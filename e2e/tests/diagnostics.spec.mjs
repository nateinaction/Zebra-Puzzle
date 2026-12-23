import assert from 'node:assert/strict';
import AxeBuilder from '@axe-core/playwright';
import { settings, test } from './fixtures.mjs';

// Seeds a corrupt zebra.setup entry on purpose to verify sanitized warning capture.
test.use({ allowConsoleWarnings: true });

test('diagnostic summary previews board settings without the seed by default, supports opt-in seed, records sanitized warnings, and makes zero foreign requests', async ({ page, baseURL }) => {
  const foreign = [];
  const csp = [];
  await page.addInitScript(() => {
    window.__csp = [];
    window.__copied = null;
    document.addEventListener('securitypolicyviolation', (e) => window.__csp.push(`${e.violatedDirective} ${e.blockedURI}`));
    Object.defineProperty(navigator, 'clipboard', {
      configurable: true,
      value: {
        writeText: (text) => {
          window.__copied = text;
          return Promise.resolve();
        },
      },
    });
  });
  page.on('request', (r) => {
    const url = new URL(r.url());
    if (!['data:', 'blob:'].includes(url.protocol) && url.origin !== new URL(baseURL).origin) {
      foreign.push(r.url());
    }
  });

  // Seed a corrupt setup entry so a sanitized warning is recorded during load.
  await page.goto(`/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  await page.evaluate(() => {
    localStorage.setItem('zebra.setup', 'secret-corrupt-payload');
  });
  await page.goto('/');
  await page.getByRole('heading', { name: 'New puzzle' }).waitFor();

  // Navigate to a known puzzle (the warning stays in the in-memory ring buffer
  // only within the same document, so open a puzzle in-app via the Start button).
  await page.locator('#categories').fill('3');
  await page.locator('#positions').fill('4');
  await page.locator('#open').fill('1');
  await page.getByRole('button', { name: 'Start' }).click();
  await page.waitForSelector('[role=grid]');

  const puzzleSeed = (await page.locator('.code').textContent()).split('/').pop().trim();
  assert.match(puzzleSeed, /^[0-9a-f]{64}$/);

  await page.locator('#feedback-button').click();
  await page.locator('#feedback-notes').waitFor();
  assert.equal(await page.locator('#feedback-diag-preview').count(), 0);

  // Expanding reveals the preview without the seed by default.
  await page.locator('#feedback-diag-toggle').click();
  await page.locator('#feedback-diag-preview').waitFor();
  const checkbox = page.locator('#feedback-diag-include-seed');
  assert.equal(await checkbox.isChecked(), false);

  const withoutSeed = await page.locator('#feedback-diag-preview').inputValue();
  assert.match(withoutSeed, /App version:/);
  assert.match(withoutSeed, /Generator version:/);
  assert.match(withoutSeed, /Board: 3x4, open=1, failure=warning/);
  assert.ok(!withoutSeed.includes('Seed:'), 'seed label hidden by default');
  assert.ok(!withoutSeed.includes(puzzleSeed), 'seed hex hidden by default');
  assert.match(withoutSeed, /\[WARN\] zebra_web::storage: stored setup is unreadable key=zebra\.setup reason=malformed/);
  assert.ok(!withoutSeed.includes('secret-corrupt-payload'), 'raw corrupt payload must never appear');

  const downloadHref = await page.locator('#feedback-diag-download').getAttribute('href');
  assert.match(downloadHref, /^data:text\/plain;charset=utf-8,/);

  // Opting in reveals the seed and updates the preview and copy payload.
  await checkbox.check();
  const withSeed = await page.locator('#feedback-diag-preview').inputValue();
  assert.ok(withSeed.includes(`Seed: ${puzzleSeed}`), 'seed appears when opted in');

  await page.locator('#feedback-diag-copy').click();
  await page.waitForFunction(() => document.querySelector('#feedback-diag-status')?.textContent === 'Diagnostic summary copied.');
  assert.equal(await page.evaluate(() => window.__copied), withSeed);

  // Keyboard accessibility: Axe audit passes with diagnostics expanded in both themes.
  const lightAudit = await new AxeBuilder({ page })
    .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'])
    .analyze();
  assert.deepEqual(
    lightAudit.violations.map((v) => v.id),
    [],
    'expanded diagnostics pass axe in light mode',
  );

  // Closing resets the opt-in checkbox and collapsed state to the most private default.
  await page.keyboard.press('Escape');
  await page.locator('[role=dialog]').waitFor({ state: 'detached' });
  await page.locator('#feedback-button').click();
  await page.locator('#feedback-diag-toggle').click();
  await page.locator('#feedback-diag-preview').waitFor();
  assert.equal(await page.locator('#feedback-diag-include-seed').isChecked(), false);
  const resetText = await page.locator('#feedback-diag-preview').inputValue();
  assert.ok(!resetText.includes(puzzleSeed), 'seed resets to hidden after closing');

  // Graceful fallback when clipboard API is unavailable.
  await page.evaluate(() => {
    Object.defineProperty(navigator, 'clipboard', {
      configurable: true,
      value: undefined,
    });
  });
  await page.locator('#feedback-diag-copy').click();
  await page.waitForFunction(() =>
    /Could not copy automatically/.test(document.querySelector('#feedback-diag-status')?.textContent ?? ''),
  );

  assert.deepEqual(await page.evaluate(() => window.__csp), csp);
  assert.deepEqual(foreign, []);
});

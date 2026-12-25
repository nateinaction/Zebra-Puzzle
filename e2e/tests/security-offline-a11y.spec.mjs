import assert from 'node:assert/strict';
import AxeBuilder from '@axe-core/playwright';
import {
  choose,
  chooseLanguage,
  closeSettings,
  openClueExplanation,
  openDataPage,
  openSettings,
  settings,
  solve,
  test,
} from './fixtures.mjs';

test('the page works under its Content Security Policy and talks only to its own server', async ({ page, baseURL }) => {
  const violations = [];
  const foreign = [];
  await page.addInitScript(() => {
    window.__csp = [];
    document.addEventListener('securitypolicyviolation', (e) => window.__csp.push(`${e.violatedDirective} ${e.blockedURI}`));
  });
  page.on('console', (m) => { if (/Content Security Policy|Refused to/.test(m.text())) violations.push(m.text()); });
  page.on('request', (r) => {
    const url = new URL(r.url());
    if (!['data:', 'blob:'].includes(url.protocol) && url.origin !== new URL(baseURL).origin) foreign.push(r.url());
  });
  const csp = (await (await page.request.get('/index.html')).text()).match(/Content-Security-Policy"\s+content="([^"]+)"/);
  if (!csp) return; // the development build has no policy; only the real site is checked
  await page.goto(`/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  await page.locator('[data-state=open] button.cand[data-status=candidate]').first().click();
  await page.locator('#pop-primary').click();
  await chooseLanguage(page, 'Español');
  await openClueExplanation(page);
  await page.goto('/');
  await openDataPage(page);
  assert.deepEqual(await page.evaluate(() => window.__csp), []);
  assert.deepEqual(violations, []);
  assert.deepEqual(foreign, []);
});

test('after one visit the game reloads and plays offline', async ({ page, context }) => {
  const probe = await page.request.get('/sw.js');
  if (!probe.ok()) return; // the development build has no service worker
  await page.goto('/');
  await page.getByRole('heading', { name: 'New puzzle' }).waitFor();
  // Wait for the worker to take over and fill its cache.
  await page.waitForFunction(async () => {
    const reg = await navigator.serviceWorker.ready;
    const keys = await caches.keys();
    const files = keys.length ? await (await caches.open(keys[0])).keys() : [];
    return Boolean(reg.active) && files.length >= 8;
  });
  await page.reload();
  await page.waitForFunction(() => navigator.serviceWorker.controller !== null);
  await context.setOffline(true);
  // Export works with no network at all.
  await page.goto('/');
  await openDataPage(page);
  assert.match(await page.locator('#download').getAttribute('href'), /^data:application\/json/);
  await page.goto(`/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  await page.locator('[data-state=open] button.cand[data-status=candidate]').first().click();
  await page.locator('#pop-primary').click();
  await page.locator('.announcer p').first().waitFor();
  await page.goto('/');
  await page.getByRole('heading', { name: 'New puzzle' }).waitFor();
  await context.setOffline(false);
});

test('the shell serves manifest and favicon, applies the saved theme before wasm boots, and clears the loading indicator', async ({ page }) => {
  const probe = await page.request.get('/start.js');
  if (!probe.ok()) return; // the development build has no static shell
  const manifestRes = await page.request.get('/manifest.webmanifest');
  assert.equal(manifestRes.status(), 200);
  const manifest = await manifestRes.json();
  assert.equal(manifest.display, 'standalone');
  assert.equal(manifest.start_url, './');
  const iconRes = await page.request.get('/favicon.svg');
  assert.equal(iconRes.status(), 200);

  // Save dark theme under a light OS preference, then stall wasm on reload to
  // verify pre-boot theme application and the initial loading indicator.
  await page.emulateMedia({ colorScheme: 'light' });
  await page.goto('/');
  await page.getByRole('heading', { name: 'New puzzle' }).waitFor();

  const shellMeta = await page.evaluate(() => {
    const desc = document.querySelector('meta[name="description"]')?.getAttribute('content') ?? '';
    const modulePreload = document.querySelector('link[rel="modulepreload"][href="zebra-web.js"]');
    const wasmPreload = document.querySelector('link[rel="preload"][href="zebra-web_bg.wasm"][as="fetch"]');
    const resources = performance.getEntriesByType('resource').map((r) => r.name);
    return {
      desc: desc.trim(),
      hasModulePreload: Boolean(modulePreload),
      hasWasmPreload: Boolean(wasmPreload && wasmPreload.hasAttribute('crossorigin')),
      jsCount: resources.filter((n) => n.endsWith('/zebra-web.js')).length,
      wasmCount: resources.filter((n) => n.endsWith('/zebra-web_bg.wasm')).length,
    };
  });
  assert.ok(shellMeta.desc.length > 0, 'index.html should include a meta description');
  assert.equal(shellMeta.hasModulePreload, true, 'index.html should modulepreload zebra-web.js');
  assert.equal(shellMeta.hasWasmPreload, true, 'index.html should preload zebra-web_bg.wasm with crossorigin');
  assert.equal(shellMeta.jsCount, 1, 'zebra-web.js should be fetched once (reusing modulepreload)');
  assert.equal(shellMeta.wasmCount, 1, 'zebra-web_bg.wasm should be fetched once (reusing preload)');

  await openSettings(page);
  await page.selectOption('#theme', 'dark');
  await closeSettings(page);
  // Unregister any service worker installed during the first load so the next
  // navigation fetches zebra-web_bg.wasm through page.route() instead of SW cache.
  await page.evaluate(async () => {
    if ('serviceWorker' in navigator) {
      const regs = await navigator.serviceWorker.getRegistrations();
      await Promise.all(regs.map((r) => r.unregister()));
    }
  });

  let releaseWasm;
  const wasmHeld = new Promise((resolve) => {
    releaseWasm = resolve;
  });
  await page.route('**/zebra-web_bg.wasm', async (route) => {
    await wasmHeld;
    await route.continue();
  });
  await page.goto('/', { waitUntil: 'domcontentloaded' });
  assert.equal(await page.evaluate(() => document.documentElement.dataset.theme), 'dark');
  assert.equal(await page.locator('#boot-loading').isVisible(), true);
  releaseWasm();
  await page.getByRole('heading', { name: 'New puzzle' }).waitFor();
  assert.equal(await page.locator('#boot-loading').count(), 0);
  await page.unroute('**/zebra-web_bg.wasm');
});

// An automated audit of the built page against WCAG 2.2 A and AA. It finds
// what a tool can see; the release checklist adds a human screen-reader pass.
async function audit(page, label) {
  const found = await new AxeBuilder({ page })
    .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'])
    .analyze();
  const summary = found.violations.map((v) => `${v.id}: ${v.help} (${v.nodes.length} nodes, e.g. ${v.nodes[0].target.join(' ')})`);
  assert.deepEqual(summary, [], `${label} has accessibility violations`);
}

for (const [theme, lang] of [
  ['light', 'English'],
  ['dark', 'Español'],
  ['light', 'Français'],
  ['dark', 'Deutsch'],
  ['light', 'Português'],
  ['dark', 'Русский'],
]) {
  test(`an automated accessibility audit passes in ${theme} mode (${lang})`, async ({ page }) => {
    await page.goto('/');
    await page.getByRole('heading', { name: /puzzle|rompecabezas|rätsel|quebra|головоломка/i, level: 2 }).waitFor();
    await openSettings(page);
    await page.selectOption('#theme', theme);
    await page.locator('#lang').selectOption({ label: lang });
    await audit(page, `settings (${theme}, ${lang})`);
    await closeSettings(page);
    await page.locator('#menu-button').click();
    await page.locator('#menu').waitFor();
    await audit(page, `menu open (${theme}, ${lang})`);
    await page.keyboard.press('Escape');
    await audit(page, `setup (${theme}, ${lang})`);
    await page.locator('#feedback-button').click();
    await page.locator('#feedback-notes').waitFor();
    await audit(page, `feedback dialog (${theme}, ${lang})`);
    await page.keyboard.press('Escape');
    await page.locator('[role=dialog]').waitFor({ state: 'detached' });
    await openDataPage(page);
    await audit(page, `setup with data open (${theme}, ${lang})`);
    await page.goto(`/?${settings}&failure=warning`);
    await page.waitForSelector('[role=grid]');
    await audit(page, `game (${theme}, ${lang})`);
    await page.locator('[data-state=open] button.cand[data-status=candidate]').first().click();
    await page.locator('[role=dialog]').waitFor();
    await audit(page, `game with the popover open (${theme}, ${lang})`);
    await page.keyboard.press('Escape');
    await page.locator('.clue .clue-btn').first().click();
    await page.locator('.clue [role=dialog]').waitFor();
    await audit(page, `game with a clue popup open (${theme}, ${lang})`);
    await page.keyboard.press('Escape');
    await openClueExplanation(page);
    await page.getByRole('dialog').waitFor();
    await audit(page, `game with an explanation open (${theme}, ${lang})`);
    await page.goto('/?help=1');
    await page.locator('.explain-body').first().waitFor();
    await audit(page, `help page (${theme}, ${lang})`);
  });
}

test('an automated accessibility audit finds nothing on Won and Lost states in both themes', async ({ page }) => {
  for (const theme of ['light', 'dark']) {
    await page.goto('/');
    await page.evaluate(() => localStorage.clear());
    await page.getByRole('heading', { name: 'New puzzle', level: 2 }).waitFor();
    await openSettings(page);
    await page.selectOption('#theme', theme);
    await closeSettings(page);

    // Won state
    await page.goto(`/?${settings}&failure=warning`);
    await page.waitForSelector('[role=grid]');
    await solve(page);
    await page.locator('.status-won').waitFor();
    await page.waitForFunction(() => {
      const toast = document.querySelector('.toast');
      return !toast || Number(getComputedStyle(toast).opacity) === 1;
    });
    await audit(page, `won state (${theme})`);

    // Lost state
    await page.evaluate(() => localStorage.removeItem('zebra.moves'));
    await page.goto(`/?${settings}&failure=loss`);
    await page.waitForSelector('[role=grid]');
    for (let i = 0; i < 40 && !(await page.locator('.status-lost').count()); i += 1) {
      await choose(page, page.locator('[data-state=open] button.cand[data-status=candidate]').first());
    }
    await page.locator('.status-lost').waitFor();
    await page.locator('.toast .toast-new').waitFor();
    await page.waitForFunction(() => {
      const toast = document.querySelector('.toast');
      return !toast || Number(getComputedStyle(toast).opacity) === 1;
    });
    await audit(page, `lost state (${theme})`);
  }
});

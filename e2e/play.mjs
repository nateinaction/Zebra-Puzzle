// End-to-end checks of the wiring only: the rules are tested in the core.
// Usage: BASE_URL=http://127.0.0.1:8765 node play.mjs
import assert from 'node:assert/strict';
import { chromium } from 'playwright';

const base = process.env.BASE_URL ?? 'http://127.0.0.1:8765';
const browser = await chromium.launch();
const results = [];
async function check(name, fn) {
  const page = await browser.newPage();
  const errors = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  try {
    await fn(page);
    assert.deepEqual(errors, [], 'page errors');
    results.push(`ok   ${name}`);
  } catch (e) {
    results.push(`FAIL ${name}\n     ${e.message}`);
    process.exitCode = 1;
  } finally {
    await page.close();
  }
}

const settings = 'c=3&p=4&o=1&seed=11';
const active = (page) => page.evaluate(() => document.activeElement?.id ?? '');

// Reads the revealed solution as rows of tile names.
async function solutionRows(page) {
  return page.$$eval('table.solution tr', (rows) =>
    rows.map((r) => [...r.querySelectorAll('td')].map((td) => td.textContent)));
}

// Loses on purpose (loss-on-fail) and returns the solution.
async function loseAndRead(page) {
  await page.goto(`${base}/?${settings}&failure=loss`);
  await page.waitForSelector('[role=grid]');
  for (let r = 0; r < 3; r++) {
    for (let c = 0; c < 4; c++) {
      if (await page.$('table.solution')) return solutionRows(page);
      const cell = page.locator(`#cell-${r}-${c}`);
      if ((await cell.getAttribute('data-state')) !== 'open') continue;
      for (let t = 0; t < 4; t++) {
        if (await page.$('table.solution')) return solutionRows(page);
        const cand = page.locator(`#cand-${r}-${c}-${t}`);
        if ((await cand.getAttribute('data-status')) !== 'candidate') continue;
        await cand.click();
        await page.locator('#pop-primary').click();
        break;
      }
    }
  }
  await page.waitForSelector('table.solution');
  return solutionRows(page);
}

await check('a puzzle can be played to a Win by mouse', async (page) => {
  const rows = await loseAndRead(page);
  assert.equal(rows.length, 3);
  await page.goto(`${base}/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  for (let r = 0; r < 3; r++) {
    for (let c = 0; c < 4; c++) {
      const cell = page.locator(`#cell-${r}-${c}`);
      if ((await cell.getAttribute('data-state')) !== 'open') continue;
      await cell.locator(`button[aria-label^="${rows[r][c]},"]`).click();
      await page.locator('#pop-primary').click();
    }
  }
  await page.getByText('You solved it.').first().waitFor();
  assert.equal(await page.locator('[data-state=open]').count(), 0);
});

await check('a wrong move under loss-on-fail ends in a Loss and reveals the solution', async (page) => {
  const rows = await loseAndRead(page);
  assert.ok(rows.every((r) => r.length === 4));
  await page.getByText('The puzzle is lost.').first().waitFor();
});

await check('warning-only refuses a wrong move and names a clue', async (page) => {
  const rows = await loseAndRead(page);
  await page.goto(`${base}/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  // Find an open cell and choose a tile that is not its answer.
  const cell = page.locator('[data-state=open]').first();
  const id = await cell.getAttribute('id');
  const [, r, c] = id.split('-').map(Number);
  const wrong = rows[r].find((_, i) => i !== c);
  await cell.locator(`button[aria-label^="${wrong},"]`).click();
  await page.locator('#pop-primary').click();
  await page.locator('p.message.warn').waitFor();
  assert.match(await page.locator('p.message.warn').textContent(), /breaks clue \d+/);
  assert.equal(await page.locator(`#cell-${r}-${c}`).getAttribute('data-state'), 'open');
});

await check('the board can be played by keyboard alone', async (page) => {
  await page.goto(`${base}/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  // Exactly one cell is a tab stop.
  assert.equal(await page.locator('[role=gridcell][tabindex="0"]').count(), 1);
  await page.locator('[role=gridcell][tabindex="0"]').focus();
  await page.keyboard.press('ArrowDown');
  await page.keyboard.press('ArrowRight');
  const cellId = await active(page);
  assert.match(cellId, /^cell-/);
  if ((await page.locator(`#${cellId}`).getAttribute('data-state')) !== 'open') return;
  await page.keyboard.press('Enter');
  assert.match(await active(page), /^cand-/);
  await page.keyboard.press('ArrowRight');
  const candId = await active(page);
  await page.keyboard.press('Enter');
  await page.locator('#pop-primary').waitFor();
  await page.waitForFunction(() => document.activeElement?.id === 'pop-primary');
  await page.keyboard.press('Escape');
  await page.waitForFunction((id) => document.activeElement?.id === id, candId);
  // The cell can be described on request.
  await page.keyboard.press('Escape');
  await page.keyboard.press('i');
  await page.locator('.announcer p', { hasText: 'Candidates:' }).first().waitFor();
});

await check('every cell state is shown in text as well as styling', async (page) => {
  await page.goto(`${base}/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  const labels = await page.$$eval('[role=gridcell]', (cs) => cs.map((c) => c.getAttribute('aria-label')));
  assert.ok(labels.every((l) => l && l.length > 0));
  assert.ok(labels.some((l) => l.endsWith('given.')));
});

await check('the page respects reduced motion and does not animate', async (page) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.goto(`${base}/?${settings}`);
  await page.waitForSelector('[role=grid]');
  const animated = await page.evaluate(() => document.getAnimations().length);
  assert.equal(animated, 0);
});

await check('clues are grouped, drawn, switchable and can be marked as used', async (page) => {
  await page.goto(`${base}/?${settings}&failure=warning`);
  await page.waitForSelector('.clue');
  assert.ok((await page.locator('.clue-group').count()) >= 2);
  const names = await page.$$eval('.clue [role=img]', (els) => els.map((e) => e.getAttribute('aria-label')));
  assert.ok(names.length > 0 && names.every((n) => n && n.endsWith('.')));
  // Pictures are the default view, and every card carries a text tag.
  assert.equal(await page.locator('.clue .picture-wrap').first().isVisible(), true);
  assert.equal(await page.locator('.clue .words').first().isVisible(), false);
  assert.ok((await page.locator('.clue .tag').first().textContent()).length > 0);
  await page.getByRole('button', { name: 'Words' }).click();
  assert.equal(await page.locator('.clue .words').first().isVisible(), true);
  assert.equal(await page.locator('.clue .picture-wrap').first().isVisible(), false);
  assert.equal(await page.getByRole('button', { name: 'Words' }).getAttribute('aria-pressed'), 'true');
  // Marking as used is visible and keyboard operable.
  const first = page.locator('.clue').first();
  const button = first.locator('button.used');
  await button.focus();
  await page.keyboard.press('Enter');
  assert.equal(await first.getAttribute('data-used'), 'true');
  assert.equal(await button.getAttribute('aria-pressed'), 'true');
  await page.keyboard.press('Enter');
  assert.equal(await first.getAttribute('data-used'), 'false');
});

await check('a warning highlights the clue it names', async (page) => {
  const rows = await loseAndRead(page);
  await page.goto(`${base}/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  const cell = page.locator('[data-state=open]').first();
  const [, r, c] = (await cell.getAttribute('id')).split('-').map(Number);
  const wrong = rows[r].find((_, i) => i !== c);
  await cell.locator(`button[aria-label^="${wrong},"]`).click();
  await page.locator('#pop-primary').click();
  const text = await page.locator('p.message.warn').textContent();
  const number = Number(text.match(/clue (\d+)/)[1]);
  const marked = page.locator('.clue[data-broken=true]');
  await marked.first().waitFor();
  assert.equal(await marked.count(), 1);
  assert.equal(await marked.locator('.num').textContent(), `${number}`);
});

await check('the setup form starts a puzzle with the chosen settings', async (page) => {
  await page.goto(`${base}/`);
  await page.getByRole('heading', { name: 'New puzzle' }).waitFor();
  await page.fill('#categories', '3');
  await page.fill('#positions', '4');
  await page.getByRole('button', { name: 'None' }).click();
  assert.equal(await page.inputValue('#open'), '0');
  await page.getByRole('button', { name: 'Many' }).click();
  assert.equal(await page.inputValue('#open'), '4');
  await page.getByRole('button', { name: 'Some' }).click();
  assert.equal(await page.inputValue('#open'), '2');
  // Each failure option is explained where it is chosen.
  for (const id of ['f-warning', 'f-loss', 'f-quiet']) {
    const described = await page.locator(`#${id}`).getAttribute('aria-describedby');
    assert.ok((await page.locator(`#${described}`).textContent()).length > 10);
  }
  await page.locator('#f-loss').check();
  await page.getByRole('button', { name: 'Start' }).click();
  await page.waitForSelector('[role=grid]');
  assert.equal(await page.locator('[role=row]').count(), 3);
  assert.equal(await page.locator('[data-state=given]').count(), 2);
  const url = new URL(page.url());
  assert.equal(url.searchParams.get('failure'), 'loss');
  assert.equal(url.searchParams.get('seed').length, 64);
  // The address reproduces the same puzzle.
  const first = await page.locator('.clue .words').allTextContents();
  await page.goto(page.url());
  await page.waitForSelector('[role=grid]');
  assert.deepEqual(await page.locator('.clue .words').allTextContents(), first);
});

await check('impossible settings show a readable message', async (page) => {
  await page.goto(`${base}/`);
  await page.getByRole('heading', { name: 'New puzzle' }).waitFor();
  await page.fill('#categories', '2');
  await page.getByRole('button', { name: 'Start' }).click();
  await page.getByText('A board needs at least 3 rows.').waitFor();
  await page.fill('#categories', '3');
  await page.fill('#positions', '4');
  await page.fill('#open', '40');
  await page.getByRole('button', { name: 'Start' }).click();
  await page.getByText(/At most \d+ given positions fit/).waitFor();
  await page.fill('#open', '12');
  await page.getByRole('button', { name: 'Start' }).click();
  await page.getByText(/No puzzle with these settings/).waitFor();
});

console.log(results.join('\n'));
await browser.close();

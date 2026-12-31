import assert from 'node:assert/strict';
import {
  chooseClueView,
  chooseLanguage,
  closeScreen,
  loseAndRead,
  openSettings,
  recordTones,
  settings,
  test,
  tones,
} from './fixtures.mjs';

test('switching language updates every sentence, including clues and tile names', async ({ page }) => {
  await page.goto(`/?${settings}&failure=warning`);
  await page.waitForSelector('.clue');
  await chooseClueView(page, 'words');
  const before = await page.locator('.clue .words').first().textContent();
  const cellBefore = await page.locator('#cell-0-0').getAttribute('aria-label');
  const rowBefore = await page.locator('.rowhead').first().textContent();
  await openSettings(page);
  await page.locator('#lang').selectOption('es');
  await page.waitForFunction(() => document.documentElement.lang === 'es');
  assert.equal(await page.locator('#lang').inputValue(), 'es');
  await closeScreen(page);
  const after = await page.locator('.clue .words').first().textContent();
  assert.notEqual(after, before);
  assert.match(after, /está/);
  assert.notEqual(await page.locator('#cell-0-0').getAttribute('aria-label'), cellBefore);
  assert.notEqual(await page.locator('.rowhead').first().textContent(), rowBefore);
  assert.equal(await page.getByRole('heading', { level: 1 }).textContent(), 'Rompecabezas de la cebra');
  // The choice is remembered, and the setup form follows it.
  await page.goto('/');
  await page.getByRole('heading', { name: 'Nuevo rompecabezas' }).waitFor();
  assert.equal(await page.evaluate(() => document.documentElement.lang), 'es');
  await chooseLanguage(page, 'English');
  await page.getByRole('heading', { name: 'New puzzle' }).waitFor();
});

test('the browser language is the first choice, and English the fallback', async ({ browser, baseURL }) => {
  for (const [locale, heading] of [
    ['es-ES', 'Nuevo rompecabezas'],
    ['fr-FR', 'Nouveau puzzle'],
    ['de-DE', 'Neues Rätsel'],
    ['pt-BR', 'Novo quebra-cabeça'],
    ['pt-PT', 'Novo quebra-cabeça'],
    ['ru-RU', 'Новая головоломка'],
    ['ja-JP', 'New puzzle'],
  ]) {
    const context = await browser.newContext({ locale, baseURL });
    try {
      const page = await context.newPage();
      await page.goto('/');
      await page.getByRole('heading', { name: heading, level: 2 }).waitFor();
    } finally {
      await context.close();
    }
  }
});

test('every language can be chosen in Settings and reads without a missing message', async ({ page }) => {
  const languages = [
    ['en', 'English', 'Zebra Puzzle'],
    ['es', 'Español', 'Rompecabezas de la cebra'],
    ['fr', 'Français', 'Puzzle du zèbre'],
    ['de', 'Deutsch', 'Zebrarätsel'],
    ['pt', 'Português', 'Quebra-cabeça da zebra'],
    ['ru', 'Русский', 'Загадка зебры'],
  ];
  await page.goto(`/?${settings}&failure=warning`);
  await page.waitForSelector('.clue');
  await chooseClueView(page, 'words');
  await openSettings(page);
  // One option per language, each named in its own language.
  assert.deepEqual(await page.locator('#lang option').allTextContents(), languages.map(([, name]) => name));
  await closeScreen(page);
  const bad = /\[(Format|MissingMessage|BadSource|UnnamedTile)/;
  for (const [tag, , title] of languages) {
    await openSettings(page);
    await page.locator('#lang').selectOption(tag);
    await page.waitForFunction((t) => document.documentElement.lang === t, tag);
    assert.equal(await page.locator('#lang').inputValue(), tag);
    assert.equal(await page.locator(`#lang option[value=${tag}]`).getAttribute('lang'), tag);
    await closeScreen(page);
    assert.equal(await page.getByRole('heading', { level: 1 }).textContent(), title);
    // Every clue is a sentence in this language, with its first letter a capital.
    const sentences = await page.locator('.clue .words').allTextContents();
    assert.ok(sentences.length > 0);
    for (const s of sentences) {
      assert.match(s, /^\p{Lu}.*\.$/u, `${tag}: ${s}`);
    }
    // A move is announced in this language, and nothing on the page is an error.
    const cell = page.locator('[data-state=open]').first();
    await cell.locator('button.cand[data-status=candidate]').first().click();
    await page.locator('#pop-primary').click();
    await page.locator('.toast').waitFor();
    assert.doesNotMatch(await page.locator('body').innerText(), bad, tag);
    assert.doesNotMatch(await page.locator('.announcer').textContent(), bad, tag);
    await page.locator('.toast').waitFor({ state: 'detached', timeout: 4000 });
  }
});

test('the theme follows the system, can be chosen, and is remembered', async ({ page }) => {
  await page.emulateMedia({ colorScheme: 'light' });
  await page.goto('/');
  const background = () => page.evaluate(() => getComputedStyle(document.body).backgroundColor);
  const themeColorMedia = () => page.evaluate(() => {
    const metas = [...document.querySelectorAll('meta[name="theme-color"][data-scheme]')];
    return Object.fromEntries(metas.map((m) => [m.dataset.scheme, m.getAttribute('media')]));
  });
  const isProductionShell = await page.evaluate(
    () => document.querySelector('link[rel="manifest"]') !== null,
  );
  const hasThemeColorMeta = Object.keys(await themeColorMedia()).length > 0;
  if (isProductionShell) {
    assert.equal(
      hasThemeColorMeta,
      true,
      'production shell must define theme-color meta tags with data-scheme',
    );
  }
  const light = await background();
  await page.emulateMedia({ colorScheme: 'dark' });
  const system = await background();
  assert.notEqual(system, light);
  if (isProductionShell) {
    assert.deepEqual(await themeColorMedia(), {
      light: '(prefers-color-scheme: light)',
      dark: '(prefers-color-scheme: dark)',
    });
  }
  // Choosing light overrides a dark system.
  await openSettings(page);
  await page.selectOption('#theme', 'light');
  assert.equal(await page.evaluate(() => document.documentElement.dataset.theme), 'light');
  assert.equal(await background(), light);
  if (isProductionShell) {
    assert.deepEqual(await themeColorMedia(), { light: 'all', dark: 'not all' });
  }
  // Choosing dark overrides a light system, and persists.
  await page.emulateMedia({ colorScheme: 'light' });
  await page.selectOption('#theme', 'dark');
  assert.equal(await background(), system);
  if (isProductionShell) {
    assert.deepEqual(await themeColorMedia(), { light: 'not all', dark: 'all' });
  }
  await page.goto('/');
  // The theme is applied once the game has started, a moment after the page loads.
  await page.waitForFunction(() => document.documentElement.dataset.theme === 'dark');
  if (isProductionShell) {
    assert.deepEqual(await themeColorMedia(), { light: 'not all', dark: 'all' });
  }
  await openSettings(page);
  assert.equal(await page.locator('#theme').inputValue(), 'dark');
  await page.selectOption('#theme', 'system');
  assert.equal(await page.evaluate(() => document.documentElement.dataset.theme ?? ''), '');
  if (isProductionShell) {
    assert.deepEqual(await themeColorMedia(), {
      light: '(prefers-color-scheme: light)',
      dark: '(prefers-color-scheme: dark)',
    });
  }
});

test('sound is on by default, cues go with text, and no audio files are fetched', async ({ page, browser, baseURL }) => {
  const media = [];
  page.on('request', (r) => {
    if (r.resourceType() === 'media' || /\.(mp3|wav|ogg|m4a|aac|flac)(\?|$)/.test(r.url())) media.push(r.url());
  });
  await page.addInitScript(recordTones);
  await page.goto(`/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  await openSettings(page);
  assert.equal(await page.locator('#sound-toggle').isChecked(), true);
  await closeScreen(page);
  // A right move sounds the Correct cue (two tones) and says so in text.
  const cell = page.locator('[data-state=open]').first();
  const [, r, c] = (await cell.getAttribute('id')).split('-').map(Number);
  const rows = await (async () => {
    const ctx = await browser.newContext({ baseURL });
    try {
      const other = await ctx.newPage();
      return await loseAndRead(other);
    } finally {
      await ctx.close();
    }
  })();
  await cell.locator(`button[aria-label^="${rows[r][c]},"]`).click();
  await page.locator('#pop-primary').click();
  await page.locator('.announcer p', { hasText: 'chosen for' }).waitFor();
  assert.equal(await tones(page), 2);
  // A wrong move sounds the Wrong cue and shows a warning.
  const next = page.locator('[data-state=open]').first();
  const [, r2, c2] = (await next.getAttribute('id')).split('-').map(Number);
  const labels = await next.locator('button.cand[data-status=candidate]').evaluateAll((bs) => bs.map((b) => b.getAttribute('aria-label')));
  const wrong = labels.find((l) => !l.startsWith(`${rows[r2][c2]},`));
  await next.locator(`button[aria-label="${wrong}"]`).click();
  await page.locator('#pop-primary').click();
  await page.locator('.toast.warn').waitFor();
  assert.equal(await tones(page), 4);
  assert.deepEqual(media, []);
});

test('the sound switch and volume work by keyboard and are remembered', async ({ page }) => {
  await page.addInitScript(recordTones);
  await page.goto(`/?${settings}&failure=loss`);
  await page.waitForSelector('[role=grid]');
  await openSettings(page);
  await page.locator('#sound-toggle').focus();
  await page.keyboard.press('Space');
  assert.equal(await page.locator('#sound-toggle').isChecked(), false);
  await closeScreen(page);
  await page.locator('[data-state=open] button.cand[data-status=candidate]').first().click();
  await page.locator('#pop-primary').click();
  await page.waitForTimeout(100);
  assert.equal(await tones(page), 0);
  await page.goto(`/?${settings}&failure=loss`);
  await openSettings(page);
  assert.equal(await page.locator('#sound-toggle').isChecked(), false);
  await page.locator('#sound-toggle').check();
  await page.fill('#volume', '0');
  await page.goto(`/?${settings}&failure=loss`);
  await openSettings(page);
  assert.equal(await page.inputValue('#volume'), '0');
  assert.equal(await page.locator('#sound-toggle').isChecked(), true);
});

test('under Quiet no cue marks a single move, but the end still sounds', async ({ page }) => {
  await page.addInitScript(recordTones);
  await page.goto(`/?${settings}&failure=quiet`);
  await page.waitForSelector('[role=grid]');
  for (let r = 0; r < 3; r++) {
    for (let c = 0; c < 4; c++) {
      const cell = page.locator(`#cell-${r}-${c}`);
      if ((await cell.getAttribute('data-state')) !== 'open') continue;
      const cand = cell.locator('button.cand[data-status=candidate]').first();
      if (!(await cand.count())) continue;
      await cand.click();
      await page.locator('#pop-primary').click();
      if (await page.$('.status-lost, .status-won')) break;
      assert.equal(await tones(page), 0, 'no per-move cue under Quiet');
    }
  }
  await page.waitForSelector('.status-lost, .status-won');
  assert.ok((await tones(page)) >= 4, 'the end cue played');
});

test('volume slider shows percent readout, aria-valuetext, and plays a preview tone on change', async ({ page }) => {
  await page.addInitScript(recordTones);
  await page.goto(`/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  await openSettings(page);
  const slider = page.locator('#volume');
  const readout = page.locator('#volume-value');
  await readout.waitFor();
  const initial = await readout.textContent();
  assert.match(initial, /^\d+%$/);
  assert.equal(await slider.getAttribute('aria-valuetext'), initial);

  const before = await tones(page);
  await slider.fill('75');
  assert.equal(await readout.textContent(), '75%');
  assert.equal(await slider.getAttribute('aria-valuetext'), '75%');
  assert.ok((await tones(page)) > before, 'changing volume plays a preview tone');
});

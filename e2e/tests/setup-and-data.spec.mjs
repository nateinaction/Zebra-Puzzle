import assert from 'node:assert/strict';
import {
  chooseClueView,
  closeSettings,
  clueAction,
  loseAndRead,
  openData,
  openDataPage,
  openSettings,
  playSolution,
  settings,
  test,
} from './fixtures.mjs';

test('the setup form starts a puzzle with the chosen settings', async ({ page }) => {
  await page.goto('/');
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

// Submitting an unsolvable board (open=12 on 3x4) intentionally logs tracing::warn!.
test.describe(() => {
  test.use({ allowConsoleWarnings: true });

  test('impossible settings show a readable message', async ({ page }) => {
    await page.goto('/');
    await page.getByRole('heading', { name: 'New puzzle' }).waitFor();
    await page.fill('#categories', '2');
    await page.getByRole('button', { name: 'Start' }).click();
    await page.getByText('A board needs at least 3 categories.').waitFor();
    await page.fill('#categories', '3');
    await page.fill('#positions', '4');
    await page.fill('#open', '40');
    await page.getByRole('button', { name: 'Start' }).click();
    await page.getByText(/At most \d+ open clues fit/).waitFor();
    await page.fill('#open', '12');
    await page.getByRole('button', { name: 'Start' }).click();
    await page.getByText(/No puzzle with these settings/).waitFor();
  });
});

test('finished puzzles are recorded in totals and move the starting default', async ({ page }) => {
  const rows = await loseAndRead(page);
  await playSolution(page, rows, 'warning');
  await page.getByText('You solved it.').first().waitFor();
  await openData(page);
  const totals = await page.locator('#totals').textContent();
  assert.match(totals, /3x4\/loss: 0 won, 1 lost/);
  assert.match(totals, /3x4\/warning: 1 won, 0 lost/);
  await closeSettings(page);
  // Default for 3x4 is 2; a loss raised it to 3 and an unaided win lowered it back to 2.
  await page.fill('#categories', '3');
  await page.fill('#positions', '4');
  assert.equal(await page.inputValue('#open'), '2');
});

test('an aided win does not lower the default', async ({ page }) => {
  const rows = await loseAndRead(page); // a loss raises the 3x4 default from 2 to 3
  await page.goto(`/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  // One wrong move first, so the win is aided.
  const first = page.locator('[data-state=open]').first();
  const [, r0, c0] = (await first.getAttribute('id')).split('-').map(Number);
  await first.locator(`button[aria-label^="${rows[r0].find((_, i) => i !== c0)},"]`).click();
  await page.locator('#pop-primary').click();
  await page.locator('.toast.warn').waitFor();
  for (let r = 0; r < 3; r++) {
    for (let c = 0; c < 4; c++) {
      const cell = page.locator(`#cell-${r}-${c}`);
      if ((await cell.getAttribute('data-state')) !== 'open') continue;
      await cell.locator(`button[aria-label^="${rows[r][c]},"]`).click();
      await page.locator('#pop-primary').click();
    }
  }
  await page.getByText('You solved it.').first().waitFor();
  await openData(page);
  await closeSettings(page);
  await page.fill('#categories', '3');
  await page.fill('#positions', '4');
  assert.equal(await page.inputValue('#open'), '3');
});

test('an aided win still does not lower the default after a reload', async ({ page }) => {
  const rows = await loseAndRead(page); // a loss raises the 3x4 default from 2 to 3
  await page.goto(`/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  // Trigger a warning, then reload before solving so warned must survive storage.
  const first = page.locator('[data-state=open]').first();
  const [, r0, c0] = (await first.getAttribute('id')).split('-').map(Number);
  await first.locator(`button[aria-label^="${rows[r0].find((_, i) => i !== c0)},"]`).click();
  await page.locator('#pop-primary').click();
  await page.locator('.toast.warn').waitFor();
  await page.reload();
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
  await openData(page);
  await closeSettings(page);
  await page.fill('#categories', '3');
  await page.fill('#positions', '4');
  assert.equal(await page.inputValue('#open'), '3');
});

test('the clue view is remembered', async ({ page }) => {
  await page.goto(`/?${settings}`);
  await page.waitForSelector('.clue');
  await chooseClueView(page, 'words');
  await page.goto(`/?${settings}`);
  await page.waitForSelector('.clue');
  assert.equal(await page.locator('.clue .words').first().isVisible(), true);
  await openSettings(page);
  assert.equal(await page.locator('#clue-view-words').getAttribute('aria-pressed'), 'true');
});

test('tile set choices persist and decide which families are drawn', async ({ page }) => {
  await openData(page);
  // Every set starts on; "Clear all" then one pick leaves just that one.
  assert.ok((await page.locator('.tilesets input:checked').count()) > 30);
  await page.locator('#ts-none').click();
  assert.equal(await page.locator('.tilesets input:checked').count(), 0);
  await page.locator('#ts-shapes').check();
  await openData(page);
  assert.equal(await page.locator('#ts-shapes').isChecked(), true);
  assert.equal(await page.locator('#ts-music').isChecked(), false);
  await closeSettings(page);
  await page.fill('#categories', '4');
  await page.getByRole('button', { name: 'Start' }).click();
  await page.waitForSelector('[role=grid]');
  const heads = await page.locator('.rowhead').allTextContents();
  assert.ok(heads.length === 4 && heads.every((h) => h.endsWith('shapes')), heads.join());
  // Picking themes by name draws exactly those.
  await openData(page);
  await page.locator('#ts-shapes').uncheck();
  for (const id of ['music', 'sports', 'health']) await page.locator(`#ts-${id}`).check();
  await closeSettings(page);
  await page.fill('#categories', '3');
  await page.getByRole('button', { name: 'Start' }).click();
  await page.waitForSelector('[role=grid]');
  const themed = (await page.locator('.rowhead').allTextContents()).join('|');
  for (const word of ['Music', 'Sports', 'Health']) assert.ok(themed.includes(word), themed);
  // With no set on, there is nothing to draw.
  await openData(page);
  await page.locator('#ts-none').click();
  await closeSettings(page);
  await page.getByRole('button', { name: 'Start' }).click();
  await page.getByText(/Enable more tile sets/).waitFor();
});

test('Your data is a page in the hamburger menu, off the setup form, and easy to touch', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('heading', { name: 'New puzzle' }).waitFor();
  assert.equal(await page.locator('#data').count(), 0);
  await page.locator('#menu-button').click();
  assert.equal(await page.locator('#menu').getByRole('button', { name: 'Your data' }).count(), 1);
  await page.locator('#menu-data').click();
  await page.locator('#data').waitFor();
  await page.waitForFunction(() => document.activeElement?.id === 'screen-back');
  assert.equal(await page.getByRole('heading', { name: 'Your data', level: 2 }).count(), 1);
  // Every button, link and field is at least 44 CSS pixels tall; checkboxes sit in a row that tall.
  const small = await page.evaluate(() => {
    const out = [];
    for (const el of document.querySelectorAll('#data button, #data a, #data textarea, #data label')) {
      const h = el.getBoundingClientRect().height;
      if (h > 0 && h < 44) out.push(`${el.id || el.tagName}:${Math.round(h)}`);
    }
    return out;
  });
  assert.deepEqual(small, []);
  assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), true);
  await page.locator('#screen-back').click();
  await page.getByRole('heading', { name: 'New puzzle' }).waitFor();
  assert.equal(await page.locator('#data').count(), 0);
});

test('sets that share an emoji are never on one board, so they cannot fill it together', async ({ page }) => {
  await openData(page);
  await page.locator('#ts-none').click();
  for (const id of ['farm', 'ungulates', 'herbivores']) await page.locator(`#ts-${id}`).check();
  await closeSettings(page);
  await page.fill('#categories', '3');
  await page.getByRole('button', { name: 'Start' }).click();
  await page.getByText(/can be played together/).waitFor();
  await openDataPage(page);
  // Adding sets that share nothing with them makes a board possible.
  await page.locator('#ts-music').check();
  await page.locator('#ts-sports').check();
  await closeSettings(page);
  await page.getByRole('button', { name: 'Start' }).click();
  await page.waitForSelector('[role=grid]');
  const heads = (await page.locator('.rowhead').allTextContents()).join('|');
  const overlapping = ['Farm animals', 'Ungulates', 'Herbivores'].filter((n) => heads.includes(n));
  assert.ok(overlapping.length <= 1, heads);
});

test('the new sets are offered, and jellyfish turns up even in the smallest sea boards', async ({ page }) => {
  await openData(page);
  const wanted = ['plants', 'weather', 'weapons', 'birds', 'occupations', 'flags', 'bugs', 'farm', 'wildlife', 'ungulates', 'herbivores', 'carnivores', 'mythical', 'halloween', 'christmas', 'winter', 'astronomy', 'moon-phases', 'vegetables', 'drinks', 'desserts', 'breakfast', 'handheld', 'sports', 'music', 'technology', 'health'];
  for (const id of wanted) assert.equal(await page.locator(`#ts-${id}`).count(), 1, id);
  assert.equal(await page.locator('#ts-nature').count(), 0);
  await page.locator('#ts-none').click();
  for (const id of ['sea', 'music', 'sports']) await page.locator(`#ts-${id}`).check();
  await closeSettings(page);
  await page.fill('#categories', '3');
  await page.fill('#positions', '4');
  await page.getByRole('button', { name: 'Start' }).click();
  await page.waitForSelector('[role=grid]');
  assert.ok((await page.content()).includes('🪼'));
});

test('export and import round trip, and a bad file changes nothing', async ({ page }) => {
  await openData(page);
  const href = await page.locator('#download').getAttribute('href');
  const doc = JSON.parse(decodeURIComponent(href.split(',')[1]));
  assert.equal(doc.format, 'zebra-player-data');
  assert.ok(Object.values(doc.sections).every((s) => s.version === 1));
  doc.sections.difficulty.data.frozen = true;
  await page.fill('#import-text', JSON.stringify(doc));
  await page.locator('#import-preview').click();
  await page.getByText(/This file holds/).waitFor();
  await page.locator('#import-apply').click();
  await page.getByText('Your data was replaced.').waitFor();
  await openData(page);
  assert.equal(await page.locator('#frozen').isChecked(), true);
  // A bad file is refused with a message and leaves the data alone.
  await page.fill('#import-text', JSON.stringify({ format: 'zebra-player-data', sections: {} }));
  await page.locator('#import-preview').click();
  await page.getByText(/not a valid data file/).waitFor();
  assert.equal(await page.locator('#import-apply').isDisabled(), true);
  const wrongVersion = JSON.parse(JSON.stringify(doc));
  wrongVersion.sections.totals.version = 2;
  await page.fill('#import-text', JSON.stringify(wrongVersion));
  await page.locator('#import-preview').click();
  await page.getByText(/newer or unknown version of the totals section/).waitFor();
  await openData(page);
  assert.equal(await page.locator('#frozen').isChecked(), true);
  // Erase puts everything back.
  await page.locator('#erase').click();
  await page.getByText('Your data was erased from this device.').waitFor();
  assert.equal(await page.locator('#frozen').isChecked(), false);
});

// Throwing from localStorage getter intentionally logs theme-read console warnings.
test.describe(() => {
  test.use({ allowConsoleWarnings: true });

  test('play carries on when storage is blocked, and says so', async ({ page }) => {
    await page.addInitScript(() => {
      Object.defineProperty(window, 'localStorage', { get() { throw new Error('blocked'); } });
    });
    await page.goto('/');
    await page.getByText(/not letting this page store data/).waitFor();
    await page.goto(`/?${settings}&failure=warning`);
    await page.waitForSelector('[role=grid]');
    await page.getByText(/not letting this page store data/).waitFor();
    await page.locator('[data-state=open] button.cand[data-status=candidate]').first().click();
    await page.locator('#pop-primary').click();
  });
});

test('export, wipe, then import brings everything back', async ({ page }) => {
  await openData(page);
  await page.locator('#frozen').check();
  await page.locator('#ts-music').uncheck();
  const href = await page.locator('#download').getAttribute('href');
  const exported = decodeURIComponent(href.split(',')[1]);
  await page.locator('#erase').click();
  await page.getByText('Your data was erased from this device.').waitFor();
  assert.equal(await page.locator('#frozen').isChecked(), false);
  assert.equal(await page.locator('#ts-music').isChecked(), true);
  // Storage is empty; the export alone restores the player's choices.
  assert.equal(await page.evaluate(() => localStorage.getItem('zebra.player')), null);
  await page.fill('#import-text', exported);
  await page.locator('#import-preview').click();
  await page.getByText(/This file holds/).waitFor();
  await page.locator('#import-apply').click();
  await page.getByText('Your data was replaced.').waitFor();
  assert.equal(await page.locator('#frozen').isChecked(), true);
  assert.equal(await page.locator('#ts-music').isChecked(), false);
  // The erase button says what it cannot reach.
  assert.match(await page.locator('#data').textContent(), /cannot reach files you exported/);
});

// Malformed zebra.player JSON intentionally logs theme-read and tracing::warn! messages.
test.describe(() => {
  test.use({ allowConsoleWarnings: true });

  test('unreadable stored data falls back to the private defaults and says so', async ({ page }) => {
    await page.addInitScript(() => localStorage.setItem('zebra.player', '{"format":"zebra-player-data","sections":'));
    await page.goto('/');
    await page.getByText(/Saved data could not be read/).waitFor();
    await openDataPage(page);
    assert.equal(await page.locator('#frozen').isChecked(), false);
    // The only things stored are settings, never anything about the player.
    assert.match(await page.locator('#data').textContent(), /Nothing is sent anywhere/);
    await closeSettings(page);
    await openSettings(page);
    assert.equal(await page.locator('#sound-toggle').isChecked(), true);
    await closeSettings(page);
  });
});

test('the new-puzzle form starts from the values used last', async ({ page }) => {
  await page.goto('/');
  await page.locator('#categories').fill('3');
  await page.locator('#positions').fill('4');
  await page.locator('#f-loss').check();
  await page.getByRole('button', { name: 'Start' }).click();
  await page.waitForSelector('[role=grid]');
  await page.goto('/');
  assert.equal(await page.locator('#categories').inputValue(), '3');
  assert.equal(await page.locator('#positions').inputValue(), '4');
  assert.equal(await page.locator('#f-loss').isChecked(), true);
});

test('importing a backup with another language updates the Data page live without reloading', async ({ page }) => {
  await openData(page);
  assert.equal(await page.evaluate(() => document.documentElement.lang), 'en');
  assert.equal(await page.locator('#data h2').textContent(), 'Your data');
  assert.match(await page.locator('label[for="ts-shapes"]').textContent(), /Colored shapes/);
  assert.match(await page.locator('label[for="ts-music"]').textContent(), /Music/);

  const href = await page.locator('#download').getAttribute('href');
  const doc = JSON.parse(decodeURIComponent(href.split(',')[1]));
  doc.sections.settings.data.language = 'spanish';
  await page.fill('#import-text', JSON.stringify(doc));
  await page.locator('#import-preview').click();
  await page.locator('#import-apply').click();

  await page.waitForFunction(() => document.documentElement.lang === 'es');
  assert.equal(await page.locator('#import-feedback').textContent(), 'Tus datos fueron reemplazados.');
  assert.equal(await page.locator('#data h2').textContent(), 'Tus datos');
  assert.equal(await page.locator('#screen-back').textContent(), 'Volver al rompecabezas');
  assert.match(await page.locator('label[for="ts-shapes"]').textContent(), /Formas de colores/);
  assert.match(await page.locator('label[for="ts-music"]').textContent(), /Música/);

  // Erasing also restores the browser default language immediately without reloading.
  await page.locator('#erase').click();
  await page.waitForFunction(() => document.documentElement.lang === 'en');
  assert.match(await page.locator('#import-feedback').textContent(), /Your data was erased from this device\./);
  assert.equal(await page.locator('#data h2').textContent(), 'Your data');
  assert.match(await page.locator('label[for="ts-shapes"]').textContent(), /Colored shapes/);
});

test('erasing data clears Feedback notes and unmounts the hidden puzzle in memory', async ({ page }) => {
  await page.goto(`/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  await clueAction(page, page.locator('.clue').first(), 'Hide');
  assert.equal(await page.locator('.clue[data-used=true]').count(), 1);
  assert.ok(await page.evaluate(() => localStorage.getItem('zebra.moves')));
  assert.ok(await page.evaluate(() => localStorage.getItem('zebra.marks')?.includes('1')));

  await page.locator('#feedback-button').click();
  await page.locator('#feedback-notes').fill('notes that should vanish on erase');
  await page.keyboard.press('Escape');
  await page.locator('[role=dialog]').waitFor({ state: 'detached' });
  assert.equal(
    await page.evaluate(() => localStorage.getItem('zebra.feedback')),
    'notes that should vanish on erase',
  );

  await openDataPage(page);
  await page.locator('#erase').click();
  await page.getByText('Your data was erased from this device.').waitFor();

  const keysAfterErase = await page.evaluate(() =>
    ['zebra.player', 'zebra.moves', 'zebra.marks', 'zebra.time', 'zebra.feedback', 'zebra.setup'].map(
      (k) => localStorage.getItem(k),
    ),
  );
  assert.deepEqual(keysAfterErase, [null, null, null, null, null, null]);

  // Feedback textarea is cleared immediately in memory without reloading.
  await page.locator('#feedback-button').click();
  assert.equal(await page.locator('#feedback-notes').inputValue(), '');
  await page.keyboard.press('Escape');
  await page.locator('[role=dialog]').waitFor({ state: 'detached' });

  // Returning from Data shows a clean New puzzle form rather than the erased hidden board.
  await closeSettings(page);
  await page.getByRole('heading', { name: 'New puzzle' }).waitFor();
  assert.equal(await page.locator('[role=grid]').count(), 0);
  assert.equal(new URL(page.url()).search, '');

  // Navigating back to the same puzzle URL starts fresh with no erased progress persisted.
  await page.goto(`/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  assert.equal(await page.locator('.clue[data-used=true]').count(), 0);
  assert.equal(await page.evaluate(() => localStorage.getItem('zebra.moves')), null);
});

test('one-tap board size presets fill categories, positions, and recommended open clues', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('heading', { name: 'New puzzle' }).waitFor();
  const group = page.getByRole('group', { name: 'Choose a board size' });
  await group.waitFor();

  const small = group.getByRole('button', { name: 'Small (3×4)' });
  const classic = group.getByRole('button', { name: 'Classic (4×5)' });
  const large = group.getByRole('button', { name: 'Large (6×6)' });

  await small.click();
  assert.equal(await page.inputValue('#categories'), '3');
  assert.equal(await page.inputValue('#positions'), '4');
  assert.equal(await small.getAttribute('aria-pressed'), 'true');
  assert.equal(await classic.getAttribute('aria-pressed'), 'false');

  await large.click();
  assert.equal(await page.inputValue('#categories'), '6');
  assert.equal(await page.inputValue('#positions'), '6');
  assert.equal(await large.getAttribute('aria-pressed'), 'true');
  assert.ok(Number(await page.inputValue('#open')) <= 13);

  await classic.click();
  assert.equal(await page.inputValue('#categories'), '4');
  assert.equal(await page.inputValue('#positions'), '5');
  assert.equal(await classic.getAttribute('aria-pressed'), 'true');
});

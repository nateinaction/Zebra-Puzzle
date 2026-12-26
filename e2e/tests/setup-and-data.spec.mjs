import assert from 'node:assert/strict';
import {
  chooseClueView,
  closeScreen,
  clueAction,
  loseAndRead,
  openFreshSettings,
  openSettings,
  openStats,
  playSolution,
  settings,
  stat,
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
  await openFreshSettings(page);
  assert.equal(await page.locator('#stats-3x4-loss').count(), 0, 'stats are not on the settings page');
  await closeScreen(page);
  await openStats(page);
  assert.deepEqual([await stat(page, '#stats-3x4-loss', 'wins'), await stat(page, '#stats-3x4-loss', 'losses')], ['0', '1']);
  assert.deepEqual([await stat(page, '#stats-3x4-warning', 'wins'), await stat(page, '#stats-3x4-warning', 'losses')], ['1', '0']);
  await closeScreen(page);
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
  await openFreshSettings(page);
  await closeScreen(page);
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
  await openFreshSettings(page);
  await closeScreen(page);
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
  await openFreshSettings(page);
  // Every set starts on; "Clear all" then one pick leaves just that one.
  assert.ok((await page.locator('.tilesets input:checked').count()) > 30);
  await page.locator('#ts-none').click();
  assert.equal(await page.locator('.tilesets input:checked').count(), 0);
  await page.locator('#ts-shapes').check();
  await openFreshSettings(page);
  assert.equal(await page.locator('#ts-shapes').isChecked(), true);
  assert.equal(await page.locator('#ts-music').isChecked(), false);
  await closeScreen(page);
  await page.fill('#categories', '4');
  await page.getByRole('button', { name: 'Start' }).click();
  await page.waitForSelector('[role=grid]');
  const heads = await page.locator('.rowhead').allTextContents();
  assert.ok(heads.length === 4 && heads.every((h) => h.endsWith('shapes')), heads.join());
  // Picking themes by name draws exactly those.
  await openFreshSettings(page);
  await page.locator('#ts-shapes').uncheck();
  for (const id of ['music', 'sports', 'health']) await page.locator(`#ts-${id}`).check();
  await closeScreen(page);
  await page.fill('#categories', '3');
  await page.getByRole('button', { name: 'Start' }).click();
  await page.waitForSelector('[role=grid]');
  const themed = (await page.locator('.rowhead').allTextContents()).join('|');
  for (const word of ['Instruments', 'Sports', 'Health']) assert.ok(themed.includes(word), themed);
  // With no set on, there is nothing to draw.
  await openFreshSettings(page);
  await page.locator('#ts-none').click();
  await closeScreen(page);
  await page.getByRole('button', { name: 'Start' }).click();
  await page.locator('#setup-shortage').getByText('These tile sets cannot fill the board').waitFor();
});

test('Settings holds tile sets and Your data, off the setup form, and is easy to touch', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('heading', { name: 'New puzzle' }).waitFor();
  assert.equal(await page.locator('#data').count(), 0);
  for (const width of [390, 1280]) {
    await page.setViewportSize({ width, height: 844 });
    await openSettings(page);
    assert.equal(await page.getByRole('heading', { name: 'Settings', level: 2 }).count(), 1);
    assert.equal(await page.getByRole('heading', { name: 'Your data', level: 3 }).count(), 1);
    // Every button, link, field and tile set card is at least 44 CSS pixels tall.
    const small = await page.evaluate(() => {
      const out = [];
      for (const el of document.querySelectorAll('.settings button, .settings a, .settings textarea, .settings select, .ts-card')) {
        const h = el.getBoundingClientRect().height;
        if (h > 0 && h < 44) out.push(`${el.id || el.tagName}:${Math.round(h)}`);
      }
      return out;
    });
    assert.deepEqual(small, []);
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), true);
    await closeScreen(page);
    await page.getByRole('heading', { name: 'New puzzle' }).waitFor();
    assert.equal(await page.locator('#data').count(), 0);
  }
});

test('the volume slider leaves room for its label in every language on a narrow phone', async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 640 });
  await openFreshSettings(page);
  for (const lang of await page.locator('#lang option').evaluateAll((all) => all.map((o) => o.value))) {
    await page.locator('#lang').selectOption(lang);
    const over = await page.evaluate(() => {
      const text = document.createRange();
      text.selectNodeContents(document.querySelector('label[for=volume]'));
      return text.getBoundingClientRect().right - document.querySelector('#volume').getBoundingClientRect().left;
    });
    assert.ok(over <= 0, `${lang}: label runs ${over}px under the slider`);
  }
});

test('settings under a switch are its group, go when it is off, and come back as they were', async ({ page }) => {
  await openFreshSettings(page);
  const sound = page.getByRole('group', { name: 'Sound', exact: true });
  const stats = page.getByRole('group', { name: 'Keep stats', exact: true });
  await sound.locator('#volume').fill('25');
  await stats.locator('#wrong-toggle').uncheck();
  await stats.locator('#timer-toggle').check();
  await page.locator('#sound-toggle').uncheck();
  await page.locator('#stats-toggle').uncheck();
  assert.equal(await page.locator('#volume, #results-toggle, #wrong-toggle, #timer-toggle').count(), 0);
  await page.reload();
  await openSettings(page);
  assert.equal(await page.locator('#volume, #results-toggle, #wrong-toggle, #timer-toggle').count(), 0);
  await page.locator('#sound-toggle').check();
  await page.locator('#stats-toggle').check();
  assert.equal(await sound.locator('#volume').inputValue(), '25');
  assert.equal(await page.locator('#volume-value').textContent(), '25%');
  const on = await stats.getByRole('switch').evaluateAll((all) => all.map((el) => [el.id, el.checked]));
  assert.deepEqual(on, [['results-toggle', true], ['wrong-toggle', false], ['timer-toggle', true]]);
});

test('a group of tile sets is turned on and off together, and a card anywhere turns its set', async ({ page }) => {
  await openFreshSettings(page);
  const food = page.locator('.ts-group', { has: page.locator('#tsg-food') });
  const button = page.getByRole('button', { name: 'Clear all Food and drink' });
  const everything = await page.locator('.tilesets input:checked').count();
  await button.click();
  assert.equal(await food.locator('input:checked').count(), 0);
  assert.equal(await page.locator('.tilesets input:checked').count(), everything - 7);
  await food.locator('.ts-card', { hasText: 'Fruit' }).locator('.ts-art').click();
  assert.equal(await page.locator('#ts-fruit').isChecked(), true);
  assert.equal(await food.locator('.ts-count').textContent(), '1 of 7 on');
  await page.getByRole('button', { name: 'Select all Food and drink' }).click();
  assert.equal(await food.locator('input:checked').count(), 7);
  assert.equal(await page.locator('#ts-count').textContent(), `${everything} of ${everything} on`);
});

test('the stats page sums finished puzzles and counts wrong moves, over a reload too', async ({ page }) => {
  await page.goto('/');
  await openStats(page);
  await page.locator('#stats-empty').waitFor();
  const rows = await loseAndRead(page);
  // Two wrong moves with a reload between them, then the solution.
  await page.goto(`/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  for (let i = 0; i < 2; i += 1) {
    const cell = page.locator('[data-state=open]').first();
    const [, r, c] = (await cell.getAttribute('id')).split('-').map(Number);
    await cell.locator(`button[aria-label^="${rows[r].find((_, at) => at !== c)},"]`).click();
    await page.locator('#pop-primary').click();
    await page.locator('.toast.warn').waitFor();
    await page.reload();
    // Leaving while the game still loads would log an aborted download.
    await page.waitForSelector('[role=grid]');
  }
  await playSolution(page, rows, 'warning');
  await page.getByText('You solved it.').first().waitFor();
  await openStats(page);
  const of = async (within) => Promise.all(['played', 'wins', 'losses', 'win-rate', 'flawless', 'wrong'].map((n) => stat(page, within, n)));
  assert.deepEqual(await of('#stats-3x4-loss'), ['1', '0', '1', '0%', '0', '1']);
  assert.deepEqual(await of('#stats-3x4-warning'), ['1', '1', '0', '100%', '0', '2']);
  assert.deepEqual(await of('#stats-overall'), ['2', '1', '1', '50%', '0', '3']);
});

test('the statistics settings leave out single counts, or all of them and the page', async ({ page }) => {
  const stored = () => page.evaluate(() => JSON.parse(localStorage.getItem('zebra.player')).sections);
  await loseAndRead(page);
  await openSettings(page);
  await page.locator('#results-toggle').uncheck();
  await closeScreen(page);
  await openStats(page);
  // The loss is still stored, but nothing of it shows.
  assert.equal(await page.locator('[data-stat=stats-wins]').count(), 0);
  assert.deepEqual((await stored()).totals.data.by_kind['3x4/loss'], { wins: 0, losses: 1 });
  await closeScreen(page);
  // Another loss, from a fresh start, is not counted.
  await page.evaluate(() => localStorage.removeItem('zebra.moves'));
  await loseAndRead(page);
  assert.deepEqual((await stored()).totals.data.by_kind['3x4/loss'], { wins: 0, losses: 1 });
  await openSettings(page);
  await page.locator('#timer-toggle').check();
  await page.locator('#stats-toggle').uncheck();
  assert.equal(await page.locator('#results-toggle, #wrong-toggle, #timer-toggle').count(), 0);
  await closeScreen(page);
  // With all stats off there is no page to open and no timer, and the arrows skip the gap.
  assert.equal(await page.getByRole('timer').count(), 0);
  await page.locator('#menu-button').click();
  await page.waitForFunction(() => document.activeElement?.id === 'menu-new');
  assert.equal(await page.locator('#menu-stats').count(), 0);
  await page.keyboard.press('ArrowDown');
  assert.equal(await page.evaluate(() => document.activeElement?.id), 'menu-settings');
  await page.keyboard.press('Enter');
  await page.locator('#stats-toggle').check();
  await page.locator('#results-toggle').check();
  await closeScreen(page);
  await openStats(page);
  assert.equal(await stat(page, '#stats-overall', 'losses'), '1');
});

test('All puzzles hides unknown loss-on-fail wrong moves instead of saying Not checked', async ({ page }) => {
  await page.clock.install();
  await openFreshSettings(page);
  await page.locator('#results-toggle').uncheck();
  await page.locator('#timer-toggle').check();
  await closeScreen(page);
  await page.goto(`/?${settings}&failure=loss`);
  await page.waitForSelector('[role=grid]');
  await page.clock.runFor(5000);
  // Make a wrong move to end the timed loss-on-fail puzzle.
  const cell = page.locator('[data-state=open]').first();
  await cell.locator('button').first().click();
  await page.locator('#pop-primary').click();
  if ((await page.locator('.status-lost').count()) === 0) {
    // First candidate happened to be right; pick a second cell and trigger a loss.
    for (const c of await page.locator('[data-state=open]').all()) {
      for (const b of await c.locator('button').all()) {
        await b.click();
        await page.locator('#pop-primary').click();
        if ((await page.locator('.status-lost').count()) > 0) break;
      }
      if ((await page.locator('.status-lost').count()) > 0) break;
    }
  }
  await page.locator('.status-lost').waitFor();
  await openStats(page);
  assert.equal(await page.locator('#stats-3x4-loss').count(), 1);
  assert.equal(await page.locator('[data-stat=stats-wrong], [data-stat=stats-flawless]').count(), 0);
});

test('with every count off the stats page leaves the menu, and the switches stay', async ({ page }) => {
  await openFreshSettings(page);
  const inMenu = async () => {
    await page.locator('#menu-button').click();
    await page.locator('#menu').waitFor();
    const there = (await page.locator('#menu-stats').count()) === 1;
    await page.keyboard.press('Escape');
    await page.locator('#menu').waitFor({ state: 'detached' });
    return there;
  };
  await page.locator('#results-toggle').uncheck();
  assert.equal(await inMenu(), true);
  await page.locator('#wrong-toggle').uncheck();
  assert.equal(await inMenu(), false);
  assert.equal(await page.locator('#stats-toggle').isChecked(), true);
  await page.locator('#timer-toggle').check();
  assert.equal(await inMenu(), true);
});

test('clearing the stats keeps every setting', async ({ page }) => {
  await loseAndRead(page);
  await openSettings(page);
  await page.locator('#ts-music').uncheck();
  await page.locator('#theme').selectOption('dark');
  // Counts that are switched off are cleared too.
  await page.locator('#results-toggle').uncheck();
  await page.getByRole('button', { name: 'Clear my stats' }).click();
  await page.getByRole('dialog', { name: 'Clear your stats?' }).getByRole('button', { name: 'Clear my stats' }).click();
  await page.getByText('Your stats were cleared.').waitFor();
  assert.equal(await page.locator('#ts-music').isChecked(), false);
  assert.equal(await page.locator('#theme').inputValue(), 'dark');
  assert.equal(await page.locator('#results-toggle').isChecked(), false);
  await page.locator('#results-toggle').check();
  await closeScreen(page);
  // The puzzle behind the settings is still there, and is not counted again.
  assert.equal(await page.locator('.status-lost').count(), 1);
  await openStats(page);
  await page.locator('#stats-empty').waitFor();
});

test('clearing and erasing ask first, and only a clear yes removes anything', async ({ page }) => {
  const stored = () => page.evaluate(() => localStorage.getItem('zebra.player'));
  const focused = (id) => page.waitForFunction((want) => document.activeElement?.id === want, id);
  await loseAndRead(page);
  await openSettings(page);
  const before = await stored();
  for (const [opener, title] of [['stats-clear', 'Clear your stats?'], ['erase', 'Erase all your data?']]) {
    const dialog = page.getByRole('dialog', { name: title });
    const ways = [
      () => page.keyboard.press('Escape'),
      // Enter again lands on Cancel, where the dialog opens.
      () => page.keyboard.press('Enter'),
      () => page.locator('#confirm-close').click(),
      () => page.locator('.scrim').click({ position: { x: 3, y: 3 } }),
    ];
    for (const leave of ways) {
      await page.locator(`#${opener}`).focus();
      await page.keyboard.press('Enter');
      await dialog.waitFor();
      await focused('confirm-cancel');
      await leave();
      await dialog.waitFor({ state: 'detached' });
      await focused(opener);
      assert.equal(await stored(), before);
    }
    // Tab stays inside the dialog.
    await page.locator(`#${opener}`).click();
    await focused('confirm-cancel');
    for (const id of ['confirm-yes', 'confirm-close', 'confirm-cancel']) {
      await page.keyboard.press('Tab');
      await focused(id);
    }
    await page.keyboard.press('Escape');
  }
  await page.locator('#erase').click();
  await page.locator('#confirm-yes').click();
  await page.getByText('Your data was erased from this device.').waitFor();
  await focused('erase');
  assert.notEqual(await stored(), before);
});

test('every setting and the stats survive export, erase and import', async ({ page }) => {
  await loseAndRead(page);
  await openSettings(page);
  await page.locator('#lang').selectOption('en');
  await page.locator('#theme').selectOption('dark');
  await page.locator('#clue-view-words').click();
  // Volume is only on the page while sound is on.
  await page.locator('#volume').fill('25');
  await page.locator('#sound-toggle').uncheck();
  await page.locator('#frozen').check();
  await page.locator('#wrong-toggle').uncheck();
  await page.locator('#timer-toggle').check();
  await page.locator('#ts-music').uncheck();
  const read = () => page.evaluate(() => [...document.querySelectorAll('.settings input, .settings select, .settings [aria-pressed]')]
    .map((el) => `${el.id}=${el.getAttribute('aria-pressed') ?? (el.type === 'checkbox' ? el.checked : el.value)}`));
  const chosen = await read();
  const href = await page.locator('#download').getAttribute('href');
  await closeScreen(page);
  await openStats(page);
  const before = await page.locator('#stats-overall').textContent();
  await closeScreen(page);
  await openSettings(page);
  await page.locator('#erase').click();
  await page.locator('#confirm-yes').click();
  await page.getByText('Your data was erased from this device.').waitFor();
  assert.notDeepEqual(await read(), chosen);
  await page.fill('#import-text', decodeURIComponent(href.split(',')[1]));
  await page.locator('#import-preview').click();
  await page.locator('#import-apply').click();
  await page.getByText('Your data was replaced.').waitFor();
  assert.equal(await page.locator('#data-feedback').textContent(), '');
  assert.deepEqual(await read(), chosen);
  await page.locator('#sound-toggle').check();
  assert.equal(await page.inputValue('#volume'), '25');
  await closeScreen(page);
  await openStats(page);
  assert.equal(await page.locator('#stats-overall').textContent(), before);
});

test('sets that share an emoji are never on one board, so they cannot fill it together', async ({ page }) => {
  await openFreshSettings(page);
  await page.locator('#ts-none').click();
  for (const id of ['farm', 'ungulates', 'herbivores']) await page.locator(`#ts-${id}`).check();
  await closeScreen(page);
  await page.fill('#categories', '3');
  // The form says so before Start is pressed, and names the sets and what they share.
  const panel = page.locator('#setup-shortage');
  await panel.waitFor();
  assert.match(await panel.innerText(), /can be played together/);
  assert.match(await panel.innerText(), /Ungulates and Herbivores/);
  await page.getByRole('button', { name: 'Start' }).click();
  await page.waitForFunction(() => document.activeElement?.id === 'setup-shortage');
  assert.equal(await page.locator('[role=grid]').count(), 0);
  await page.locator('#shortage-choose').click();
  await page.waitForFunction(() => document.activeElement?.id === 'ts-all');
  assert.match(await page.locator('.ts-card[for="ts-ungulates"] .ts-clash').innerText(), /Herbivores/);
  // Adding sets that share nothing with them makes a board possible.
  await page.locator('#ts-music').check();
  await page.locator('#ts-sports').check();
  assert.equal(await page.locator('.ts-clash').count(), 0);
  await closeScreen(page);
  await panel.waitFor({ state: 'detached' });
  await page.getByRole('button', { name: 'Start' }).click();
  await page.waitForSelector('[role=grid]');
  const heads = (await page.locator('.rowhead').allTextContents()).join('|');
  const overlapping = ['Farm animals', 'Ungulates', 'Herbivores'].filter((n) => heads.includes(n));
  assert.ok(overlapping.length <= 1, heads);
});

test('the most categories follows the tile sets, up to all forty-one', async ({ page }) => {
  await openFreshSettings(page);
  await page.locator('#ts-none').click();
  for (const id of ['music', 'sports', 'office', 'health', 'ungulates', 'herbivores']) await page.locator(`#ts-${id}`).check();
  // Ungulates and herbivores share tiles, so the six sets fill five categories.
  await page.locator('#ts-most').getByText('up to 5 categories').waitFor();
  await closeScreen(page);
  await page.locator('#categories-most').getByText('Up to 5').waitFor();
  await page.fill('#categories', '4');
  const more = page.getByRole('button', { name: 'Categories: one more' });
  await more.click();
  // The button stops at the most a board can have, and keeps the focus.
  assert.equal(await more.getAttribute('aria-disabled'), 'true');
  await more.press('Enter');
  assert.equal(await page.inputValue('#categories'), '5');
  // One more than the sets can fill brings up the panel, and all sets clear it.
  await page.fill('#categories', '41');
  await page.locator('#shortage-all').click();
  await page.locator('#setup-shortage').waitFor({ state: 'detached' });
  await page.locator('#categories-most').getByText('Up to 41').waitFor();
  await page.fill('#positions', '8');
  await page.getByRole('button', { name: 'Positions: one more' }).click();
  assert.equal(await page.inputValue('#positions'), '9');
  // Generation can finish faster than a post-click waitFor polls, so observe the
  // submit button's synchronous transition before clicking Start.
  const sawMaking = page.evaluate(() => new Promise((resolve) => {
    const button = document.querySelector('button[type="submit"]');
    if (!button) return resolve(false);
    const check = () => {
      if (button.textContent?.trim() === 'Making your puzzle…' && button.getAttribute('aria-disabled') === 'true') {
        observer.disconnect();
        resolve(true);
      }
    };
    const observer = new MutationObserver(check);
    observer.observe(button, { childList: true, subtree: true, characterData: true, attributes: true });
    check();
  }));
  await page.getByRole('button', { name: 'Start' }).click();
  await page.waitForSelector('[role=grid]', { timeout: 20_000 });
  assert.equal(await sawMaking, true);
  assert.equal(await page.locator('.rowhead').count(), 41);
  assert.equal(await page.locator('[id^="cell-40-"]').count(), 9);
  // A move survives a reload, so the last category is saved and read back.
  // Retried, since one hide in a new puzzle may be the wrong move that is refused.
  const last = page.locator('.cand[id^="cand-40-"][data-status=candidate]:visible');
  let hidden = '';
  for (let i = 0; i < 8 && !hidden; i += 1) {
    const id = await last.nth(i).getAttribute('id');
    await page.locator(`#${id}`).click();
    await page.locator('.popover [data-act=hide]').click();
    if (await page.locator(`#${id}[data-status=hidden]`).count()) hidden = id;
  }
  assert.ok(hidden, 'a candidate of the last category can be hidden');
  await page.waitForFunction(() => (localStorage.getItem('zebra.moves') ?? '').includes('H40.'));
  await page.reload();
  await page.locator(`#${hidden}[data-status=hidden]`).waitFor({ timeout: 20_000 });
});

test('one tap turns every set on when the board cannot be filled', async ({ page }) => {
  await openFreshSettings(page);
  await page.locator('#ts-none').click();
  await closeScreen(page);
  await page.locator('#shortage-all').click();
  await page.locator('#setup-shortage').waitFor({ state: 'detached' });
  await page.getByRole('button', { name: 'Start' }).click();
  await page.waitForSelector('[role=grid]');
});

test('the new sets are offered, and jellyfish turns up even in the smallest sea boards', async ({ page }) => {
  await openFreshSettings(page);
  const wanted = ['plants', 'weather', 'weapons', 'birds', 'occupations', 'flags', 'bugs', 'farm', 'wildlife', 'ungulates', 'herbivores', 'carnivores', 'mythical', 'halloween', 'christmas', 'winter', 'astronomy', 'moon-phases', 'vegetables', 'drinks', 'desserts', 'breakfast', 'handheld', 'sports', 'music', 'technology', 'health', 'faces', 'cat-faces', 'hands', 'night-out', 'amusement-park', 'office', 'street-signs'];
  for (const id of wanted) assert.equal(await page.locator(`#ts-${id}`).count(), 1, id);
  assert.equal(await page.locator('#ts-nature').count(), 0);
  await page.locator('#ts-none').click();
  for (const id of ['sea', 'music', 'sports']) await page.locator(`#ts-${id}`).check();
  await closeScreen(page);
  await page.fill('#categories', '3');
  await page.fill('#positions', '4');
  await page.getByRole('button', { name: 'Start' }).click();
  await page.waitForSelector('[role=grid]');
  assert.ok((await page.content()).includes('🪼'));
});

test('export and import round trip, and a bad file changes nothing', async ({ page }) => {
  await openFreshSettings(page);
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
  await openFreshSettings(page);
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
  await openFreshSettings(page);
  assert.equal(await page.locator('#frozen').isChecked(), true);
  // Erase puts everything back.
  await page.locator('#erase').click();
  await page.locator('#confirm-yes').click();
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
  await openFreshSettings(page);
  await page.locator('#frozen').check();
  await page.locator('#ts-music').uncheck();
  const href = await page.locator('#download').getAttribute('href');
  const exported = decodeURIComponent(href.split(',')[1]);
  await page.locator('#erase').click();
  await page.locator('#confirm-yes').click();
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
    await openSettings(page);
    assert.equal(await page.locator('#frozen').isChecked(), false);
    // The only things stored are settings, never anything about the player.
    assert.match(await page.locator('#data').textContent(), /Nothing is sent anywhere/);
    assert.equal(await page.locator('#sound-toggle').isChecked(), true);
    await closeScreen(page);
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

test('importing a backup with another language updates the Settings page live without reloading', async ({ page }) => {
  await openFreshSettings(page);
  assert.equal(await page.evaluate(() => document.documentElement.lang), 'en');
  assert.equal(await page.locator('#data h3').textContent(), 'Your data');
  assert.match(await page.locator('label[for="ts-shapes"]').textContent(), /Colored shapes/);
  assert.match(await page.locator('label[for="ts-music"]').textContent(), /Instruments/);

  const href = await page.locator('#download').getAttribute('href');
  const doc = JSON.parse(decodeURIComponent(href.split(',')[1]));
  doc.sections.settings.data.language = 'spanish';
  await page.fill('#import-text', JSON.stringify(doc));
  await page.locator('#import-preview').click();
  await page.locator('#import-apply').click();

  await page.waitForFunction(() => document.documentElement.lang === 'es');
  assert.equal(await page.locator('#import-feedback').textContent(), 'Tus datos fueron reemplazados.');
  assert.equal(await page.locator('#data h3').textContent(), 'Tus datos');
  assert.equal(await page.locator('#screen-back').textContent(), 'Volver al rompecabezas');
  assert.match(await page.locator('label[for="ts-shapes"]').textContent(), /Formas de colores/);
  assert.match(await page.locator('label[for="ts-music"]').textContent(), /Instrumentos/);

  // Erasing also restores the browser default language immediately without reloading.
  await page.locator('#erase').click();
  await page.locator('#confirm-yes').click();
  await page.waitForFunction(() => document.documentElement.lang === 'en');
  assert.match(await page.locator('#data-feedback').textContent(), /Your data was erased from this device\./);
  assert.equal(await page.locator('#data h3').textContent(), 'Your data');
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

  await openSettings(page);
  await page.locator('#erase').click();
  await page.locator('#confirm-yes').click();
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

  // Returning from Settings shows a clean New puzzle form rather than the erased hidden board.
  await closeScreen(page);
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

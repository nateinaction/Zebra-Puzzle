import assert from 'node:assert/strict';
import {
  chooseLanguage,
  closeScreen,
  highlightClue,
  loseAndRead,
  openClueExplanation,
  openFreshSettings,
  openSettings,
  settings,
  test,
} from './fixtures.mjs';

test('the How to play page explains every topic with a sentence, a picture and text', async ({ page }) => {
  await page.goto('/');
  // How to play is in the hamburger menu.
  await page.locator('#menu-button').click();
  await page.locator('#menu-howto').click();
  await page.getByRole('heading', { name: 'How to play', level: 2 }).waitFor();
  const topics = await page.locator('.explain-body').count();
  assert.equal(topics, 10);
  for (const topic of ['goal', 'board', 'near', 'directional', 'vertical', 'either', 'between', 'open', 'failure', 'try-path']) {
    const body = page.locator(`.explain-body[data-topic=${topic}]`);
    assert.ok((await body.locator('h3').textContent()).length > 0, `${topic} title`);
    assert.ok((await body.locator('.explain-text').textContent()).length > 20, `${topic} sentence`);
    assert.ok((await body.locator('.example-sentence').textContent()).length > 10, `${topic} example text`);
    assert.ok((await body.locator('.picture, .strip').count()) > 0, `${topic} picture`);
  }
  // A clue example reads as a real clue sentence, and a worked arrangement follows it.
  const near = page.locator('.explain-body[data-topic=near]');
  assert.equal(await near.locator('.example-sentence').textContent(), 'The dog is next to the pizza.');
  assert.match(await near.locator('.example-arrangement').textContent(), /dog: position 2; pizza: position 3/);
  // Near, either, and between show both orders and one arrangement that breaks the clue.
  for (const topic of ['near', 'either', 'between']) {
    const body = page.locator(`.explain-body[data-topic=${topic}]`);
    assert.equal(await body.locator('.order').textContent(), 'Either order');
    assert.equal(await body.locator('.scene[data-holds=true]').count(), 2, `${topic} fits both ways round`);
    assert.equal(await body.locator('.scene[data-holds=false]').count(), 1, `${topic} counterexample`);
  }
  const either = page.locator('.explain-body[data-topic=either]');
  assert.equal(
    await either.locator('.example-sentence').textContent(),
    'The dog is in the same position as either the apple or the banana.',
  );
  // In Spanish the same example is in Spanish. The language is a setting.
  await chooseLanguage(page, 'Español');
  await page.locator('#menu-button').click();
  await page.locator('#menu-howto').click();
  assert.equal(await near.locator('.example-sentence').textContent(), 'El perro está al lado de la pizza.');
  await page.getByRole('button', { name: 'Volver al rompecabezas' }).click();
  await page.getByRole('heading', { name: 'Nuevo rompecabezas' }).waitFor();
});

test('the examples in Help wear the borders of a highlighted clue, except an open clue, which never is one', async ({ page }) => {
  await page.goto(`/?${settings}`);
  await page.locator('#menu-button').click();
  await page.locator('#menu-howto').click();
  await page.waitForSelector('.explain-body');
  const drawn = (topic) => page.locator(`.explain-body[data-topic=${topic}] .example .tile`).evaluateAll((els) => els.map((el) => {
    const after = getComputedStyle(el, '::after');
    if (after.content === 'none') return 'none';
    return after.clipPath === 'none' ? `${el.dataset.mark} ${after.borderTopStyle}` : `${el.dataset.mark} pointed`;
  }));
  for (const [topic, want] of [
    ['near', ['solid solid', 'double double']],
    ['directional', ['before pointed', 'after pointed']],
    ['vertical', ['solid solid', 'double double']],
    ['either', ['corners solid', 'solid solid', 'double double']],
    ['between', ['solid solid', 'corners solid', 'double double']],
    ['open', ['none']],
  ]) assert.deepEqual(await drawn(topic), want, topic);
});

test('a ? opens its explanation, takes focus, and gives it back on Escape or Close', async ({ page }) => {
  await page.goto(`/?${settings}&failure=warning`);
  await page.waitForSelector('.clue-group');
  const opener = page.locator('.clue .clue-btn').first();
  const id = await opener.getAttribute('id');
  await opener.focus();
  await page.keyboard.press('Enter');
  const button = page.locator('.clue .popover .explain');
  assert.equal(await button.getAttribute('aria-label'), 'What kind of clue is this?');
  // The popup takes focus just after it opens, which would undo an earlier move to the "?".
  await page.waitForFunction(() => document.activeElement?.id === 'clue-pop-primary');
  await button.focus();
  await page.keyboard.press('Enter');
  const dialog = page.getByRole('dialog');
  await dialog.waitFor();
  await page.waitForFunction(() => document.activeElement?.id === 'explain-close');
  const title = await dialog.getByRole('heading').textContent();
  assert.ok(title.length > 0);
  assert.ok((await dialog.locator('.example-sentence').textContent()).endsWith('.'));
  assert.ok((await dialog.locator('.picture, .strip').count()) > 0);
  await page.keyboard.press('Escape');
  await page.waitForFunction((want) => document.activeElement?.id === want, id);
  assert.equal(await page.getByRole('dialog').count(), 0);
  await openClueExplanation(page);
  await page.locator('#explain-close').click();
  await page.waitForFunction((want) => document.activeElement?.id === want, id);
});

test('failure options and open clues are explained where they are chosen', async ({ page }) => {
  await page.goto('/');
  await page.locator('#help-failure').click();
  await page.getByRole('dialog').waitFor();
  assert.match(await page.getByRole('dialog').textContent(), /stays that way until the puzzle ends/);
  await page.waitForFunction(() => document.activeElement?.id === 'explain-close');
  await page.keyboard.press('Escape');
  await page.waitForFunction(() => !document.querySelector('[role=dialog]'));
  await page.locator('#help-open').click();
  assert.equal(await page.getByRole('dialog').getByRole('heading').textContent(), 'Open clue');
});

test('first-sight tips show once, do not block play, stay dismissed, and can be reset', async ({ page }) => {
  await page.goto(`/?${settings}&failure=warning`);
  const board = page.locator('[data-note=first-board]');
  await board.waitFor();
  assert.equal(await page.locator('[data-note=first-warning]').count(), 0);
  // Non-blocking: play carries on with the tip showing, and focus is not taken.
  assert.notEqual(await page.evaluate(() => document.activeElement?.closest('[role=note]') !== null), true);
  await page.locator('[data-state=open] button.cand[data-status=candidate]').first().click();
  await page.locator('#pop-primary').click();
  await page.locator('.toast').filter({ hasText: /./ }).first().waitFor();
  await board.getByRole('button', { name: 'Got it' }).click();
  await page.goto(`/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  assert.equal(await page.locator('[data-note=first-board]').count(), 0);
  await openFreshSettings(page);
  await page.locator('#tips-reset').click();
  await page.getByText('The tips will show again.').waitFor();
  await page.goto(`/?${settings}&failure=warning`);
  await page.locator('[data-note=first-board]').waitFor();
});

test('the first warning brings its own tip, which can be dismissed for good', async ({ page, browser, baseURL }) => {
  const rows = await (async () => {
    const ctx = await browser.newContext({ baseURL });
    try {
      const other = await ctx.newPage();
      return await loseAndRead(other);
    } finally {
      await ctx.close();
    }
  })();
  await page.goto(`/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  assert.equal(await page.locator('[data-note=first-warning]').count(), 0);
  const cell = page.locator('[data-state=open]').first();
  const [, r, c] = (await cell.getAttribute('id')).split('-').map(Number);
  const labels = await cell.locator('button.cand[data-status=candidate]').evaluateAll((bs) => bs.map((b) => b.getAttribute('aria-label')));
  const wrong = labels.find((l) => !l.startsWith(`${rows[r][c]},`));
  await cell.locator(`button[aria-label="${wrong}"]`).click();
  await page.locator('#pop-primary').click();
  const tip = page.locator('[data-note=first-warning]');
  await tip.waitFor();
  await tip.getByRole('button', { name: 'Got it' }).click();
  assert.equal(await tip.count(), 0);
  await page.goto(`/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  assert.equal(await page.locator('[data-note=first-warning]').count(), 0);
});

test('the title sits beside the menu on every page, and other pages name themselves under it', async ({ page }) => {
  await page.goto('/');
  await page.getByRole('heading', { name: 'New puzzle', level: 2 }).waitFor();
  const menu = await page.locator('#menu-button').boundingBox();
  const title = await page.getByRole('heading', { level: 1 }).boundingBox();
  assert.ok(title.x >= menu.x + menu.width && Math.abs((title.y + title.height / 2) - (menu.y + menu.height / 2)) < 6, 'title right of the menu button');
  assert.equal(await page.getByRole('heading', { level: 1 }).count(), 1);
  await page.goto(`/?${settings}&failure=warning`);
  await page.waitForSelector('.clue');
  assert.equal(await page.getByRole('heading', { level: 1 }).textContent(), 'Zebra Puzzle');
  await openSettings(page);
  assert.equal(await page.getByRole('heading', { level: 1 }).textContent(), 'Zebra Puzzle');
  await page.getByRole('heading', { name: 'Settings', level: 2 }).waitFor();
  await closeScreen(page);
  await page.locator('#menu-button').click();
  await page.locator('#menu-howto').click();
  await page.getByRole('heading', { name: 'How to play', level: 2 }).waitFor();
  assert.equal(await page.getByRole('heading', { level: 1 }).textContent(), 'Zebra Puzzle');
});

test('a feedback button at the top right opens notes that persist across reloads', async ({ page }) => {
  await page.goto(`/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  // In landscape the clue rail stands to the right of the top bar.
  const bar = await page.locator('.topbar').boundingBox();
  const b = await page.locator('#feedback-button').boundingBox();
  assert.ok(b.x + b.width > bar.x + bar.width - 40 && b.y < 40, `top right, got ${b.x},${b.y}`);
  assert.ok(b.height >= 44, 'a touch-sized target');
  await page.locator('#feedback-button').click();
  await page.waitForFunction(() => document.activeElement?.id === 'feedback-notes');
  const close = await page.locator('#feedback-close').boundingBox();
  assert.ok(close.width >= 44 && close.height >= 44, `close is ${close.width}x${close.height}`);
  // Tab stays inside the dialog, cycling across notes, the collapsed diagnostic toggle, and close.
  await page.keyboard.press('Tab');
  assert.equal(await page.evaluate(() => document.activeElement?.id), 'feedback-diag-toggle');
  await page.keyboard.press('Tab');
  assert.equal(await page.evaluate(() => document.activeElement?.id), 'feedback-close');
  await page.keyboard.press('Tab');
  assert.equal(await page.evaluate(() => document.activeElement?.id), 'feedback-notes');
  await page.locator('#feedback-notes').fill('the clue text is too small');
  // Escape closes the dialog and gives focus back.
  await page.keyboard.press('Escape');
  await page.locator('[role=dialog]').waitFor({ state: 'detached' });
  await page.waitForFunction(() => document.activeElement?.id === 'feedback-button');
  assert.equal(await page.evaluate(() => localStorage.getItem('zebra.feedback')), 'the clue text is too small');
  await page.reload();
  await page.waitForSelector('[role=grid]');
  await page.locator('#feedback-button').click();
  assert.equal(await page.locator('#feedback-notes').inputValue(), 'the clue text is too small');
});

test('a hamburger menu at the top left holds Settings and How to play, and Settings holds the rest', async ({ page }) => {
  await page.goto(`/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  const b = await page.locator('#menu-button').boundingBox();
  assert.ok(b.x < 40 && b.y < 40, `top left, got ${b.x},${b.y}`);
  assert.ok(b.width >= 44 && b.height >= 44, 'a touch-sized target');
  // The controls that used to sit in a bar are not on the puzzle page.
  for (const gone of ['#theme', '#sound-toggle', '#volume', '#lang', '#help-link', '#menu']) {
    assert.equal(await page.locator(gone).count(), 0, gone);
  }
  await page.locator('#menu-button').click();
  assert.equal(await page.locator('#menu-button').getAttribute('aria-expanded'), 'true');
  assert.deepEqual(await page.locator('#menu button').allTextContents(), ['New puzzle', 'Stats', 'Settings', 'How to play']);
  await page.waitForFunction(() => document.activeElement?.id === 'menu-new');
  // Escape closes it and gives focus back.
  await page.keyboard.press('Escape');
  await page.locator('#menu').waitFor({ state: 'detached' });
  await page.waitForFunction(() => document.activeElement?.id === 'menu-button');
  // A tap elsewhere closes it too.
  await page.locator('#menu-button').click();
  await page.mouse.click(300, 400);
  await page.locator('#menu').waitFor({ state: 'detached' });
  // The puzzle waits behind Settings and is as it was when Back returns to it.
  await highlightClue(page, page.locator('.clue').first());
  await openSettings(page);
  await page.getByRole('heading', { name: 'Settings', level: 2 }).waitFor();
  for (const id of ['#lang', '#theme', '#sound-toggle', '#volume', '#clue-view-pictures', '#clue-view-words']) {
    assert.equal(await page.locator(id).isVisible(), true, id);
  }
  assert.equal(await page.locator('[role=grid]').isVisible(), false);
  await closeScreen(page);
  assert.equal(await page.locator('[role=grid]').isVisible(), true);
  assert.equal(await page.locator('.clue').first().getAttribute('data-lit'), 'true');
});

test('hamburger menu supports ArrowDown/ArrowUp navigation and closes when Tab leaves it', async ({ page }) => {
  await page.goto(`/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  await page.locator('#menu-button').click();
  await page.waitForFunction(() => document.activeElement?.id === 'menu-new');
  await page.keyboard.press('ArrowDown');
  assert.equal(await page.evaluate(() => document.activeElement?.id), 'menu-stats');
  await page.keyboard.press('ArrowDown');
  assert.equal(await page.evaluate(() => document.activeElement?.id), 'menu-settings');
  await page.keyboard.press('ArrowUp');
  assert.equal(await page.evaluate(() => document.activeElement?.id), 'menu-stats');
  await page.keyboard.press('ArrowUp');
  assert.equal(await page.evaluate(() => document.activeElement?.id), 'menu-new');
  await page.keyboard.press('ArrowUp');
  assert.equal(await page.evaluate(() => document.activeElement?.id), 'menu-howto');
  await page.keyboard.press('Tab');
  await page.locator('#menu').waitFor({ state: 'detached' });
});

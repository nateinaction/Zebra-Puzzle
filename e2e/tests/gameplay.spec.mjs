import assert from 'node:assert/strict';
import {
  active,
  choose,
  closeSettings,
  clueAction,
  loseAndRead,
  openDataPage,
  openSettings,
  settings,
  solve,
  test,
} from './fixtures.mjs';

test('a puzzle can be played to a Win by mouse', async ({ page }) => {
  await page.goto(`/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  await solve(page);
  await page.getByText('You solved it.').first().waitFor();
  assert.equal(await page.locator('[data-state=open]').count(), 0);
});

test('a wrong move under loss-on-fail ends in a Loss, offers a new puzzle, and shows no solution', async ({ page }) => {
  await page.goto(`/?${settings}&failure=loss`);
  await page.waitForSelector('[role=grid]');
  for (let i = 0; i < 40 && !(await page.locator('.status-lost').count()); i += 1) {
    await choose(page, page.locator('[data-state=open] button.cand[data-status=candidate]').first());
  }
  await page.locator('.status-lost').waitFor();
  await page.getByText('The puzzle is lost.').first().waitFor();
  assert.equal(await page.locator('table.solution').count(), 0);
  // No clue is marked as broken; only the failing cell is marked.
  assert.equal(await page.locator('.clue[data-broken=true]').count(), 0);
  // The loss notification stays, past the two seconds an ordinary one lasts.
  await page.waitForTimeout(2500);
  await page.locator('.toast .toast-new').waitFor();
  // Clicking the button navigates to a new puzzle rather than being swallowed by swipe capture.
  await page.locator('.toast .toast-new').click();
  await page.getByRole('heading', { name: 'New puzzle' }).waitFor();
});

test('warning-only refuses a wrong move with a message that does not name the clue', async ({ page }) => {
  await page.goto(`/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  const id = await page.locator('[data-state=open]').first().getAttribute('id');
  for (let t = 0; t < 4 && !(await page.locator('.toast.warn').count()); t++) {
    await choose(page, page.locator(`#${id} button.cand[data-status=candidate]`).nth(t));
  }
  await page.locator('.toast.warn').waitFor();
  assert.match(await page.locator('.toast.warn').textContent(), /not right/);
});

test('the board can be played by keyboard alone', async ({ page }) => {
  await page.goto(`/?${settings}&failure=warning`);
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

test('every cell state is shown in text as well as styling', async ({ page }) => {
  await page.goto(`/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  const labels = await page.$$eval('[role=gridcell]', (cs) => cs.map((c) => c.getAttribute('aria-label')));
  assert.ok(labels.every((l) => l && l.length > 0));
  assert.ok(labels.some((l) => l.endsWith('open clue.')));
});

test('the page respects reduced motion and does not animate', async ({ page }) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.goto(`/?${settings}`);
  await page.waitForSelector('[role=grid]');
  const animated = await page.evaluate(() => document.getAnimations().length);
  assert.equal(animated, 0);
});

test('the timer is off by default, and once on it times, saves and averages solved puzzles', async ({ page }) => {
  await page.clock.install();
  const time = page.getByRole('timer');
  const stored = () => page.evaluate(() => localStorage.getItem('zebra.time'));
  await page.goto(`/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  await page.clock.runFor(3000);
  assert.equal(await time.count(), 0);
  assert.equal(await stored(), null);
  await openSettings(page);
  assert.equal(await page.locator('#timer-toggle').isChecked(), false);
  await page.locator('#timer-toggle').check();
  // It stands still behind the settings.
  await page.clock.runFor(5000);
  await closeSettings(page);
  assert.equal(await time.textContent(), 'Time: 0:00');
  await page.clock.runFor(65000);
  const shown = await time.textContent();
  assert.match(shown, /^Time: 1:0[4-6]$/);
  // A reload carries on from there.
  await page.reload();
  await page.waitForSelector('[role=grid]');
  await page.clock.runFor(10);
  assert.match(await time.textContent(), /^Time: 1:0[4-7]$/);
  assert.equal(await page.locator('.timer').textContent().then((t) => t.includes('Average')), false);
  // The steps of a solve wait on timers, so the clock runs on by itself here.
  await page.clock.resume();
  await solve(page);
  await page.getByText('You solved it.').first().waitFor();
  assert.match(await page.locator('.timer').textContent(), /Average for this kind of puzzle: 1:\d\d/);
  await openDataPage(page);
  assert.match(await page.locator('#times').textContent(), /^3x4\/1\/warning: average 1:\d\d, solved 1, total 1:\d\d$/);
  // Off again: no times on show, nothing kept for the puzzle.
  await closeSettings(page);
  await openSettings(page);
  await page.locator('#timer-toggle').uncheck();
  await closeSettings(page);
  assert.equal(await time.count(), 0);
  assert.equal(await stored(), null);
  await openDataPage(page);
  assert.equal(await page.locator('#times').count(), 0);
});

test('undo takes back moves one at a time, all the way to the start', async ({ page }) => {
  await page.goto(`/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  const undo = page.getByRole('button', { name: 'Undo the last move' });
  assert.equal(await undo.isDisabled(), true);
  const hiddenCount = () => page.locator('.cand[data-status=hidden]').count();
  // Hide three tiles; a wrong one is refused under warning-only, so keep going until three stick.
  for (let i = 0; i < 40 && (await hiddenCount()) < 3; i += 1) {
    await page.locator('[data-state=open] button.cand[data-status=candidate]').nth(i % 5).click();
    await page.locator('.popover button').nth(1).click();
  }
  assert.equal(await hiddenCount(), 3);
  assert.equal(await undo.isDisabled(), false);
  for (const left of [2, 1, 0]) {
    await undo.click();
    await page.waitForFunction((n) => document.querySelectorAll('.cand[data-status=hidden]').length === n, left);
  }
  assert.equal(await undo.isDisabled(), true);
  // The moves left are saved, so a reload keeps the undo.
  await page.locator('[data-state=open] button.cand[data-status=candidate]').first().click();
  await page.locator('.popover button').nth(1).click();
  await undo.click();
  await page.reload();
  await page.waitForSelector('[role=grid]');
  assert.equal(await hiddenCount(), 0);
});

test('moves survive a reload, a lost puzzle stays lost, and bad saved moves start fresh', async ({ page }) => {
  const url = '/?c=3&p=4&o=1&failure=loss&seed=11';
  await page.goto(url);
  await page.waitForSelector('[role=grid]');
  const hide = async () => {
    await page.locator('.cand[data-status=candidate]').first().click();
    await page.locator('.popover button').nth(1).click();
  };
  await hide();
  const hidden = await page.locator('.cand[data-status=hidden]').count();
  assert.ok(hidden >= 1 || (await page.locator('.status-lost').count()) === 1);
  const before = await page.locator('.cand').evaluateAll((e) => e.map((x) => x.dataset.status).join());
  await page.reload();
  await page.waitForSelector('[role=grid]');
  assert.equal(await page.locator('.cand').evaluateAll((e) => e.map((x) => x.dataset.status).join()), before);
  // Play on until the puzzle is lost, then reload: still lost, with the failing move marked.
  for (let i = 0; i < 40 && (await page.locator('.status-lost').count()) === 0; i += 1) await hide();
  assert.equal(await page.locator('.status-lost').count(), 1);
  await page.reload();
  await page.waitForSelector('[role=grid]');
  assert.equal(await page.locator('.status-lost').count(), 1);
  assert.ok((await page.locator('[data-failed=true]').count()) >= 1);
  // Damaged saved moves are dropped, along with stale clue marks and timer.
  await page.evaluate(() => {
    const [id] = localStorage.getItem('zebra.moves').split('|');
    localStorage.setItem('zebra.moves', id + '|Q999');
    const clueCount = document.querySelectorAll('.clue').length;
    localStorage.setItem('zebra.marks', id + '|' + '1'.repeat(clueCount));
    localStorage.setItem('zebra.time', id + '|95');
  });
  await page.reload();
  await page.waitForSelector('[role=grid]');
  assert.equal(await page.locator('.status-lost').count(), 0);
  assert.equal(await page.locator('.cand[data-status=hidden]').count(), 0);
  assert.equal(await page.locator('.clue[data-used=true]').count(), 0);
  assert.equal(await page.evaluate(() => localStorage.getItem('zebra.moves')), null);
  assert.equal(await page.evaluate(() => localStorage.getItem('zebra.time')), null);
});

test('switching failure setting on the same seed does not leak moves, marks, or time', async ({ page }) => {
  await page.clock.install();
  const time = page.getByRole('timer');
  await page.goto(`/?${settings}&failure=quiet`);
  await page.waitForSelector('[role=grid]');
  await openSettings(page);
  await page.locator('#timer-toggle').check();
  await closeSettings(page);
  await page.clock.runFor(15000);
  assert.match(await time.textContent(), /^Time: 0:1[4-6]$/);
  await choose(page, page.locator('[data-state=open] button.cand[data-status=candidate]').first());
  await clueAction(page, page.locator('.clue').first(), 'Hide');
  assert.equal(await page.locator('[data-state=answered]').count(), 1);
  assert.equal(await page.locator('.clue[data-used=true]').count(), 1);

  for (const failure of ['loss', 'warning']) {
    await page.goto(`/?${settings}&failure=${failure}`);
    await page.waitForSelector('[role=grid]');
    await page.clock.runFor(10);
    assert.equal(await page.locator('.status-lost').count(), 0);
    assert.equal(await page.locator('[data-state=answered]').count(), 0);
    assert.equal(await page.locator('.cand[data-status=hidden]').count(), 0);
    assert.equal(await page.locator('.clue[data-used=true]').count(), 0);
    assert.equal(await time.textContent(), 'Time: 0:00');
  }
});

test('a warning highlights the clue without quoting it', async ({ page }) => {
  const rows = await loseAndRead(page);
  await page.goto(`/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  const cell = page.locator('[data-state=open]').first();
  const [, r, c] = (await cell.getAttribute('id')).split('-').map(Number);
  const wrong = rows[r].find((_, i) => i !== c);
  await cell.locator(`button[aria-label^="${wrong},"]`).click();
  await page.locator('#pop-primary').click();
  const text = await page.locator('.toast.warn').textContent();
  const marked = page.locator('.clue[data-broken=true]');
  await marked.first().waitFor();
  assert.equal(await marked.count(), 1);
  // The warning is generic, so it never gives the clue away; the card says
  // "broken" in words.
  const sentence = await marked.locator('[role=img]').getAttribute('aria-label');
  assert.ok(!text.includes(sentence), `${text} should not quote ${sentence}`);
  assert.equal(await marked.locator('.flag', { hasText: 'broken' }).isVisible(), true);
});

test('an answered cell can be reset to its candidates, even if one candidate is left', async ({ page }) => {
  const rows = await loseAndRead(page);
  await page.goto(`/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  const cell = page.locator('[role=gridcell][data-state=open]').first();
  const id = await cell.getAttribute('id');
  const [, r, c] = id.split('-').map(Number);
  const answer = rows[r][c];
  // Rule wrong tiles out until only the answer is left: the game then answers the cell itself.
  const wrongTiles = rows[r].filter((name) => name !== answer);
  for (const name of wrongTiles) {
    if ((await page.locator(`#${id}`).getAttribute('data-state')) !== 'open') break;
    const cand = page.locator(`#${id} button[aria-label^="${name},"]`);
    if ((await cand.getAttribute('data-status')) !== 'candidate') continue;
    await cand.click();
    await page.locator('[role=dialog] button').nth(1).click();
  }
  assert.equal(await page.locator(`#${id}`).getAttribute('data-state'), 'answered');
  await page.locator(`#${id}`).click({ position: { x: 3, y: 3 } });
  await page.locator('#pop-primary').click();
  assert.equal(await page.locator(`#${id}`).getAttribute('data-state'), 'open', 'the reset stuck');
});

test('under Quiet, hiding candidates never auto-chooses or loses early, and mistakes can be restored', async ({ page }) => {
  await page.goto(`/?${settings}&failure=quiet`);
  await page.waitForSelector('[role=grid]');
  const cell = page.locator('[role=gridcell][data-state=open]').first();
  const id = await cell.getAttribute('id');
  const candidates = () => page.locator(`#${id} button.cand[data-status=candidate]`);
  const initial = await candidates().count();
  assert.ok(initial >= 2);
  // Hide every candidate except one: Quiet must not auto-choose the remaining tile.
  for (let i = 0; i < initial - 1; i += 1) {
    await candidates().first().click();
    await page.locator('[role=dialog] button').nth(1).click();
  }
  assert.equal(await page.locator(`#${id}`).getAttribute('data-state'), 'open');
  assert.equal(await candidates().count(), 1);
  // Hide the last remaining candidate: Quiet must not end in a loss.
  await candidates().first().click();
  await page.locator('[role=dialog] button').nth(1).click();
  assert.equal(await page.locator(`#${id}`).getAttribute('data-state'), 'open');
  assert.equal(await candidates().count(), 0);
  assert.equal(await page.locator('.status-lost').count(), 0);
  assert.equal(await page.getByRole('button', { name: 'Undo the last move' }).isDisabled(), false);
  // Restoring a hidden candidate makes it selectable again.
  await page.locator(`#${id} button.cand[data-status=hidden]`).first().click();
  await page.locator('#pop-primary').click();
  assert.equal(await candidates().count(), 1);
});

test('under Quiet, filling the whole board settles as Lost when wrong and Won after fixing mistakes', async ({ page }) => {
  const rows = await loseAndRead(page);
  // Filling the board with a wrong answer loses only once every cell is answered.
  await page.evaluate(() => localStorage.clear());
  await page.goto(`/?${settings}&failure=quiet`);
  await page.waitForSelector('[role=grid]');
  const firstOpen = page.locator('[role=gridcell][data-state=open]').first();
  const [, fr, fc] = (await firstOpen.getAttribute('id')).split('-').map(Number);
  const candLabels = await firstOpen
    .locator('button.cand[data-status=candidate]')
    .evaluateAll((bs) => bs.map((b) => b.getAttribute('aria-label')));
  const wrongLabel = candLabels.find((l) => !l.startsWith(`${rows[fr][fc]},`));
  assert.ok(wrongLabel, 'a wrong candidate exists in the first open cell');
  await firstOpen.locator(`button[aria-label="${wrongLabel}"]`).click();
  await page.locator('#pop-primary').click();
  assert.equal(await page.locator('.status-lost').count(), 0);
  for (let r = 0; r < 3; r++) {
    for (let c = 0; c < 4; c++) {
      const cell = page.locator(`#cell-${r}-${c}`);
      if ((await cell.getAttribute('data-state')) !== 'open') continue;
      await choose(page, cell.locator('button.cand[data-status=candidate]').first());
    }
  }
  await page.locator('.status-lost').waitFor();
  assert.equal(await page.locator('[data-state=open]').count(), 0);

  // A wrong answer can be cleared and fixed before the board is full, ending in a Win.
  await page.evaluate(() => localStorage.clear());
  await page.goto(`/?${settings}&failure=quiet`);
  await page.waitForSelector('[role=grid]');
  const cell0 = page.locator(`#cell-${fr}-${fc}`);
  await cell0.locator(`button[aria-label="${wrongLabel}"]`).click();
  await page.locator('#pop-primary').click();
  await cell0.click({ position: { x: 3, y: 3 } });
  await page.locator('#pop-primary').click();
  assert.equal(await cell0.getAttribute('data-state'), 'open');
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

test('an answered cell shows only the picture, with no word under it', async ({ page }) => {
  const rows = await loseAndRead(page);
  await page.goto(`/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  const given = page.locator('.cell[data-state=given] .answer').first();
  assert.equal(await given.locator(':scope > span').count(), 1);
  const cell = page.locator('[data-state=open]').first();
  const [, r, c] = (await cell.getAttribute('id')).split('-').map(Number);
  await cell.locator(`button[aria-label^="${rows[r][c]},"]`).click();
  await page.locator('#pop-primary').click();
  const answered = page.locator(`#cell-${r}-${c}[data-state=answered] .answer`);
  await answered.waitFor();
  assert.equal(await answered.locator(':scope > span').count(), 1);
  assert.equal(await answered.locator('.answer-art').count(), 1);
  // The name is still there for assistive technology.
  assert.match(await page.locator(`#cell-${r}-${c}`).getAttribute('aria-label'), new RegExp(rows[r][c]));
});

test('the tile popup shows a picture of the tile it changes', async ({ page }) => {
  const rows = await loseAndRead(page);
  await page.goto(`/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  const cell = page.locator('[data-state=open]').first();
  const [, r, c] = (await cell.getAttribute('id')).split('-').map(Number);
  const wrong = rows[r].find((_, i) => i !== c);
  const picture = (dialog) => dialog.locator('.pop-art .emoji, .pop-art .shape');
  // A candidate: Choose and Hide, with the candidate drawn beside them.
  await cell.locator(`button[aria-label^="${wrong},"]`).click();
  const dialog = cell.getByRole('dialog');
  await dialog.waitFor();
  assert.equal(await picture(dialog).count(), 1);
  assert.equal(await picture(dialog).isVisible(), true);
  assert.equal(await dialog.getAttribute('aria-label'), wrong);
  await dialog.getByRole('button', { name: 'Hide' }).click();
  // A hidden candidate: Restore, still with its picture.
  await cell.locator(`button[aria-label^="${wrong},"]`).click();
  assert.equal(await picture(dialog).count(), 1);
  await dialog.getByRole('button', { name: 'Show' }).waitFor();
  // It has no Close button, and clicking the candidate again closes the popup.
  assert.deepEqual(await dialog.getByRole('button').allTextContents(), ['Show']);
  await cell.locator(`button[aria-label^="${wrong},"]`).click();
  await dialog.waitFor({ state: 'detached' });
  await cell.locator(`button[aria-label^="${wrong},"]`).click();
  await dialog.waitFor();
  await page.keyboard.press('Escape');
  // An answered cell: Clear, with the answer drawn beside it.
  await cell.locator(`button[aria-label^="${rows[r][c]},"]`).click();
  await page.locator('#pop-primary').click();
  await page.locator(`#cell-${r}-${c}[data-state=answered]`).click();
  const reset = page.locator(`#cell-${r}-${c}`).getByRole('dialog');
  await reset.waitFor();
  assert.equal(await picture(reset).count(), 1);
  await reset.getByRole('button', { name: 'Clear' }).waitFor();
});

test("a player's own move shows no notification, only the live region", async ({ page }) => {
  await page.goto(`/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  // Hiding one of several candidates is the player's own act and forces nothing.
  await page.locator('[data-state=open] button.cand[data-status=candidate]').first().click();
  await page.locator('[role=dialog] button').nth(1).click();
  await page.locator('.announcer p', { hasText: 'hidden' }).waitFor();
  assert.equal(await page.locator('.toast').count(), 0);
});

test('the play-by-play drops in as a notification, goes after two seconds, and can be swiped away', async ({ page }) => {
  const rows = await loseAndRead(page);
  await page.goto(`/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  // No permanent message line any more.
  assert.equal(await page.locator('p.message').count(), 0);
  // A wrong move is refused with a warning, which is a notification.
  const chooseWrong = async () => {
    const cell = page.locator('[data-state=open]').first();
    const [, r, c] = (await cell.getAttribute('id')).split('-').map(Number);
    const wrong = rows[r].find((name, i) => i !== c && name !== rows[r][c]);
    await cell.locator(`button[aria-label^="${wrong},"]`).click();
    await page.locator('#pop-primary').click();
  };
  await chooseWrong();
  const toast = page.locator('.toast');
  // It drops in, so wait until it has come to rest at the top.
  const settled = () => page.waitForFunction(() => document.querySelector('.toast')?.getBoundingClientRect().top >= 0);
  await toast.waitFor();
  await settled();
  const b0 = await toast.boundingBox();
  assert.ok(b0.y >= 0 && b0.y < 40, `at the top of the page, got y=${b0.y}`);
  assert.ok(Math.abs(b0.x + b0.width / 2 - page.viewportSize().width / 2) < 4, 'centred');
  // The same words are in the live region for assistive technology.
  assert.ok((await page.locator('.announcer p').count()) >= 1);
  assert.equal(await toast.getAttribute('aria-hidden'), 'true');
  // It goes by itself after about two seconds.
  const shown = Date.now();
  await toast.waitFor({ state: 'detached', timeout: 4000 });
  const lasted = Date.now() - shown;
  assert.ok(lasted > 1000 && lasted < 3500, `lasted ${lasted} ms`);
  // A swipe sideways takes it away at once; so does a swipe up.
  for (const [dx, dy] of [[140, 0], [0, -28]]) {
    await chooseWrong();
    await toast.waitFor();
    await settled();
    const b = await toast.boundingBox();
    // Start near the bottom edge so an upward drag stays on the screen.
    const [x, y] = [b.x + b.width / 2, b.y + b.height - 3];
    await page.mouse.move(x, y);
    await page.mouse.down();
    await page.mouse.move(x + dx / 2, y + dy / 2, { steps: 3 });
    await page.mouse.move(x + dx, y + dy, { steps: 3 });
    await page.mouse.up();
    await toast.waitFor({ state: 'detached', timeout: 800 });
  }
  // A tap or a short drag leaves it alone.
  await chooseWrong();
  await toast.waitFor();
  await settled();
  const t = await toast.boundingBox();
  await page.mouse.move(t.x + 20, t.y + 10);
  await page.mouse.down();
  await page.mouse.move(t.x + 30, t.y + 12, { steps: 2 });
  await page.mouse.up();
  assert.equal(await toast.count(), 1);
});

import assert from 'node:assert/strict';
import {
  active,
  allKinds,
  choose,
  closeScreen,
  clueAction,
  loseAndRead,
  openClueExplanation,
  openSettings,
  openStats,
  settings,
  solve,
  stat,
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
  await closeScreen(page);
  assert.equal(await time.textContent(), 'Time: 0:00');
  await page.clock.runFor(65000);
  const shown = await time.textContent();
  assert.match(shown, /^Time: 1:0[4-6]$/);
  // The dial shows the seconds past the minute.
  const seconds = Number(shown.split(':').at(-1));
  assert.equal(await page.locator('.timer-arc').getAttribute('stroke-dasharray'), `${seconds} 60`);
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
  await openStats(page);
  const played = await stat(page, '#stats-overall', 'time');
  assert.match(played, /^1:\d\d$/);
  for (const name of ['best', 'average', 'total']) {
    assert.equal(await stat(page, '#stats-3x4-warning', name), played, name);
  }
  // Off again: no times on show, nothing kept for the puzzle.
  await closeScreen(page);
  await openSettings(page);
  await page.locator('#timer-toggle').uncheck();
  await closeScreen(page);
  assert.equal(await time.count(), 0);
  assert.equal(await stored(), null);
  await openStats(page);
  assert.equal(await page.locator('[data-stat=stats-time], [data-stat=stats-best], [data-stat=stats-average], [data-stat=stats-total]').count(), 0);
  // The page says where the timer is, and takes the player there.
  await page.locator('#stats-settings').click();
  assert.equal(await page.locator('#timer-toggle').isVisible(), true);
});

test('the timer pauses on Feedback, Help, and document visibilitychange, skips storage at 0:00, and resumes after mid-puzzle toggle', async ({ page }) => {
  await page.clock.install();
  const time = page.getByRole('timer');
  const stored = () => page.evaluate(() => localStorage.getItem('zebra.time'));
  const readSeconds = async () => {
    const text = await time.textContent();
    const parts = text.replace(/^Time:\s*/, '').split(':').map(Number);
    return parts.reduce((acc, n) => acc * 60 + n, 0);
  };

  await page.goto(`/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  await openSettings(page);
  await page.locator('#timer-toggle').check();
  await page.clock.runFor(5000);
  // Before move 1 and before time advances, nothing is written to localStorage.
  assert.equal(await stored(), null);
  await closeScreen(page);
  assert.equal(await time.textContent(), 'Time: 0:00');
  assert.equal(await stored(), null);

  await page.clock.runFor(10000);
  const afterTen = await readSeconds();
  assert.ok(afterTen >= 9 && afterTen <= 11, `expected ~10s, got ${afterTen}s`);
  assert.ok(await stored(), 'elapsed time persisted once timer advanced');

  // Make a step so the puzzle is begun before testing pauses and mid-puzzle toggle.
  await clueAction(page, page.locator('.clue').first(), 'Hide');

  // Opening Feedback pauses the timer.
  const beforeFeedback = await readSeconds();
  await page.locator('#feedback-button').click();
  await page.locator('#feedback-notes').waitFor();
  await page.clock.runFor(10000);
  await page.keyboard.press('Escape');
  await page.locator('[role=dialog]').waitFor({ state: 'detached' });
  const afterFeedback = await readSeconds();
  assert.ok(afterFeedback - beforeFeedback <= 1, `timer ticked during Feedback: ${beforeFeedback} -> ${afterFeedback}`);

  // Opening the contextual Help explainer pauses the timer.
  const beforeHelp = await readSeconds();
  await openClueExplanation(page);
  await page.locator('#explain-close').waitFor();
  await page.clock.runFor(10000);
  await page.locator('#explain-close').click();
  await page.locator('[role=dialog]').waitFor({ state: 'detached' });
  const afterHelp = await readSeconds();
  assert.ok(afterHelp - beforeHelp <= 1, `timer ticked during Help: ${beforeHelp} -> ${afterHelp}`);

  // Non-bubbling visibilitychange on document pauses when hidden and resumes when visible.
  const beforeHidden = await readSeconds();
  await page.evaluate(() => {
    Object.defineProperty(document, 'hidden', { configurable: true, get: () => true });
    document.dispatchEvent(new Event('visibilitychange'));
  });
  await page.clock.runFor(10000);
  const afterHidden = await readSeconds();
  assert.ok(afterHidden - beforeHidden <= 1, `timer ticked while hidden: ${beforeHidden} -> ${afterHidden}`);
  await page.evaluate(() => {
    Object.defineProperty(document, 'hidden', { configurable: true, get: () => false });
    document.dispatchEvent(new Event('visibilitychange'));
  });
  await page.clock.runFor(5000);
  const afterVisible = await readSeconds();
  assert.ok(
    afterVisible - afterHidden >= 4 && afterVisible - afterHidden <= 6,
    `timer did not resume cleanly after visibilitychange: ${afterHidden} -> ${afterVisible}`,
  );

  // Toggling the timer off mid-puzzle hides it and clears storage, then toggling back on resumes cleanly.
  const beforeToggle = await readSeconds();
  await openSettings(page);
  await page.locator('#timer-toggle').uncheck();
  await closeScreen(page);
  assert.equal(await time.count(), 0);
  assert.equal(await stored(), null);
  await page.clock.runFor(10000);

  await openSettings(page);
  await page.locator('#timer-toggle').check();
  await closeScreen(page);
  const afterToggle = await readSeconds();
  assert.ok(
    afterToggle >= beforeToggle && afterToggle <= beforeToggle + 1,
    `mid-puzzle toggle did not preserve elapsed time: ${beforeToggle} -> ${afterToggle}`,
  );
  await page.clock.runFor(5000);
  const afterResumeTick = await readSeconds();
  assert.ok(
    afterResumeTick - afterToggle >= 4 && afterResumeTick - afterToggle <= 6,
    `timer did not keep ticking after mid-puzzle resume: ${afterToggle} -> ${afterResumeTick}`,
  );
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

// Corrupting zebra.moves and zebra.marks intentionally emits tracing::warn! messages.
test.describe(() => {
  test.use({ allowConsoleWarnings: true });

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
});

test('switching failure setting on the same seed does not leak moves, marks, or time', async ({ page }) => {
  await page.clock.install();
  const time = page.getByRole('timer');
  await page.goto(`/?${settings}&failure=quiet`);
  await page.waitForSelector('[role=grid]');
  await openSettings(page);
  await page.locator('#timer-toggle').check();
  await closeScreen(page);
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

test('a warning refuses the wrong move without marking or naming a broken clue', async ({ page }) => {
  const rows = await loseAndRead(page);
  await page.goto(`/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  const cell = page.locator('[data-state=open]').first();
  const cellId = await cell.getAttribute('id');
  const [, r, c] = cellId.split('-').map(Number);
  const wrong = rows[r].find((_, i) => i !== c);
  await cell.locator(`button[aria-label^="${wrong},"]`).click();
  await page.locator('#pop-primary').click();
  const toast = page.locator('.toast.warn');
  await toast.waitFor();
  const text = await toast.textContent();
  assert.match(text, /not right/);
  // The move was refused, and no clue is marked as broken (ADR 0009).
  assert.equal(await page.locator(`#${cellId}`).getAttribute('data-state'), 'open');
  assert.equal(await page.locator('.clue[data-broken=true]').count(), 0);
  assert.equal(await page.locator('.clue .flag').count(), 0);
  const sentences = await page.$$eval('.clue [role=img]', (els) => els.map((e) => e.getAttribute('aria-label')));
  assert.ok(sentences.every((s) => !text.includes(s)), `${text} should not quote any clue`);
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

test('winning and losing show persistent end-of-game actions to start a new puzzle or try again', async ({ page }) => {
  await page.goto(`/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  await solve(page);
  await page.locator('.status-won').waitFor();
  // Even after the win toast disappears, the persistent New puzzle action remains visible.
  await page.waitForTimeout(2500);
  await page.locator('.status-won #status-new-puzzle').waitFor();
  await page.locator('.status-won #status-new-puzzle').click();
  await page.getByRole('heading', { name: 'New puzzle' }).waitFor();

  // After a loss, both Try again and New puzzle are persistently available.
  await page.goto(`/?${settings}&failure=loss`);
  await page.waitForSelector('[role=grid]');
  for (let i = 0; i < 40 && !(await page.locator('.status-lost').count()); i += 1) {
    await choose(page, page.locator('[data-state=open] button.cand[data-status=candidate]').first());
  }
  await page.locator('.status-lost').waitFor();
  await page.locator('.status-lost #status-new-puzzle').waitFor();
  await page.locator('.status-lost #status-try-again').click();
  await page.locator('.status-lost').waitFor({ state: 'detached' });
  assert.equal(await page.locator('[data-failed=true]').count(), 0);
  assert.equal(await page.evaluate(() => localStorage.getItem('zebra.moves')), null);
});

test('clicking outside closes tile and clue popovers, Tab exits them, and repeat-clicking an answered cell toggles its popover', async ({ page }) => {
  const rows = await loseAndRead(page);
  await page.goto(`/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');

  // Outside click closes tile popover.
  const cell = page.locator('[data-state=open]').first();
  const cellId = await cell.getAttribute('id');
  const [, r, c] = cellId.split('-').map(Number);
  await cell.locator('button.cand[data-status=candidate]').first().click();
  await page.locator('.cell .popover').waitFor();
  await page.locator('.topbar h1').click();
  await page.locator('.cell .popover').waitFor({ state: 'detached' });

  // Tabbing out of tile popover closes it.
  await cell.locator('button.cand[data-status=candidate]').first().click();
  await page.waitForFunction(() => document.activeElement?.id === 'pop-primary');
  await page.keyboard.press('Tab');
  await page.keyboard.press('Tab');
  await page.locator('.cell .popover').waitFor({ state: 'detached' });

  // Outside click closes clue popover, and Tabbing out closes it too.
  await page.locator('.clue .clue-btn').first().click();
  await page.locator('.clue .popover').waitFor();
  await page.locator('.topbar h1').click();
  await page.locator('.clue .popover').waitFor({ state: 'detached' });

  await page.locator('.clue .clue-btn').first().click();
  await page.waitForFunction(() => document.activeElement?.id === 'clue-pop-primary');
  for (let i = 0; i < 4 && (await page.locator('.clue .popover').count()); i += 1) {
    await page.keyboard.press('Tab');
  }
  await page.locator('.clue .popover').waitFor({ state: 'detached' });

  // Repeat-clicking an answered cell toggles its popover closed.
  await cell.locator(`button[aria-label^="${rows[r][c]},"]`).click();
  await page.locator('#pop-primary').click();
  const answered = page.locator(`#${cellId}[data-state=answered]`);
  await answered.waitFor();
  await answered.click();
  await answered.getByRole('dialog').waitFor();
  await answered.click({ position: { x: 3, y: 3 } });
  await answered.getByRole('dialog').waitFor({ state: 'detached' });
});

test('2D candidate arrows, Enter skipping ruled-out tiles, Ctrl+Z undo, and right-click hide/restore work', async ({ page }) => {
  const rows = await loseAndRead(page);
  await page.goto(`/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');

  // Find a cell whose row has a given/ruled-out tile so Enter must skip ruled-out slots.
  const givenCell = page.locator('[role=gridcell][data-state=given]').first();
  const [, gr] = (await givenCell.getAttribute('id')).split('-').map(Number);
  const openInRow = page.locator(`[id^="cell-${gr}-"][data-state=open]`).first();
  const openId = await openInRow.getAttribute('id');
  const [, r, c] = openId.split('-').map(Number);

  // Enter on an open cell focuses a non-ruled-out candidate.
  await openInRow.focus();
  await page.keyboard.press('Enter');
  const firstFocused = await active(page);
  assert.match(firstFocused, new RegExp(`^cand-${r}-${c}-`));
  assert.notEqual(await page.locator(`#${firstFocused}`).getAttribute('data-status'), 'ruled-out');

  // 2D candidate grid on 4 positions (2 columns): ArrowDown from 0 jumps to 2, ArrowUp returns to 0.
  await page.locator(`#cand-${r}-${c}-0`).focus();
  await page.keyboard.press('ArrowDown');
  assert.equal(await active(page), `cand-${r}-${c}-2`);
  await page.keyboard.press('ArrowUp');
  assert.equal(await active(page), `cand-${r}-${c}-0`);

  // Desktop right-click hides an open candidate directly and restores a hidden one.
  const candLabels = await openInRow
    .locator('button.cand[data-status=candidate]')
    .evaluateAll((bs) => bs.map((b) => b.getAttribute('aria-label')));
  const wrongLabel = candLabels.find((l) => !l.startsWith(`${rows[r][c]},`));
  assert.ok(wrongLabel, 'a wrong open candidate exists');
  const wrongName = wrongLabel.split(',')[0];
  const wrongCand = openInRow.locator(`button[aria-label^="${wrongName},"]`);
  await wrongCand.click({ button: 'right' });
  await page.waitForFunction(
    (sel) => document.querySelector(sel)?.getAttribute('data-status') === 'hidden',
    `#${await wrongCand.getAttribute('id')}`,
  );
  assert.equal(await page.locator('.cell .popover').count(), 0);

  await wrongCand.click({ button: 'right' });
  await page.waitForFunction(
    (sel) => document.querySelector(sel)?.getAttribute('data-status') === 'candidate',
    `#${await wrongCand.getAttribute('id')}`,
  );

  // Ctrl+Z undoes the last move, but yields while typing in the Feedback textarea.
  await wrongCand.click({ button: 'right' });
  await page.waitForFunction(
    (sel) => document.querySelector(sel)?.getAttribute('data-status') === 'hidden',
    `#${await wrongCand.getAttribute('id')}`,
  );
  await page.locator('#feedback-button').click();
  await page.locator('#feedback-notes').fill('draft note');
  await page.keyboard.press('Control+z');
  assert.equal(await wrongCand.getAttribute('data-status'), 'hidden');
  await page.keyboard.press('Escape');
  await page.locator('[role=dialog]').waitFor({ state: 'detached' });

  await page.keyboard.press('Control+z');
  await page.waitForFunction(
    (sel) => document.querySelector(sel)?.getAttribute('data-status') === 'candidate',
    `#${await wrongCand.getAttribute('id')}`,
  );
});

test('bottom-row desktop popovers flip above their cell without clipping and position indices are shown', async ({ page }) => {
  await page.goto('/?c=4&p=5&o=0&seed=3&failure=warning');
  await page.waitForSelector('[role=grid]');
  assert.deepEqual(await page.locator('.board-indices .pos-index').allTextContents(), ['1', '2', '3', '4', '5']);

  await page.locator('#cand-3-0-0').click();
  const dialog = page.locator('.cell .popover');
  await dialog.waitFor();
  await page.waitForFunction(() => document.activeElement?.id === 'pop-primary');
  assert.equal(await dialog.getAttribute('data-above'), 'true');
  const pop = await dialog.boundingBox();
  const wrap = await page.locator('.board-wrap').boundingBox();
  assert.ok(pop.y >= wrap.y - 1 && pop.y + pop.height <= wrap.y + wrap.height + 1, 'popover stays vertically inside board-wrap');
});

test('the row and column marks follow the pointer and the open tile, then go', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto('/?c=3&p=4&o=1&seed=1');
  const marked = page.locator('.cell:not([data-glow="0"])');
  await page.locator('#cand-0-0-0').click();
  // The mouse goes to the sheet, but the marks stay on the tile it acts on.
  await page.locator('.cell .popover [data-act=hide]').hover();
  assert.equal(await page.locator('.cand[data-open=true]').getAttribute('id'), 'cand-0-0-0');
  assert.equal(await page.locator('.cell[data-band=both]').getAttribute('id'), 'cell-0-0');
  assert.equal(await marked.count(), 6, 'the cell, two more in its column and three in its row');
  // The sheet closes under a stationary pointer, so the marks go right away.
  await page.locator('.cell .popover [data-act=hide]').click();
  await page.waitForFunction(() => !document.querySelector('.cell:not([data-glow="0"]), .cand[data-open=true]'));
});

// Presses Finish path, then the button that ends it.
async function finishPath(page, how) {
  await page.locator('#trial-start').click();
  await page.locator(`#trial-${how}`).click();
  await page.locator('.clue-dock[data-trial=idle]').waitFor();
}

test('Try a path lets players test unchecked moves, survive reload, undo, discard, and keep', async ({ page }) => {
  const rows = await loseAndRead(page);
  await page.evaluate(() => localStorage.clear());
  await page.goto(`/?${settings}&failure=loss`);
  await page.waitForSelector('[role=grid]');

  const cell = page.locator('[data-state=open]').first();
  const cellId = await cell.getAttribute('id');
  const [, r, c] = cellId.split('-').map(Number);
  const right = rows[r][c];
  const openLabels = await cell
    .locator('button.cand[data-status=candidate]')
    .evaluateAll((els) => els.map((e) => e.getAttribute('aria-label') ?? ''));
  const wrong = rows[r].find((name, i) => i !== c && name !== right && openLabels.some((l) => l.startsWith(`${name},`)));

  // Enter Try a path.
  await page.locator('#trial-start').click();
  const dock = page.locator('.clue-dock');
  await page.locator('.clue-dock[data-trial=trying]').waitFor();
  assert.equal(await page.locator('.board-stage').getAttribute('data-trying'), 'true');

  // Nothing has changed, so a second press just switches it off.
  await page.locator('#trial-start').click();
  assert.equal(await dock.getAttribute('data-trial'), 'idle');
  await page.locator('#trial-start').click();

  // Under Loss on fail, a wrong move inside Try a path is unchecked and marked as tried.
  await cell.locator(`button[aria-label^="${wrong},"]`).click();
  await page.locator('#pop-primary').click();
  assert.equal(await page.locator('.status-lost').count(), 0);
  assert.equal(await page.locator(`#${cellId}`).getAttribute('data-state'), 'answered');
  assert.equal(await page.locator(`#${cellId}`).getAttribute('data-trial'), 'true');
  assert.match(await page.locator('#trial-count').textContent(), /1 change/);
  assert.ok(await page.locator('.cand[data-trial-out=true]').count() > 0);

  // Finishing asks Discard or Keep; the same button, Escape, or playing on goes back.
  await page.locator('#trial-start').click();
  assert.equal(await dock.getAttribute('data-trial'), 'deciding');
  assert.equal(await page.locator('#trial-start').getAttribute('aria-expanded'), 'true');
  await page.locator('#trial-start').click();
  assert.equal(await dock.getAttribute('data-trial'), 'trying');
  await page.locator('#trial-start').click();
  await page.keyboard.press('Escape');
  assert.equal(await dock.getAttribute('data-trial'), 'trying');
  await page.locator('#trial-start').click();
  await page.locator('.board-indices').click();
  assert.equal(await dock.getAttribute('data-trial'), 'trying');

  // Reloading mid-trial restores the active path and tentative moves without
  // writing them into committed progress.
  assert.equal(await page.evaluate(() => localStorage.getItem('zebra.moves')), null);
  assert.ok(await page.evaluate(() => localStorage.getItem('zebra.trial')));
  await page.reload();
  await page.waitForSelector('[role=grid]');
  assert.equal(await dock.getAttribute('data-trial'), 'trying');
  assert.equal(await page.locator('.board-stage').getAttribute('data-trying'), 'true');
  assert.equal(await page.locator(`#${cellId}`).getAttribute('data-state'), 'answered');
  assert.equal(await page.locator(`#${cellId}`).getAttribute('data-trial'), 'true');
  assert.match(await page.locator('#trial-count').textContent(), /1 change/);

  // Undo works across the reload inside Try mode.
  await page.locator('.dock-undo').click();
  assert.equal(await page.locator(`#${cellId}`).getAttribute('data-state'), 'open');
  assert.equal(await dock.getAttribute('data-trial'), 'trying');

  // Re-apply, cross out a clue, reload again, then Discard: restores checkpoint and clears zebra.trial.
  await cell.locator(`button[aria-label^="${wrong},"]`).click();
  await page.locator('#pop-primary').click();
  await page.locator('.clue[data-cur] .clue-btn').first().click();
  await page.locator('#clue-pop-primary').click();
  assert.equal(await page.locator('.clue[data-used=true]').count(), 1);
  await page.reload();
  await page.waitForSelector('[role=grid]');
  assert.equal(await dock.getAttribute('data-trial'), 'trying');
  assert.equal(await page.locator(`#${cellId}`).getAttribute('data-trial'), 'true');
  assert.equal(await page.locator('.clue[data-used=true][data-trial=true]').count(), 1);
  await finishPath(page, 'discard');
  assert.equal(await page.locator(`#${cellId}`).getAttribute('data-state'), 'open');
  assert.equal(await page.locator('.clue[data-used=true]').count(), 0);
  assert.equal(await page.evaluate(() => localStorage.getItem('zebra.trial')), null);

  // Try a valid move and Keep it: commits to the real board, clears zebra.trial, and survives reload.
  await page.locator('#trial-start').click();
  // Hiding all but one candidate in an open cell auto-selects the last candidate in Try mode.
  const cands = await page
    .locator(`#${cellId} button.cand[data-status=candidate]`)
    .evaluateAll((els) => els.map((e) => e.id));
  for (const cid of cands.slice(0, -1)) {
    await page.locator(`#${cid}`).click();
    await page.locator('.cell .popover [data-act=hide]').click();
  }
  assert.equal(await page.locator(`#${cellId}`).getAttribute('data-state'), 'answered');
  assert.equal(await page.locator(`#${cellId}`).getAttribute('data-trial'), 'true');
  // Undoing that last hide reverts both the hide and its auto-selected tile.
  await page.locator('.dock-undo').click();
  assert.equal(await page.locator(`#${cellId}`).getAttribute('data-state'), 'open');
  // That was the only change, but the other hides are still there to discard.
  await finishPath(page, 'discard');

  await page.locator('#trial-start').click();
  await cell.locator(`button[aria-label^="${right},"]`).click();
  await page.locator('#pop-primary').click();
  await finishPath(page, 'keep');
  assert.equal(await page.locator(`#${cellId}`).getAttribute('data-state'), 'answered');
  assert.equal(await page.locator(`#${cellId}`).getAttribute('data-trial'), 'false');
  assert.equal(await page.evaluate(() => localStorage.getItem('zebra.trial')), null);

  await page.reload();
  await page.waitForSelector('[role=grid]');
  assert.equal(await dock.getAttribute('data-trial'), 'idle');
  assert.equal(await page.locator(`#${cellId}`).getAttribute('data-state'), 'answered');
});

// Corrupting zebra.trial intentionally emits a tracing::warn! message.
test.describe(() => {
  test.use({ allowConsoleWarnings: true });

  test('a corrupt saved trial is dropped on reload while keeping committed progress', async ({ page }) => {
    const rows = await loseAndRead(page);
    await page.evaluate(() => localStorage.clear());
    await page.goto(`/?${settings}&failure=warning`);
    await page.waitForSelector('[role=grid]');

    // Commit one right answer before starting a trial.
    const cell = page.locator('[data-state=open]').first();
    const cellId = await cell.getAttribute('id');
    const [, r, c] = cellId.split('-').map(Number);
    await cell.locator(`button[aria-label^="${rows[r][c]},"]`).click();
    await page.locator('#pop-primary').click();
    await page.locator(`#${cellId}[data-state=answered]`).waitFor();

    // Inject corrupt zebra.trial for this puzzle id.
    await page.evaluate(() => {
      const [id] = localStorage.getItem('zebra.moves').split('|');
      localStorage.setItem('zebra.trial', id + '|@bad');
    });
    await page.reload();
    await page.waitForSelector('[role=grid]');
    assert.equal(await page.locator('.clue-dock').getAttribute('data-trial'), 'idle');
    assert.equal(await page.locator(`#${cellId}`).getAttribute('data-state'), 'answered');
    assert.equal(await page.evaluate(() => localStorage.getItem('zebra.trial')), null);
  });
});

test('a clue crossed out on a path stays in the list until the path is kept', async ({ page }) => {
  await page.goto(`/?${allKinds}`);
  await page.waitForSelector('.clue[data-cur]');
  const used = page.locator('.clue[data-used=true]');
  const crossOut = async () => {
    await page.locator('.clue[data-cur] .clue-btn').first().click();
    await page.locator('#clue-pop-primary').click();
  };
  await page.locator('#trial-start').click();
  await crossOut();
  assert.equal(await used.getAttribute('data-trial'), 'true');
  assert.equal(await used.isVisible(), true);
  // Screen-reader text distinguishes a trial cross-out from a committed one,
  // and no "0" board-change badge is shown for clue-only edits.
  assert.match(await used.locator('.visually-hidden:not([hidden])').textContent(), /while trying/);
  assert.equal(await page.locator('#trial-start .trial-badge').count(), 0);
  // Uncrossing the clue returns to zero net changes, so one press exits Try mode.
  await used.locator('.clue-btn').click();
  await page.locator('#clue-pop-primary').click();
  await page.locator('#trial-start').click();
  await page.locator('.clue-dock[data-trial=idle]').waitFor();

  await page.locator('#trial-start').click();
  await crossOut();
  await finishPath(page, 'discard');
  assert.equal(await used.count(), 0);

  // Crossing out a clue is enough of a change to keep, and outlives a reload.
  await page.locator('#trial-start').click();
  await crossOut();
  await finishPath(page, 'keep');
  await used.waitFor({ state: 'hidden' });
  assert.equal(await used.getAttribute('data-trial'), 'false');
  await page.reload();
  await page.waitForSelector('.clue[data-cur]');
  assert.equal(await used.count(), 1);
});

test('Try a path closes popovers on locked tiles, reverts clue marks on failed Keep, and keeps focus', async ({ page }) => {
  const rows = await loseAndRead(page);
  await page.evaluate(() => localStorage.clear());
  await page.goto(`/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');

  // Commit one right answer before entering Try a path.
  const firstOpen = page.locator('[data-state=open]').first();
  const lockedId = await firstOpen.getAttribute('id');
  const [, lr, lc] = lockedId.split('-').map(Number);
  await firstOpen.locator(`button[aria-label^="${rows[lr][lc]},"]`).click();
  await page.locator('#pop-primary').click();
  await page.locator(`#${lockedId}[data-state=answered]`).waitFor();

  // Start Try a path: committed cell is labelled locked and closes any open popover when clicked.
  await page.locator('#trial-start').click();
  await page.locator('.clue-dock[data-trial=trying]').waitFor();
  assert.equal(await page.locator(`#${lockedId}`).getAttribute('aria-disabled'), 'true');
  assert.match(await page.locator(`#${lockedId}`).getAttribute('aria-label'), /locked while trying/);

  const secondOpen = page.locator('[data-state=open]').first();
  const secondId = await secondOpen.getAttribute('id');
  const [, sr, sc] = secondId.split('-').map(Number);
  const openLabels = await secondOpen
    .locator('button.cand[data-status=candidate]')
    .evaluateAll((els) => els.map((e) => e.getAttribute('aria-label') ?? ''));
  const wrong = rows[sr].find(
    (name, i) => i !== sc && name !== rows[sr][sc] && openLabels.some((l) => l.startsWith(`${name},`)),
  );
  await secondOpen.locator(`button[aria-label^="${wrong},"]`).click();
  await page.locator('.cell .popover').waitFor();
  await page.locator(`#${lockedId}`).click({ position: { x: 3, y: 3 }, force: true });
  assert.equal(await page.locator('.cell .popover').count(), 0, 'clicking a locked cell closes the open popover');

  // Make a wrong move and cross out a clue; Keep hits Warning and must revert the clue cross-out.
  await secondOpen.locator(`button[aria-label^="${wrong},"]`).click();
  await page.locator('#pop-primary').click();
  // Ruled-out tiles from the trial placement carry a distinct accessible label.
  const trialOutLabel = await page.locator('.cand[data-trial-out=true]').first().getAttribute('aria-label');
  assert.match(trialOutLabel, /ruled out while trying/);
  await page.locator('.clue[data-cur] .clue-btn').first().click();
  await page.locator('#clue-pop-primary').click();
  assert.equal(await page.locator('.clue[data-used=true]').count(), 1);
  await finishPath(page, 'keep');
  await page.locator('.toast.warn').waitFor();
  assert.equal(await page.locator('.clue[data-used=true]').count(), 0, 'failed Keep reverts tentative clue marks');

  // Under Loss on fail, Keep ending the puzzle moves focus to Try again.
  await page.evaluate(() => localStorage.clear());
  await page.goto(`/?${settings}&failure=loss`);
  await page.waitForSelector('[role=grid]');
  const cell = page.locator('[data-state=open]').first();
  const cid = await cell.getAttribute('id');
  const [, r, c] = cid.split('-').map(Number);
  const bad = rows[r].find((name, i) => i !== c && name !== rows[r][c]);
  await page.locator('#trial-start').click();
  await cell.locator(`button[aria-label^="${bad},"]`).click();
  await page.locator('#pop-primary').click();
  await finishPath(page, 'keep');
  await page.locator('.status-lost').waitFor();
  await page.waitForFunction(() => document.activeElement?.id === 'status-try-again');
});

// Pressing where Try was must never discard a path, whatever the layout and the
// number of filters, and the clues must not move while deciding.
const layouts = {
  phone: { width: 390, height: 844 },
  'small phone': { width: 360, height: 640 },
  'phone on its side': { width: 844, height: 390 },
  tablet: { width: 768, height: 1024 },
  desktop: { width: 1280, height: 800 },
};
for (const [name, viewport] of Object.entries(layouts)) {
  for (const query of [allKinds, settings]) {
    test(`the Try a path button keeps its place on a ${name} (${query})`, async ({ page }) => {
      await page.setViewportSize(viewport);
      await page.goto(`/?${query}`);
      await page.waitForSelector('.clue[data-cur]');
      const button = page.locator('#trial-start');
      const { x, y, width, height } = await button.boundingBox();
      const under = () => page.evaluate(
        ([px, py]) => document.elementFromPoint(px, py)?.closest('button')?.id,
        [x + width / 2, y + height / 2],
      );
      const clues = async () => {
        const box = await page.locator('.clue-panel').boundingBox();
        return [Math.round(box.y), Math.round(box.height)];
      };
      await button.click();
      assert.equal(await under(), 'trial-start');
      await page.locator('.clue[data-cur] .clue-btn').first().click();
      await page.locator('#clue-pop-primary').click();
      await page.locator('.clue[data-trial=true]').waitFor();
      const before = await clues();
      await button.click();
      await page.locator('.clue-dock[data-trial=deciding]').waitFor();
      assert.equal(await under(), 'trial-start');
      assert.deepEqual(await clues(), before);
      const small = await page.locator('.dock-bar .trial-choice button:visible, #trial-start').evaluateAll(
        (els) => els.map((e) => e.getBoundingClientRect())
          .filter((r) => r.width < 43.5 || r.height < 43.5).length,
      );
      assert.equal(small, 0, 'every choice is a full touch target');
    });
  }
}

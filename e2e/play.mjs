// End-to-end checks of the wiring only: the rules are tested in the core.
// Usage: BASE_URL=http://127.0.0.1:8765 node play.mjs
import assert from 'node:assert/strict';
import { chromium } from 'playwright';
import AxeBuilder from '@axe-core/playwright';

const base = process.env.BASE_URL ?? 'http://127.0.0.1:8765';
const browser = await chromium.launch();
const results = [];
async function check(name, fn) {
  // ONLY=text runs just the checks whose name contains the text.
  if (process.env.ONLY && !name.includes(process.env.ONLY)) return;
  const context = await browser.newContext();
  const page = await context.newPage();
  const errors = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  try {
    await fn(page, context);
    assert.deepEqual(errors, [], 'page errors');
    results.push(`ok   ${name}`);
  } catch (e) {
    results.push(`FAIL ${name}\n     ${e.message}`);
    process.exitCode = 1;
  } finally {
    await context.close();
  }
}

const settings = 'c=3&p=4&o=1&seed=11';
const active = (page) => page.evaluate(() => document.activeElement?.id ?? '');

// The settings page is reached through the hamburger menu; Back returns to the puzzle.
async function openSettings(page) {
  await page.locator('#menu-button').click();
  await page.locator('#menu-settings').click();
  await page.locator('#screen-back').waitFor();
}
async function closeSettings(page) {
  await page.locator('#screen-back').click();
}
// Chooses how clues are shown (pictures or words), then returns to the puzzle.
async function chooseClueView(page, view) {
  await openSettings(page);
  await page.locator(`#clue-view-${view}`).click();
  await closeSettings(page);
}
// Chooses the interface language by its own name, then returns to the puzzle.
async function chooseLanguage(page, name) {
  await openSettings(page);
  await page.locator('#lang').selectOption({ label: name });
  await closeSettings(page);
}
// Opens the popup of a clue and presses one of its buttons.
async function clueAction(page, clue, name) {
  await clue.locator('.clue-btn').click();
  await page.getByRole('dialog').getByRole('button', { name }).click();
}

// Opens the explanation of a clue's kind from the ? in the clue's popup.
async function openClueExplanation(page, how = 'click') {
  await page.locator('.clue .clue-btn').first()[how]();
  await page.locator('.clue .popover .explain')[how]();
}

// Chooses `cand` in its cell through the popup.
async function choose(page, cand) {
  await cand.click();
  await page.locator('#pop-primary').click();
}

// Solves the puzzle by trial under warning-only: a wrong choice is refused and
// leaves the cell open, so trying each candidate in turn finds the answer.
async function solve(page) {
  for (let r = 0; r < 3; r++) {
    for (let c = 0; c < 4; c++) {
      const cell = page.locator(`#cell-${r}-${c}`);
      for (let t = 0; t < 4; t++) {
        if ((await cell.getAttribute('data-state')) !== 'open') break;
        const cand = page.locator(`#cand-${r}-${c}-${t}`);
        if ((await cand.getAttribute('data-status')) !== 'candidate') continue;
        await choose(page, cand);
      }
    }
  }
}

// Reads the tile name out of a settled cell's label: "Family, position 1: Tile." or
// "..., Tile, open clue."
async function settledName(page, r, c) {
  const label = await page.locator(`#cell-${r}-${c}`).getAttribute('aria-label');
  return label.split(': ').slice(1).join(': ').replace(/(, open clue)?\.$/, '');
}

// Finds the answer of every cell, as rows of tile names, on a page of its own,
// by trial under warning-only: a wrong choice is refused and leaves the cell open.
async function readAnswers(context) {
  const page = await context.browser().newContext().then((c) => c.newPage());
  try {
    await page.goto(`${base}/?${settings}&failure=warning`);
    await page.waitForSelector('[role=grid]');
    const rows = [];
    for (let r = 0; r < 3; r++) {
      rows.push([]);
      for (let c = 0; c < 4; c++) {
        const cell = page.locator(`#cell-${r}-${c}`);
        for (let t = 0; t < 4; t++) {
          if ((await cell.getAttribute('data-state')) !== 'open') break;
          const cand = page.locator(`#cand-${r}-${c}-${t}`);
          if ((await cand.getAttribute('data-status')) !== 'candidate') continue;
          await cand.click();
          await page.locator('#pop-primary').click();
        }
        rows[r].push(await settledName(page, r, c));
      }
    }
    return rows;
  } finally {
    await page.context().close();
  }
}

// Loses on purpose (loss-on-fail), then returns the answers read elsewhere.
async function loseAndRead(page) {
  await page.goto(`${base}/?${settings}&failure=loss`);
  await page.waitForSelector('[role=grid]');
  for (let i = 0; i < 40 && !(await page.locator('.status-lost').count()); i += 1) {
    await choose(page, page.locator('[data-state=open] button.cand[data-status=candidate]').first());
  }
  await page.locator('.status-lost').waitFor();
  return readAnswers(page.context());
}

await check('a puzzle can be played to a Win by mouse', async (page) => {
  await page.goto(`${base}/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  await solve(page);
  await page.getByText('You solved it.').first().waitFor();
  assert.equal(await page.locator('[data-state=open]').count(), 0);
});

await check('a wrong move under loss-on-fail ends in a Loss, offers a new puzzle, and shows no solution', async (page) => {
  await page.goto(`${base}/?${settings}&failure=loss`);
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
});

await check('warning-only refuses a wrong move with a message that does not name the clue', async (page) => {
  await page.goto(`${base}/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  const id = await page.locator('[data-state=open]').first().getAttribute('id');
  for (let t = 0; t < 4 && !(await page.locator('.toast.warn').count()); t++) {
    await choose(page, page.locator(`#${id} button.cand[data-status=candidate]`).nth(t));
  }
  await page.locator('.toast.warn').waitFor();
  assert.match(await page.locator('.toast.warn').textContent(), /not right/);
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
  assert.ok(labels.some((l) => l.endsWith('open clue.')));
});

await check('the page respects reduced motion and does not animate', async (page) => {
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.goto(`${base}/?${settings}`);
  await page.waitForSelector('[role=grid]');
  const animated = await page.evaluate(() => document.getAnimations().length);
  assert.equal(animated, 0);
});

await check('clues are grouped, drawn and unnumbered, and the view is a setting', async (page) => {
  await page.goto(`${base}/?${settings}&failure=warning`);
  await page.waitForSelector('.clue');
  assert.ok((await page.locator('.clue-group').count()) >= 2);
  const names = await page.$$eval('.clue [role=img]', (els) => els.map((e) => e.getAttribute('aria-label')));
  assert.ok(names.length > 0 && names.every((n) => n && n.endsWith('.')));
  // Pictures are the default view. The group heading names the kind, so a card
  // carries no kind label of its own, and no number.
  assert.equal(await page.locator('.clue .picture-wrap').first().isVisible(), true);
  assert.equal(await page.locator('.clue .words').first().isVisible(), false);
  assert.equal(await page.locator('.clue-group h3').first().isVisible(), true);
  assert.equal(await page.locator('.clue .picture-wrap > .tag').count(), 0);
  assert.equal(await page.locator('.clue .num').count(), 0);
  // The Pictures and Words choice is not on the puzzle page.
  assert.equal(await page.locator('.clue-panel').getByRole('button', { name: 'Words' }).count(), 0);
  await chooseClueView(page, 'words');
  assert.equal(await page.locator('.clue .words').first().isVisible(), true);
  assert.equal(await page.locator('.clue .picture-wrap').first().isVisible(), false);
  await openSettings(page);
  assert.equal(await page.locator('#clue-view-words').getAttribute('aria-pressed'), 'true');
  assert.equal(await page.locator('#clue-view-pictures').getAttribute('aria-pressed'), 'false');
});

await check('a clue opens a popup to cross it out or light its tiles, by keyboard too', async (page) => {
  await page.goto(`${base}/?${settings}&failure=warning`);
  await page.waitForSelector('.clue');
  // Crossed-out clues are tucked away unless asked for; this test keeps them in view.
  await page.getByRole('button', { name: 'Hidden clues' }).click();
  // There is no checkbox any more: the clue itself opens a popup.
  assert.equal(await page.locator('.clue button.used').count(), 0);
  const first = page.locator('.clue').first();
  const opener = first.locator('.clue-btn');
  assert.equal(await opener.getAttribute('aria-expanded'), 'false');
  await opener.focus();
  await page.keyboard.press('Enter');
  const popup = first.getByRole('dialog');
  await popup.waitFor();
  assert.equal(await opener.getAttribute('aria-expanded'), 'true');
  await page.waitForFunction(() => document.activeElement?.id === 'clue-pop-primary');
  const names = await popup.getByRole('button').allTextContents();
  // The ? leads to the explanation of the clue's kind.
  assert.deepEqual(names, ['Hide', 'Highlight', '?']);
  // Crossing out closes the popup, marks the clue, and returns focus to it.
  await page.keyboard.press('Enter');
  await popup.waitFor({ state: 'detached' });
  assert.equal(await first.getAttribute('data-used'), 'true');
  await page.waitForFunction((id) => document.activeElement?.id === id, await opener.getAttribute('id'));
  // A hidden clue offers only Show: there is nothing to highlight.
  await opener.click();
  assert.deepEqual(await popup.getByRole('button').allTextContents(), ['Show', '?']);
  await opener.click();
  await popup.waitFor({ state: 'detached' });
  // The same popup takes it back.
  await clueAction(page, first, 'Show');
  assert.equal(await first.getAttribute('data-used'), 'false');
  // Highlighting lights tiles on the board; the popup then offers to remove it.
  assert.equal(await page.locator('.cand[data-lit=true], .cell[data-lit=true]').count(), 0);
  await clueAction(page, first, 'Highlight');
  assert.equal(await first.getAttribute('data-lit'), 'true');
  assert.ok((await page.locator('.cand[data-lit=true], .cell[data-lit=true]').count()) > 0);
  // A lit tile looks the same on the light and the tinted bands.
  const fills = await page.$$eval('.cand[data-lit=true][data-status=candidate]', (els) => [...new Set(els.map((e) => getComputedStyle(e).backgroundColor))]);
  assert.equal(fills.length, 1, `lit tiles use one fill, got ${fills}`);
  await opener.click();
  assert.equal(await popup.getByRole('button', { name: 'Remove highlight' }).count(), 1);
  // Escape closes it without changing anything.
  await page.keyboard.press('Escape');
  await popup.waitFor({ state: 'detached' });
  assert.equal(await first.getAttribute('data-lit'), 'true');
  await clueAction(page, first, 'Remove highlight');
  assert.equal(await page.locator('.cand[data-lit=true], .cell[data-lit=true]').count(), 0);
});

await check('only one popup is open at a time, whether it belongs to a clue or a candidate', async (page) => {
  await page.goto(`${base}/?${settings}&failure=warning`);
  await page.waitForSelector('.clue');
  await page.locator('[data-state=open] button.cand[data-status=candidate]').first().click();
  await page.locator('#pop-primary').waitFor();
  await page.locator('.clue .clue-btn').first().click();
  await page.locator('#clue-pop-primary').waitFor();
  assert.equal(await page.getByRole('dialog').count(), 1);
  await page.locator('[data-state=open] button.cand[data-status=candidate]').first().click();
  await page.locator('#pop-primary').waitFor();
  assert.equal(await page.getByRole('dialog').count(), 1);
});

// A puzzle with all four listed kinds of clue, more than one phone screen of them.
const allKinds = 'c=4&p=6&o=3&seed=7&failure=warning';

await onPhone('the clue dock pages through the clues, and filters them by kind', async (page) => {
  await page.goto(`${base}/?${allKinds}`);
  await page.waitForSelector('.clue[data-cur]');
  const chips = await page.locator('.dock-filters button').allTextContents();
  assert.deepEqual(chips, ['Next to', 'Above', 'Same position', 'Between', 'Hidden clues']);
  assert.equal(await page.getByRole('group', { name: 'Filters' }).count(), 1);
  assert.equal(await page.getByRole('button', { name: 'Hidden clues' }).getAttribute('aria-pressed'), 'false');
  // There is no way to fold the clues away.
  assert.equal(await page.getByRole('button', { name: /(hide|show) clues/i }).count(), 0);
  const shown = () => page.locator('.clue[data-cur]').count();
  const arrow = (name) => page.getByRole('button', { name });
  // The first page has room for some of the clues; the arrows go from there.
  const first = await shown();
  const total = await page.locator('.clue').count();
  assert.ok(first > 0 && first < total, `${first} of ${total} on the first page`);
  // An arrow is there only when there is a page that way, at the far side of the clues.
  assert.equal(await arrow('Previous clues').count(), 0);
  const right = await arrow('Next clues').boundingBox();
  assert.ok(right.x + right.width >= 389, `the next arrow ends at ${right.x + right.width}`);
  const firstIds = await page.locator('.clue[data-cur]').evaluateAll((e) => e.map((x) => x.id));
  await arrow('Next clues').click();
  await page.waitForFunction((ids) => ![...document.querySelectorAll('.clue[data-cur]')].some((e) => ids.includes(e.id)), firstIds);
  assert.equal((await arrow('Previous clues').boundingBox()).x, 0);
  await arrow('Previous clues').click();
  await page.waitForFunction((ids) => ids.every((id) => document.getElementById(id).hasAttribute('data-cur')), firstIds);
  // A kind can be switched off, and the page then holds only the others.
  const between = page.getByRole('button', { name: 'Between', exact: true });
  assert.equal(await between.getAttribute('aria-pressed'), 'true');
  await between.click();
  assert.equal(await between.getAttribute('aria-pressed'), 'false');
  await page.waitForFunction(() => document.querySelectorAll('.clue[data-kind=between][data-cur]').length === 0);
  // With every kind off the clue area says so.
  for (const name of ['Next to', 'Above', 'Same position']) await page.getByRole('button', { name, exact: true }).click();
  await page.waitForFunction(() => document.querySelector('.dock-note')?.textContent.startsWith('No clues match'));
  await page.waitForFunction(() => document.querySelectorAll('.clue[data-cur]').length === 0);
  await between.click();
  await page.waitForFunction(() => !document.querySelector('.dock-note').textContent);
  for (const name of ['Next to', 'Above', 'Same position']) await page.getByRole('button', { name, exact: true }).click();
  await arrow('Next clues').waitFor();
  // At the last page the next arrow goes, and focus moves to the other one.
  for (let i = 0; i < total && (await arrow('Next clues').count()); i += 1) {
    await arrow('Next clues').focus();
    const before = await page.locator('.clue[data-cur]').first().getAttribute('id');
    await page.keyboard.press('Enter');
    await page.waitForFunction((id) => !document.getElementById(id).hasAttribute('data-cur'), before);
  }
  assert.equal(await arrow('Next clues').count(), 0);
  await page.waitForFunction(() => document.activeElement?.id === 'dock-previous');
});

// Drags a finger over the clues with real touch input, so the browser decides
// what is a tap, a scroll or a swipe.
async function drag(page, context, dx, dy) {
  const cdp = await context.newCDPSession(page);
  const area = await page.locator('.clue-panel').boundingBox();
  const [x, y] = [area.x + area.width / 2, area.y + area.height / 2];
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] });
  for (let i = 1; i <= 5; i += 1) {
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: [{ x: x + (dx * i) / 5, y: y + (dy * i) / 5 }] });
  }
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
}

await onPhone('a swipe on the clues turns the page, and a drag up or down does not', async (page, context) => {
  await page.goto(`${base}/?${allKinds}`);
  await page.locator('#dock-next').waitFor();
  const ids = () => page.locator('.clue[data-cur]').evaluateAll((e) => e.map((x) => x.id).join());
  const first = await ids();
  const turned = (from) => page.waitForFunction((was) => [...document.querySelectorAll('.clue[data-cur]')].map((x) => x.id).join() !== was, from);
  // Nothing comes before the first page.
  await drag(page, context, 120, 0);
  await page.waitForTimeout(100);
  assert.equal(await ids(), first);
  await drag(page, context, -120, 5);
  await turned(first);
  await page.locator('#dock-previous').waitFor();
  // The swipe did not also tap the clue it started on.
  assert.equal(await page.locator('.clue [role=dialog]').count(), 0);
  const second = await ids();
  await drag(page, context, 10, -100);
  await page.waitForTimeout(100);
  assert.equal(await ids(), second);
  await drag(page, context, 120, 5);
  await turned(second);
  assert.equal(await ids(), first);
});

await onPhone('changing a setting leaves the clues a page at a time', async (page) => {
  await page.goto(`${base}/?${allKinds}`);
  await page.locator('#dock-next').waitFor();
  const shown = () => page.locator('.clue[data-cur]').count();
  const first = await shown();
  await openSettings(page);
  await page.locator('#sound-toggle').uncheck();
  await page.waitForTimeout(100);
  await closeSettings(page);
  await page.locator('.clue-panel').waitFor();
  await page.waitForTimeout(100);
  assert.equal(await shown(), first);
  assert.equal(await page.locator('#dock-next').isVisible(), true);
});

await onPhone('undo brings back a hidden clue, turns to its page and marks it', async (page) => {
  await page.goto(`${base}/?${allKinds}`);
  await page.locator('#dock-next').waitFor();
  const undo = page.getByRole('button', { name: 'Undo the last move' });
  const clue = page.locator('.clue[data-cur]').first();
  const id = await clue.getAttribute('id');
  // A move first, so undo has to tell the two apart.
  await page.locator('[data-state=open] button.cand[data-status=candidate]').first().click();
  await page.locator('.popover button').nth(1).click();
  const moves = await page.locator('.cand[data-status=hidden]').count();
  await clueAction(page, page.locator(`#${id}`), 'Hide');
  await page.waitForFunction((i) => !document.getElementById(i).hasAttribute('data-cur'), id);
  // The record outlives a reload.
  await page.reload();
  await page.locator('#dock-next').click();
  await page.locator('#dock-previous').waitFor();
  await undo.click();
  await page.locator(`#${id}[data-undone=true][data-used=false]`).waitFor();
  assert.match(await page.locator('.toast').textContent(), /^Undone: Clue hidden\. The .*\.$/);
  assert.equal(await page.locator('.cand[data-status=hidden]').count(), moves);
  // The move is next, and the mark moves with it.
  if (moves > 0) {
    await undo.click();
    await page.locator('.cand[data-undone=true]').first().waitFor();
    assert.equal(await page.locator('.clue[data-undone=true]').count(), 0);
    assert.match(await page.locator('.toast').textContent(), /^Undone: .* hidden\.$/);
  }
  // The next step takes the mark away.
  await clueAction(page, page.locator('.clue[data-cur]').first(), 'Hide');
  await page.waitForFunction(() => !document.querySelector('[data-undone=true]'));
});

await check('the timer is off by default, and once on it times, saves and averages solved puzzles', async (page) => {
  await page.clock.install();
  const time = page.getByRole('timer');
  const stored = () => page.evaluate(() => localStorage.getItem('zebra.time'));
  await page.goto(`${base}/?${settings}&failure=warning`);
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

await onPhone('every button in the clue dock is a touch-sized target with square corners', async (page) => {
  await page.goto(`${base}/?${allKinds}`);
  await page.waitForSelector('.clue[data-cur]');
  const buttons = await page.locator('.dock-turn:not([hidden]), .dock-bar button').evaluateAll((els) =>
    els.map((e) => {
      const r = e.getBoundingClientRect();
      return { name: e.textContent.trim(), w: r.width, h: r.height, radius: getComputedStyle(e).borderTopLeftRadius };
    }),
  );
  assert.ok(buttons.length >= 7);
  // Undo shares a line with the last filters instead of taking one of its own.
  const line = async (name) => (await page.getByRole('button', { name }).boundingBox()).y;
  assert.equal(await line('Undo the last move'), await line('Hidden clues'));
  // The dock spans the screen without making the page wider than it.
  const wide = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
  assert.ok(wide <= 0, `the page is ${wide}px wider than the screen`);
  for (const b of buttons) {
    assert.ok(b.w >= 44 && b.h >= 44, `${b.name} is ${b.w}x${b.h}`);
    assert.equal(b.radius, '0px', `${b.name} has square corners`);
  }
});

await onPhone('a clue popup stays on the screen, even for the clue at the right edge', async (page) => {
  await page.goto(`${base}/?${allKinds}`);
  await page.waitForSelector('.clue[data-cur]');
  const last = page.locator('.clue[data-cur] .clue-btn').last();
  await last.click();
  // The popup is moved onto the screen just after it opens.
  await page.waitForFunction(() => {
    const { left, right } = document.querySelector('.clue .popover').getBoundingClientRect();
    return left >= 0 && right <= document.documentElement.clientWidth;
  });
  const pop = await page.locator('.clue .popover').boundingBox();
  const width = await page.evaluate(() => window.innerWidth);
  assert.ok(pop.x >= 0 && pop.x + pop.width <= width, `popup spans ${pop.x}..${pop.x + pop.width} of ${width}`);
});

await check('undo takes back moves one at a time, all the way to the start', async (page) => {
  await page.goto(`${base}/?${settings}&failure=warning`);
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

await check('clues crossed out stay crossed out after a reload', async (page) => {
  await page.goto(`${base}/?${settings}&failure=warning`);
  await page.waitForSelector('.clue');
  await clueAction(page, page.locator('.clue').first(), 'Hide');
  await page.reload();
  await page.waitForSelector('.clue', { state: 'attached' });
  // The crossed-out clue stays tucked away until it is asked for.
  assert.equal(await page.locator('.clue[data-used=true]').count(), 1);
  assert.equal(await page.locator('.clue[data-used=true]').isVisible(), false);
  await page.getByRole('button', { name: 'Hidden clues' }).click();
  await page.locator('.clue[data-used=true]').waitFor();
});

await check('moves survive a reload, a lost puzzle stays lost, and bad saved moves start fresh', async (page) => {
  const url = `${base}/?c=3&p=4&o=1&failure=loss&seed=11`;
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
  // Damaged saved moves are dropped.
  await page.evaluate(() => {
    const [id] = localStorage.getItem('zebra.moves').split('|');
    localStorage.setItem('zebra.moves', id + '|Q999');
  });
  await page.reload();
  await page.waitForSelector('[role=grid]');
  assert.equal(await page.locator('.status-lost').count(), 0);
  assert.equal(await page.locator('.cand[data-status=hidden]').count(), 0);
});

await check('a warning highlights the clue without quoting it', async (page) => {
  const rows = await loseAndRead(page);
  await page.goto(`${base}/?${settings}&failure=warning`);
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

async function playSolution(page, rows, failure) {
  await page.goto(`${base}/?${settings}&failure=${failure}`);
  await page.waitForSelector('[role=grid]');
  for (let r = 0; r < 3; r++) {
    for (let c = 0; c < 4; c++) {
      const cell = page.locator(`#cell-${r}-${c}`);
      if ((await cell.getAttribute('data-state')) !== 'open') continue;
      await cell.locator(`button[aria-label^="${rows[r][c]},"]`).click();
      await page.locator('#pop-primary').click();
    }
  }
}

// "Your data" is a page of its own, reached through the hamburger menu; Back returns.
async function openDataPage(page) {
  await page.locator('#menu-button').click();
  await page.locator('#menu-data').click();
  await page.locator('#screen-back').waitFor();
}

async function openData(page) {
  await page.goto(`${base}/`);
  await page.getByRole('heading', { name: 'New puzzle' }).waitFor();
  await openDataPage(page);
}

await check('finished puzzles are recorded in totals and move the starting default', async (page) => {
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

await check('an aided win does not lower the default', async (page) => {
  const rows = await loseAndRead(page); // a loss raises the 3x4 default from 2 to 3
  await page.goto(`${base}/?${settings}&failure=warning`);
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

await check('the clue view is remembered', async (page) => {
  await page.goto(`${base}/?${settings}`);
  await page.waitForSelector('.clue');
  await chooseClueView(page, 'words');
  await page.goto(`${base}/?${settings}`);
  await page.waitForSelector('.clue');
  assert.equal(await page.locator('.clue .words').first().isVisible(), true);
  await openSettings(page);
  assert.equal(await page.locator('#clue-view-words').getAttribute('aria-pressed'), 'true');
});

await check('tile set choices persist and decide which families are drawn', async (page) => {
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

await check('Your data is a page in the hamburger menu, off the setup form, and easy to touch', async (page) => {
  await page.goto(`${base}/`);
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

await check('sets that share an emoji are never on one board, so they cannot fill it together', async (page) => {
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

await check('the new sets are offered, and jellyfish turns up even in the smallest sea boards', async (page) => {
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

await check('export and import round trip, and a bad file changes nothing', async (page) => {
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

await check('play carries on when storage is blocked, and says so', async (page) => {
  await page.addInitScript(() => {
    Object.defineProperty(window, 'localStorage', { get() { throw new Error('blocked'); } });
  });
  await page.goto(`${base}/`);
  await page.getByText(/not letting this page store data/).waitFor();
  await page.goto(`${base}/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  await page.getByText(/not letting this page store data/).waitFor();
  await page.locator('[data-state=open] button.cand[data-status=candidate]').first().click();
  await page.locator('#pop-primary').click();
});

await check('switching language updates every sentence, including clues and tile names', async (page) => {
  await page.goto(`${base}/?${settings}&failure=warning`);
  await page.waitForSelector('.clue');
  await chooseClueView(page, 'words');
  const before = await page.locator('.clue .words').first().textContent();
  const cellBefore = await page.locator('#cell-0-0').getAttribute('aria-label');
  const rowBefore = await page.locator('.rowhead').first().textContent();
  await openSettings(page);
  await page.locator('#lang').selectOption('es');
  await page.waitForFunction(() => document.documentElement.lang === 'es');
  assert.equal(await page.locator('#lang').inputValue(), 'es');
  await closeSettings(page);
  const after = await page.locator('.clue .words').first().textContent();
  assert.notEqual(after, before);
  assert.match(after, /está/);
  assert.notEqual(await page.locator('#cell-0-0').getAttribute('aria-label'), cellBefore);
  assert.notEqual(await page.locator('.rowhead').first().textContent(), rowBefore);
  assert.equal(await page.getByRole('heading', { level: 1 }).textContent(), 'Rompecabezas de la cebra');
  // The choice is remembered, and the setup form follows it.
  await page.goto(`${base}/`);
  await page.getByRole('heading', { name: 'Nuevo rompecabezas' }).waitFor();
  assert.equal(await page.evaluate(() => document.documentElement.lang), 'es');
  await chooseLanguage(page, 'English');
  await page.getByRole('heading', { name: 'New puzzle' }).waitFor();
});

await check('the browser language is the first choice, and English the fallback', async () => {
  for (const [locale, heading] of [
    ['es-ES', 'Nuevo rompecabezas'],
    ['fr-FR', 'Nouveau puzzle'],
    ['de-DE', 'Neues Rätsel'],
    ['pt-BR', 'Novo quebra-cabeça'],
    ['pt-PT', 'Novo quebra-cabeça'],
    ['ru-RU', 'Новая головоломка'],
    ['ja-JP', 'New puzzle'],
  ]) {
    const context = await browser.newContext({ locale });
    const page = await context.newPage();
    await page.goto(`${base}/`);
    await page.getByRole('heading', { name: heading, level: 2 }).waitFor();
    await context.close();
  }
});

await check('every language can be chosen in Settings and reads without a missing message', async (page) => {
  const languages = [
    ['en', 'English', 'Zebra Puzzle'],
    ['es', 'Español', 'Rompecabezas de la cebra'],
    ['fr', 'Français', 'Puzzle du zèbre'],
    ['de', 'Deutsch', 'Zebrarätsel'],
    ['pt', 'Português', 'Quebra-cabeça da zebra'],
    ['ru', 'Русский', 'Загадка зебры'],
  ];
  await page.goto(`${base}/?${settings}&failure=warning`);
  await page.waitForSelector('.clue');
  await chooseClueView(page, 'words');
  await openSettings(page);
  // One option per language, each named in its own language.
  assert.deepEqual(await page.locator('#lang option').allTextContents(), languages.map(([, name]) => name));
  await closeSettings(page);
  const bad = /\[(Format|MissingMessage|BadSource|UnnamedTile)/;
  for (const [tag, name, title] of languages) {
    await openSettings(page);
    await page.locator('#lang').selectOption(tag);
    await page.waitForFunction((t) => document.documentElement.lang === t, tag);
    assert.equal(await page.locator('#lang').inputValue(), tag);
    assert.equal(await page.locator(`#lang option[value=${tag}]`).getAttribute('lang'), tag);
    await closeSettings(page);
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

await check('the theme follows the system, can be chosen, and is remembered', async (page) => {
  await page.emulateMedia({ colorScheme: 'light' });
  await page.goto(`${base}/`);
  const background = () => page.evaluate(() => getComputedStyle(document.body).backgroundColor);
  const light = await background();
  await page.emulateMedia({ colorScheme: 'dark' });
  const system = await background();
  assert.notEqual(system, light);
  // Choosing light overrides a dark system.
  await openSettings(page);
  await page.selectOption('#theme', 'light');
  assert.equal(await page.evaluate(() => document.documentElement.dataset.theme), 'light');
  assert.equal(await background(), light);
  // Choosing dark overrides a light system, and persists.
  await page.emulateMedia({ colorScheme: 'light' });
  await page.selectOption('#theme', 'dark');
  assert.equal(await background(), system);
  await page.goto(`${base}/`);
  // On the built site, start.js applies the saved theme before WASM boots; on
  // the dev build it applies as soon as the app starts.
  await page.waitForFunction(() => document.documentElement.dataset.theme === 'dark');
  await openSettings(page);
  assert.equal(await page.locator('#theme').inputValue(), 'dark');
  await page.selectOption('#theme', 'system');
  assert.equal(await page.evaluate(() => document.documentElement.dataset.theme ?? ''), '');
});

// Counts oscillators, so the checks can tell whether a cue was played.
const recordTones = () => {
  window.__tones = 0;
  const Real = window.AudioContext;
  window.AudioContext = class extends Real {
    createOscillator() {
      window.__tones += 1;
      return super.createOscillator();
    }
  };
};
const tones = (page) => page.evaluate(() => window.__tones);

await check('sound is on by default, cues go with text, and no audio files are fetched', async (page) => {
  const media = [];
  page.on('request', (r) => {
    if (r.resourceType() === 'media' || /\.(mp3|wav|ogg|m4a|aac|flac)(\?|$)/.test(r.url())) media.push(r.url());
  });
  await page.addInitScript(recordTones);
  await page.goto(`${base}/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  await openSettings(page);
  assert.equal(await page.locator('#sound-toggle').isChecked(), true);
  await closeSettings(page);
  // A right move sounds the Correct cue (two tones) and says so in text.
  const cell = page.locator('[data-state=open]').first();
  const [, r, c] = (await cell.getAttribute('id')).split('-').map(Number);
  const rows = await (async () => {
    const other = await browser.newPage();
    try { return await loseAndRead(other); } finally { await other.close(); }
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

await check('the sound switch and volume work by keyboard and are remembered', async (page) => {
  await page.addInitScript(recordTones);
  await page.goto(`${base}/?${settings}&failure=loss`);
  await page.waitForSelector('[role=grid]');
  await openSettings(page);
  await page.locator('#sound-toggle').focus();
  await page.keyboard.press('Space');
  assert.equal(await page.locator('#sound-toggle').isChecked(), false);
  await closeSettings(page);
  await page.locator('[data-state=open] button.cand[data-status=candidate]').first().click();
  await page.locator('#pop-primary').click();
  await page.waitForTimeout(100);
  assert.equal(await tones(page), 0);
  await page.goto(`${base}/?${settings}&failure=loss`);
  await openSettings(page);
  assert.equal(await page.locator('#sound-toggle').isChecked(), false);
  await page.locator('#sound-toggle').check();
  await page.fill('#volume', '0');
  await page.goto(`${base}/?${settings}&failure=loss`);
  await openSettings(page);
  assert.equal(await page.inputValue('#volume'), '0');
  assert.equal(await page.locator('#sound-toggle').isChecked(), true);
});

await check('under Quiet no cue marks a single move, but the end still sounds', async (page) => {
  await page.addInitScript(recordTones);
  await page.goto(`${base}/?${settings}&failure=quiet`);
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

await check('an answered cell can be reset to its candidates, even if one candidate is left', async (page) => {
  await page.goto(`${base}/?${settings}&failure=quiet`);
  await page.waitForSelector('[role=grid]');
  const cell = page.locator('[role=gridcell][data-state=open]').first();
  const id = await cell.getAttribute('id');
  // Rule tiles out until one is left: the game then answers the cell itself.
  for (let i = 0; i < 6 && (await page.locator(`#${id}`).getAttribute('data-state')) === 'open'; i++) {
    await page.locator(`#${id} button.cand[data-status=candidate]`).first().click();
    await page.locator('[role=dialog] button').nth(1).click();
  }
  assert.equal(await page.locator(`#${id}`).getAttribute('data-state'), 'answered');
  await page.locator(`#${id}`).click({ position: { x: 3, y: 3 } });
  await page.locator('#pop-primary').click();
  assert.equal(await page.locator(`#${id}`).getAttribute('data-state'), 'open', 'the reset stuck');
});

// A phone: touch input, a narrow portrait screen, and the mobile viewport rules.
async function onPhone(name, fn, size = { width: 390, height: 844 }) {
  const context = await browser.newContext({ viewport: size, hasTouch: true, isMobile: true });
  const page = await context.newPage();
  const errors = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  try {
    await fn(page, context);
    assert.deepEqual(errors, [], 'page errors');
    results.push(`ok   ${name}`);
  } catch (e) {
    results.push(`FAIL ${name}\n     ${e.message}`);
    process.exitCode = 1;
  } finally {
    await context.close();
  }
}

const box = (page, selector) => page.locator(selector).first().boundingBox();

await onPhone('on a phone the board comes first, all clues follow, and the page never scrolls sideways', async (page) => {
  for (const size of ['c=4&p=5&o=2', 'c=6&p=6&o=3']) {
    await page.goto(`${base}/?${size}&seed=5&failure=warning`);
    await page.waitForSelector('[role=grid]');
    const grid = await box(page, '[role=grid]');
    const clues = await box(page, '.clue');
    assert.ok(grid.y < clues.y, `${size}: board above clues`);
    const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
    assert.ok(overflow <= 0, `${size}: page overflows by ${overflow}px`);
  }
});

await onPhone('candidates meet the agreed touch target on every board size', async (page) => {
  // Floor: 24 CSS px (WCAG 2.2 AA). Comfortable: 44 px, kept whenever the
  // cell holds four or fewer candidates. Larger boards step down, never below 28.
  const sizes = [[3, 4], [4, 4], [4, 5], [5, 5], [6, 6], [6, 8], [8, 8]];
  const report = [];
  for (const [c, p] of sizes) {
    await page.goto(`${base}/?c=${c}&p=${p}&o=0&seed=9&failure=warning`);
    await page.waitForSelector('[role=grid]');
    const smallest = await page.$$eval('.cand', (els) =>
      Math.min(...els.map((e) => { const r = e.getBoundingClientRect(); return Math.min(r.width, r.height); })));
    report.push(`${c}x${p}:${Math.round(smallest)}px`);
    assert.ok(smallest >= 24, `${c}x${p} target is ${smallest}px, below the 24px floor`);
    if (p <= 4) assert.ok(smallest >= 44, `${c}x${p} target is ${smallest}px, below 44px`);
  }
  console.log('touch targets', report.join(' '));
});

await onPhone('rotating keeps focus and reading order, and the arrows follow the screen', async (page) => {
  await page.goto(`${base}/?c=4&p=5&o=0&seed=3&failure=warning`);
  await page.waitForSelector('[role=grid]');
  const at = async (id) => (await box(page, `#${id}`));
  // Portrait: a category is a column and positions run down.
  const a = await at('cell-0-0');
  const b = await at('cell-0-1');
  const c = await at('cell-1-0');
  assert.ok(Math.abs(a.x - b.x) < 2 && b.y > a.y, 'positions run down in portrait');
  assert.ok(Math.abs(a.y - c.y) < 2 && c.x > a.x, 'categories run across in portrait');
  // Every cell is the same size, so positions line up across categories.
  const sizes = await page.$$eval('[role=gridcell]', (cs) => cs.map((c) => { const r = c.getBoundingClientRect(); return `${Math.round(r.width)}x${Math.round(r.height)}`; }));
  assert.equal(new Set(sizes).size, 1, `cell sizes differ: ${[...new Set(sizes)].join(' ')}`);
  await page.locator('#cell-0-0').focus();
  await page.keyboard.press('ArrowDown');
  assert.equal(await page.evaluate(() => document.activeElement.id), 'cell-0-1');
  await page.keyboard.press('ArrowRight');
  assert.equal(await page.evaluate(() => document.activeElement.id), 'cell-1-1');
  // Rotate to landscape: same focus, same document order, arrows swap.
  await page.setViewportSize({ width: 844, height: 390 });
  assert.equal(await page.evaluate(() => document.activeElement.id), 'cell-1-1');
  const a2 = await at('cell-0-0');
  const b2 = await at('cell-0-1');
  assert.ok(Math.abs(a2.y - b2.y) < 2 && b2.x > a2.x, 'positions run across in landscape');
  await page.keyboard.press('ArrowRight');
  assert.equal(await page.evaluate(() => document.activeElement.id), 'cell-1-2');
  const order = await page.$$eval('[role=gridcell]', (cs) => cs.map((x) => x.id));
  await page.setViewportSize({ width: 390, height: 844 });
  assert.deepEqual(await page.$$eval('[role=gridcell]', (cs) => cs.map((x) => x.id)), order);
  // Announcements still work after rotating.
  await page.locator('#cell-1-2').focus();
  await page.keyboard.press('i');
  await page.locator('.announcer p', { hasText: 'Candidates:' }).first().waitFor();
});

await onPhone('clues are worded for the way the board is turned, and follow a rotation', async (page) => {
  await page.goto(`${base}/?c=4&p=5&o=0&seed=3&failure=warning`);
  await page.waitForSelector('[role=grid]');
  await chooseClueView(page, 'words');
  const words = () => page.locator('.clue-group .words').allTextContents();
  const headings = () => page.locator('.clue-group h3').allTextContents();
  const directional = page.locator('.clue[data-kind=directional] .words');
  assert.ok((await directional.count()) > 0, 'this puzzle has a left/above clue');
  // Portrait: positions run down, so "left of" is "above".
  assert.ok((await words()).every((w) => !/left of/.test(w)), 'no "left of" in portrait');
  assert.ok((await directional.first().textContent()).includes('somewhere above'));
  assert.ok((await headings()).some((h) => h.startsWith('Above')));
  assert.ok((await headings()).every((h) => !h.startsWith('Left of')));
  // Rotating rewords the clues without a reload.
  await page.setViewportSize({ width: 844, height: 390 });
  await page.waitForFunction(() => document.querySelector('.clue[data-kind=directional] .words')?.textContent.includes('to the left of'));
  assert.ok((await headings()).some((h) => h.startsWith('Left of')));
  await page.setViewportSize({ width: 390, height: 844 });
  await page.waitForFunction(() => document.querySelector('.clue[data-kind=directional] .words')?.textContent.includes('somewhere above'));
});

await onPhone('the help dialog is a modal with a big close button in its top right, and a tap outside closes it', async (page) => {
  await page.goto(`${base}/?c=4&p=5&o=0&seed=3&failure=warning`);
  await page.waitForSelector('.clue-group');
  const open = async () => {
    await openClueExplanation(page, 'tap');
    await page.getByRole('dialog').waitFor();
  };
  await open();
  const dialog = await box(page, '[role=dialog]');
  const close = await box(page, '#explain-close');
  assert.ok(close.width >= 44 && close.height >= 44, `close is ${close.width}x${close.height}`);
  assert.ok(close.x + close.width > dialog.x + dialog.width - 16 && close.y < dialog.y + 16, 'close sits in the top right');
  const view = page.viewportSize();
  assert.ok(dialog.x >= 0 && dialog.y >= 0 && dialog.x + dialog.width <= view.width && dialog.y + dialog.height <= view.height, 'dialog fits the screen');
  assert.equal(await page.locator('[role=dialog]').getAttribute('aria-modal'), 'true');
  // A tap inside the card leaves it open; a tap on the backdrop closes it.
  await page.locator('[role=dialog] h3').tap();
  assert.equal(await page.getByRole('dialog').count(), 1);
  await page.touchscreen.tap(4, 4);
  await page.waitForFunction(() => !document.querySelector('[role=dialog]'));
  await open();
  await page.locator('#explain-close').tap();
  await page.waitForFunction(() => !document.querySelector('[role=dialog]'));
});

await onPhone('the tile popover is a sheet that is fully visible, labelled and easy to tap', async (page) => {
  await page.goto(`${base}/?c=4&p=5&o=0&seed=3&failure=warning`);
  await page.waitForSelector('[role=grid]');
  // The last category and last position are the hardest to fit.
  const cand = page.locator('#cand-3-4-0');
  await cand.scrollIntoViewIfNeeded();
  await cand.tap();
  const dialog = page.locator('[role=dialog]');
  await dialog.waitFor();
  assert.ok((await dialog.getAttribute('aria-label')).length > 0);
  const view = page.viewportSize();
  const d = await dialog.boundingBox();
  assert.ok(d.x >= 0 && d.y >= 0 && d.x + d.width <= view.width && d.y + d.height <= view.height + 1, 'popover inside the screen');
  for (const button of await dialog.locator('button').all()) {
    assert.ok((await button.boundingBox()).height >= 44, 'popover buttons are at least 44px tall');
  }
  await page.waitForFunction(() => document.activeElement?.id === 'pop-primary');
  await page.keyboard.press('Escape');
  await page.waitForFunction(() => document.activeElement?.id === 'cand-3-4-0');
  // Tapping Choose plays the move.
  await cand.tap();
  await page.locator('#pop-primary').tap();
  // Either the move or a warning is announced; which one depends on the puzzle.
  await page.locator('.announcer p').first().waitFor();
});

// Above the phone sheet breakpoint the popover hangs under its cell, so the
// rightmost column must pull it back onto the screen.
await onPhone('the tile popover beside the rightmost column stays on the screen', async (page) => {
  await page.goto(`${base}/?c=4&p=5&o=0&seed=3&failure=warning`);
  await page.waitForSelector('[role=grid]');
  const cand = page.locator('#cand-3-4-0');
  await cand.scrollIntoViewIfNeeded();
  await cand.tap();
  const dialog = page.locator('[role=dialog]');
  await dialog.waitFor();
  await page.waitForFunction(() => document.activeElement?.id === 'pop-primary');
  const view = page.viewportSize();
  const d = await dialog.boundingBox();
  assert.ok(d.x >= 0 && d.x + d.width <= view.width, `popover inside the width (${d.x}..${d.x + d.width} of ${view.width})`);
}, { width: 700, height: 900 });

await check('the How to play page explains every topic with a sentence, a picture and text', async (page) => {
  await page.goto(`${base}/`);
  // How to play is in the hamburger menu.
  await page.locator('#menu-button').click();
  await page.locator('#menu-howto').click();
  await page.getByRole('heading', { name: 'How to play', level: 2 }).waitFor();
  const topics = await page.locator('.explain-body').count();
  assert.equal(topics, 8);
  for (const topic of ['goal', 'board', 'near', 'directional', 'vertical', 'between', 'open', 'failure']) {
    const body = page.locator(`.explain-body[data-topic=${topic}]`);
    assert.ok((await body.locator('h3').textContent()).length > 0, `${topic} title`);
    assert.ok((await body.locator('.explain-text').textContent()).length > 20, `${topic} sentence`);
    assert.ok((await body.locator('.example-sentence').textContent()).length > 10, `${topic} example text`);
    assert.ok((await body.locator('.picture, .strip').count()) > 0, `${topic} picture`);
  }
  // A clue example reads as a real clue sentence, and a worked arrangement follows it.
  const near = page.locator('.explain-body[data-topic=near]');
  assert.equal(await near.locator('.example-sentence').textContent(), 'The dog is next to the cat.');
  assert.match(await near.locator('.example-arrangement').textContent(), /dog: position 2; cat: position 3/);
  // In Spanish the same example is in Spanish. The language is a setting.
  await chooseLanguage(page, 'Español');
  await page.locator('#menu-button').click();
  await page.locator('#menu-howto').click();
  assert.equal(await near.locator('.example-sentence').textContent(), 'El perro está al lado del gato.');
  await page.getByRole('button', { name: 'Volver al rompecabezas' }).click();
  await page.getByRole('heading', { name: 'Nuevo rompecabezas' }).waitFor();
});

await check('a ? opens its explanation, takes focus, and gives it back on Escape or Close', async (page) => {
  await page.goto(`${base}/?${settings}&failure=warning`);
  await page.waitForSelector('.clue-group');
  const opener = page.locator('.clue .clue-btn').first();
  const id = await opener.getAttribute('id');
  await opener.focus();
  await page.keyboard.press('Enter');
  const button = page.locator('.clue .popover .explain');
  assert.equal(await button.getAttribute('aria-label'), 'What kind of clue is this?');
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

await check('failure options and open clues are explained where they are chosen', async (page) => {
  await page.goto(`${base}/`);
  await page.locator('#help-failure').click();
  await page.getByRole('dialog').waitFor();
  assert.match(await page.getByRole('dialog').textContent(), /stays that way until the puzzle ends/);
  await page.waitForFunction(() => document.activeElement?.id === 'explain-close');
  await page.keyboard.press('Escape');
  await page.waitForFunction(() => !document.querySelector('[role=dialog]'));
  await page.locator('#help-open').click();
  assert.equal(await page.getByRole('dialog').getByRole('heading').textContent(), 'Open clue');
});

await check('first-sight tips show once, do not block play, stay dismissed, and can be reset', async (page) => {
  await page.goto(`${base}/?${settings}&failure=warning`);
  const board = page.locator('[data-note=first-board]');
  await board.waitFor();
  assert.equal(await page.locator('[data-note=first-warning]').count(), 0);
  // Non-blocking: play carries on with the tip showing, and focus is not taken.
  assert.notEqual(await page.evaluate(() => document.activeElement?.closest('[role=note]') !== null), true);
  await page.locator('[data-state=open] button.cand[data-status=candidate]').first().click();
  await page.locator('#pop-primary').click();
  await page.locator('.toast').filter({ hasText: /./ }).first().waitFor();
  await board.getByRole('button', { name: 'Got it' }).click();
  await page.goto(`${base}/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  assert.equal(await page.locator('[data-note=first-board]').count(), 0);
  await openData(page);
  await page.locator('#tips-reset').click();
  await page.getByText('The tips will show again.').waitFor();
  await page.goto(`${base}/?${settings}&failure=warning`);
  await page.locator('[data-note=first-board]').waitFor();
});

await check('the first warning brings its own tip, which can be dismissed for good', async (page) => {
  const rows = await (async () => {
    const other = await browser.newPage();
    try { return await loseAndRead(other); } finally { await other.close(); }
  })();
  await page.goto(`${base}/?${settings}&failure=warning`);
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
  await page.goto(`${base}/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  assert.equal(await page.locator('[data-note=first-warning]').count(), 0);
});

await check('export, wipe, then import brings everything back', async (page) => {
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

await check('unreadable stored data falls back to the private defaults and says so', async (page) => {
  await page.addInitScript(() => localStorage.setItem('zebra.player', '{"format":"zebra-player-data","sections":'));
  await page.goto(`${base}/`);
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

await check('the title sits beside the menu on every page, and other pages name themselves under it', async (page) => {
  await page.goto(`${base}/`);
  await page.getByRole('heading', { name: 'New puzzle', level: 2 }).waitFor();
  const menu = await page.locator('#menu-button').boundingBox();
  const title = await page.getByRole('heading', { level: 1 }).boundingBox();
  assert.ok(title.x >= menu.x + menu.width && Math.abs((title.y + title.height / 2) - (menu.y + menu.height / 2)) < 6, 'title right of the menu button');
  assert.equal(await page.getByRole('heading', { level: 1 }).count(), 1);
  await page.goto(`${base}/?${settings}&failure=warning`);
  await page.waitForSelector('.clue');
  assert.equal(await page.getByRole('heading', { level: 1 }).textContent(), 'Zebra Puzzle');
  await openSettings(page);
  assert.equal(await page.getByRole('heading', { level: 1 }).textContent(), 'Zebra Puzzle');
  await page.getByRole('heading', { name: 'Settings', level: 2 }).waitFor();
  await closeSettings(page);
  await page.locator('#menu-button').click();
  await page.locator('#menu-howto').click();
  await page.getByRole('heading', { name: 'How to play', level: 2 }).waitFor();
  assert.equal(await page.getByRole('heading', { level: 1 }).textContent(), 'Zebra Puzzle');
});

await check('the new-puzzle form starts from the values used last', async (page) => {
  await page.goto(`${base}/`);
  await page.locator('#categories').fill('3');
  await page.locator('#positions').fill('4');
  await page.locator('#f-loss').check();
  await page.getByRole('button', { name: 'Start' }).click();
  await page.waitForSelector('[role=grid]');
  await page.goto(`${base}/`);
  assert.equal(await page.locator('#categories').inputValue(), '3');
  assert.equal(await page.locator('#positions').inputValue(), '4');
  assert.equal(await page.locator('#f-loss').isChecked(), true);
});

await check('a feedback button at the top right opens notes that persist across reloads', async (page) => {
  await page.goto(`${base}/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  const vp = page.viewportSize();
  const box = await page.locator('#feedback-button').boundingBox();
  assert.ok(box.x + box.width > vp.width - 40 && box.y < 40, `top right, got ${box.x},${box.y}`);
  assert.ok(box.height >= 44, 'a touch-sized target');
  await page.locator('#feedback-button').click();
  await page.waitForFunction(() => document.activeElement?.id === 'feedback-notes');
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

await check('a hamburger menu at the top left holds Settings and How to play, and Settings holds the rest', async (page) => {
  await page.goto(`${base}/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  const box = await page.locator('#menu-button').boundingBox();
  assert.ok(box.x < 40 && box.y < 40, `top left, got ${box.x},${box.y}`);
  assert.ok(box.width >= 44 && box.height >= 44, 'a touch-sized target');
  // The controls that used to sit in a bar are not on the puzzle page.
  for (const gone of ['#theme', '#sound-toggle', '#volume', '#lang', '#help-link', '#menu']) {
    assert.equal(await page.locator(gone).count(), 0, gone);
  }
  await page.locator('#menu-button').click();
  assert.equal(await page.locator('#menu-button').getAttribute('aria-expanded'), 'true');
  assert.deepEqual(await page.locator('#menu button').allTextContents(), ['New puzzle', 'Settings', 'Your data', 'How to play']);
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
  await clueAction(page, page.locator('.clue').first(), 'Highlight');
  await openSettings(page);
  await page.getByRole('heading', { name: 'Settings', level: 2 }).waitFor();
  for (const id of ['#lang', '#theme', '#sound-toggle', '#volume', '#clue-view-pictures', '#clue-view-words']) {
    assert.equal(await page.locator(id).isVisible(), true, id);
  }
  assert.equal(await page.locator('[role=grid]').isVisible(), false);
  await closeSettings(page);
  assert.equal(await page.locator('[role=grid]').isVisible(), true);
  assert.equal(await page.locator('.clue').first().getAttribute('data-lit'), 'true');
});

await check('an answered cell shows only the picture, with no word under it', async (page) => {
  const rows = await loseAndRead(page);
  await page.goto(`${base}/?${settings}&failure=warning`);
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

await check('the tile popup shows a picture of the tile it changes', async (page) => {
  const rows = await loseAndRead(page);
  await page.goto(`${base}/?${settings}&failure=warning`);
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

await check('a player\'s own move shows no notification, only the live region', async (page) => {
  await page.goto(`${base}/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  // Hiding one of several candidates is the player's own act and forces nothing.
  await page.locator('[data-state=open] button.cand[data-status=candidate]').first().click();
  await page.locator('[role=dialog] button').nth(1).click();
  await page.locator('.announcer p', { hasText: 'hidden' }).waitFor();
  assert.equal(await page.locator('.toast').count(), 0);
});

await check('the play-by-play drops in as a notification, goes after two seconds, and can be swiped away', async (page) => {
  const rows = await loseAndRead(page);
  await page.goto(`${base}/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  // No permanent message line any more.
  assert.equal(await page.locator('p.message').count(), 0);
  // A wrong move is refused with a warning, which is a notification.
  const choose = async () => {
    const cell = page.locator('[data-state=open]').first();
    const [, r, c] = (await cell.getAttribute('id')).split('-').map(Number);
    const wrong = rows[r].find((name, i) => i !== c && name !== rows[r][c]);
    await cell.locator(`button[aria-label^="${wrong},"]`).click();
    await page.locator('#pop-primary').click();
  };
  await choose();
  const toast = page.locator('.toast');
  // It drops in, so wait until it has come to rest at the top.
  const settled = () => page.waitForFunction(() => document.querySelector('.toast')?.getBoundingClientRect().top >= 0);
  await toast.waitFor();
  await settled();
  const box = await toast.boundingBox();
  assert.ok(box.y >= 0 && box.y < 40, `at the top of the page, got y=${box.y}`);
  assert.ok(Math.abs(box.x + box.width / 2 - page.viewportSize().width / 2) < 4, 'centred');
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
    await choose();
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
  await choose();
  await toast.waitFor();
  await settled();
  const t = await toast.boundingBox();
  await page.mouse.move(t.x + 20, t.y + 10);
  await page.mouse.down();
  await page.mouse.move(t.x + 30, t.y + 12, { steps: 2 });
  await page.mouse.up();
  assert.equal(await toast.count(), 1);
});

await check('the page works under its Content Security Policy and talks only to its own server', async (page) => {
  const violations = [];
  const foreign = [];
  await page.addInitScript(() => {
    window.__csp = [];
    document.addEventListener('securitypolicyviolation', (e) => window.__csp.push(`${e.violatedDirective} ${e.blockedURI}`));
  });
  page.on('console', (m) => { if (/Content Security Policy|Refused to/.test(m.text())) violations.push(m.text()); });
  page.on('request', (r) => {
    const url = new URL(r.url());
    if (!['data:', 'blob:'].includes(url.protocol) && url.origin !== new URL(base).origin) foreign.push(r.url());
  });
  const csp = (await (await page.request.get(`${base}/index.html`)).text()).match(/Content-Security-Policy"\s+content="([^"]+)"/);
  if (!csp) return; // the development build has no policy; only the real site is checked
  await page.goto(`${base}/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  await page.locator('[data-state=open] button.cand[data-status=candidate]').first().click();
  await page.locator('#pop-primary').click();
  await chooseLanguage(page, 'Español');
  await openClueExplanation(page);
  await page.goto(`${base}/`);
  await openDataPage(page);
  assert.deepEqual(await page.evaluate(() => window.__csp), []);
  assert.deepEqual(violations, []);
  assert.deepEqual(foreign, []);
});

await check('after one visit the game reloads and plays offline', async (page, context) => {
  const probe = await page.request.get(`${base}/sw.js`);
  if (!probe.ok()) return; // the development build has no service worker
  await page.goto(`${base}/`);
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
  await page.goto(`${base}/`);
  await openDataPage(page);
  assert.match(await page.locator('#download').getAttribute('href'), /^data:application\/json/);
  await page.goto(`${base}/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  await page.locator('[data-state=open] button.cand[data-status=candidate]').first().click();
  await page.locator('#pop-primary').click();
  await page.locator('.announcer p').first().waitFor();
  await page.goto(`${base}/`);
  await page.getByRole('heading', { name: 'New puzzle' }).waitFor();
  await context.setOffline(false);
});

await check('the shell serves manifest and favicon, applies the saved theme before wasm boots, and clears the loading indicator', async (page) => {
  const probe = await page.request.get(`${base}/start.js`);
  if (!probe.ok()) return; // the development build has no static shell
  const manifestRes = await page.request.get(`${base}/manifest.webmanifest`);
  assert.equal(manifestRes.status(), 200);
  const manifest = await manifestRes.json();
  assert.equal(manifest.display, 'standalone');
  assert.equal(manifest.start_url, './');
  const iconRes = await page.request.get(`${base}/favicon.svg`);
  assert.equal(iconRes.status(), 200);

  // Save dark theme under a light OS preference, then stall wasm on reload to
  // verify pre-boot theme application and the initial loading indicator.
  await page.emulateMedia({ colorScheme: 'light' });
  await page.goto(`${base}/`);
  await page.getByRole('heading', { name: 'New puzzle' }).waitFor();
  await openSettings(page);
  await page.selectOption('#theme', 'dark');
  await closeSettings(page);

  let releaseWasm;
  const wasmHeld = new Promise((resolve) => {
    releaseWasm = resolve;
  });
  await page.route('**/zebra-web_bg.wasm', async (route) => {
    await wasmHeld;
    await route.continue();
  });
  await page.goto(`${base}/`, { waitUntil: 'domcontentloaded' });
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

await check('an automated accessibility audit finds nothing on the main pages, in both themes and languages', async (page) => {
  for (const [theme, lang] of [['light', 'English'], ['dark', 'Español'], ['light', 'Deutsch'], ['dark', 'Русский']]) {
    await page.goto(`${base}/`);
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
    await openDataPage(page);
    await audit(page, `setup with data open (${theme}, ${lang})`);
    await page.goto(`${base}/?${settings}&failure=warning`);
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
    await page.goto(`${base}/?help=1`);
    await page.locator('.explain-body').first().waitFor();
    await audit(page, `help page (${theme}, ${lang})`);
  }
});

console.log(results.join('\n'));
await browser.close();

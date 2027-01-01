import assert from 'node:assert/strict';
import AxeBuilder from '@axe-core/playwright';
import {
  clueAction,
  closeScreen,
  highlightClue,
  loseAndRead,
  openClueExplanation,
  openSettings,
  settings,
  test,
} from './fixtures.mjs';

async function audit(page, label) {
  const results = await new AxeBuilder({ page })
    .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa'])
    .analyze();
  assert.deepEqual(
    results.violations.map((v) => `${v.id}: ${v.help} (${v.nodes.length})`),
    [],
    `${label} accessibility violations`,
  );
}

async function assertNoDuplicateIds(page, context) {
  const dupes = await page.evaluate(() => {
    const counts = new Map();
    for (const el of document.querySelectorAll('[id]')) {
      counts.set(el.id, (counts.get(el.id) ?? 0) + 1);
    }
    return [...counts.entries()].filter(([, n]) => n > 1).map(([id, n]) => `${id} (${n})`);
  });
  assert.deepEqual(dupes, [], `${context}: duplicate DOM ids`);
}

// Plays the guided puzzle to completion by following the coach, choosing
// `branchIndex` (0 or 1) when asked to try either branch of the Either clue.
async function finishGuidedByFollowingCoach(page, branchIndex) {
  const coach = page.locator('.guided-main .coach');
  await coach.waitFor();
  let triedPath = false;
  let pickedBranch = branchIndex;

  for (let guard = 0; guard < 120; guard += 1) {
    const stage = await coach.getAttribute('data-stage');
    if (stage === 'won') {
      assert.ok(triedPath, 'guided puzzle should reach Try a path');
      return;
    }

    if (stage === 'clue' || stage === 'follow') {
      // Escalate help until tiles are marked if the coach has faded.
      for (let m = 0; m < 2; m += 1) {
        const more = coach.locator('.coach-more');
        if (await more.count()) {
          await more.click();
        }
      }
      const marked = page.locator('.guided-main .cand[data-cross=true][data-status=candidate]').first();
      await marked.waitFor();
      await marked.click();
      await page.locator('.guided-main .cell .popover button[data-act=hide]').click();
      continue;
    }

    if (stage === 'suppose') {
      triedPath = true;
      const lit = page.locator('.guided-main .clue[data-lit=true] .clue-btn').first();
      await lit.click();
      const tryBtns = page.locator('.guided-main .clue .popover .branch-try');
      await tryBtns.nth(pickedBranch).click();
      continue;
    }

    if (stage === 'dead' || stage === 'loose') {
      const startBtn = page.locator('#guided-trial-start');
      await startBtn.click();
      const discard = page.locator('#guided-trial-discard');
      if (await discard.count()) {
        await discard.click();
      }
      if (stage === 'loose') {
        pickedBranch = pickedBranch === 0 ? 1 : 0;
      }
      continue;
    }

    if (stage === 'fits') {
      await page.locator('#guided-trial-start').click();
      await page.locator('#guided-trial-keep').click();
      continue;
    }

    if (stage === 'cross') {
      const lit = page.locator('.guided-main .clue[data-lit=true] .clue-btn').first();
      await lit.click();
      // The coach names which tile to cross out; match its button label.
      const doText = (await coach.locator('.coach-do').textContent()) ?? '';
      const crossBtns = page.locator('.guided-main .clue .popover .branch-cross');
      const count = await crossBtns.count();
      let clicked = false;
      for (let i = 0; i < count; i += 1) {
        const label = (await crossBtns.nth(i).getAttribute('aria-label')) ?? '';
        if (doText.includes(label)) {
          await crossBtns.nth(i).click();
          clicked = true;
          break;
        }
      }
      assert.ok(clicked, `could not match cross-out button for "${doText}"`);
      continue;
    }

    throw new Error(`unexpected guided coach stage: ${stage}`);
  }
  throw new Error('guided puzzle did not finish within 120 coach steps');
}

test('the "New here?" offer follows every visibility and dismissal rule, including with stats off', async ({ page }) => {
  await page.goto('/');
  await page.locator('#tutorial-offer').waitFor();

  // Starting an ordinary puzzle does NOT hide the offer if the player comes back without finishing.
  await page.locator('#setup-start').click();
  await page.waitForSelector('[role=grid]');
  await page.locator('#menu-button').click();
  await page.locator('#menu-new').click();
  await page.locator('#tutorial-offer').waitFor();

  // Closing with X dismisses it for good and moves focus to Start.
  await page.locator('#tutorial-offer-dismiss').click();
  assert.equal(await page.locator('#tutorial-offer').count(), 0);
  await page.waitForFunction(() => document.activeElement?.id === 'setup-start');
  await page.reload();
  await page.getByRole('heading', { name: 'New puzzle' }).waitFor();
  assert.equal(await page.locator('#tutorial-offer').count(), 0);

  // Erasing all data brings it back.
  await openSettings(page);
  await page.locator('#erase').click();
  await page.locator('#confirm-yes').click();
  await closeScreen(page);
  await page.locator('#tutorial-offer').waitFor();

  // Opening the guided puzzle retires it immediately, even without finishing.
  await page.locator('#tutorial-offer-start').click();
  await page.locator('.guided-main .coach').waitFor();
  await page.locator('#guided-screen-back').click();
  await page.getByRole('heading', { name: 'New puzzle' }).waitFor();
  assert.equal(await page.locator('#tutorial-offer').count(), 0);
  await page.reload();
  await page.getByRole('heading', { name: 'New puzzle' }).waitFor();
  assert.equal(await page.locator('#tutorial-offer').count(), 0);

  // Finishing any puzzle retires it even when stats are switched off.
  await openSettings(page);
  await page.locator('#erase').click();
  await page.locator('#confirm-yes').click();
  await page.locator('#stats-toggle').uncheck();
  await closeScreen(page);
  // With stats off and nothing in progress, the offer still shows once.
  await page.locator('#tutorial-offer').waitFor();
  // Lose an ordinary puzzle quickly (loss-on-fail) with stats off.
  await loseAndRead(page);
  await page.goto('/');
  await page.getByRole('heading', { name: 'New puzzle' }).waitFor();
  assert.equal(await page.locator('#tutorial-offer').count(), 0);

  // A player with an existing puzzle in progress (saved moves) never sees the offer.
  await page.evaluate(() => {
    localStorage.clear();
    localStorage.setItem('zebra.moves', '3x4/1/warning/v3/00|H0.0.0;');
  });
  await page.goto('/');
  await page.getByRole('heading', { name: 'New puzzle' }).waitFor();
  assert.equal(await page.locator('#tutorial-offer').count(), 0);
});

test('the guided puzzle finishes by following the coach whichever branch is tried first, shows no code, and leaves stats unchanged', async ({ page }) => {
  for (const branchIndex of [0, 1]) {
    await page.goto('/');
    await page.evaluate(() => localStorage.clear());
    await page.reload();
    await page.locator('#tutorial-offer-start').click();
    await page.locator('.guided-main .coach').waitFor();

    // No puzzle code (ADR 0008).
    assert.equal(await page.locator('.guided-main .code').count(), 0);

    // Marked candidate carries both the cross attribute and accessible text (ADR 0001).
    const firstMarked = page.locator('.guided-main .cand[data-cross=true][data-status=candidate]').first();
    await firstMarked.waitFor();
    const label = await firstMarked.getAttribute('aria-label');
    assert.match(label, /marked to hide/, 'marked tile accessible name announces it is marked');

    // A hide that happens to match the solution but no single clue proves yet gets a gentle guess note.
    await page.locator('#guided-cand-0-0-1').click();
    await page.locator('.guided-main .cell .popover button[data-act=hide]').click();
    const said = page.locator('.guided-main .coach-said');
    await said.filter({ hasText: /no single clue shows it yet/ }).waitFor();
    assert.equal(await said.getAttribute('data-good'), 'true');
    await page.locator('.guided-main .dock-undo').click();

    // A wrong hide on a tile from the active clue explains why it still fits, without a generic warning toast.
    await page.locator('#guided-cand-2-1-2').click();
    await page.locator('.guided-main .cell .popover button[data-act=hide]').click();
    await said.filter({ hasText: /Not ruled out:/ }).waitFor();
    assert.equal(await said.getAttribute('data-good'), 'false');
    assert.equal(await page.locator('.guided-main .toast[data-warn=true]').count(), 0);

    await finishGuidedByFollowingCoach(page, branchIndex);

    // Completion card links to clue drills and receives focus.
    await page.waitForFunction(() => document.activeElement?.id === 'guided-done-action');

    // Stats and totals remain untouched.
    const player = await page.evaluate(() => JSON.parse(localStorage.getItem('zebra.player') ?? '{}'));
    assert.deepEqual(player.sections?.totals?.data?.by_kind ?? {}, {});
  }
});

test('clue drills cover every clue kind and Either compare rounds, refuse unproved hides, and leave stats unchanged', async ({ page }) => {
  await page.goto('/');
  await page.locator('#menu-button').click();
  await page.locator('#menu-howto').click();
  await page.getByRole('heading', { name: 'Learn by playing', level: 3 }).waitFor();
  await page.getByRole('button', { name: 'Practice every clue' }).click();
  await page.locator('.drills').waitFor();

  // All 5 chapters are listed.
  assert.deepEqual(
    await page.locator('.drill-chapters button').allTextContents(),
    ['Left of', 'Same position', 'Next to', 'Between', 'Either'],
  );

  // Round 1 of Left of: wrong hide is refused with why it still fits.
  const unmarked = page.locator('.drills .cand[data-cross=false][data-status=candidate]').first();
  await unmarked.click();
  await page.locator('.drills .cell .popover button[data-act=hide]').click();
  await page.locator('.drills .coach-said[data-good=false]').filter({ hasText: /Not ruled out|not ruled out/ }).waitFor();

  // Exhaust all marked targets in Round 1 -> Next appears and receives focus.
  for (let i = 0; i < 6; i += 1) {
    const target = page.locator('.drills .cand[data-cross=true][data-status=candidate]').first();
    if (!(await target.count())) break;
    await target.click();
    await page.locator('.drills .cell .popover button[data-act=hide]').click();
  }
  await page.locator('#drill-next').waitFor();
  await page.waitForFunction(() => document.activeElement?.id === 'drill-next');

  // Round 2 has a "Show me" button that marks tiles when clicked.
  await page.locator('#drill-next').click();
  await page.getByRole('button', { name: 'Show me' }).click();
  assert.ok((await page.locator('.drills .cand[data-cross=true][data-status=candidate]').count()) > 0);

  // Jump to Either chapter's three "Compare the clues" rounds (dots 4, 5, 6).
  await page.locator('.drill-chapters button', { hasText: 'Either' }).click();
  const dots = page.locator('.drill-dot');
  assert.equal(await dots.count(), 6);

  // Compare round 1: another clue directly contradicts the apple branch.
  await dots.nth(3).click();
  await page.getByRole('heading', { name: 'Compare the clues' }).waitFor();
  await page.getByRole('button', { name: 'Can’t tell yet' }).click();
  await page.locator('.drills .coach-said').filter({ hasText: /You can tell this time/ }).waitFor();
  await page.getByRole('button', { name: 'Cross out apple' }).click();
  await page.locator('#drill-next').click();

  // Compare round 2: two other clues together contradict the banana branch.
  await page.getByRole('button', { name: 'Cross out apple' }).click();
  await page.locator('.drills .coach-said').filter({ hasText: /still possible/ }).waitFor();
  await page.getByRole('button', { name: 'Cross out banana' }).click();
  await page.locator('#drill-next').click();

  // Compare round 3: both branches still fit -> "Can’t tell yet" is right.
  await page.getByRole('button', { name: 'Can’t tell yet' }).click();
  await page.locator('.drills .coach-text').filter({ hasText: /both branches still fit/ }).waitFor();
  await page.locator('#drill-next').click();

  // Completion card links to the guided puzzle.
  await page.locator('#drill-done-action').waitFor();
  await page.waitForFunction(() => document.activeElement?.id === 'drill-done-action');

  // Stats untouched.
  const stored = await page.evaluate(() => localStorage.getItem('zebra.player'));
  assert.equal(stored, null);
});

test('practicing from a clue explanation and going back leaves the puzzle, marks, and timer unchanged', async ({ page }) => {
  // Enable timer first.
  await page.goto('/');
  await openSettings(page);
  await page.locator('#timer-toggle').check();
  await closeScreen(page);

  await page.goto(`/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');

  // Make one move so the timer starts, mark a clue as hidden, and highlight another clue.
  const firstCand = page.locator('[data-state=open] button.cand[data-status=candidate]').first();
  await firstCand.click();
  await page.locator('.cell .popover button[data-act=hide]').click();
  // Wait for the timer to tick past 0:00.
  await page.waitForFunction(() => {
    const t = document.querySelector('.timer')?.textContent ?? '';
    return /0:0[1-9]/.test(t);
  });

  const secondClue = page.locator('.clue').nth(1);
  await clueAction(page, secondClue, 'Hide');
  const firstClue = page.locator('.clue').first();
  await highlightClue(page, firstClue);
  const timeBefore = await page.locator('.timer').textContent();

  // Open the clue's ? explanation -> Practice this clue.
  await openClueExplanation(page);
  await page.locator('#explain-practice').click();
  await page.locator('.drills').waitFor();
  await assertNoDuplicateIds(page, 'drills over active puzzle');

  // Wait 2.5 seconds while practicing so a non-paused timer would advance noticeably.
  await page.waitForTimeout(2500);

  // Return to the puzzle.
  await page.locator('#screen-back').click();
  await page.locator('[role=grid]').waitFor();

  assert.equal(await secondClue.getAttribute('data-used'), 'true', 'clue mark preserved');
  assert.equal(await firstClue.getAttribute('data-lit'), 'true', 'highlighted clue preserved');
  const timeAfter = await page.locator('.timer').textContent();
  assert.equal(timeAfter, timeBefore, 'timer stayed paused while practicing');
});

test('guided puzzle and clue drills pass accessibility audits and fit a 320px portrait phone without sideways scrolling', async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 568 });
  await page.goto('/');
  await page.locator('#tutorial-offer').waitFor();
  await audit(page, 'setup with tutorial offer (320px)');
  let overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
  assert.ok(overflow <= 1, `setup 320px overflow: ${overflow}px`);

  // Guided puzzle on 320px portrait phone: "Above" wording, zero overflow, passes axe.
  await page.locator('#tutorial-offer-start').click();
  await page.locator('.guided-main .coach').waitFor();
  await assertNoDuplicateIds(page, 'guided puzzle');
  await audit(page, 'guided puzzle (320px portrait)');
  const heading = (await page.locator('#coach-heading').textContent()) ?? '';
  assert.match(heading, /Above/, `portrait guided puzzle should say Above, got "${heading}"`);
  overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
  assert.ok(overflow <= 1, `guided 320px overflow: ${overflow}px`);

  // Clue drills on 320px portrait phone: board round + compare round, zero overflow, passes axe.
  await page.locator('#guided-screen-back').click();
  await page.locator('#menu-button').click();
  await page.locator('#menu-howto').click();
  await audit(page, 'how to play with learn card (320px)');
  await page.getByRole('button', { name: 'Practice every clue' }).click();
  await page.locator('.drills').waitFor();
  assert.equal(await page.locator('.drill-chapters button').first().textContent(), 'Above');
  await audit(page, 'drills board round (320px portrait)');
  overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
  assert.ok(overflow <= 1, `drills board 320px overflow: ${overflow}px`);

  await page.locator('.drill-chapters button', { hasText: 'Either' }).click();
  await page.locator('.drill-dot').nth(3).click();
  await page.getByRole('heading', { name: 'Compare the clues' }).waitFor();
  await audit(page, 'drills compare round (320px portrait)');
  overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
  assert.ok(overflow <= 1, `drills compare 320px overflow: ${overflow}px`);
});

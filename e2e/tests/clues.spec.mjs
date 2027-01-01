import assert from 'node:assert/strict';
import {
  allKinds,
  choose,
  chooseClueView,
  closeScreen,
  clueAction,
  drag,
  highlightClue,
  openSettings,
  phoneTest,
  settings,
  test,
} from './fixtures.mjs';

test('clues are grouped, drawn and unnumbered, and the view is a setting', async ({ page }) => {
  await page.goto(`/?${settings}&failure=warning`);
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

// The buttons of the open clue popup that stick out of it, or cut off their own text.
const cutOff = (page) => page.locator('.clue .popover').evaluate((popup) => {
  const { left, right } = popup.getBoundingClientRect();
  return [...popup.querySelectorAll('button')]
    .filter((b) => b.checkVisibility())
    .filter((b) => {
      const at = b.getBoundingClientRect();
      return b.scrollWidth > b.clientWidth + 1 || at.left < left || at.right > right;
    })
    .map((b) => b.textContent);
});

for (const locale of ['en', 'es', 'fr', 'de', 'pt', 'ru']) {
  test(`every button of a clue popup fits in ${locale}`, async ({ browser, baseURL }) => {
    for (const viewport of [{ width: 360, height: 740 }, { width: 1280, height: 800 }]) {
      const context = await browser.newContext({ baseURL, locale, viewport });
      const page = await context.newPage();
      await page.goto(`/?${allKinds}`);
      await page.waitForSelector('.clue');
      await page.locator('.clue-btn:visible').first().click();
      await page.locator('.clue .popover').waitFor();
      assert.deepEqual(await cutOff(page), [], `${viewport.width} wide`);
      // An Either clue has the most buttons, and differs once a branch is out.
      await page.goto(`/?${eitherPuzzle}`);
      await page.waitForSelector('.clue');
      const card = await openEither(page);
      assert.deepEqual(await cutOff(page), [], `Either, ${viewport.width} wide`);
      await branchButton(card, 1).click();
      await openEither(page);
      assert.deepEqual(await cutOff(page), [], `one branch out, ${viewport.width} wide`);
      await context.close();
    }
  });
}

test('a clue opens a popup to cross it out or light its tiles, by keyboard too', async ({ page }) => {
  await page.goto(`/?${settings}&failure=warning`);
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
  assert.deepEqual(names, ['Hide', '?']);
  // Opening the clue highlighted it.
  assert.equal(await first.getAttribute('data-lit'), 'true');
  // Crossing out closes the popup, marks the clue, and returns focus to it.
  await page.keyboard.press('Enter');
  await popup.waitFor({ state: 'detached' });
  assert.equal(await first.getAttribute('data-used'), 'true');
  await page.waitForFunction((id) => document.activeElement?.id === id, await opener.getAttribute('id'));
  // A hidden clue offers only Show: there is nothing to highlight.
  await opener.click();
  assert.deepEqual(await popup.getByRole('button').allTextContents(), ['Show', '?']);
  assert.equal(await first.getAttribute('data-lit'), 'false');
  await opener.click();
  await popup.waitFor({ state: 'detached' });
  // The same popup takes it back.
  await clueAction(page, first, 'Show');
  assert.equal(await first.getAttribute('data-used'), 'false');
  // Highlighting lights tiles on the board.
  assert.equal(await page.locator('.board [data-mark]').count(), 0);
  await highlightClue(page, first);
  assert.equal(await first.getAttribute('data-lit'), 'true');
  assert.ok((await page.locator('.cand[data-lit=true]').count()) > 0);
  assert.equal(await first.getByText('highlighted', { exact: true }).count(), 1);
  // Each tile has one look, the same on the light and the tinted bands, and wears the
  // border its tile has on the clue.
  const looks = await page.$$eval('.cand[data-lit=true]', (els) => [...new Set(els.map((e) => `${e.dataset.mark} ${getComputedStyle(e).backgroundColor}`))]);
  const marks = await first.locator('.tile').evaluateAll((els) => els.map((e) => e.dataset.mark));
  assert.equal(looks.length, marks.length, `one look per tile, got ${looks}`);
  assert.deepEqual(looks.map((l) => l.split(' ')[0]).sort(), [...marks].sort());
  assert.match(await page.locator('.cand[data-lit=true]').first().getAttribute('aria-label'), /in the highlighted clue$/);
  // Closing the clue, by Escape or by pressing it again, puts the light out.
  for (const shut of [() => page.keyboard.press('Escape'), () => opener.click()]) {
    await opener.click();
    await popup.waitFor();
    assert.equal(await first.getAttribute('data-lit'), 'true');
    await shut();
    await popup.waitFor({ state: 'detached' });
    assert.equal(await first.getAttribute('data-lit'), 'false');
    assert.equal(await page.locator('.board [data-mark]').count(), 0);
  }
});

test('a click on nothing puts a clue away, and one on the board keeps it highlighted', async ({ page }) => {
  await page.goto(`/?${settings}&failure=quiet`);
  await page.waitForSelector('.clue');
  const first = page.locator('.clue').first();
  await first.locator('.clue-btn').click();
  await first.getByRole('dialog').waitFor();
  await page.evaluate(() => document.querySelector('main').click());
  await first.getByRole('dialog').waitFor({ state: 'detached' });
  assert.equal(await first.getAttribute('data-lit'), 'false');
  await first.locator('.clue-btn').click();
  await page.locator('.cand[data-lit=true]').first().click();
  await first.getByRole('dialog').waitFor({ state: 'detached' });
  assert.equal(await first.getAttribute('data-lit'), 'true');
});

test('with its popup open or closed, only a click on nothing puts a highlighted clue out', async ({ page }) => {
  // `blank` is how far down the left edge the page is empty: below the board in
  // landscape, and beside it on a tablet held upright.
  for (const { blank, ...viewport } of [{ width: 1280, height: 800, blank: 797 }, { width: 820, height: 1180, blank: 700 }]) {
    const name = `${viewport.width}x${viewport.height}`;
    await page.setViewportSize(viewport);
    await page.goto('/?c=3&p=4&o=1&seed=11');
    const clue = page.locator('.clue[data-cur]').first();
    const lit = () => page.locator('.clue[data-lit=true]').count();
    for (const popup of ['open', 'closed']) {
      const light = async () => {
        await clue.locator('.clue-btn').click();
        await page.waitForFunction(() => document.activeElement?.id === 'clue-pop-primary');
        if (popup === 'closed') {
          await page.keyboard.press('Shift+Tab');
          await clue.locator('.popover').waitFor({ state: 'detached' });
        }
      };
      // The space between two tiles is part of the board, and a tip is a message.
      for (const keeps of ['.board-wrap', '.note']) {
        await light();
        await page.locator(keeps).first().dispatchEvent('click');
        await clue.locator('.popover').waitFor({ state: 'detached' });
        assert.equal(await lit(), 1, `${name}, popup ${popup}: a click on ${keeps} keeps the clue`);
        await page.keyboard.press('Escape');
        await page.waitForFunction(() => !document.querySelector('.clue[data-lit=true]'));
      }
      await light();
      const under = await page.evaluate((y) => document.elementFromPoint(3, y).tagName, blank);
      assert.ok(['HTML', 'BODY'].includes(under), `${name}: nothing is there, not ${under}`);
      await page.mouse.click(3, blank);
      await page.waitForFunction(() => !document.querySelector('.clue[data-lit=true]'));
    }
    // Closing the menu by its backdrop is not a click on nothing.
    await clue.locator('.clue-btn').click();
    await page.locator('#menu-button').click();
    await page.locator('.menu-scrim').click({ position: { x: 3, y: blank } });
    await page.locator('.menu-scrim').waitFor({ state: 'detached' });
    assert.equal(await lit(), 1, `${name}: closing the menu keeps the clue`);
  }
});

test('a clue popup draws the clue only where it can cover the card, and not for clues in words', async ({ page }) => {
  await page.goto('/?c=3&p=4&o=1&seed=11');
  const art = page.locator('.clue .pop-picture');
  const open = async () => {
    await page.locator('.clue[data-cur] .clue-btn').first().click();
    await page.locator('.clue .popover').waitFor();
  };
  await open();
  assert.equal(await art.isVisible(), false, 'landscape');
  await page.setViewportSize({ width: 390, height: 844 });
  await page.keyboard.press('Escape');
  await open();
  assert.equal(await art.isVisible(), true, 'portrait');
  await page.keyboard.press('Escape');
  await chooseClueView(page, 'words');
  await open();
  assert.equal(await art.isVisible(), false, 'portrait, in words');
});

test('a placed tile wears its mark, and a focused or open tile shows its ring outside the mark', async ({ page }) => {
  await page.goto(`/?${settings}&failure=quiet`);
  await page.waitForSelector('.clue');
  const first = page.locator('.clue').first();
  await highlightClue(page, first);
  const cand = page.locator('.cand[data-lit=true]').first();
  const inset = () => cand.evaluate((e) => getComputedStyle(e, '::after').top);
  assert.equal(await inset(), '0px');
  await cand.focus();
  assert.equal(await inset(), '3px');
  await cand.click();
  assert.equal(await cand.getAttribute('data-open'), 'true');
  // The ring alone: a glow would wash the mark out.
  assert.equal((await cand.evaluate((e) => getComputedStyle(e).boxShadow)).match(/inset/g).length, 1);
  const mark = await cand.getAttribute('data-mark');
  const cell = page.locator('.cell:has([data-open=true])');
  const id = await cell.getAttribute('id');
  await page.locator('#pop-primary').click();
  const answer = page.locator(`#${id} .answer`);
  await answer.waitFor();
  assert.equal(await answer.getAttribute('data-mark'), mark);
  assert.match(await page.locator(`#${id}`).getAttribute('aria-label'), /In the highlighted clue\.$/);
  await first.locator('.clue-btn').click();
  await first.locator('.clue-btn').click();
  await page.waitForFunction((i) => !document.querySelector(`#${i} .answer`).hasAttribute('data-mark'), id);
  assert.doesNotMatch(await page.locator(`#${id}`).getAttribute('aria-label'), /highlighted/);
});

test('a highlighted Either or Between clue puts corners on the tile the others relate to', async ({ page }) => {
  await page.goto(`/?${allKinds}`);
  await page.waitForSelector('.clue');
  for (const [kind, want] of [['either', ['corners', 'solid', 'double']], ['between', ['solid', 'corners', 'double']], ['near', ['solid', 'double']]]) {
    const tiles = page.locator(`.clue[data-kind=${kind}]`).first().locator('.tile');
    assert.deepEqual(await tiles.evaluateAll((els) => els.map((e) => e.dataset.mark)), want, kind);
  }
});

test('the tiles of a left-of clue point to their own sides, on the clue and on the board', async ({ page }) => {
  const pointed = (selector) => page.locator(selector).evaluateAll((els) => els.map((el) => {
    // The border's outline comes first, and its point is the corner halfway along a side.
    const ring = getComputedStyle(el, '::after').clipPath;
    const tip = ring.match(/polygon\((.*)\)/)?.[1].split(', ').find((p) => p.split(' ').includes('50%'));
    return { '0px 50%': 'left', '100% 50%': 'right', '50% 0px': 'up', '50% 100%': 'down' }[tip] ?? `${tip} of ${ring}`;
  }));
  await page.setViewportSize({ width: 1280, height: 800 });
  // Quiet, so that any tile can be placed.
  await page.goto(`/?${allKinds.replace('warning', 'quiet')}`);
  const clue = page.locator('.clue[data-kind=directional]').first();
  await clue.locator('.clue-btn').waitFor();
  await highlightClue(page, clue);
  assert.deepEqual(await clue.locator('.tile').evaluateAll((els) => els.map((e) => e.dataset.mark)), ['before', 'after']);
  const label = (mark) => page.locator(`.cand[data-mark=${mark}]`).first().getAttribute('aria-label');
  for (const [width, height, sides, names] of [
    [1280, 800, ['left', 'right'], ['left', 'right']],
    [390, 844, ['up', 'down'], ['upper', 'lower']],
  ]) {
    await page.setViewportSize({ width, height });
    await page.waitForFunction((n) => document.querySelector('.cand[data-mark=before]').getAttribute('aria-label').includes(n), names[0]);
    assert.deepEqual(await pointed('.clue[data-lit=true] .tile'), sides);
    // The same at every position: the point says the clue's order, not what it rules out.
    assert.deepEqual([...new Set(await pointed('.cand[data-mark=before]'))], [sides[0]]);
    assert.deepEqual([...new Set(await pointed('.cand[data-mark=after]'))], [sides[1]]);
    assert.match(await label('before'), new RegExp(`, candidate, the ${names[0]} tile of the highlighted clue$`));
    assert.match(await label('after'), new RegExp(`, candidate, the ${names[1]} tile of the highlighted clue$`));
  }
  // A placed tile keeps its point and its words.
  const cand = page.locator('.cand[data-mark=after]').first();
  const cell = `#cell-${(await cand.getAttribute('id')).split('-').slice(1, 3).join('-')}`;
  await choose(page, cand);
  await page.locator(`${cell} .answer[data-mark=after]`).waitFor();
  assert.deepEqual(await pointed(`${cell} .answer`), ['down']);
  assert.match(await page.locator(cell).getAttribute('aria-label'), /The lower tile of the highlighted clue\.$/);
  // A tile that an undo brought back wears the undo sign as well as its point.
  const back = page.locator('.cand[data-mark=before]').first();
  const id = await back.getAttribute('id');
  await back.click({ button: 'right' });
  await page.locator('.dock-undo').click();
  await page.locator(`#${id}[data-undone=true]`).waitFor();
  if ((await clue.getAttribute('data-lit')) !== 'true') await highlightClue(page, clue);
  await page.locator(`#${id}[data-undone=true][data-mark=before]`).waitFor();
  assert.match(await page.locator(`#${id}`).evaluate((el) => getComputedStyle(el, '::before').content), /\u21b6/);
  assert.deepEqual(await pointed(`#${id}`), ['up']);
});

test('highlighting a clue lights open candidates only, never hidden or ruled-out ones', async ({ page }) => {
  await page.goto(`/?${settings}&failure=quiet`);
  await page.waitForSelector('.clue');
  const first = page.locator('.clue').first();
  await highlightClue(page, first);

  // Find a highlighted tile that appears as an open candidate in at least two cells.
  const litIds = await page.locator('.cand[data-lit=true][data-status=candidate]').evaluateAll((els) => els.map((e) => e.id));
  const byTile = new Map();
  for (const id of litIds) {
    const [, r, , t] = id.split('-');
    const key = `${r}-${t}`;
    const list = byTile.get(key) ?? [];
    list.push(id);
    byTile.set(key, list);
  }
  const pair = [...byTile.values()].find((ids) => ids.length >= 2);
  assert.ok(pair, `expected a highlighted tile in at least two open cells, got ${litIds}`);
  const [hideId, openId] = pair;

  const styleOf = (id) => page.locator(`#${id}`).evaluate((el) => {
    const s = getComputedStyle(el);
    return {
      status: el.getAttribute('data-status'),
      lit: el.getAttribute('data-lit'),
      bg: s.backgroundColor,
      mark: el.getAttribute('data-mark'),
    };
  });

  const beforeOpen = await styleOf(openId);
  assert.equal(beforeOpen.lit, 'true');
  assert.ok(beforeOpen.mark);

  // Hiding the tile in one cell removes its highlight while leaving the open candidate lit.
  await page.locator(`#${hideId}`).click({ button: 'right' });
  await page.mouse.move(0, 0);
  await page.waitForFunction((id) => {
    const el = document.getElementById(id);
    return el?.getAttribute('data-status') === 'hidden' && !el.hasAttribute('data-mark');
  }, hideId);

  const hiddenStyle = await styleOf(hideId);
  const openStyle = await styleOf(openId);
  assert.equal(hiddenStyle.status, 'hidden');
  assert.equal(hiddenStyle.lit, 'false');
  assert.equal(hiddenStyle.mark, null);
  assert.notEqual(hiddenStyle.bg, openStyle.bg);
  assert.equal(openStyle.status, 'candidate');
  assert.equal(openStyle.lit, 'true');
  assert.equal(openStyle.bg, beforeOpen.bg);
  assert.equal(await page.locator('.cand[data-status=hidden][data-lit=true], .cand[data-status=ruled-out][data-lit=true]').count(), 0);

  // Removing and re-applying the highlight keeps the hidden candidate unhighlighted.
  await first.locator('.clue-btn').click();
  await first.locator('.clue-btn').click();
  assert.equal(await first.getAttribute('data-lit'), 'false');
  await highlightClue(page, first);
  await page.mouse.move(0, 0);
  await page.waitForFunction((id) => document.getElementById(id).hasAttribute('data-mark'), openId);
  const stillHidden = await styleOf(hideId);
  const litAgain = await styleOf(openId);
  assert.equal(stillHidden.lit, 'false');
  assert.equal(stillHidden.mark, null);
  assert.notEqual(stillHidden.bg, litAgain.bg);
  assert.equal(litAgain.lit, 'true');

  // Restoring the hidden candidate while the clue is highlighted lights it up again.
  await page.locator(`#${hideId}`).click({ button: 'right' });
  await page.mouse.move(0, 0);
  await page.waitForFunction((id) => {
    const el = document.getElementById(id);
    return el?.getAttribute('data-status') === 'candidate' && el.hasAttribute('data-mark');
  }, hideId);
  const restored = await styleOf(hideId);
  assert.equal(restored.lit, 'true');
  assert.equal(restored.bg, litAgain.bg);
  assert.equal(restored.mark, litAgain.mark);
});

test('only one popup is open at a time, whether it belongs to a clue or a candidate', async ({ page }) => {
  await page.goto(`/?${settings}&failure=warning`);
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

phoneTest('the clue dock pages through the clues, and filters them by kind', async ({ page }) => {
  await page.goto(`/?${allKinds}`);
  await page.waitForSelector('.clue[data-cur]');
  const chips = await page.locator('.dock-filters button .dock-chip-label').allTextContents();
  assert.deepEqual(chips, ['Next to', 'Above', 'Same position', 'Either', 'Between', 'Hidden clues']);
  const counts = await page.locator('.dock-filters button .dock-count').allTextContents();
  assert.equal(counts.length, 6);
  assert.equal(counts[5], '0');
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
  for (const name of ['Next to', 'Above', 'Same position', 'Either']) await page.getByRole('button', { name, exact: true }).click();
  await page.waitForFunction(() => document.querySelector('.dock-note')?.textContent.startsWith('No clues match'));
  await page.waitForFunction(() => document.querySelectorAll('.clue[data-cur]').length === 0);
  await between.click();
  await page.waitForFunction(() => !document.querySelector('.dock-note').textContent);
  for (const name of ['Next to', 'Above', 'Same position', 'Either']) await page.getByRole('button', { name, exact: true }).click();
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

phoneTest('a swipe on the clues turns the page, and a drag up or down does not', async ({ page, context }) => {
  await page.goto(`/?${allKinds}`);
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

phoneTest('changing a setting leaves the clues a page at a time', async ({ page }) => {
  await page.goto(`/?${allKinds}`);
  await page.locator('#dock-next').waitFor();
  const shown = () => page.locator('.clue[data-cur]').count();
  const first = await shown();
  await openSettings(page);
  await page.locator('#sound-toggle').uncheck();
  await page.waitForTimeout(100);
  await closeScreen(page);
  await page.locator('.clue-panel').waitFor();
  await page.waitForTimeout(100);
  assert.equal(await shown(), first);
  assert.equal(await page.locator('#dock-next').isVisible(), true);
});

phoneTest('undo brings back a hidden clue, turns to its page and marks it', async ({ page }) => {
  await page.goto(`/?${allKinds}`);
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

phoneTest('every button in the clue dock is a touch-sized target with square corners', async ({ page }) => {
  await page.goto(`/?${allKinds}`);
  await page.waitForSelector('.clue[data-cur]');
  const buttons = await page.locator('.dock-turn:not([hidden]), .dock-bar button').evaluateAll((els) =>
    els.map((e) => {
      const r = e.getBoundingClientRect();
      return { name: e.textContent.trim(), w: r.width, h: r.height, radius: getComputedStyle(e).borderTopLeftRadius };
    }),
  );
  assert.ok(buttons.length >= 8);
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

phoneTest('a clue popup stays on the screen, even for the clue at the right edge', async ({ page }) => {
  await page.goto(`/?${allKinds}`);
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

test('clues crossed out stay crossed out after a reload', async ({ page }) => {
  await page.goto(`/?${settings}&failure=warning`);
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

phoneTest('page indicator, filter counts, Show all, and clearing highlights work smoothly', async ({ page }) => {
  await page.goto(`/?${allKinds}`);
  await page.locator('#dock-next').waitFor();

  // Page indicator shows current / total with accessible label and tracks turns.
  const indicator = page.locator('#dock-page');
  await indicator.waitFor();
  const initialPage = await indicator.textContent();
  const match = initialPage.match(/^1 \/ ([2-9]\d*)$/);
  assert.ok(match, `expected page indicator 1 / N, got ${initialPage}`);
  const totalPages = match[1];
  assert.equal(await indicator.getAttribute('aria-label'), `Page 1 of ${totalPages}`);

  await page.locator('#dock-next').click();
  await page.waitForFunction((t) => document.querySelector('#dock-page')?.textContent === `2 / ${t}`, totalPages);
  assert.equal(await indicator.getAttribute('aria-label'), `Page 2 of ${totalPages}`);
  await page.locator('#dock-previous').click();
  await page.waitForFunction((t) => document.querySelector('#dock-page')?.textContent === `1 / ${t}`, totalPages);

  // Filter chips update remaining/total and hidden counts when a clue is crossed out.
  const firstClue = page.locator('.clue[data-cur]').first();
  const firstKind = await firstClue.getAttribute('data-kind');
  const kindNames = {
    near: 'Next to',
    directional: 'Above',
    vertical: 'Same position',
    either: 'Either',
    between: 'Between',
  };
  const kindButton = page.getByRole('button', { name: kindNames[firstKind], exact: true });
  const initialCount = Number(await kindButton.locator('.dock-count').textContent());
  assert.ok(initialCount >= 1);
  await clueAction(page, firstClue, 'Hide');
  await page.waitForFunction(
    ([name, expected]) => {
      const btn = [...document.querySelectorAll('.dock-filters button')].find(
        (b) => b.querySelector('.dock-chip-label')?.textContent === name,
      );
      return btn?.querySelector('.dock-count')?.textContent === expected;
    },
    [kindNames[firstKind], `${initialCount - 1}/${initialCount}`],
  );
  assert.equal(
    await page.getByRole('button', { name: 'Hidden clues' }).locator('.dock-count').textContent(),
    '1',
  );

  // Turning off every kind filter shows a one-click Show all button in the clue panel.
  for (const name of ['Next to', 'Above', 'Same position', 'Either', 'Between']) {
    await page.getByRole('button', { name, exact: true }).click();
  }
  const showAll = page.locator('.clue-panel #dock-show-all');
  await showAll.waitFor();
  assert.equal(await showAll.textContent(), 'Show all');
  await showAll.click();
  await showAll.waitFor({ state: 'detached' });
  await page.locator('.clue[data-cur]').first().waitFor();

  // Escape clears a highlight left on after its popup closed.
  const activeClue = page.locator('.clue[data-cur]').first();
  await highlightClue(page, activeClue);
  assert.ok((await page.locator('.cand[data-lit=true]').count()) > 0);
  await page.keyboard.press('Escape');
  await page.waitForFunction(() => !document.querySelector('.cand[data-lit=true]'));
});

phoneTest('warnings leave clue filters and pages alone, and undo reveals filtered-out clues', async ({ page }) => {
  await page.goto(`/?${allKinds}`);
  await page.locator('#dock-next').waitFor();

  // Find a wrong candidate that triggers a warning without marking any clue.
  let wrongCandId = null;
  const openIds = await page.locator('[data-state=open]').evaluateAll((els) => els.map((e) => e.id));
  for (const cellId of openIds) {
    if (wrongCandId) break;
    const candIds = await page
      .locator(`#${cellId} button.cand[data-status=candidate]`)
      .evaluateAll((els) => els.map((e) => e.id));
    for (const candId of candIds) {
      if ((await page.locator(`#${cellId}`).getAttribute('data-state')) !== 'open') break;
      const cand = page.locator(`#${candId}`);
      if ((await cand.getAttribute('data-status')) !== 'candidate') continue;
      await cand.click();
      await page.locator('#pop-primary').click();
      if (await page.locator('.toast.warn').count()) {
        wrongCandId = candId;
        break;
      }
    }
  }
  assert.ok(wrongCandId, 'found a wrong candidate that triggers a warning');
  assert.equal(await page.locator('.clue[data-broken=true]').count(), 0);

  const kindNames = {
    near: 'Next to',
    directional: 'Above',
    vertical: 'Same position',
    either: 'Either',
    between: 'Between',
  };
  // Hide a clue, turn off a kind filter, and turn to page 2; a warning must not touch any of them.
  const firstClue = page.locator('.clue[data-cur]').first();
  await clueAction(page, firstClue, 'Hide');
  const betweenBtn = page.getByRole('button', { name: 'Between', exact: true });
  await betweenBtn.click();
  assert.equal(await betweenBtn.getAttribute('aria-pressed'), 'false');
  const hiddenBtn = page.getByRole('button', { name: 'Hidden clues' });
  assert.equal(await hiddenBtn.getAttribute('aria-pressed'), 'false');
  if (await page.locator('#dock-next').isVisible()) {
    await page.locator('#dock-next').click();
    await page.locator('#dock-previous').waitFor();
  }
  const pageBefore = await page.locator('.clue[data-cur]').evaluateAll((els) => els.map((e) => e.id));

  await page.locator(`#${wrongCandId}`).click();
  await page.locator('#pop-primary').click();
  await page.locator('.toast.warn').first().waitFor();
  assert.equal(await page.locator('.clue[data-broken=true]').count(), 0);
  assert.equal(await betweenBtn.getAttribute('aria-pressed'), 'false');
  assert.equal(await hiddenBtn.getAttribute('aria-pressed'), 'false');
  assert.deepEqual(
    await page.locator('.clue[data-cur]').evaluateAll((els) => els.map((e) => e.id)),
    pageBefore,
  );

  // Undoing a clue toggle when its kind filter is off re-enables that filter and reveals the clue.
  const target = page.locator('.clue[data-cur]').first();
  const targetId = await target.getAttribute('id');
  const targetKind = await target.getAttribute('data-kind');
  await clueAction(page, target, 'Hide');
  const targetKindBtn = page.getByRole('button', { name: kindNames[targetKind], exact: true });
  await targetKindBtn.click();
  assert.equal(await targetKindBtn.getAttribute('aria-pressed'), 'false');
  await page.getByRole('button', { name: 'Undo the last move' }).click();
  await page.locator(`#${targetId}[data-cur][data-undone=true][data-used=false]`).waitFor();
  assert.equal(await targetKindBtn.getAttribute('aria-pressed'), 'true');
});

phoneTest('touch swipes ignore clue popovers and tapping a clue card still opens its popover', async ({ page, context }) => {
  await page.goto(`/?${allKinds}`);
  await page.locator('#dock-next').waitFor();
  const firstIds = await page.locator('.clue[data-cur]').evaluateAll((e) => e.map((x) => x.id).join());

  // Tapping a clue card opens its popover cleanly (pointer capture waits for horizontal drag).
  const firstClue = page.locator('.clue[data-cur]').first();
  await firstClue.locator('.clue-btn').tap();
  const popover = firstClue.locator('.popover');
  await popover.waitFor();

  // Dragging sideways inside the open popover does not turn the clue page.
  const cdp = await context.newCDPSession(page);
  const popBox = await popover.boundingBox();
  const [x, y] = [popBox.x + popBox.width / 2, popBox.y + popBox.height / 2];
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y, id: 1 }] });
  for (let i = 1; i <= 5; i += 1) {
    await cdp.send('Input.dispatchTouchEvent', {
      type: 'touchMove',
      touchPoints: [{ x: x - (120 * i) / 5, y, id: 1 }],
    });
  }
  await page.waitForTimeout(80);
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
  await cdp.detach();
  await page.waitForTimeout(100);
  assert.equal(
    await page.locator('.clue[data-cur]').evaluateAll((e) => e.map((x) => x.id).join()),
    firstIds,
  );

  // Clicking a button inside the popover still works.
  await popover.getByRole('button', { name: 'Hide' }).tap();
  await popover.waitFor({ state: 'detached' });
  assert.equal(await page.locator('.clue[data-used=true]').count(), 1);
});

const eitherPuzzle = 'c=6&p=6&o=2&failure=quiet&seed=a39f9372a131f5da82c5381f9896395d4a8c05891d6a20e521868ead8e373ccf';

// Opens the first Either clue, on whichever page of the dock it is.
async function openEither(page) {
  const card = page.locator('.clue[data-kind=either]').first();
  const button = card.locator('.clue-btn');
  // Starting a path pages the clues anew, so it can be behind as well as ahead.
  let way = '#dock-next';
  for (let turn = 0; turn < 20 && !(await button.isVisible()); turn += 1) {
    if (!(await page.locator(way).isVisible())) {
      way = way === '#dock-next' ? '#dock-previous' : '#dock-next';
      continue;
    }
    const before = await page.locator('#dock-page').textContent();
    await page.locator(way).click();
    await page.waitForFunction((b) => document.querySelector('#dock-page')?.textContent !== b, before);
  }
  await button.click();
  await card.getByRole('dialog').waitFor();
  return card;
}

const sentenceOf = (card) => card.locator('[role=img]').getAttribute('aria-label');
const branchButton = (card, n) => card.locator('.branch-cross').nth(n);

test('crossing out a branch leaves a same-position clue, and undo and reload keep it', async ({ page }) => {
  await page.goto(`/?${eitherPuzzle}`);
  await page.waitForSelector('.clue');
  let card = await openEither(page);
  const whole = await sentenceOf(card);
  assert.match(whole, /same position as either/);
  assert.equal(await page.locator('.cand[data-mark=double]').count() > 0, true);
  assert.match(await branchButton(card, 1).getAttribute('aria-label'), /^Cross out /);
  await branchButton(card, 1).click();

  // The words, the picture and the board all drop the branch; the other borders stay.
  const second = await sentenceOf(card);
  assert.match(second, /is in the same position as (?!either).* Crossed out: .+\.$/);
  assert.equal(await card.getAttribute('data-branch-out'), 'true');
  assert.equal(await card.locator('.one-left .gone[data-was=second]').count(), 1);
  assert.equal(await page.locator('.cand[data-mark=double]').count(), 0);
  assert.ok((await page.locator('.cand[data-mark=corners]').count()) > 0);
  assert.ok((await page.locator('.cand[data-mark=solid]').count()) > 0);

  // What is read out is what is left, not the whole clue.
  const live = () => page.locator('[aria-live]').allTextContents().then((t) => t.join(' '));
  assert.match(await live(), /^\s*Crossed out .+ is in the same position as (?!either)/);
  await page.locator('.cell[data-state=open]:has([data-mark=corners])').first().focus();
  await page.keyboard.press('i');
  await page.waitForFunction(() => [...document.querySelectorAll('[aria-live]')].some((e) => /candidates|Clues/.test(e.textContent)));
  const told = second.replace(/ Crossed out: .*$/, '');
  assert.ok((await live()).includes(told), `${await live()} should include ${told}`);
  assert.ok(!(await live()).includes(whole));

  // Crossing out the other one instead is one step, and undo takes it back as one.
  card = await openEither(page);
  assert.match(await branchButton(card, 1).getAttribute('aria-label'), /^Bring back /);
  await branchButton(card, 0).click();
  assert.equal(await card.locator('.gone[data-was=first]').count(), 1);
  await page.getByRole('button', { name: 'Undo the last move' }).click();
  assert.equal(await sentenceOf(card), second);
  assert.equal(await card.getAttribute('data-undone'), 'true');

  // A reload keeps the branch crossed out, and undo still reaches it.
  await page.reload();
  await page.waitForSelector('.clue');
  card = page.locator('.clue[data-kind=either]').first();
  assert.equal(await sentenceOf(card), second);
  await page.getByRole('button', { name: 'Undo the last move' }).click();
  assert.equal(await sentenceOf(card), whole);
  assert.equal(await card.getAttribute('data-branch-out'), 'false');
});

test('a branch crossed out on a path goes when the path is discarded and stays when it is kept', async ({ page }) => {
  await page.goto(`/?${eitherPuzzle}`);
  await page.waitForSelector('.clue');
  const card = page.locator('.clue[data-kind=either]').first();
  const whole = await sentenceOf(card);
  const saved = () => page.evaluate(() => localStorage.getItem('zebra.marks') ?? '');
  for (const how of ['discard', 'keep']) {
    await page.locator('#trial-start').click();
    await openEither(page);
    await branchButton(card, 0).click();
    assert.match(await sentenceOf(card), /Crossed out while trying: .+\.$/);
    assert.equal(await card.getAttribute('data-branch-trial'), 'true');
    assert.doesNotMatch(await saved(), /\|.*[2-5]/, 'a path never writes into committed marks');
    await page.locator('#trial-start').click();
    await page.locator(`#trial-${how}`).click();
    await page.locator('.clue-dock[data-trial=idle]').waitFor();
    assert.equal(await card.getAttribute('data-branch-trial'), 'false');
    if (how === 'discard') assert.equal(await sentenceOf(card), whole);
  }
  assert.match(await sentenceOf(card), /Crossed out: .+\.$/);
  assert.match(await saved(), /\|.*2/);
  await page.getByRole('button', { name: 'Undo the last move' }).click();
  assert.equal(await sentenceOf(card), whole, 'a kept path can still be undone');
});

test('trying a branch starts a path, names the branch, and offers the second tile', async ({ page }) => {
  await page.goto(`/?${eitherPuzzle}`);
  await page.waitForSelector('.clue');
  const card = await openEither(page);
  const attempt = card.locator('.branch-try').first();
  assert.match(await attempt.getAttribute('aria-label'), /^Try: .+ = .+$/);
  await attempt.click();
  await page.locator('.clue-dock[data-trial=trying]').waitFor();
  const reminder = page.locator('.branch-trial:visible');
  assert.equal(await reminder.count(), 1, 'one of the two copies shows');
  assert.match(await reminder.textContent(), /Trying: .* is in the same position as (?!either).*Neither tile is placed yet\./);
  assert.equal(await card.getAttribute('data-lit'), 'true');
  // This clue's own tile is a drawn shape, which fills whatever box it is given.
  assert.ok((await reminder.locator('.equation').boundingBox()).height < 40);

  // Place the clue's own tile anywhere it can go; the branch tile is offered beside it.
  const own = page.locator('.cand[data-mark=corners][data-status=candidate]').first();
  const position = Number((await own.getAttribute('id')).split('-')[2]);
  await own.click();
  await page.locator('#pop-primary').click();
  const offer = reminder.locator('.branch-place');
  assert.match(await offer.textContent(), new RegExp(`Place .+ at position ${position + 1}$`));
  // A reload mid-path preserves the active path, the Either reminder, and the offer.
  await page.reload();
  await page.waitForSelector('.clue[data-cur]');
  await page.locator('.clue-dock[data-trial=trying]').waitFor();
  assert.equal(await reminder.count(), 1);
  assert.equal(await card.isVisible(), true);
  assert.equal(await card.getAttribute('data-lit'), 'true');
  assert.match(await offer.textContent(), new RegExp(`Place .+ at position ${position + 1}$`));
  // Placing it takes the offer away, so focus goes to the cell it filled.
  await offer.press('Enter');
  assert.match(await reminder.textContent(), /Both tiles are placed together\./);
  await page.waitForFunction((at) => document.activeElement?.matches(`.cell[id$="-${at}"][data-state=answered]`), position);

  // Undo takes the placed tile back and the clue stays lit; so does the reminder.
  const undo = page.getByRole('button', { name: 'Undo the last move' });
  await undo.click();
  assert.equal(await offer.count(), 1);
  assert.equal(await card.getAttribute('data-lit'), 'true');

  // When the second tile cannot go there, the game does not say so.
  await page.locator(`.cand[data-mark=solid][id$="-${position}-${await tileIndex(page, position)}"]`).click({ button: 'right' });
  assert.equal(await offer.count(), 0);
  assert.equal(await reminder.locator('.branch-trial-note').count(), 0);

  await page.locator('#trial-start').click();
  await page.locator('#trial-discard').click();
  await page.locator('.clue-dock[data-trial=idle]').waitFor();
  assert.equal(await page.locator('.branch-trial').count(), 0);
});

// The index of the first branch's tile in its cell at a position.
async function tileIndex(page, position) {
  const ids = await page.locator('.cand[data-mark=solid]').evaluateAll((els) => els.map((e) => e.id.split('-')));
  return ids.find(([, , c]) => Number(c) === position)[3];
}

phoneTest('on a phone the branch being tried is named over the clues', async ({ page }) => {
  await page.goto(`/?${eitherPuzzle}`);
  await page.waitForSelector('.clue');
  const card = await openEither(page);
  await card.locator('.branch-try').nth(1).click();
  const reminder = page.locator('.branch-trial:visible');
  await reminder.waitFor();
  assert.equal(await reminder.getAttribute('data-at'), 'top');
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth);
  assert.equal(overflow, 0);
  // Crossing out the branch being tried ends the supposing, not the path.
  await openEither(page);
  await branchButton(card, 1).click();
  assert.equal(await page.locator('.branch-trial').count(), 0);
  assert.equal(await page.locator('.clue-dock').getAttribute('data-trial'), 'trying');
});

test('crossing out or hiding ends what is being tried for good', async ({ page }) => {
  await page.goto(`/?${eitherPuzzle}`);
  await page.waitForSelector('.clue');
  await page.getByRole('button', { name: 'Hidden clues' }).click();
  const card = await openEither(page);
  const attempt = card.locator('.branch-try').first();
  await attempt.click();
  const reminder = page.locator('.branch-trial');
  await page.locator('.branch-trial:visible').waitFor();
  // While it is tried the button's name has its words in it, and it says nothing new.
  const spoken = () => page.locator('[aria-live]').evaluateAll((els) => els.map((e) => e.textContent).join().match(/Trying: /g)?.length);
  const before = await spoken();
  await openEither(page);
  const label = await attempt.getAttribute('aria-label');
  assert.ok(label.startsWith((await attempt.locator('span').first().textContent()).trim()), label);
  assert.equal(await attempt.getAttribute('aria-current'), 'true');
  await attempt.click();
  await card.getByRole('dialog').waitFor({ state: 'detached' });
  assert.equal(await spoken(), before);
  // Crossed out and brought back, the branch is not tried again.
  await openEither(page);
  await branchButton(card, 0).click();
  await openEither(page);
  await branchButton(card, 0).click();
  assert.equal(await card.getAttribute('data-branch-out'), 'false');
  assert.equal(await reminder.count(), 0);
  // A hidden clue offers no branch to try.
  await openEither(page);
  await card.locator('#clue-pop-primary').click();
  await openEither(page);
  assert.equal(await card.locator('.branch-try').count(), 0);
});

test('trying a branch keeps its clue in view and focused', async ({ browser }) => {
  for (const viewport of [{ width: 1280, height: 720 }, { width: 844, height: 390 }]) {
    const context = await browser.newContext({ viewport });
    const page = await context.newPage();
    await page.goto(`/?${eitherPuzzle}`);
    await page.waitForSelector('.clue[data-cur]');
    const ids = await page.locator('.clue[data-kind=either]').evaluateAll((els) => els.map((e) => e.id));
    for (const id of ids) {
      const card = page.locator(`#${id}`);
      for (let turn = 0; turn < 20 && !(await card.isVisible()); turn += 1) {
        const was = await page.locator('#dock-page').textContent();
        await page.locator('#dock-next').click();
        await page.waitForFunction((b) => document.querySelector('#dock-page')?.textContent !== b, was);
      }
      await card.locator('.clue-btn').press('Enter');
      // The popup takes focus just after it opens, and would take the next key too.
      await page.waitForFunction(() => document.activeElement?.id === 'clue-pop-primary');
      await card.locator('.branch-try').first().press('Enter');
      await page.locator('.branch-trial:visible').waitFor();
      await page.waitForTimeout(150);
      const at = `${viewport.width} ${id}`;
      assert.equal(await card.isVisible(), true, `${at}: the clue left the page`);
      assert.equal(await page.evaluate(() => document.activeElement?.closest('.clue')?.id), id, `${at}: focus was lost`);
      await page.locator('#trial-start').click();
      await page.locator('.clue-dock[data-trial=idle]').waitFor();
      await page.waitForTimeout(100);
      while (await page.locator('#dock-previous').isVisible()) {
        const was = await page.locator('#dock-page').textContent();
        await page.locator('#dock-previous').click();
        await page.waitForFunction((b) => document.querySelector('#dock-page')?.textContent !== b, was);
      }
    }
    await context.close();
  }
});

test('the reminder takes its room from the clues without cutting one off', async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  await page.goto(`/?${eitherPuzzle}`);
  await page.waitForSelector('.clue[data-cur]');
  await page.locator('#trial-start').click();
  await page.locator('.clue-dock[data-trial=trying]').waitFor();
  const card = await openEither(page);
  await card.locator('.branch-try').first().click();
  await page.locator('.branch-trial:visible').waitFor();
  const whole = () => page.waitForFunction(() => {
    const panel = document.querySelector('.clue-panel');
    return panel.scrollHeight <= panel.clientHeight;
  }, null, { timeout: 3000 });
  await whole();
  // Asked whether to keep the path, a move from the reminder is an answer: play on.
  const own = page.locator('.cand[data-mark=corners][data-status=candidate]').first();
  const position = Number((await own.getAttribute('id')).split('-')[2]);
  await own.click();
  await page.locator('#pop-primary').click();
  const offer = page.locator('.branch-place:visible');
  await offer.waitFor();
  await whole();
  const row = (await page.locator('.cand[data-mark=solid]').first().getAttribute('id')).split('-')[1];
  await page.locator(`#cell-${row}-${position} .cand[data-status=candidate]:not([data-mark])`).first().click({ button: 'right' });
  await page.locator('#trial-start').click();
  await page.locator('.clue-dock[data-trial=deciding]').waitFor();
  await offer.click();
  await page.locator('.clue-dock[data-trial=trying]').waitFor();
});

test('a branch brought back on a path says so, in pictures and in words', async ({ page }) => {
  await page.goto(`/?${eitherPuzzle}`);
  await page.waitForSelector('.clue');
  const card = await openEither(page);
  await branchButton(card, 0).click();
  const out = await sentenceOf(card);
  await page.locator('#trial-start').click();
  await openEither(page);
  await branchButton(card, 0).click();
  assert.match(await sentenceOf(card), /as either .+ Brought back while trying: .+\.$/);
  assert.equal(await card.getAttribute('data-branch-trial'), 'true');
  await chooseClueView(page, 'words');
  assert.equal(await card.locator('.words').evaluate((e) => getComputedStyle(e).outlineStyle), 'dashed');
  // Undone on the path, the ✎ and ↶ marks sit side by side.
  await openEither(page);
  await branchButton(card, 1).click();
  await page.getByRole('button', { name: 'Undo the last move' }).click();
  await page.waitForFunction((id) => document.getElementById(id).dataset.undone === 'true', await card.getAttribute('id'));
  assert.ok(await card.evaluate((e) => parseFloat(getComputedStyle(e, '::after').left) >= parseFloat(getComputedStyle(e, '::before').width)));
  await page.locator('#trial-start').click();
  await page.locator('#trial-discard').click();
  await page.locator('.clue-dock[data-trial=idle]').waitFor();
  assert.equal(await sentenceOf(card), out);
});

test('a right-click on a branch in the picture crosses it out and closes any popup', async ({ page }) => {
  await page.goto(`/?${eitherPuzzle}`);
  await page.waitForSelector('.clue');
  const card = await openEither(page);
  await page.keyboard.press('Escape');
  await page.locator('.cand[data-status=candidate]').first().click();
  await page.locator('#pop-primary').waitFor();
  await card.locator('.either-pair .tile').nth(1).click({ button: 'right' });
  await page.getByRole('dialog').waitFor({ state: 'detached' });
  assert.equal(await card.getAttribute('data-branch-out'), 'true');
  await card.locator('.gone').click({ button: 'right' });
  assert.equal(await card.getAttribute('data-branch-out'), 'false');
});

test('every button of an Either popup is on the screen in short windows', async ({ browser }) => {
  for (const viewport of [{ width: 844, height: 390 }, { width: 932, height: 430 }, { width: 640, height: 300 }]) {
    const context = await browser.newContext({ viewport, hasTouch: true });
    const page = await context.newPage();
    await page.goto(`/?${eitherPuzzle}`);
    await page.waitForSelector('.clue');
    await openEither(page);
    await page.keyboard.press('Escape');
    for (const card of await page.locator('.clue[data-kind=either][data-cur]').all()) {
      await card.locator('.clue-btn').click();
      const pop = card.getByRole('dialog');
      await pop.waitFor();
      await page.waitForFunction(() => document.activeElement?.id === 'clue-pop-primary');
      const box = await pop.boundingBox();
      assert.ok(box.y >= 0 && box.y + box.height <= viewport.height, `${viewport.width}: popup spans ${box.y} to ${box.y + box.height}`);
      for (const button of await pop.getByRole('button').all()) {
        await button.scrollIntoViewIfNeeded();
        const b = await button.boundingBox();
        assert.ok(b.y >= box.y && b.y + b.height <= box.y + box.height + 1, `${viewport.width}: a button is out of reach`);
      }
      await page.keyboard.press('Escape');
    }
    await context.close();
  }
});

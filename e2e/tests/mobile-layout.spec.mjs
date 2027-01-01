import assert from 'node:assert/strict';
import {
  box,
  chooseClueView,
  chooseLanguage,
  openClueExplanation,
  phoneTest,
} from './fixtures.mjs';

phoneTest('on a phone the board comes first, all clues follow, and the page never scrolls sideways', async ({ page }) => {
  for (const size of ['c=4&p=5&o=2', 'c=6&p=6&o=3']) {
    await page.goto(`/?${size}&seed=5&failure=warning`);
    await page.waitForSelector('[role=grid]');
    const grid = await box(page, '[role=grid]');
    const clues = await box(page, '.clue');
    assert.ok(grid.y < clues.y, `${size}: board above clues`);
    const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
    assert.ok(overflow <= 0, `${size}: page overflows by ${overflow}px`);
  }
});

phoneTest('candidates meet the agreed touch target on every board size', async ({ page }) => {
  // Floor: 24 CSS px (WCAG 2.2 AA). Comfortable: 44 px, kept whenever the
  // cell holds four or fewer candidates. Larger boards step down, never below 28.
  const sizes = [[3, 4], [4, 4], [4, 5], [5, 5], [6, 6], [6, 8], [8, 8]];
  for (const [c, p] of sizes) {
    await page.goto(`/?c=${c}&p=${p}&o=0&seed=9&failure=warning`);
    await page.waitForSelector('[role=grid]');
    const smallest = await page.$$eval('.cand', (els) =>
      Math.min(...els.map((e) => { const r = e.getBoundingClientRect(); return Math.min(r.width, r.height); })));
    assert.ok(smallest >= 24, `${c}x${p} target is ${smallest}px, below the 24px floor`);
    if (p <= 4) assert.ok(smallest >= 44, `${c}x${p} target is ${smallest}px, below 44px`);
  }
});

phoneTest('on an 8x8 board candidate emoji fit inside their cells and the header never overlaps in longer locales', async ({ page }) => {
  await page.goto('/?c=8&p=8&o=0&seed=9&failure=warning');
  await page.waitForSelector('[role=grid]');
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
  assert.ok(overflow <= 0, `8x8: page overflows by ${overflow}px`);

  // Every candidate emoji stays inside its candidate cell without overflowing.
  const { checked, oversized } = await page.evaluate(() => {
    const bad = [];
    let count = 0;
    for (const emoji of document.querySelectorAll('.cand .emoji')) {
      const cand = emoji.closest('.cand');
      if (!cand) continue;
      const er = emoji.getBoundingClientRect();
      const cr = cand.getBoundingClientRect();
      if (er.width === 0 || cr.width === 0) continue;
      count += 1;
      if (
        er.width > cr.width + 1
        || er.height > cr.height + 1
        || er.left < cr.left - 1
        || er.right > cr.right + 1
        || er.top < cr.top - 1
        || er.bottom > cr.bottom + 1
      ) {
        bad.push(`${cand.id}: emoji ${Math.round(er.width)}x${Math.round(er.height)} in cand ${Math.round(cr.width)}x${Math.round(cr.height)}`);
      }
    }
    return { checked: count, oversized: bad };
  });
  assert.ok(checked > 0, '8x8 board rendered emoji candidates');
  assert.deepEqual(oversized, [], 'candidate emoji must fit inside their 8x8 cells');

  // Feedback button lives in the top bar flex flow (right after h1) and never overlaps the title.
  const inTopbar = await page.evaluate(() => {
    const bar = document.querySelector('.topbar');
    const h1 = bar?.querySelector('h1');
    const fb = bar?.querySelector('#feedback-button');
    return Boolean(bar && h1 && fb && h1.nextElementSibling === fb);
  });
  assert.equal(inTopbar, true, '#feedback-button sits in .topbar right after h1');

  for (const lang of ['Deutsch', 'Русский', 'Português', 'Español']) {
    await chooseLanguage(page, lang);
    const localeOverflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
    assert.ok(localeOverflow <= 0, `${lang}: page overflows by ${localeOverflow}px`);
    const menu = await box(page, '#menu-button');
    const title = await page.getByRole('heading', { level: 1 }).boundingBox();
    const feedback = await box(page, '#feedback-button');
    const vp = page.viewportSize();
    assert.ok(title.x >= menu.x + menu.width - 1, `${lang}: title overlaps menu button`);
    assert.ok(title.x + title.width <= feedback.x + 1, `${lang}: title overlaps feedback button`);
    assert.ok(feedback.x + feedback.width <= vp.width + 1, `${lang}: feedback button overflows viewport`);
    assert.ok(feedback.height >= 44, `${lang}: feedback button is touch-sized`);
  }
});

// The smallest phone, a phone with its browser's bars showing, and a large phone.
const uprightPhones = [{ width: 320, height: 568 }, { width: 390, height: 664 }, { width: 430, height: 932 }];

phoneTest('on an upright phone the clue dock stays small and keeps one height on every page', async ({ page }) => {
  for (const viewport of uprightPhones) {
    const name = `${viewport.width}x${viewport.height}`;
    await page.setViewportSize(viewport);
    await page.goto('/?c=6&p=6&o=4&seed=7');
    await page.waitForSelector('.clue[data-cur]');
    const first = await box(page, '.clue-dock');
    assert.ok(first.height <= viewport.height / 3, `${name}: dock is ${first.height}px, over a third of the screen`);
    const page1Cut = await page.locator('.clue-panel').evaluate((e) => e.scrollHeight > e.clientHeight || e.scrollWidth > e.clientWidth);
    assert.equal(page1Cut, false, `${name}: a clue is cut off on page 1`);
    const total = Number((await page.locator('#dock-page').textContent()).split('/')[1]);
    assert.ok(total > 1, `${name}: there are pages to turn`);
    for (let at = 2; at <= total; at += 1) {
      await page.locator('#dock-next').click();
      await page.waitForFunction((n) => document.querySelector('#dock-page')?.textContent.startsWith(`${n} /`), at);
      assert.equal((await box(page, '.clue-dock')).height, first.height, `${name}: dock height changed on page ${at}`);
      const cut = await page.locator('.clue-panel').evaluate((e) => e.scrollHeight > e.clientHeight || e.scrollWidth > e.clientWidth);
      assert.equal(cut, false, `${name}: a clue is cut off on page ${at}`);
    }
    // The last page holds a "between" clue, whose popup must leave the dock where it is
    // and cover it rather than the board.
    await page.locator('.clue[data-cur] .clue-btn').last().click();
    const popup = await box(page, '.clue .popover');
    const dock = await box(page, '.clue-dock');
    assert.equal(dock.y + dock.height, viewport.height, `${name}: the popup moved the dock`);
    assert.ok(popup.x >= 0 && popup.x + popup.width <= viewport.width && popup.y >= dock.y - 1 && popup.y + popup.height <= viewport.height + 1,
      `${name}: popup is on the screen, over the dock and clear of the board`);
    // Opening the clue highlighted it, and leaving the popup keeps that.
    await page.waitForFunction(() => document.activeElement?.id === 'clue-pop-primary');
    await page.keyboard.press('Shift+Tab');
    await page.locator('.clue [role=dialog]').waitFor({ state: 'detached' });
    assert.equal(await page.locator('.clue[data-lit=true]').count(), 1);
    assert.equal((await box(page, '.clue-dock')).height, first.height, `${name}: highlighting changed the dock height`);
  }
});

phoneTest('held upright, a clue popup shows its clue, Close keeps the clue selected, and a tap on nothing lets it go', async ({ page }) => {
  for (const viewport of [...uprightPhones, { width: 820, height: 1180 }]) {
    const name = `${viewport.width}x${viewport.height}`;
    await page.setViewportSize(viewport);
    await page.goto('/?c=4&p=4&o=2&seed=7');
    await page.locator('.clue[data-cur] .clue-btn').first().click();
    const popup = await box(page, '.clue .popover');
    const dock = await box(page, '.clue-dock');
    assert.ok(popup.y >= dock.y - 1, `${name}: popup reaches ${dock.y - popup.y}px over the board`);
    const marks = (within) => page.locator(`.clue[data-lit=true] ${within} .tile`).evaluateAll((els) => els.map((e) => e.dataset.mark));
    assert.ok(await page.locator('.pop-picture').isVisible(), `${name}: popup shows the clue`);
    assert.deepEqual(await marks('.pop-picture'), await marks('.clue-btn'), `${name}: with the card's borders`);
    await page.locator('.clue .popover').getByRole('button', { name: 'Close' }).click();
    await page.locator('.clue .popover').waitFor({ state: 'detached' });
    assert.equal(await page.locator('.clue[data-lit=true]').count(), 1, `${name}: the clue stays selected`);
    await page.waitForFunction(() => document.activeElement?.classList.contains('clue-btn'));
    // Opening a tile and tapping away closes only the tile's popup.
    await page.locator('.cand[data-status=candidate]').first().click();
    await page.locator('#pop-primary').waitFor();
    await page.locator('.topbar').click({ position: { x: 2, y: 2 } });
    await page.locator('.cell .popover').waitFor({ state: 'detached' });
    assert.equal(await page.locator('.clue[data-lit=true]').count(), 1, `${name}: still selected after a tile popup`);
    await page.locator('.code').click({ position: { x: 1, y: 1 } });
    await page.waitForFunction(() => !document.querySelector('.clue[data-lit=true]'));
  }
});

phoneTest('on a wide upright screen an open clue hides its trial badge rather than losing it to the dock corner', async ({ page }) => {
  await page.setViewportSize({ width: 820, height: 1180 });
  await page.goto('/?c=4&p=4&o=2&seed=7');
  await page.locator('#trial-start').click();
  const card = page.locator('.clue[data-cur]').first();
  const badge = () => card.evaluate((e) => getComputedStyle(e, '::after').display);
  await card.locator('.clue-btn').click();
  await page.locator('#clue-pop-primary').click();
  await page.locator('.clue[data-trial=true]').waitFor();
  assert.notEqual(await badge(), 'none', 'a clue hidden on a path wears the badge');
  await card.locator('.clue-btn').click();
  await card.locator('.popover').waitFor();
  assert.equal(await badge(), 'none');
  await page.keyboard.press('Escape');
  await card.locator('.popover').waitFor({ state: 'detached' });
  assert.notEqual(await badge(), 'none', 'the badge comes back');
});

phoneTest('on an upright phone candidate pictures fill their tiles', async ({ page }) => {
  for (const viewport of uprightPhones) {
    await page.setViewportSize(viewport);
    for (const [size, least] of [['c=3&p=4', 32], ['c=4&p=5', 30], ['c=6&p=6', 30], ['c=8&p=8', 25]]) {
      await page.goto(`/?${size}&o=0&seed=9`);
      await page.waitForSelector('.cand .emoji');
      const px = await page.locator('.cand .emoji').first().evaluate((e) => parseFloat(getComputedStyle(e).fontSize));
      assert.ok(px >= least, `${viewport.width}px wide, ${size}: pictures are ${px}px, below ${least}px`);
    }
  }
});

phoneTest('on an upright phone the board fills the screen symmetrically and position numbers stay sticky when scrolling', async ({ page }) => {
  for (const viewport of uprightPhones) {
    const name = `${viewport.width}x${viewport.height}`;
    await page.setViewportSize(viewport);
    await page.goto('/?c=6&p=6&o=4&seed=7');
    await page.waitForSelector('[role=grid]');
    const scrollBox = await box(page, '.board-scroll');
    const rightMargin = viewport.width - (scrollBox.x + scrollBox.width);
    assert.ok(scrollBox.x <= 3 && rightMargin <= 3, `${name}: board margins left=${scrollBox.x}px right=${rightMargin}px`);
    assert.ok(Math.abs(scrollBox.x - rightMargin) <= 1, `${name}: board margins asymmetric (left=${scrollBox.x}px, right=${rightMargin}px)`);
    const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
    assert.ok(overflow <= 0, `${name}: page overflows by ${overflow}px`);

    const before = await box(page, '.board-indices');
    const scrolled = await page.locator('.board-wrap').evaluate((el) => {
      el.scrollLeft = el.scrollWidth;
      return el.scrollLeft;
    });
    assert.ok(scrolled > 0, `${name}: 6x6 board scrolls horizontally`);
    const after = await box(page, '.board-indices');
    assert.ok(Math.abs(after.x - before.x) <= 1, `${name}: position numbers moved from x=${before.x} to x=${after.x}`);
  }
});

phoneTest('on an upright phone empty-state notices never cover Show all and 10+ page numbers stay inside the dock', async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 568 });
  await page.goto('/?c=6&p=6&o=4&seed=7');
  await page.waitForSelector('.clue[data-cur]');

  for (const lang of ['English', 'Deutsch', 'Русский']) {
    if (lang !== 'English') await chooseLanguage(page, lang);
    // Turn off every clue-kind filter button (all buttons with data-kind).
    for (const btn of await page.locator('.dock-filters button[data-kind]').all()) {
      if ((await btn.getAttribute('aria-pressed')) === 'true') await btn.click();
    }
    const showAll = page.locator('#dock-show-all');
    await showAll.waitFor();
    const noteBox = await box(page, '.dock-note');
    const btnBox = await box(page, '#dock-show-all');
    assert.ok(
      noteBox.y + noteBox.height <= btnBox.y + 1,
      `${lang}: .dock-note (bottom ${noteBox.y + noteBox.height}) overlaps #dock-show-all (top ${btnBox.y})`,
    );
    const hitId = await page.evaluate(
      ({ x, y }) => document.elementFromPoint(x, y)?.closest('button')?.id ?? null,
      { x: btnBox.x + btnBox.width / 2, y: btnBox.y + btnBox.height / 2 },
    );
    assert.equal(hitId, 'dock-show-all', `${lang}: #dock-show-all center tap is intercepted`);
    await showAll.click();
    await showAll.waitFor({ state: 'detached' });
    await page.locator('.clue[data-cur]').first().waitFor();
  }

  // On an 8x8 puzzle at 320px wide in Words mode, page count reaches 10+ and must fit in column 3.
  await page.goto('/?c=8&p=8&o=0&seed=9');
  await page.waitForSelector('.clue[data-cur]');
  await chooseClueView(page, 'words');
  await page.waitForSelector('#dock-page');
  const total = Number((await page.locator('#dock-page').textContent()).split('/')[1]);
  assert.ok(total >= 10, `expected 10+ pages on 8x8 words mode at 320px, got ${total}`);
  for (let i = 1; i < 10; i += 1) {
    await page.locator('#dock-next').click();
  }
  await page.waitForFunction(() => document.querySelector('#dock-page')?.textContent.startsWith('10 /'));
  const pageBox = await box(page, '#dock-page');
  assert.ok(pageBox.x + pageBox.width <= 320 + 0.5, `10+ page indicator overflows right edge (${pageBox.x + pageBox.width}px)`);
  const pageClipped = await page.locator('#dock-page').evaluate((e) => e.scrollWidth > e.clientWidth + 1);
  assert.equal(pageClipped, false, '10+ page indicator text is clipped');
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
  assert.ok(overflow <= 0, `page overflows horizontally by ${overflow}px on 10+ page indicator`);
});

phoneTest('on an upright phone a warning keeps dock height fixed without marking any clue or overflowing', async ({ page }) => {
  for (const viewport of [{ width: 320, height: 568 }, { width: 430, height: 932 }]) {
    const name = `${viewport.width}x${viewport.height}`;
    await page.setViewportSize(viewport);
    await page.goto('/?c=6&p=6&o=4&seed=7&failure=warning');
    await page.waitForSelector('.clue[data-cur]');
    const initialDock = await box(page, '.clue-dock');
    const initialCur = await page.locator('.clue[data-cur]').count();

    let triggered = false;
    const openIds = await page.locator('[data-state=open]').evaluateAll((els) => els.map((e) => e.id));
    for (const cellId of openIds) {
      if (triggered) break;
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
          triggered = true;
          break;
        }
      }
    }
    assert.ok(triggered, `${name}: triggered a warning`);
    assert.equal(await page.locator('.clue[data-broken=true]').count(), 0, `${name}: warning marks no broken clue`);
    assert.equal(await page.locator('.clue .flag').count(), 0, `${name}: warning renders no broken badge`);
    const cut = await page.locator('.clue-panel').evaluate((e) => e.scrollHeight > e.clientHeight || e.scrollWidth > e.clientWidth);
    assert.equal(cut, false, `${name}: warning caused .clue-panel overflow/clipping`);
    assert.equal((await box(page, '.clue-dock')).height, initialDock.height, `${name}: warning changed dock height`);
    assert.equal(await page.locator('.clue[data-cur]').count(), initialCur, `${name}: warning kept the same clues on the page`);
  }
});

phoneTest('rotating keeps focus and reading order, and the arrows follow the screen', async ({ page }) => {
  await page.goto('/?c=4&p=5&o=0&seed=3&failure=warning');
  await page.waitForSelector('[role=grid]');
  const at = async (id) => (await box(page, `#${id}`));
  // Portrait: a category is a column and positions run down.
  const a = await at('cell-0-0');
  const b = await at('cell-0-1');
  const c = await at('cell-1-0');
  assert.ok(Math.abs(a.x - b.x) < 2 && b.y > a.y, 'positions run down in portrait');
  assert.ok(Math.abs(a.y - c.y) < 2 && c.x > a.x, 'categories run across in portrait');
  // Every cell is the same size, so positions line up across categories.
  const sizes = await page.$$eval('[role=gridcell]', (cs) => cs.map((cell) => { const r = cell.getBoundingClientRect(); return `${Math.round(r.width)}x${Math.round(r.height)}`; }));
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

phoneTest('in landscape the clues stand at the right, full height, and leave the board clear', async ({ page }) => {
  for (const viewport of [{ width: 667, height: 375 }, { width: 844, height: 390 }, { width: 1280, height: 800 }]) {
    const name = `${viewport.width}x${viewport.height}`;
    await page.setViewportSize(viewport);
    await page.goto('/?c=6&p=6&o=4&seed=7');
    await page.waitForSelector('.clue[data-cur]');
    const dock = await box(page, '.clue-dock');
    assert.equal(dock.y, 0, `${name}: dock starts at the top`);
    assert.equal(dock.height, viewport.height, `${name}: dock is as tall as the screen`);
    assert.equal(dock.x + dock.width, viewport.width, `${name}: dock ends at the right edge`);
    for (const selector of ['.topbar', '.board-wrap']) {
      const beside = await box(page, selector);
      assert.ok(beside.x + beside.width <= dock.x, `${name}: ${selector} runs under the dock`);
    }
    const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
    assert.ok(overflow <= 0, `${name}: page overflows by ${overflow}px`);
    const small = await page.locator('.dock-turn:not([hidden]), .dock-bar button').evaluateAll((els) =>
      els.map((e) => e.getBoundingClientRect()).filter((r) => r.width < 44 || r.height < 44 || r.bottom > window.innerHeight).length);
    assert.equal(small, 0, `${name}: dock buttons are touch-sized and on the screen`);
    // The first card has nothing above it, so its popup must not open off the screen.
    await page.locator('.clue[data-cur] .clue-btn').first().click();
    const popup = await box(page, '.clue .popover');
    assert.ok(popup.y >= 0 && popup.y + popup.height <= viewport.height, `${name}: popup is on the screen`);
  }
  // Behind the settings the page takes the whole width back.
  await page.keyboard.press('Escape');
  await page.locator('#menu-button').click();
  await page.locator('#menu-settings').click();
  await page.locator('#screen-back').waitFor();
  const bar = await box(page, '.topbar');
  assert.equal(bar.x + bar.width, 1280);
});

phoneTest('clues are worded for the way the board is turned, and follow a rotation', async ({ page }) => {
  await page.goto('/?c=4&p=5&o=0&seed=3&failure=warning');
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

phoneTest('the help dialog is a modal with a big close button in its top right, and a tap outside closes it', async ({ page }) => {
  await page.goto('/?c=4&p=5&o=0&seed=3&failure=warning');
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

phoneTest('the tile popover is a sheet that is fully visible, labelled and easy to tap', async ({ page }) => {
  await page.goto('/?c=4&p=5&o=0&seed=3&failure=warning');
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
phoneTest.describe('wide touch screen', () => {
  phoneTest.use({ viewport: { width: 700, height: 900 } });

  phoneTest('the tile popover beside the rightmost column stays on the screen', async ({ page }) => {
    await page.goto('/?c=4&p=5&o=0&seed=3&failure=warning');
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
  });
});

phoneTest('mobile bottom sheet offers an explicit Close button for Choose and Restore popovers', async ({ page }) => {
  await page.goto('/?c=3&p=4&o=1&seed=11&failure=quiet');
  await page.waitForSelector('[role=grid]');
  const cand = page.locator('[data-state=open] button.cand[data-status=candidate]').first();
  await cand.tap();
  const dialog = page.locator('.cell [role=dialog]');
  await dialog.waitFor();
  const closeBtn = dialog.getByRole('button', { name: 'Close' });
  await closeBtn.waitFor();
  assert.ok((await closeBtn.boundingBox()).height >= 44, 'Close button is touch-sized');
  await closeBtn.tap();
  await dialog.waitFor({ state: 'detached' });

  // Hide the candidate, then re-open its Restore sheet and confirm Close is present there too.
  await cand.tap();
  await dialog.getByRole('button', { name: 'Hide' }).tap();
  const hidden = page.locator('[data-state=open] button.cand[data-status=hidden]').first();
  await hidden.tap();
  await dialog.waitFor();
  assert.deepEqual(await dialog.getByRole('button').allTextContents(), ['Show', 'Close']);
  await dialog.getByRole('button', { name: 'Close' }).tap();
  await dialog.waitFor({ state: 'detached' });
});

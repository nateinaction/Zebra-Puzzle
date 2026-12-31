// Shared Playwright Test fixtures and game helpers.
// Every test automatically fails on uncaught page errors, unexpected browser
// console errors (including tracing::error! from zebra-web), and unexpected
// browser console warnings (including tracing::warn! from zebra-web), and
// attaches a compact ARIA/DOM + console diagnostic bundle on failure.
import assert from 'node:assert/strict';
import { test as base } from '@playwright/test';

export const settings = 'c=3&p=4&o=1&seed=1';
// A puzzle with all four listed kinds of clue, more than one phone screen of them.
export const allKinds = 'c=4&p=6&o=3&seed=4&failure=warning';

const MAX_CONSOLE_MESSAGES = 40;
const MAX_CONSOLE_TEXT = 400;
const MAX_STORAGE_KEYS = 30;
const MAX_STORAGE_SCAN = 200;
const MAX_STORAGE_VALUE = 500;
const MAX_TOASTS = 5;
const MAX_ANNOUNCER = 3;
const MAX_DIALOGS = 5;
const MAX_DIALOG_BUTTONS = 10;

function pushBounded(buffer, item, limit) {
  if (buffer.length >= limit) buffer.shift();
  buffer.push(item);
}

// Runs inside the browser page to snapshot game UI state and zebra.* storage.
function collectPageDiagnostics({
  maxStorageKeys,
  maxStorageScan,
  maxStorageValue,
  maxToasts,
  maxAnnouncer,
  maxDialogs,
  maxDialogButtons,
}) {
  const isVisible = (el) => el.getClientRects().length > 0;
  const storage = {};
  const scanLimit = Math.min(window.localStorage.length, maxStorageScan);
  let storedCount = 0;
  for (let i = 0; i < scanLimit && storedCount < maxStorageKeys; i += 1) {
    const key = window.localStorage.key(i);
    if (!key || !key.startsWith('zebra.')) continue;
    const raw = window.localStorage.getItem(key) ?? '';
    storage[key] = raw.slice(0, maxStorageValue);
    storedCount += 1;
  }

  const headings = [...document.querySelectorAll('h2, h1')];
  const visibleHeading = headings.find(isVisible);

  const cells = {};
  for (const cell of document.querySelectorAll('[role=gridcell]')) {
    const state = cell.getAttribute('data-state') ?? 'unknown';
    cells[state] = (cells[state] ?? 0) + 1;
  }

  const candidates = {};
  for (const cand of document.querySelectorAll('.cand')) {
    const status = cand.getAttribute('data-status') ?? 'unknown';
    candidates[status] = (candidates[status] ?? 0) + 1;
  }

  const clueEls = [...document.querySelectorAll('.clue')];
  const clues = {
    total: clueEls.length,
    visible: clueEls.filter(isVisible).length,
    used: clueEls.filter((el) => el.dataset.used === 'true').length,
    lit: clueEls.filter((el) => el.dataset.lit === 'true').length,
  };

  const toasts = [...document.querySelectorAll('.toast')]
    .slice(0, maxToasts)
    .map((el) => (el.textContent ?? '').trim());

  const announcer = [...document.querySelectorAll('.announcer p')]
    .slice(-maxAnnouncer)
    .map((el) => (el.textContent ?? '').trim());

  const dialogs = [...document.querySelectorAll('[role=dialog]')]
    .slice(0, maxDialogs)
    .map((dialog) => ({
      ariaLabel: dialog.getAttribute('aria-label') ?? null,
      buttons: [...dialog.querySelectorAll('button')]
        .slice(0, maxDialogButtons)
        .map((btn) => (btn.textContent ?? btn.getAttribute('aria-label') ?? '').trim()),
    }));

  return {
    activeElementId: document.activeElement?.id ?? '',
    localStorage: storage,
    domState: {
      heading: visibleHeading ? (visibleHeading.textContent ?? '').trim() : null,
      cells,
      candidates,
      clues,
      toasts,
      announcer,
      dialogs,
      statusLost: document.querySelectorAll('.status-lost').length > 0,
      statusWon: document.querySelectorAll('.status-won').length > 0,
    },
  };
}

export const test = base.extend({
  allowConsoleErrors: [false, { option: true }],
  allowConsoleWarnings: [false, { option: true }],
  page: async ({ page, allowConsoleErrors, allowConsoleWarnings }, use, testInfo) => {
    const pageErrors = [];
    const consoleMessages = [];
    const consoleErrors = [];
    const consoleWarnings = [];
    page.on('pageerror', (e) => pageErrors.push(String(e)));
    page.on('console', (msg) => {
      const type = msg.type();
      const text = msg.text().slice(0, MAX_CONSOLE_TEXT);
      pushBounded(consoleMessages, { type, text }, MAX_CONSOLE_MESSAGES);
      if (type === 'error') {
        pushBounded(consoleErrors, text, MAX_CONSOLE_MESSAGES);
      } else if (type === 'warning') {
        pushBounded(consoleWarnings, text, MAX_CONSOLE_MESSAGES);
      }
    });

    await use(page);

    if (consoleWarnings.length > 0) {
      await testInfo.attach('console-warnings.json', {
        body: JSON.stringify(consoleWarnings, null, 2),
        contentType: 'application/json',
      });
    }

    const unexpectedErrors = !allowConsoleErrors && consoleErrors.length > 0;
    const unexpectedWarnings = !allowConsoleWarnings && consoleWarnings.length > 0;
    const shouldAttachDiagnostics = testInfo.status !== testInfo.expectedStatus
      || pageErrors.length > 0
      || unexpectedErrors
      || unexpectedWarnings;

    if (shouldAttachDiagnostics) {
      let ariaSnapshot = null;
      let activeElementId = null;
      let localStorage = null;
      let domState = null;
      try {
        ariaSnapshot = await page.locator('body').ariaSnapshot({ timeout: 2000 });
      } catch {
        // Page may already be closed or unresponsive; keep the rest of the diagnostics.
      }
      try {
        const snapshot = await page.evaluate(collectPageDiagnostics, {
          maxStorageKeys: MAX_STORAGE_KEYS,
          maxStorageScan: MAX_STORAGE_SCAN,
          maxStorageValue: MAX_STORAGE_VALUE,
          maxToasts: MAX_TOASTS,
          maxAnnouncer: MAX_ANNOUNCER,
          maxDialogs: MAX_DIALOGS,
          maxDialogButtons: MAX_DIALOG_BUTTONS,
        });
        activeElementId = snapshot.activeElementId;
        localStorage = snapshot.localStorage;
        domState = snapshot.domState;
      } catch {
        // Page may already be closed or unresponsive; keep the rest of the diagnostics.
      }
      const diag = {
        url: page.url(),
        viewport: page.viewportSize(),
        activeElementId,
        pageErrors,
        consoleMessages,
        consoleWarnings,
        localStorage,
        domState,
        ariaSnapshot: ariaSnapshot ? ariaSnapshot.slice(0, 4000) : null,
      };
      await testInfo.attach('diagnostics.json', {
        body: JSON.stringify(diag, null, 2),
        contentType: 'application/json',
      });
    }

    if (testInfo.status === testInfo.expectedStatus) {
      assert.deepEqual(pageErrors, [], 'uncaught page errors');
      if (!allowConsoleErrors) {
        assert.deepEqual(consoleErrors, [], 'unexpected console errors');
      }
      if (!allowConsoleWarnings) {
        assert.deepEqual(consoleWarnings, [], 'unexpected console warnings');
      }
    }
  },
});

// A phone: touch input, a narrow portrait screen, and the mobile viewport rules.
export const phoneTest = test.extend({
  viewport: { width: 390, height: 844 },
  hasTouch: true,
  isMobile: true,
});

export const active = (page) => page.evaluate(() => document.activeElement?.id ?? '');
export const box = (page, selector) => page.locator(selector).first().boundingBox();

// The settings page is reached through the hamburger menu; Back returns to the puzzle.
export async function openSettings(page) {
  await page.locator('#menu-button').click();
  await page.locator('#menu-settings').click();
  await page.locator('#screen-back').waitFor();
  await page.waitForFunction(() => document.activeElement?.id === 'screen-back');
}

export async function closeScreen(page) {
  await page.locator('#screen-back').click();
}

// Chooses how clues are shown (pictures or words), then returns to the puzzle.
export async function chooseClueView(page, view) {
  await openSettings(page);
  await page.locator(`#clue-view-${view}`).click();
  await closeScreen(page);
}

// Chooses the interface language by its own name, then returns to the puzzle.
export async function chooseLanguage(page, name) {
  await openSettings(page);
  await page.locator('#lang').selectOption({ label: name });
  await closeScreen(page);
}

// Opens the popup of a clue and presses one of its buttons.
export async function clueAction(page, clue, name) {
  await clue.locator('.clue-btn').click();
  await page.getByRole('dialog').getByRole('button', { name }).click();
}

// Highlights `clue`: opening it is enough, and leaving the popup with Shift+Tab
// keeps the highlight, where closing it would not.
export async function highlightClue(page, clue) {
  await clue.locator('.clue-btn').click();
  await page.waitForFunction(() => document.activeElement?.id === 'clue-pop-primary');
  await page.keyboard.press('Shift+Tab');
  await clue.getByRole('dialog').waitFor({ state: 'detached' });
}

// Opens the explanation of a clue's kind from the ? in the clue's popup.
export async function openClueExplanation(page, how = 'click') {
  await page.locator('.clue[data-cur]:not([data-hide]) .clue-btn').first()[how]();
  await page.locator('.clue .popover .explain')[how]();
}

// Chooses `cand` in its cell through the popup.
export async function choose(page, cand) {
  await cand.click();
  await page.locator('#pop-primary').click();
}

// Solves the puzzle by trial under warning-only: a wrong choice is refused and
// leaves the cell open, so trying each candidate in turn finds the answer.
export async function solve(page) {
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
export async function settledName(page, r, c) {
  const label = await page.locator(`#cell-${r}-${c}`).getAttribute('aria-label');
  return label.split(': ').slice(1).join(': ').replace(/(, open clue)?\.$/, '');
}

// Finds the answer of every cell, as rows of tile names, on a page of its own,
// by trial under warning-only: a wrong choice is refused and leaves the cell open.
export async function readAnswers(context, origin) {
  const ctx = await context.browser().newContext();
  const page = await ctx.newPage();
  try {
    await page.goto(`${origin}/?${settings}&failure=warning`);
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
    await ctx.close();
  }
}

// Loses on purpose (loss-on-fail), then returns the answers read elsewhere.
export async function loseAndRead(page) {
  await page.goto(`/?${settings}&failure=loss`);
  await page.waitForSelector('[role=grid]');
  for (let i = 0; i < 40 && !(await page.locator('.status-lost').count()); i += 1) {
    await choose(page, page.locator('[data-state=open] button.cand[data-status=candidate]').first());
  }
  await page.locator('.status-lost').waitFor();
  return readAnswers(page.context(), new URL(page.url()).origin);
}

export async function playSolution(page, rows, failure) {
  await page.goto(`/?${settings}&failure=${failure}`);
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

// The stats page is reached through the hamburger menu; Back returns.
export async function openStats(page) {
  await page.locator('#menu-button').click();
  await page.locator('#menu-stats').click();
  await page.locator('#stats').waitFor();
  await page.waitForFunction(() => document.activeElement?.id === 'screen-back');
}

// One figure off the stats page: `stat(page, '#stats-overall', 'wins')`.
export const stat = (page, within, name) => page.locator(`${within} [data-stat=stats-${name}] dd`).textContent();

// "Your data" and the tile sets are parts of the settings page.
export async function openFreshSettings(page) {
  await page.goto('/');
  await page.getByRole('heading', { name: 'New puzzle' }).waitFor();
  await openSettings(page);
}

// Drags a finger over the clues with real touch input, so the browser decides
// what is a tap, a scroll or a swipe.
export async function drag(page, context, dx, dy) {
  const cdp = await context.newCDPSession(page);
  const area = await page.locator('.clue-panel').boundingBox();
  const [x, y] = [area.x + area.width / 2, area.y + area.height / 2];
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x, y }] });
  for (let i = 1; i <= 5; i += 1) {
    await cdp.send('Input.dispatchTouchEvent', { type: 'touchMove', touchPoints: [{ x: x + (dx * i) / 5, y: y + (dy * i) / 5 }] });
  }
  await cdp.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] });
}

// Counts oscillators, so the checks can tell whether a cue was played.
export const recordTones = () => {
  window.__tones = 0;
  const Real = window.AudioContext;
  window.AudioContext = class extends Real {
    createOscillator() {
      window.__tones += 1;
      return super.createOscillator();
    }
  };
};

export const tones = (page) => page.evaluate(() => window.__tones);

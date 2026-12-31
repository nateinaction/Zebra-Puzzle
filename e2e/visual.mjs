// Visual regression: screenshots of fixed scenarios against committed baselines.
//
//   node visual.mjs             compare; exit 1 on any difference or missing baseline
//   UPDATE=1 node visual.mjs    write the baselines (review the images before committing)
//
// Text and emoji are drawn by the operating system's fonts, so baselines are
// kept per platform: baseline/<platform>/<name>.png. CI (linux) has its own set.
// Actual images, diffs, failing baselines, and report.json land in out/
// (ignored by git; CI uploads them).
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from '@playwright/test';
import { PNG } from 'pngjs';
import pixelmatch from 'pixelmatch';
import { startServer } from './serve.mjs';

const here = path.dirname(fileURLToPath(import.meta.url));
const site = path.resolve(here, process.env.SITE_DIR ?? '../result');
const update = process.env.UPDATE === '1';
const baseDir = path.join(here, 'visual', 'baseline', process.platform);
const outDir = path.join(here, 'visual', 'out');
// A pixel counts as different past this colour distance (0 to 1), and a shot
// fails when more than this share of its pixels differ.
const PIXEL_THRESHOLD = 0.1;
const MAX_DIFF_SHARE = 0.001;

const small = 'c=3&p=4&o=1&seed=11';
const large = 'c=6&p=6&o=4&seed=7';
// A player with some puzzles behind them, for the stats page.
const playedData = fs.readFileSync(path.join(here, '../crates/data/tests/golden/v1_details.json'), 'utf8');
const phone = { width: 390, height: 844 };
const phoneLandscape = { width: 844, height: 390 };
const desktop = { width: 1280, height: 800 };

// Pads a PNG into a larger transparent canvas so pixelmatch can still produce
// a diff image when dimensions change between baseline and actual.
function padPng(src, width, height) {
  if (src.width === width && src.height === height) return src;
  const out = new PNG({ width, height, fill: true });
  out.data.fill(0);
  PNG.bitblt(src, out, 0, 0, src.width, src.height, 0, 0);
  return out;
}

// Computes the tight bounding box of differing pixels using pixelmatch's diff mask.
function computeDiffBBox(wantData, gotData, width, height) {
  const mask = new Uint8Array(width * height * 4);
  pixelmatch(wantData, gotData, mask, width, height, { threshold: PIXEL_THRESHOLD, diffMask: true });
  let minX = width;
  let minY = height;
  let maxX = -1;
  let maxY = -1;
  for (let y = 0; y < height; y += 1) {
    const rowOffset = y * width * 4;
    for (let x = 0; x < width; x += 1) {
      if (mask[rowOffset + x * 4 + 3] === 0) continue;
      if (x < minX) minX = x;
      if (x > maxX) maxX = x;
      if (y < minY) minY = y;
      if (y > maxY) maxY = y;
    }
  }
  if (maxX < minX || maxY < minY) return null;
  return { x: minX, y: minY, width: maxX - minX + 1, height: maxY - minY + 1 };
}

function collectLayoutMetrics() {
  const doc = document.documentElement;
  const scrollWidth = doc.scrollWidth;
  const clientWidth = doc.clientWidth;
  const scrollHeight = doc.scrollHeight;
  const landmarks = {};
  for (const selector of ['.topbar', '[role=grid]', '.clue-panel']) {
    const el = document.querySelector(selector);
    if (!el) continue;
    const rect = el.getBoundingClientRect();
    if (rect.width === 0 && rect.height === 0) continue;
    landmarks[selector] = {
      x: Math.round(rect.x),
      y: Math.round(rect.y),
      width: Math.round(rect.width),
      height: Math.round(rect.height),
    };
  }
  return {
    scrollWidth,
    clientWidth,
    horizontalOverflow: scrollWidth > clientWidth,
    scrollHeight,
    landmarks,
  };
}

// Each scenario: a name, a viewport, a colour scheme, the query, and optional steps.
const scenarios = [
  ...[
    ['phone-small-timer', phone, 'light', small, 754],
    ['phone-landscape-large-timer', phoneLandscape, 'light', large, 42],
    ['desktop-small-timer-dark', desktop, 'dark', small, 3725],
  ].map(([name, viewport, scheme, query, seconds]) => ({
    name, viewport, scheme, query, fakeClock: true,
    steps: async (page) => {
      await page.locator('#menu-button').click();
      await page.locator('#menu-settings').click();
      await page.locator('#timer-toggle').check();
      await page.locator('#screen-back').click();
      await page.getByRole('timer').waitFor();
      // Jumping ahead ticks once, which saves a time, then holds the clock. With
      // it held, a saved time read back on reload is the same on every run.
      await page.clock.pauseAt(new Date('2026-01-01T01:00:00Z'));
      await page.waitForFunction(() => localStorage.getItem('zebra.time') !== null);
      await page.evaluate((s) => {
        const [puzzle] = localStorage.getItem('zebra.time').split('|');
        localStorage.setItem('zebra.time', `${puzzle}|${s}`);
      }, seconds);
      await page.reload();
      await page.getByRole('timer').waitFor();
      // Half a second lets the clue dock lay out its pages, short of the next tick.
      await page.clock.runFor(500);
      await page.locator('.clue[data-cur]').first().waitFor();
    },
  })),
  { name: 'phone-small-light', viewport: phone, scheme: 'light', query: small },
  { name: 'phone-small-dark', viewport: phone, scheme: 'dark', query: small },
  { name: 'phone-large-light', viewport: phone, scheme: 'light', query: large },
  { name: 'phone-landscape-large-light', viewport: phoneLandscape, scheme: 'light', query: large },
  { name: 'desktop-large-light', viewport: desktop, scheme: 'light', query: large },
  { name: 'desktop-large-dark', viewport: desktop, scheme: 'dark', query: large },
  { name: 'desktop-small-light', viewport: desktop, scheme: 'light', query: small },
  { name: 'desktop-small-dark', viewport: desktop, scheme: 'dark', query: small },
  {
    name: 'phone-small-popover', viewport: phone, scheme: 'light', query: small,
    steps: async (page) => { await page.locator('.cand[data-status=candidate]').first().click(); await page.waitForSelector('#pop-primary'); },
  },
  ...[
    { name: 'phone-large-try-path', viewport: phone, scheme: 'light' },
    { name: 'desktop-large-try-path-dark', viewport: desktop, scheme: 'dark' },
  ].map((s) => ({
    ...s, query: large,
    steps: async (page) => {
      await page.locator('#trial-start').click();
      await page.locator('.cand[data-status=candidate]').first().click();
      await page.locator('.cell .popover [data-act=hide]').click();
      await page.locator('.clue[data-cur] .clue-btn').first().click();
      await page.locator('#clue-pop-primary').click();
      await page.locator('#trial-start').click();
      await page.waitForSelector('.clue-dock[data-trial=deciding]');
    },
  })),
  {
    name: 'phone-small-clue-lit', viewport: phone, scheme: 'light', query: small,
    steps: async (page) => {
      await page.locator('.clue .clue-btn').first().click();
      // Opening the clue lit it; leaving the popup keeps the highlight.
      await page.waitForFunction(() => document.activeElement?.id === 'clue-pop-primary');
      await page.keyboard.press('Shift+Tab');
      await page.waitForSelector('.clue [role=dialog]', { state: 'detached' });
    },
  },
  // A left-of clue, with the tile that points across the usual corner of the ✎ tried on a path.
  ...[
    { name: 'phone-large-pointed', viewport: phone, scheme: 'light', mark: 'before' },
    { name: 'desktop-large-pointed-dark', viewport: desktop, scheme: 'dark', mark: 'after' },
  ].map(({ name, viewport, scheme, mark }) => ({
    name, viewport, scheme, query: large,
    steps: async (page) => {
      await page.locator('#trial-start').click();
      await page.locator('.clue[data-kind=directional][data-cur] .clue-btn').first().click();
      await page.waitForFunction(() => document.activeElement?.id === 'clue-pop-primary');
      await page.keyboard.press('Shift+Tab');
      await page.waitForSelector('.clue [role=dialog]', { state: 'detached' });
      await page.locator(`.cand[data-mark=${mark}]`).first().click();
      await page.locator('#pop-primary').click();
      await page.waitForSelector(`.cell[data-trial=true] .answer[data-mark=${mark}]`);
    },
  })),
  {
    name: 'phone-small-crossed-out', viewport: phone, scheme: 'light', query: small,
    steps: async (page) => {
      await page.locator('.cand[data-status=candidate]').first().click();
      await page.locator('.popover button').nth(1).click();
      await page.locator('.clue .clue-btn').first().click();
      await page.locator('.clue [role=dialog] button').nth(0).click();
    },
  },
  {
    name: 'phone-small-clue-popup', viewport: phone, scheme: 'light', query: small,
    steps: async (page) => {
      await page.locator('.clue .clue-btn').first().click();
      await page.waitForSelector('#clue-pop-primary');
    },
  },
  ...[['phone-small-help', phone], ['desktop-small-help', desktop]].map(([name, viewport]) => ({
    name, viewport, scheme: 'light', query: small,
    steps: async (page) => {
      await page.locator('#menu-button').click();
      await page.locator('#menu-howto').click();
      await page.waitForSelector('.explain-body');
    },
  })),
  {
    name: 'phone-large-undone', viewport: phone, scheme: 'light', query: large,
    steps: async (page) => {
      // Hide a clue and take it back, on the second page so both arrows show.
      await page.locator('#dock-next').click();
      await page.locator('#dock-previous').waitFor();
      await page.locator('.clue[data-cur] .clue-btn').first().click();
      await page.locator('#clue-pop-primary').click();
      await page.locator('.dock-undo').click();
      await page.locator('.clue[data-undone=true]').waitFor();
      // The notification goes by itself.
      await page.locator('.toast').waitFor({ state: 'detached' });
    },
  },
  {
    name: 'phone-small-menu', viewport: phone, scheme: 'light', query: small,
    steps: async (page) => { await page.locator('#menu-button').click(); await page.waitForSelector('#menu'); },
  },
  {
    name: 'phone-small-settings', viewport: phone, scheme: 'light', query: small,
    steps: async (page) => {
      await page.locator('#menu-button').click();
      await page.locator('#menu-settings').click();
      await page.waitForSelector('#clue-view-words');
    },
  },
  ...[['phone-stats', phone, 'light'], ['desktop-stats-dark', desktop, 'dark']].map(([name, viewport, scheme]) => ({
    name, viewport, scheme, query: '', ready: 'h2',
    steps: async (page) => {
      await page.evaluate((data) => localStorage.setItem('zebra.player', data), playedData);
      await page.reload();
      await page.locator('#menu-button').click();
      await page.locator('#menu-stats').click();
      await page.waitForSelector('#stats-kinds');
    },
  })),
  {
    name: 'phone-confirm', viewport: phone, scheme: 'light', query: '', ready: 'h2',
    steps: async (page) => {
      await page.locator('#menu-button').click();
      await page.locator('#menu-settings').click();
      await page.locator('#erase').click();
      await page.waitForFunction(() => document.activeElement?.id === 'confirm-cancel');
    },
  },
  {
    name: 'desktop-settings-dark', viewport: desktop, scheme: 'dark', query: '', ready: 'h2',
    steps: async (page) => {
      await page.locator('#menu-button').click();
      await page.locator('#menu-settings').click();
      await page.locator('#ts-none').click();
      await page.locator('#tsg-food-all').click();
    },
  },
  {
    name: 'phone-small-words', viewport: phone, scheme: 'light', query: small,
    steps: async (page) => {
      await page.locator('#menu-button').click();
      await page.locator('#menu-settings').click();
      await page.locator('#clue-view-words').click();
      await page.locator('#screen-back').click();
    },
  },
  {
    name: 'phone-small-lost', viewport: phone, scheme: 'light', query: 'c=3&p=4&o=1&failure=loss&seed=11',
    steps: async (page) => {
      // Hide candidates one by one until a hide contradicts the solution.
      for (let i = 0; i < 40 && !(await page.locator('.status-lost').count()); i += 1) {
        await page.locator('.cand[data-status=candidate]').first().click();
        await page.locator('.popover button').nth(1).click();
      }
    },
  },
  {
    name: 'desktop-small-hover', viewport: desktop, scheme: 'light', query: small, keepMouse: true,
    steps: async (page) => { await page.locator('#cell-1-2').hover(); },
  },
  {
    name: 'setup-light', viewport: phone, scheme: 'light', query: '', ready: 'h2',
  },
  {
    name: 'setup-shortage', viewport: phone, scheme: 'light', query: '', ready: 'h2',
    steps: async (page) => {
      await page.locator('#menu-button').click();
      await page.locator('#menu-settings').click();
      await page.locator('#ts-none').click();
      for (const id of ['ungulates', 'herbivores']) await page.locator(`#ts-${id}`).check();
      await page.locator('#screen-back').click();
      await page.waitForSelector('#setup-shortage');
    },
  },
  { name: 'phone-most-categories', viewport: phone, scheme: 'light', query: 'c=41&p=9&o=6&seed=7' },
  { name: 'desktop-many-categories', viewport: desktop, scheme: 'light', query: 'c=24&p=9&o=6&seed=7' },
  {
    name: 'setup-dark', viewport: desktop, scheme: 'dark', query: '', ready: 'h2',
  },
];

fs.rmSync(outDir, { recursive: true, force: true });
fs.mkdirSync(outDir, { recursive: true });
if (update) fs.mkdirSync(baseDir, { recursive: true });

const server = await startServer(site);
const base = `http://127.0.0.1:${server.address().port}`;
const browser = await chromium.launch();
const report = {
  platform: process.platform,
  passed: 0,
  failed: 0,
  updated: 0,
  scenarios: [],
};

for (const s of scenarios) {
  // Reduced motion switches off the hover fade, so shots never catch a transition.
  const context = await browser.newContext({
    viewport: s.viewport, colorScheme: s.scheme, reducedMotion: 'reduce', deviceScaleFactor: 1,
    locale: 'en-US', timezoneId: 'UTC',
  });
  const page = await context.newPage();
  const errors = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  try {
    if (s.fakeClock) await page.clock.install({ time: new Date('2026-01-01T00:00:00Z') });
    await page.goto(`${base}/?${s.query}`);
    await page.waitForSelector(s.ready ?? '[role=grid]');
    await s.steps?.(page);
    // Park the mouse and the focus away from the board so no glow or ring is captured.
    if (!s.keepMouse) await page.mouse.move(0, 0);
    await page.evaluate(() => document.activeElement?.blur?.());
    await page.evaluate(() => document.fonts.ready);
    const layout = await page.evaluate(collectLayoutMetrics);
    const actual = await page.screenshot({ fullPage: true });
    if (errors.length) throw new Error(`page errors: ${errors.join('; ')}`);

    const actualFile = `${s.name}.png`;
    fs.writeFileSync(path.join(outDir, actualFile), actual);
    const got = PNG.sync.read(actual);
    const basePath = path.join(baseDir, actualFile);

    if (update) {
      fs.writeFileSync(basePath, actual);
      report.updated += 1;
      report.scenarios.push({
        name: s.name,
        status: 'updated',
        width: got.width,
        height: got.height,
        actual: actualFile,
        layout,
      });
      console.log(`wrote ${path.relative(here, basePath)}`);
    } else if (!fs.existsSync(basePath)) {
      const message = `no baseline at ${path.relative(here, basePath)} (run with UPDATE=1 on this platform)`;
      report.failed += 1;
      report.scenarios.push({
        name: s.name,
        status: 'missing_baseline',
        width: got.width,
        height: got.height,
        actual: actualFile,
        layout,
        message,
      });
      console.log(`FAIL ${s.name}\n     ${message}`);
    } else {
      const wantBuf = fs.readFileSync(basePath);
      const want = PNG.sync.read(wantBuf);
      const maxW = Math.max(want.width, got.width);
      const maxH = Math.max(want.height, got.height);
      const paddedWant = padPng(want, maxW, maxH);
      const paddedGot = padPng(got, maxW, maxH);
      const diff = new PNG({ width: maxW, height: maxH });
      const count = pixelmatch(paddedWant.data, paddedGot.data, diff.data, maxW, maxH, { threshold: PIXEL_THRESHOLD });
      const share = count / (maxW * maxH);
      const sizeChanged = want.width !== got.width || want.height !== got.height;

      if (sizeChanged || share > MAX_DIFF_SHARE) {
        const diffBBox = count > 0 ? computeDiffBBox(paddedWant.data, paddedGot.data, maxW, maxH) : null;
        const diffFile = `${s.name}.diff.png`;
        const baseFile = `${s.name}.baseline.png`;
        fs.writeFileSync(path.join(outDir, diffFile), PNG.sync.write(diff));
        fs.writeFileSync(path.join(outDir, baseFile), wantBuf);
        const message = sizeChanged
          ? `size changed from ${want.width}x${want.height} to ${got.width}x${got.height} (${count} pixels differ, ${(share * 100).toFixed(2)}%)`
          : `${count} pixels differ (${(share * 100).toFixed(2)}%), see visual/out/${diffFile}`;
        report.failed += 1;
        report.scenarios.push({
          name: s.name,
          status: sizeChanged ? 'size_changed' : 'diff',
          width: got.width,
          height: got.height,
          expectedWidth: want.width,
          expectedHeight: want.height,
          diffPixels: count,
          diffShare: Number(share.toFixed(6)),
          ...(diffBBox ? { diffBBox } : {}),
          actual: actualFile,
          baseline: baseFile,
          diff: diffFile,
          layout,
          message,
        });
        console.log(`FAIL ${s.name}\n     ${message}`);
      } else {
        report.passed += 1;
        report.scenarios.push({
          name: s.name,
          status: 'ok',
          width: got.width,
          height: got.height,
          diffPixels: count,
          diffShare: Number(share.toFixed(6)),
          actual: actualFile,
          layout,
        });
        console.log(`ok   ${s.name}`);
      }
    }
  } catch (e) {
    report.failed += 1;
    report.scenarios.push({
      name: s.name,
      status: 'error',
      message: e.message,
    });
    console.log(`FAIL ${s.name}\n     ${e.message}`);
  } finally {
    await context.close();
  }
}

fs.writeFileSync(path.join(outDir, 'report.json'), `${JSON.stringify(report, null, 2)}\n`);
await browser.close();
server.close();
process.exitCode = report.failed ? 1 : 0;

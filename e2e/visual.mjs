// Visual regression: screenshots of fixed scenarios against committed baselines.
//
//   node visual.mjs             compare; exit 1 on any difference or missing baseline
//   UPDATE=1 node visual.mjs    write the baselines (review the images before committing)
//
// Text and emoji are drawn by the operating system's fonts, so baselines are
// kept per platform: baseline/<platform>/<name>.png. CI (linux) has its own set.
// Actual images and diffs land in out/ (ignored by git; CI uploads them).
import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from 'playwright';
import { PNG } from 'pngjs';
import pixelmatch from 'pixelmatch';

const here = path.dirname(fileURLToPath(import.meta.url));
const site = path.resolve(here, process.env.SITE_DIR ?? '../result');
const update = process.env.UPDATE === '1';
const baseDir = path.join(here, 'visual', 'baseline', process.platform);
const outDir = path.join(here, 'visual', 'out');
// A pixel counts as different past this colour distance (0 to 1), and a shot
// fails when more than this share of its pixels differ.
const PIXEL_THRESHOLD = 0.1;
const MAX_DIFF_SHARE = 0.001;

const types = {
  '.html': 'text/html',
  '.js': 'text/javascript',
  '.css': 'text/css',
  '.wasm': 'application/wasm',
  '.svg': 'image/svg+xml',
  '.webmanifest': 'application/manifest+json',
};
function serve() {
  const server = http.createServer((req, res) => {
    const rel = new URL(req.url, 'http://x').pathname;
    const file = path.resolve(site, `.${rel === '/' ? '/index.html' : rel}`);
    // Refuse any path that leaves the site directory.
    if (!file.startsWith(site + path.sep)) { res.writeHead(403); res.end(); return; }
    fs.readFile(file, (err, data) => {
      if (err) { res.writeHead(404); res.end(); return; }
      res.writeHead(200, { 'content-type': types[path.extname(file)] ?? 'application/octet-stream' });
      res.end(data);
    });
  });
  return new Promise((resolve) => server.listen(0, '127.0.0.1', () => resolve(server)));
}

const small = 'c=3&p=4&o=1&seed=11';
const large = 'c=6&p=6&o=4&seed=7';
const phone = { width: 390, height: 844 };
const desktop = { width: 1280, height: 800 };

// Each scenario: a name, a viewport, a colour scheme, the query, and optional steps.
const scenarios = [
  { name: 'phone-small-light', viewport: phone, scheme: 'light', query: small },
  { name: 'phone-small-dark', viewport: phone, scheme: 'dark', query: small },
  { name: 'phone-large-light', viewport: phone, scheme: 'light', query: large },
  { name: 'desktop-small-light', viewport: desktop, scheme: 'light', query: small },
  { name: 'desktop-small-dark', viewport: desktop, scheme: 'dark', query: small },
  {
    name: 'phone-small-popover', viewport: phone, scheme: 'light', query: small,
    steps: async (page) => { await page.locator('#cand-0-0-0').click(); await page.waitForSelector('#pop-primary'); },
  },
  {
    name: 'phone-small-clue-lit', viewport: phone, scheme: 'light', query: small,
    steps: async (page) => {
      await page.locator('.clue .clue-btn').first().click();
      await page.locator('.clue [role=dialog] button').nth(1).click();
    },
  },
  {
    name: 'phone-small-crossed-out', viewport: phone, scheme: 'light', query: small,
    steps: async (page) => {
      await page.locator('#cand-0-0-0').click();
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
    name: 'setup-dark', viewport: desktop, scheme: 'dark', query: '', ready: 'h2',
  },
];

fs.mkdirSync(outDir, { recursive: true });
if (update) fs.mkdirSync(baseDir, { recursive: true });
const server = await serve();
const base = `http://127.0.0.1:${server.address().port}`;
const browser = await chromium.launch();
let failed = 0;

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
    await page.goto(`${base}/?${s.query}`);
    await page.waitForSelector(s.ready ?? '[role=grid]');
    await s.steps?.(page);
    // Park the mouse and the focus away from the board so no glow or ring is captured.
    if (!s.keepMouse) await page.mouse.move(0, 0);
    await page.evaluate(() => document.activeElement?.blur?.());
    await page.evaluate(() => document.fonts.ready);
    const actual = await page.screenshot({ fullPage: true });
    if (errors.length) throw new Error(`page errors: ${errors.join('; ')}`);
    fs.writeFileSync(path.join(outDir, `${s.name}.png`), actual);
    const basePath = path.join(baseDir, `${s.name}.png`);
    if (update) {
      fs.writeFileSync(basePath, actual);
      console.log(`wrote ${path.relative(here, basePath)}`);
    } else if (!fs.existsSync(basePath)) {
      throw new Error(`no baseline at ${path.relative(here, basePath)} (run with UPDATE=1 on this platform)`);
    } else {
      const want = PNG.sync.read(fs.readFileSync(basePath));
      const got = PNG.sync.read(actual);
      if (want.width !== got.width || want.height !== got.height) {
        throw new Error(`size changed from ${want.width}x${want.height} to ${got.width}x${got.height}`);
      }
      const diff = new PNG({ width: got.width, height: got.height });
      const count = pixelmatch(want.data, got.data, diff.data, got.width, got.height, { threshold: PIXEL_THRESHOLD });
      const share = count / (got.width * got.height);
      if (share > MAX_DIFF_SHARE) {
        fs.writeFileSync(path.join(outDir, `${s.name}.diff.png`), PNG.sync.write(diff));
        throw new Error(`${count} pixels differ (${(share * 100).toFixed(2)}%), see visual/out/${s.name}.diff.png`);
      }
      console.log(`ok   ${s.name}`);
    }
  } catch (e) {
    failed += 1;
    console.log(`FAIL ${s.name}\n     ${e.message}`);
  } finally {
    await context.close();
  }
}
await browser.close();
server.close();
process.exitCode = failed ? 1 : 0;

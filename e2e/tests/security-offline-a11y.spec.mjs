import assert from 'node:assert/strict';
import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import AxeBuilder from '@axe-core/playwright';
import {
  choose,
  chooseLanguage,
  closeScreen,
  openClueExplanation,
  openSettings,
  openStats,
  settings,
  solve,
  test,
} from './fixtures.mjs';

test('the page works under its Content Security Policy and talks only to its own server', async ({ page, baseURL }) => {
  const violations = [];
  const foreign = [];
  await page.addInitScript(() => {
    window.__csp = [];
    document.addEventListener('securitypolicyviolation', (e) => window.__csp.push(`${e.violatedDirective} ${e.blockedURI}`));
  });
  page.on('console', (m) => { if (/Content Security Policy|Refused to/.test(m.text())) violations.push(m.text()); });
  page.on('request', (r) => {
    const url = new URL(r.url());
    if (!['data:', 'blob:'].includes(url.protocol) && url.origin !== new URL(baseURL).origin) foreign.push(r.url());
  });
  const csp = (await (await page.request.get('/index.html')).text()).match(/Content-Security-Policy"\s+content="([^"]+)"/);
  if (!csp) return; // the development build has no policy; only the real site is checked
  await page.goto(`/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  await page.locator('[data-state=open] button.cand[data-status=candidate]').first().click();
  await page.locator('#pop-primary').click();
  await chooseLanguage(page, 'Español');
  await openClueExplanation(page);
  await page.goto('/');
  await openSettings(page);
  assert.deepEqual(await page.evaluate(() => window.__csp), []);
  assert.deepEqual(violations, []);
  assert.deepEqual(foreign, []);
});

test('after one visit the game reloads and plays offline', async ({ page, context }) => {
  const probe = await page.request.get('/sw.js');
  if (!probe.ok()) return; // the development build has no service worker
  await page.goto('/');
  await page.getByRole('heading', { name: 'New puzzle' }).waitFor();
  // Wait for the worker to take over and fill its versioned shell + asset caches.
  await page.waitForFunction(async () => {
    const reg = await navigator.serviceWorker.ready;
    const keys = await caches.keys();
    let total = 0;
    for (const key of keys) {
      if (key.startsWith('zebra-')) {
        total += (await (await caches.open(key)).keys()).length;
      }
    }
    return Boolean(reg.active)
      && keys.some((k) => k.startsWith('zebra-shell-'))
      && keys.includes('zebra-assets')
      && total >= 8;
  });
  await page.reload();
  await page.waitForFunction(() => navigator.serviceWorker.controller !== null);
  await context.setOffline(true);
  // Export works with no network at all.
  await page.goto('/');
  await openSettings(page);
  assert.match(await page.locator('#download').getAttribute('href'), /^data:application\/json/);
  await page.goto(`/?${settings}&failure=warning`);
  await page.waitForSelector('[role=grid]');
  await page.locator('[data-state=open] button.cand[data-status=candidate]').first().click();
  await page.locator('#pop-primary').click();
  await page.locator('.announcer p').first().waitFor();
  await page.goto('/');
  await page.getByRole('heading', { name: 'New puzzle' }).waitFor();
  await context.setOffline(false);
});

test('repeat reloads fetch only the navigation network-first and serve hashed assets from cache', async ({ page }) => {
  const probe = await page.request.get('/sw.js');
  if (!probe.ok()) return; // the development build has no service worker
  const here = path.dirname(fileURLToPath(import.meta.url));
  const builtDir = path.resolve(here, process.env.SITE_DIR ?? '../../result');
  if (!fs.existsSync(path.join(builtDir, 'index.html'))) return;

  const mime = {
    '.html': 'text/html; charset=utf-8',
    '.js': 'text/javascript; charset=utf-8',
    '.css': 'text/css; charset=utf-8',
    '.wasm': 'application/wasm',
    '.svg': 'image/svg+xml',
    '.webmanifest': 'application/manifest+json',
  };
  const hits = [];
  let deployMarker = null;
  const server = http.createServer((req, res) => {
    const pathname = new URL(req.url ?? '/', 'http://127.0.0.1').pathname;
    hits.push(pathname);
    const file = path.resolve(builtDir, `.${pathname === '/' ? '/index.html' : pathname}`);
    if (file !== builtDir && !file.startsWith(builtDir + path.sep)) {
      res.writeHead(403);
      res.end();
      return;
    }
    fs.readFile(file, (err, data) => {
      if (err) {
        res.writeHead(404);
        res.end();
        return;
      }
      const ext = path.extname(file);
      let body = data;
      if (ext === '.html' && deployMarker) {
        body = Buffer.from(
          data.toString('utf8').replace('</head>', `  <meta name="x-deploy-test" content="${deployMarker}" />\n  </head>`),
        );
      }
      res.writeHead(200, { 'content-type': mime[ext] ?? 'application/octet-stream' });
      res.end(body);
    });
  });
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  const origin = `http://127.0.0.1:${server.address().port}`;
  try {
    await page.goto(`${origin}/`);
    await page.getByRole('heading', { name: 'New puzzle' }).waitFor();
    await page.waitForFunction(async () => {
      const reg = await navigator.serviceWorker.ready;
      const keys = await caches.keys();
      return Boolean(reg.active) && keys.includes('zebra-assets');
    });
    // First reload attaches the newly active worker as controller.
    await page.reload();
    await page.waitForFunction(() => navigator.serviceWorker.controller !== null);
    await page.getByRole('heading', { name: 'New puzzle' }).waitFor();

    // Controlled online reload: navigation checks network, hashed assets hit cache.
    hits.length = 0;
    await page.reload();
    await page.getByRole('heading', { name: 'New puzzle' }).waitFor();
    assert.ok(hits.includes('/'), `expected navigation request on reload, got: ${JSON.stringify(hits)}`);
    const assetHits = hits.filter((p) => p.startsWith('/assets/'));
    assert.deepEqual(assetHits, [], `hashed assets should serve from SW cache, got: ${JSON.stringify(assetHits)}`);

    // Simulated new deploy: the very next reload receives the updated index.html immediately.
    deployMarker = 'v2';
    hits.length = 0;
    await page.reload();
    await page.getByRole('heading', { name: 'New puzzle' }).waitFor();
    const marker = await page.evaluate(
      () => document.querySelector('meta[name="x-deploy-test"]')?.getAttribute('content') ?? null,
    );
    assert.equal(marker, 'v2', 'reload should receive the latest index.html immediately');
    assert.deepEqual(
      hits.filter((p) => p.startsWith('/assets/')),
      [],
      'unchanged hashed assets stay cached across an HTML-only deploy',
    );
  } finally {
    await new Promise((resolve) => server.close(resolve));
  }
});

test('the shell serves manifest and favicon, applies the saved theme before wasm boots, and clears the loading indicator', async ({ page }) => {
  const probe = await page.request.get('/sw.js');
  if (!probe.ok()) return; // the development build has no static shell
  const manifestRes = await page.request.get('/manifest.webmanifest');
  assert.equal(manifestRes.status(), 200);
  const manifest = await manifestRes.json();
  assert.equal(manifest.display, 'standalone');
  assert.equal(manifest.start_url, './');
  const iconRes = await page.request.get('/favicon.svg');
  assert.equal(iconRes.status(), 200);

  // Save dark theme under a light OS preference, then stall wasm on reload to
  // verify pre-boot theme application and the initial loading indicator.
  await page.emulateMedia({ colorScheme: 'light' });
  await page.goto('/');
  await page.getByRole('heading', { name: 'New puzzle' }).waitFor();

  const shellMeta = await page.evaluate(() => {
    const desc = document.querySelector('meta[name="description"]')?.getAttribute('content') ?? '';
    const modulePreload = document.querySelector('link[rel="modulepreload"][href^="assets/zebra-web."][href$=".js"]');
    const wasmPreload = document.querySelector('link[rel="preload"][href^="assets/zebra-web_bg."][href$=".wasm"][as="fetch"]');
    const resources = performance.getEntriesByType('resource').map((r) => r.name);
    return {
      desc: desc.trim(),
      hasModulePreload: Boolean(modulePreload),
      hasWasmPreload: Boolean(wasmPreload && wasmPreload.hasAttribute('crossorigin')),
      jsCount: resources.filter((n) => /\/assets\/zebra-web\.[0-9a-f]{12}\.js$/.test(n)).length,
      wasmCount: resources.filter((n) => /\/assets\/zebra-web_bg\.[0-9a-f]{12}\.wasm$/.test(n)).length,
    };
  });
  assert.ok(shellMeta.desc.length > 0, 'index.html should include a meta description');
  assert.equal(shellMeta.hasModulePreload, true, 'index.html should modulepreload hashed zebra-web.js');
  assert.equal(shellMeta.hasWasmPreload, true, 'index.html should preload hashed zebra-web_bg.wasm with crossorigin');
  assert.equal(shellMeta.jsCount, 1, 'zebra-web.js should be fetched once (reusing modulepreload)');
  assert.equal(shellMeta.wasmCount, 1, 'zebra-web_bg.wasm should be fetched once (reusing preload)');

  await openSettings(page);
  await page.selectOption('#theme', 'dark');
  await closeScreen(page);
  // Unregister any service worker installed during the first load so the next
  // navigation fetches zebra-web_bg.wasm through page.route() instead of SW cache.
  await page.evaluate(async () => {
    if ('serviceWorker' in navigator) {
      const regs = await navigator.serviceWorker.getRegistrations();
      await Promise.all(regs.map((r) => r.unregister()));
    }
  });

  let releaseWasm;
  const wasmHeld = new Promise((resolve) => {
    releaseWasm = resolve;
  });
  await page.route('**/zebra-web_bg*.wasm', async (route) => {
    await wasmHeld;
    await route.continue();
  });
  await page.goto('/', { waitUntil: 'domcontentloaded' });
  assert.equal(await page.evaluate(() => document.documentElement.dataset.theme), 'dark');
  assert.deepEqual(
    await page.evaluate(() => {
      const metas = [...document.querySelectorAll('meta[name="theme-color"][data-scheme]')];
      return Object.fromEntries(metas.map((m) => [m.dataset.scheme, m.getAttribute('media')]));
    }),
    { light: 'not all', dark: 'all' },
    'start.js should sync theme-color media attributes before wasm loads',
  );
  assert.equal(await page.locator('#boot-loading').isVisible(), true);
  releaseWasm();
  await page.getByRole('heading', { name: 'New puzzle' }).waitFor();
  assert.equal(await page.locator('#boot-loading').count(), 0);
  await page.unroute('**/zebra-web_bg*.wasm');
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

for (const [theme, lang] of [
  ['light', 'English'],
  ['dark', 'Español'],
  ['light', 'Français'],
  ['dark', 'Deutsch'],
  ['light', 'Português'],
  ['dark', 'Русский'],
]) {
  test(`an automated accessibility audit passes in ${theme} mode (${lang})`, async ({ page }) => {
    await page.goto('/');
    await page.getByRole('heading', { name: /puzzle|rompecabezas|rätsel|quebra|головоломка/i, level: 2 }).waitFor();
    await openSettings(page);
    await page.selectOption('#theme', theme);
    await page.locator('#lang').selectOption({ label: lang });
    await audit(page, `settings (${theme}, ${lang})`);
    await closeScreen(page);
    await page.locator('#menu-button').click();
    await page.locator('#menu').waitFor();
    await audit(page, `menu open (${theme}, ${lang})`);
    await page.keyboard.press('Escape');
    await audit(page, `setup (${theme}, ${lang})`);
    await page.locator('#feedback-button').click();
    await page.locator('#feedback-notes').waitFor();
    await audit(page, `feedback dialog (${theme}, ${lang})`);
    await page.keyboard.press('Escape');
    await page.locator('[role=dialog]').waitFor({ state: 'detached' });
    await openStats(page);
    await audit(page, `stats with nothing finished (${theme}, ${lang})`);
    await page.locator('#stats-settings').click();
    await page.locator('#erase').click();
    await page.locator('[role=dialog]').waitFor();
    await audit(page, `asking before erasing (${theme}, ${lang})`);
    await page.goto(`/?${settings}&failure=warning`);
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
    await page.goto('/?help=1');
    await page.locator('.explain-body').first().waitFor();
    await audit(page, `help page (${theme}, ${lang})`);
  });
}

test('an automated accessibility audit finds nothing on Won and Lost states in both themes', async ({ page }) => {
  for (const theme of ['light', 'dark']) {
    await page.goto('/');
    await page.evaluate(() => localStorage.clear());
    await page.getByRole('heading', { name: 'New puzzle', level: 2 }).waitFor();
    await openSettings(page);
    await page.selectOption('#theme', theme);
    await closeScreen(page);

    // Won state
    await page.goto(`/?${settings}&failure=warning`);
    await page.waitForSelector('[role=grid]');
    await solve(page);
    await page.locator('.status-won').waitFor();
    await page.waitForFunction(() => {
      const toast = document.querySelector('.toast');
      return !toast || Number(getComputedStyle(toast).opacity) === 1;
    });
    await audit(page, `won state (${theme})`);
    await openStats(page);
    await audit(page, `stats (${theme})`);

    // Lost state
    await page.evaluate(() => localStorage.removeItem('zebra.moves'));
    await page.goto(`/?${settings}&failure=loss`);
    await page.waitForSelector('[role=grid]');
    for (let i = 0; i < 40 && !(await page.locator('.status-lost').count()); i += 1) {
      await choose(page, page.locator('[data-state=open] button.cand[data-status=candidate]').first());
    }
    await page.locator('.status-lost').waitFor();
    await page.locator('.toast .toast-new').waitFor();
    await page.waitForFunction(() => {
      const toast = document.querySelector('.toast');
      return !toast || Number(getComputedStyle(toast).opacity) === 1;
    });
    await audit(page, `lost state (${theme})`);
  }
});

test('a 6-category shapes-only board mounts one shared SVG defs block with zero duplicate ids and passes axe-core in both themes', async ({ page }) => {
  for (const theme of ['light', 'dark']) {
    await page.goto('/');
    await page.evaluate(() => localStorage.clear());
    await page.getByRole('heading', { name: 'New puzzle', level: 2 }).waitFor();
    await openSettings(page);
    await page.selectOption('#theme', theme);
    await page.locator('#ts-none').click();
    await page.locator('#ts-shapes').check();
    await closeScreen(page);

    await page.goto('/?c=6&p=9&o=3&seed=7');
    await page.waitForSelector('[role=grid]');
    await page.locator('.clue[data-cur]').first().waitFor();

    const dom = await page.evaluate(() => {
      const idCounts = new Map();
      for (const el of document.querySelectorAll('[id]')) {
        idCounts.set(el.id, (idCounts.get(el.id) ?? 0) + 1);
      }
      return {
        defsCount: document.querySelectorAll('svg.shape-defs').length,
        patternIds: [...document.querySelectorAll('svg.shape-defs pattern[id]')].map((p) => p.id).sort(),
        shapeCount: document.querySelectorAll('svg.shape').length,
        duplicateIds: [...idCounts.entries()].filter(([, n]) => n > 1),
      };
    });
    assert.equal(dom.defsCount, 1);
    assert.deepEqual(dom.patternIds, [
      'shape-pat-check',
      'shape-pat-diag',
      'shape-pat-half',
      'shape-pat-horiz',
    ]);
    assert.ok(dom.shapeCount > 100);
    assert.deepEqual(dom.duplicateIds, []);
    await audit(page, `6-category shapes board (${theme})`);
  }
});

test('a 6-category shapes-only board preserves non-color patterns and passes axe-core under forced-colors: active', async ({ page }) => {
  await page.emulateMedia({ forcedColors: 'active' });
  await page.goto('/');
  await page.evaluate(() => localStorage.clear());
  await page.getByRole('heading', { name: 'New puzzle', level: 2 }).waitFor();
  await openSettings(page);
  await page.locator('#ts-none').click();
  await page.locator('#ts-shapes').check();
  await closeScreen(page);

  await page.goto('/?c=6&p=9&o=3&seed=7');
  await page.waitForSelector('[role=grid]');
  await page.locator('.clue[data-cur]').first().waitFor();

  const state = await page.evaluate(() => {
    const forced = window.matchMedia('(forced-colors: active)').matches;
    const defs = document.querySelector('svg.shape-defs');
    const patCut = document.querySelector('svg.shape-defs .pat-cut');
    const blue = document.querySelector('svg.shape.blue');
    const yellow = document.querySelector('svg.shape.yellow');
    const hole = document.querySelector('svg.shape.yellow .shape-hole');
    const patternSpecs = [
      ['red', 'shape-pat-check'],
      ['green', 'shape-pat-diag'],
      ['orange', 'shape-pat-half'],
      ['purple', 'shape-pat-horiz'],
    ];
    const patterns = patternSpecs.map(([color, id]) => {
      const el = document.querySelector(`svg.shape.${color} .shape-pat`);
      return {
        color,
        attr: el?.getAttribute('fill') ?? null,
        computed: el ? getComputedStyle(el).fill : null,
        expectedId: id,
      };
    });
    return {
      forced,
      defsAdjust: defs ? getComputedStyle(defs).forcedColorAdjust : null,
      shapeAdjust: blue ? getComputedStyle(blue).forcedColorAdjust : null,
      blueFill: blue ? getComputedStyle(blue).fill : null,
      yellowFill: yellow ? getComputedStyle(yellow).fill : null,
      holeFill: hole ? getComputedStyle(hole).fill : null,
      patCutFill: patCut ? getComputedStyle(patCut).fill : null,
      patterns,
    };
  });

  assert.equal(state.forced, true, 'forced-colors: active media query should match');
  assert.equal(state.defsAdjust, 'none', 'svg.shape-defs must opt out of forced-color overrides');
  assert.equal(state.shapeAdjust, 'none', 'svg.shape must opt out of forced-color overrides');
  assert.ok(state.blueFill && state.holeFill && state.patCutFill);
  assert.equal(state.blueFill, state.yellowFill, 'base shapes use CanvasText in forced-colors mode');
  assert.equal(state.holeFill, state.patCutFill, 'cutouts and pattern cuts use Canvas in forced-colors mode');
  assert.notEqual(state.holeFill, state.yellowFill, 'hollow cutout must contrast with CanvasText shape fill');
  for (const p of state.patterns) {
    assert.equal(p.attr, `url(#${p.expectedId})`, `${p.color} pattern fill attribute`);
    assert.match(p.computed ?? '', new RegExp(`url\\(.*#${p.expectedId}`), `${p.color} computed fill keeps SVG pattern`);
  }
  await audit(page, '6-category shapes board (forced-colors: active)');
});

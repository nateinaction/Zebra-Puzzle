// Browser WASM performance harness against the built site (../result) or BASE_URL.
//
// Measures boot (module load + WASM init + first paint), locale switching,
// URL and in-app puzzle generation (5x6, 6x6, 6x8), move rendering, and
// saved-move replay on reload using User Timing (performance.mark / measure).
//
// Usage:
//   npm run perf                                  # 5 runs per scenario against ../result
//   node perf.mjs --runs 3                        # fewer runs
//   node perf.mjs --cpu-throttle 4                # 4x CPU slowdown via CDP
//   node perf.mjs --network slow4g                # Slow 4G network via CDP (none|4g|slow4g|slow3g)
//   node perf.mjs --mobile                        # 4x CPU + Slow 4G + 390x844 mobile viewport
//   node perf.mjs --json                          # print JSON report to stdout
//   node perf.mjs --out out/perf-report.json      # custom JSON output path
//   BASE_URL=http://127.0.0.1:8080 npm run perf
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from '@playwright/test';
import { startServer } from './serve.mjs';

const here = path.dirname(fileURLToPath(import.meta.url));
const siteDir = path.resolve(here, process.env.SITE_DIR ?? '../result');
const DEFAULT_RUNS = 5;
const MAX_RUNS = 20;
const MAX_CPU_THROTTLE = 20;
const DESKTOP_VIEWPORT = { width: 1280, height: 800 };
const MOBILE_VIEWPORT = { width: 390, height: 844 };

const NETWORK_PRESETS = {
  none: null,
  '4g': {
    offline: false,
    latency: 70,
    downloadThroughput: Math.floor((4 * 1024 * 1024) / 8),
    uploadThroughput: Math.floor((3 * 1024 * 1024) / 8),
  },
  slow4g: {
    offline: false,
    latency: 150,
    downloadThroughput: Math.floor((1.6 * 1024 * 1024) / 8),
    uploadThroughput: Math.floor((750 * 1024) / 8),
  },
  slow3g: {
    offline: false,
    latency: 400,
    downloadThroughput: Math.floor((400 * 1024) / 8),
    uploadThroughput: Math.floor((400 * 1024) / 8),
  },
};

const GENERATE_CASES = [
  { id: '5x6', c: 5, p: 6, o: 5, seed: '11' },
  { id: '6x6', c: 6, p: 6, o: 6, seed: '7' },
  { id: '6x8', c: 6, p: 8, o: 9, seed: '7' },
  { id: '8x8', c: 8, p: 8, o: 12, seed: '7' },
];

const LOCALE_LABELS = ['Español', 'Deutsch', 'Русский', 'Français', 'Português', 'English'];
const MOVE_SAMPLES = 8;

function parseArgs(argv) {
  let runs = Number(process.env.PERF_RUNS ?? DEFAULT_RUNS);
  let outPath = process.env.PERF_OUT ?? path.join(here, 'out', 'perf-report.json');
  let jsonStdout = false;
  let mobile = false;
  let cpuThrottle = null;
  let network = null;
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === '--json') {
      jsonStdout = true;
    } else if (arg === '--mobile') {
      mobile = true;
    } else if (arg === '--runs' && argv[i + 1]) {
      runs = Number(argv[i + 1]);
      i += 1;
    } else if (arg.startsWith('--runs=')) {
      runs = Number(arg.slice('--runs='.length));
    } else if (arg === '--cpu-throttle' && argv[i + 1]) {
      cpuThrottle = Number(argv[i + 1]);
      i += 1;
    } else if (arg.startsWith('--cpu-throttle=')) {
      cpuThrottle = Number(arg.slice('--cpu-throttle='.length));
    } else if (arg === '--network' && argv[i + 1]) {
      network = argv[i + 1];
      i += 1;
    } else if (arg.startsWith('--network=')) {
      network = arg.slice('--network='.length);
    } else if (arg === '--out' && argv[i + 1]) {
      outPath = path.resolve(argv[i + 1]);
      i += 1;
    } else if (arg.startsWith('--out=')) {
      outPath = path.resolve(arg.slice('--out='.length));
    }
  }
  if (!Number.isFinite(runs) || runs < 1) runs = DEFAULT_RUNS;
  runs = Math.min(Math.floor(runs), MAX_RUNS);

  const effectiveCpu = cpuThrottle ?? (mobile ? 4 : 1);
  const clampedCpu =
    Number.isFinite(effectiveCpu) && effectiveCpu >= 1
      ? Math.min(effectiveCpu, MAX_CPU_THROTTLE)
      : 1;
  const effectiveNetwork = network ?? (mobile ? 'slow4g' : 'none');
  if (!Object.hasOwn(NETWORK_PRESETS, effectiveNetwork)) {
    throw new Error(
      `Unknown --network preset ${JSON.stringify(effectiveNetwork)} (expected one of: ${Object.keys(NETWORK_PRESETS).join(', ')})`,
    );
  }
  const viewport = mobile ? MOBILE_VIEWPORT : DESKTOP_VIEWPORT;
  return {
    runs,
    outPath,
    jsonStdout,
    profile: {
      mobile,
      cpuThrottle: clampedCpu,
      network: effectiveNetwork,
      viewport,
    },
  };
}

function round2(value) {
  return Math.round(value * 100) / 100;
}

function percentile(sorted, pct) {
  if (sorted.length === 0) return 0;
  const rank = Math.ceil((sorted.length * pct) / 100);
  const idx = Math.max(0, Math.min(sorted.length - 1, rank - 1));
  return sorted[idx];
}

function summarize(samples) {
  const sorted = [...samples].sort((a, b) => a - b);
  const total = sorted.reduce((acc, v) => acc + v, 0);
  return {
    samples: samples.map(round2),
    n: sorted.length,
    min_ms: round2(sorted[0] ?? 0),
    p50_ms: round2(percentile(sorted, 50)),
    p95_ms: round2(percentile(sorted, 95)),
    max_ms: round2(sorted[sorted.length - 1] ?? 0),
    mean_ms: round2(sorted.length > 0 ? total / sorted.length : 0),
  };
}

function pushSample(bucket, key, value) {
  if (typeof value !== 'number' || !Number.isFinite(value) || value < 0) return;
  if (!bucket.has(key)) bucket.set(key, []);
  bucket.get(key).push(value);
}

async function waitForPaint(page) {
  await page.evaluate(
    () => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))),
  );
}

async function readNamedMeasures(page, names) {
  return page.evaluate((wanted) => {
    const out = {};
    const entries = performance.getEntriesByType('measure');
    for (const name of wanted) {
      const matching = entries.filter((e) => e.name === name);
      if (matching.length > 0) {
        out[name] = matching[matching.length - 1].duration;
      }
    }
    return out;
  }, names);
}

async function newCleanContext(browser, profile) {
  return browser.newContext({
    viewport: profile.viewport,
    serviceWorkers: 'block',
  });
}

async function newEmulatedPage(context, profile) {
  const page = await context.newPage();
  const net = NETWORK_PRESETS[profile.network];
  if (profile.cpuThrottle > 1 || net) {
    const cdp = await context.newCDPSession(page);
    if (profile.cpuThrottle > 1) {
      await cdp.send('Emulation.setCPUThrottlingRate', { rate: profile.cpuThrottle });
    }
    if (net) {
      await cdp.send('Network.enable');
      await cdp.send('Network.emulateNetworkConditions', net);
    }
  }
  return page;
}

async function measureColdBoot(browser, baseURL, runs, profile, samples) {
  for (let i = 0; i < runs; i += 1) {
    const context = await newCleanContext(browser, profile);
    const page = await newEmulatedPage(context, profile);
    try {
      await page.goto(`${baseURL}/`, { waitUntil: 'domcontentloaded' });
      await page.getByRole('heading', { name: 'New puzzle', level: 2 }).waitFor();
      await waitForPaint(page);
      const totalMs = await page.evaluate(() => {
        performance.mark('perf:boot-setup-end');
        const m = performance.measure('perf:boot-setup', undefined, 'perf:boot-setup-end');
        return m.duration;
      });
      pushSample(samples, 'boot/setup-e2e', totalMs);
      const internal = await readNamedMeasures(page, [
        'zebra:module-load',
        'zebra:wasm-init',
        'zebra:boot',
        'zebra:texts-load',
      ]);
      for (const [k, v] of Object.entries(internal)) {
        pushSample(samples, `boot/${k.replace('zebra:', '')}`, v);
      }
    } finally {
      await context.close();
    }
  }
}

async function measureUrlGeneration(browser, baseURL, runs, profile, samples) {
  for (const cfg of GENERATE_CASES) {
    const url = `${baseURL}/?c=${cfg.c}&p=${cfg.p}&o=${cfg.o}&seed=${cfg.seed}&failure=warning`;
    for (let i = 0; i < runs; i += 1) {
      const context = await newCleanContext(browser, profile);
      const page = await newEmulatedPage(context, profile);
      try {
        await page.goto(url, { waitUntil: 'domcontentloaded' });
        await page.waitForSelector('[role=grid]');
        await waitForPaint(page);
        const totalMs = await page.evaluate((id) => {
          const endMark = `perf:url-${id}-end`;
          performance.mark(endMark);
          const m = performance.measure(`perf:url-${id}`, undefined, endMark);
          return m.duration;
        }, cfg.id);
        pushSample(samples, `generate/url/${cfg.id}`, totalMs);
        const internal = await readNamedMeasures(page, ['zebra:generate']);
        if (typeof internal['zebra:generate'] === 'number') {
          pushSample(samples, `generate/wasm/${cfg.id}`, internal['zebra:generate']);
        }
      } finally {
        await context.close();
      }
    }
  }
}

async function measureInAppGeneration(browser, baseURL, runs, profile, samples) {
  const context = await newCleanContext(browser, profile);
  const page = await newEmulatedPage(context, profile);
  try {
    await page.goto(`${baseURL}/`, { waitUntil: 'domcontentloaded' });
    await page.getByRole('heading', { name: 'New puzzle', level: 2 }).waitFor();

    for (const cfg of GENERATE_CASES) {
      for (let i = 0; i < runs; i += 1) {
        if ((await page.locator('#categories').count()) === 0) {
          await page.goto(`${baseURL}/`, { waitUntil: 'domcontentloaded' });
          await page.getByRole('heading', { name: 'New puzzle', level: 2 }).waitFor();
        }
        await page.fill('#categories', String(cfg.c));
        await page.fill('#positions', String(cfg.p));
        await page.fill('#open', String(cfg.o));
        const tag = `${cfg.id}-${i}`;
        await page.evaluate((t) => performance.mark(`perf:inapp-start:${t}`), tag);
        await page.getByRole('button', { name: 'Start' }).click();
        await page.waitForSelector('[role=grid]');
        await waitForPaint(page);
        const durationMs = await page.evaluate((t) => {
          const end = `perf:inapp-end:${t}`;
          performance.mark(end);
          const m = performance.measure(`perf:inapp:${t}`, `perf:inapp-start:${t}`, end);
          return m.duration;
        }, tag);
        pushSample(samples, `generate/in-app/${cfg.id}`, durationMs);
        // Return to setup cleanly via top bar or direct navigation.
        await page.goto(`${baseURL}/`, { waitUntil: 'domcontentloaded' });
        await page.getByRole('heading', { name: 'New puzzle', level: 2 }).waitFor();
      }
    }
  } finally {
    await context.close();
  }
}

async function measureLocaleSwitch(browser, baseURL, runs, profile, samples) {
  const context = await newCleanContext(browser, profile);
  const page = await newEmulatedPage(context, profile);
  try {
    await page.goto(`${baseURL}/?c=5&p=6&o=5&seed=11&failure=warning`, {
      waitUntil: 'domcontentloaded',
    });
    await page.waitForSelector('[role=grid]');
    await waitForPaint(page);

    for (let r = 0; r < runs; r += 1) {
      await page.locator('#menu-button').click();
      await page.locator('#menu-settings').click();
      await page.locator('#lang').waitFor();

      for (const label of LOCALE_LABELS) {
        const tag = `${r}-${label}`;
        await page.evaluate((t) => performance.mark(`perf:locale-start:${t}`), tag);
        await page.locator('#lang').selectOption({ label });
        await waitForPaint(page);
        const switchMs = await page.evaluate((t) => {
          const end = `perf:locale-end:${t}`;
          performance.mark(end);
          const m = performance.measure(`perf:locale:${t}`, `perf:locale-start:${t}`, end);
          return m.duration;
        }, tag);
        pushSample(samples, 'locale/switch', switchMs);
        if (r === 0 && label !== 'English') {
          pushSample(samples, 'locale/switch-cold', switchMs);
        } else {
          pushSample(samples, 'locale/switch-warm', switchMs);
        }
      }

      await page.locator('#screen-back').click();
      await page.waitForSelector('[role=grid]');
    }
  } finally {
    await context.close();
  }
}

async function measureMoveAndReplay(browser, baseURL, runs, profile, samples) {
  const puzzleUrl = `${baseURL}/?c=5&p=6&o=5&seed=11&failure=quiet`;
  for (let r = 0; r < runs; r += 1) {
    const context = await newCleanContext(browser, profile);
    const page = await newEmulatedPage(context, profile);
    try {
      await page.goto(puzzleUrl, { waitUntil: 'domcontentloaded' });
      await page.waitForSelector('[role=grid]');
      await waitForPaint(page);

      // Perform MOVE_SAMPLES hide moves under Quiet mode so every move applies
      // and persists into localStorage (`zebra.moves`) for the replay run.
      for (let m = 0; m < MOVE_SAMPLES; m += 1) {
        const candidate = page
          .locator('[data-state=open] button.cand[data-status=candidate]')
          .first();
        if ((await candidate.count()) === 0) break;
        const tag = `${r}-${m}`;
        await page.evaluate((t) => performance.mark(`perf:move-start:${t}`), tag);
        await candidate.click();
        await page.locator('.popover button').nth(1).click();
        await waitForPaint(page);
        const moveMs = await page.evaluate((t) => {
          const end = `perf:move-end:${t}`;
          performance.mark(end);
          const measure = performance.measure(`perf:move:${t}`, `perf:move-start:${t}`, end);
          return measure.duration;
        }, tag);
        pushSample(samples, 'play/move-render', moveMs);
      }

      const savedMovesLen = await page.evaluate(
        () => (window.localStorage.getItem('zebra.moves') ?? '').length,
      );
      if (savedMovesLen === 0) {
        throw new Error('expected zebra.moves to be saved before measuring replay');
      }

      // Reload the exact same puzzle URL with saved moves in localStorage to measure replay.
      await page.goto(puzzleUrl, { waitUntil: 'domcontentloaded' });
      await page.waitForSelector('[role=grid]');
      await waitForPaint(page);
      const replayMs = await page.evaluate((runIdx) => {
        const end = `perf:replay-end:${runIdx}`;
        performance.mark(end);
        const measure = performance.measure(`perf:replay:${runIdx}`, undefined, end);
        return measure.duration;
      }, r);
      pushSample(samples, 'play/replay-reload', replayMs);

      const internal = await readNamedMeasures(page, ['zebra:hydrate']);
      if (typeof internal['zebra:hydrate'] === 'number') {
        pushSample(samples, 'play/wasm-hydrate', internal['zebra:hydrate']);
      }
    } finally {
      await context.close();
    }
  }
}

function formatTable(metrics) {
  const header = `${'metric'.padEnd(28)} ${'n'.padStart(4)} ${'min(ms)'.padStart(9)} ${'p50(ms)'.padStart(9)} ${'p95(ms)'.padStart(9)} ${'max(ms)'.padStart(9)} ${'mean(ms)'.padStart(9)}`;
  const lines = [header];
  for (const [name, stat] of Object.entries(metrics)) {
    lines.push(
      `${name.padEnd(28)} ${String(stat.n).padStart(4)} ${stat.min_ms.toFixed(2).padStart(9)} ${stat.p50_ms.toFixed(2).padStart(9)} ${stat.p95_ms.toFixed(2).padStart(9)} ${stat.max_ms.toFixed(2).padStart(9)} ${stat.mean_ms.toFixed(2).padStart(9)}`,
    );
  }
  return lines.join('\n');
}

async function main() {
  const { runs, outPath, jsonStdout, profile } = parseArgs(process.argv.slice(2));
  let server = null;
  let baseURL = process.env.BASE_URL;
  if (!baseURL) {
    if (!fs.existsSync(path.join(siteDir, 'index.html'))) {
      console.error(`Built site not found at ${siteDir}. Run \`nix build .#site\` or set BASE_URL.`);
      process.exit(1);
    }
    server = await startServer(siteDir, 0);
    baseURL = `http://127.0.0.1:${server.address().port}`;
  }

  const browser = await chromium.launch();
  const samples = new Map();
  try {
    await measureColdBoot(browser, baseURL, runs, profile, samples);
    await measureLocaleSwitch(browser, baseURL, runs, profile, samples);
    await measureUrlGeneration(browser, baseURL, runs, profile, samples);
    await measureInAppGeneration(browser, baseURL, runs, profile, samples);
    await measureMoveAndReplay(browser, baseURL, runs, profile, samples);
  } finally {
    await browser.close();
    if (server) {
      await new Promise((resolve) => server.close(resolve));
    }
  }

  const metrics = {};
  for (const [key, values] of samples.entries()) {
    metrics[key] = summarize(values);
  }

  const report = {
    timestamp: new Date().toISOString(),
    node: process.version,
    platform: process.platform,
    arch: process.arch,
    baseURL,
    runs,
    profile,
    metrics,
  };

  fs.mkdirSync(path.dirname(outPath), { recursive: true });
  fs.writeFileSync(outPath, `${JSON.stringify(report, null, 2)}\n`, 'utf8');

  if (jsonStdout) {
    console.log(JSON.stringify(report, null, 2));
  } else {
    if (profile.cpuThrottle > 1 || profile.network !== 'none' || profile.mobile) {
      console.log(
        `Profile: cpu=${profile.cpuThrottle}x, network=${profile.network}, viewport=${profile.viewport.width}x${profile.viewport.height}`,
      );
    }
    console.log(formatTable(metrics));
    console.log(`\nWrote ${path.relative(process.cwd(), outPath)}`);
  }
}

await main();

// Mobile Lighthouse audit gate against the built site (../result) or BASE_URL.
//
// Serves the built static site with gzip compression (matching GitHub Pages)
// and runs Lighthouse in mobile emulation using Playwright's cached Chromium.
// Takes the median across N runs to stay resilient to CI runner jitter, writes
// a structured JSON report for the sticky PR comment, and exits non-zero when
// any category or Core Web Vital gate fails.
//
// Usage:
//   npm run lighthouse                                   # 3 mobile runs -> out/lighthouse-report.json
//   node lighthouse.mjs --runs 1                         # faster local smoke check
//   node lighthouse.mjs --out ../ci-out/lighthouse-summary.json
//   BASE_URL=http://127.0.0.1:8080 npm run lighthouse
import fs from 'node:fs';
import net from 'node:net';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from '@playwright/test';
import lighthouse from 'lighthouse';
import { startServer } from './serve.mjs';

const here = path.dirname(fileURLToPath(import.meta.url));
const siteDir = path.resolve(here, process.env.SITE_DIR ?? '../result');
const DEFAULT_RUNS = 3;
const MAX_RUNS = 10;

export const LIGHTHOUSE_GATES = {
  categories: {
    performance: 90,
    accessibility: 100,
    'best-practices': 100,
    seo: 100,
  },
  metrics: {
    // Google's "Good" mobile TBT ceiling (200 ms); 100 ms flaked on shared CI runners at 110 ms (score 97).
    tbtMs: 200,
    cls: 0.01,
  },
};

function parseArgs(argv) {
  let runs = Number(process.env.LIGHTHOUSE_RUNS ?? DEFAULT_RUNS);
  let outPath = process.env.LIGHTHOUSE_OUT ?? path.join(here, 'out', 'lighthouse-report.json');
  let jsonStdout = false;
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === '--json') {
      jsonStdout = true;
    } else if (arg === '--runs' && argv[i + 1]) {
      runs = Number(argv[i + 1]);
      i += 1;
    } else if (arg.startsWith('--runs=')) {
      runs = Number(arg.slice('--runs='.length));
    } else if (arg === '--out' && argv[i + 1]) {
      outPath = path.resolve(argv[i + 1]);
      i += 1;
    } else if (arg.startsWith('--out=')) {
      outPath = path.resolve(arg.slice('--out='.length));
    }
  }
  if (!Number.isFinite(runs) || runs < 1) runs = DEFAULT_RUNS;
  runs = Math.min(Math.floor(runs), MAX_RUNS);
  return { runs, outPath, jsonStdout };
}

function freePort() {
  return new Promise((resolve, reject) => {
    const srv = net.createServer();
    srv.once('error', reject);
    srv.listen(0, '127.0.0.1', () => {
      const { port } = srv.address();
      srv.close(() => resolve(port));
    });
  });
}

export function median(values) {
  const nums = values.filter((v) => typeof v === 'number' && Number.isFinite(v)).sort((a, b) => a - b);
  if (nums.length === 0) return null;
  const mid = Math.floor(nums.length / 2);
  return nums.length % 2 === 1 ? nums[mid] : (nums[mid - 1] + nums[mid]) / 2;
}

function round(value, digits = 0) {
  if (value === null || value === undefined || !Number.isFinite(value)) return null;
  const factor = 10 ** digits;
  return Math.round(value * factor) / factor;
}

export function extractRunSummary(lhr) {
  const scorePct = (id) => {
    const raw = lhr.categories?.[id]?.score;
    return typeof raw === 'number' ? Math.round(raw * 100) : null;
  };
  const metricVal = (id) => {
    const raw = lhr.audits?.[id]?.numericValue;
    return typeof raw === 'number' && Number.isFinite(raw) ? raw : null;
  };
  const notableAudits = Object.entries(lhr.audits ?? {})
    .filter(([, a]) => typeof a.score === 'number' && a.score < 1 && a.scoreDisplayMode !== 'informative')
    .map(([id, a]) => ({
      id,
      title: a.title ?? id,
      score: Math.round(a.score * 100),
      displayValue: typeof a.displayValue === 'string' ? a.displayValue.replace(/\u00a0/g, ' ') : null,
    }))
    .sort((a, b) => a.score - b.score || a.id.localeCompare(b.id));

  return {
    categories: {
      performance: scorePct('performance'),
      accessibility: scorePct('accessibility'),
      'best-practices': scorePct('best-practices'),
      seo: scorePct('seo'),
    },
    metrics: {
      fcpMs: round(metricVal('first-contentful-paint')),
      lcpMs: round(metricVal('largest-contentful-paint')),
      tbtMs: round(metricVal('total-blocking-time')),
      cls: round(metricVal('cumulative-layout-shift'), 3),
      speedIndexMs: round(metricVal('speed-index')),
    },
    notableAudits,
  };
}

export function evaluateGates(categories, metrics, gates = LIGHTHOUSE_GATES) {
  const failures = [];
  for (const [id, minScore] of Object.entries(gates.categories)) {
    const actual = categories[id];
    if (actual === null || actual === undefined || actual < minScore) {
      failures.push({
        kind: 'category',
        id,
        actual,
        threshold: minScore,
        message: `${id} score ${actual ?? 'n/a'} < ${minScore}`,
      });
    }
  }
  if (metrics.tbtMs === null || metrics.tbtMs > gates.metrics.tbtMs) {
    failures.push({
      kind: 'metric',
      id: 'tbtMs',
      actual: metrics.tbtMs,
      threshold: gates.metrics.tbtMs,
      message: `TBT ${metrics.tbtMs ?? 'n/a'}ms > ${gates.metrics.tbtMs}ms`,
    });
  }
  if (metrics.cls === null || metrics.cls > gates.metrics.cls) {
    failures.push({
      kind: 'metric',
      id: 'cls',
      actual: metrics.cls,
      threshold: gates.metrics.cls,
      message: `CLS ${metrics.cls ?? 'n/a'} > ${gates.metrics.cls}`,
    });
  }
  return failures;
}

export function summarizeRuns(runSummaries, gates = LIGHTHOUSE_GATES) {
  const categories = {};
  for (const id of Object.keys(gates.categories)) {
    categories[id] = round(median(runSummaries.map((r) => r.categories[id])));
  }
  const metrics = {
    fcpMs: round(median(runSummaries.map((r) => r.metrics.fcpMs))),
    lcpMs: round(median(runSummaries.map((r) => r.metrics.lcpMs))),
    tbtMs: round(median(runSummaries.map((r) => r.metrics.tbtMs))),
    cls: round(median(runSummaries.map((r) => r.metrics.cls)), 3),
    speedIndexMs: round(median(runSummaries.map((r) => r.metrics.speedIndexMs))),
  };
  // Pick the run whose performance score is closest to the median for audit details.
  const medianRun = [...runSummaries].sort(
    (a, b) =>
      Math.abs((a.categories.performance ?? 0) - (categories.performance ?? 0)) -
      Math.abs((b.categories.performance ?? 0) - (categories.performance ?? 0)),
  )[0];
  const failures = evaluateGates(categories, metrics, gates);
  return {
    ok: failures.length === 0,
    formFactor: 'mobile',
    runs: runSummaries.length,
    categories,
    metrics,
    gates,
    failures,
    notableAudits: medianRun?.notableAudits ?? [],
    reproCommand: 'cd e2e && npm run lighthouse',
  };
}

async function runSingleAudit(url) {
  const port = await freePort();
  const browser = await chromium.launch({
    headless: true,
    args: [
      `--remote-debugging-port=${port}`,
      '--no-sandbox',
      '--disable-gpu',
      '--disable-dev-shm-usage',
    ],
  });
  try {
    const result = await lighthouse(url, {
      port,
      output: 'json',
      logLevel: 'error',
      onlyCategories: ['performance', 'accessibility', 'best-practices', 'seo'],
      formFactor: 'mobile',
      screenEmulation: {
        mobile: true,
        width: 412,
        height: 823,
        deviceScaleFactor: 1.75,
        disabled: false,
      },
    });
    if (!result?.lhr) {
      throw new Error('Lighthouse returned no report');
    }
    return extractRunSummary(result.lhr);
  } finally {
    await browser.close();
  }
}

function formatSummary(report) {
  const c = report.categories;
  const m = report.metrics;
  const lines = [
    `Lighthouse (${report.formFactor}, median of ${report.runs} runs): ${report.ok ? 'PASS' : 'FAIL'}`,
    `  Performance:    ${c.performance} (min ${report.gates.categories.performance})`,
    `  Accessibility:  ${c.accessibility} (min ${report.gates.categories.accessibility})`,
    `  Best Practices: ${c['best-practices']} (min ${report.gates.categories['best-practices']})`,
    `  SEO:            ${c.seo} (min ${report.gates.categories.seo})`,
    `  Metrics:        FCP=${m.fcpMs}ms  LCP=${m.lcpMs}ms  TBT=${m.tbtMs}ms  CLS=${m.cls}  SI=${m.speedIndexMs}ms`,
  ];
  if (report.failures.length > 0) {
    lines.push('  Gate failures:');
    for (const f of report.failures) {
      lines.push(`    - ${f.message}`);
    }
  }
  return lines.join('\n');
}

async function main() {
  const { runs, outPath, jsonStdout } = parseArgs(process.argv.slice(2));
  let server = null;
  let baseURL = process.env.BASE_URL;
  if (!baseURL) {
    if (!fs.existsSync(path.join(siteDir, 'index.html'))) {
      console.error(`Built site not found at ${siteDir}. Run \`nix build .#site\` or set BASE_URL.`);
      process.exit(1);
    }
    server = await startServer(siteDir, 0, { gzip: true });
    baseURL = `http://127.0.0.1:${server.address().port}`;
  }

  const runSummaries = [];
  try {
    for (let i = 0; i < runs; i += 1) {
      runSummaries.push(await runSingleAudit(`${baseURL}/`));
    }
  } finally {
    if (server) {
      await new Promise((resolve) => server.close(resolve));
    }
  }

  const report = {
    timestamp: new Date().toISOString(),
    ...summarizeRuns(runSummaries),
    runSamples: runSummaries.map((r) => ({
      categories: r.categories,
      metrics: r.metrics,
    })),
  };

  fs.mkdirSync(path.dirname(outPath), { recursive: true });
  fs.writeFileSync(outPath, `${JSON.stringify(report, null, 2)}\n`, 'utf8');

  if (jsonStdout) {
    console.log(JSON.stringify(report, null, 2));
  } else {
    console.log(formatSummary(report));
    console.log(`Wrote ${path.relative(process.cwd(), outPath)}`);
  }

  if (!report.ok) {
    process.exit(1);
  }
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  await main();
}

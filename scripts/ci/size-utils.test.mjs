import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import {
  computePct,
  detectHasSymbols,
  enrichSizeReport,
  formatDelta,
  hasBaseline,
  parseTwiggyDiffJson,
  parseTwiggyTopJson,
  renderSizeSection,
  renderTwiggyDetails,
  runTwiggyAttribution,
} from './size-utils.mjs';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const sizeReportScript = path.resolve(__dirname, '../size-report.sh');

test('formatDelta handles positive, negative, zero, and missing baselines', () => {
  assert.equal(formatDelta(2636, 445364), '+2636 B (+0.6%)');
  assert.equal(formatDelta(-512, 10000), '-512 B (-5.1%)');
  assert.equal(formatDelta(0, 10000), '0 B (0.0%)');
  assert.equal(formatDelta(0, 0), '0 B (0.0%)');
  assert.equal(formatDelta(120, 0), '+120 B');
  assert.equal(formatDelta(null, null), 'new');
  assert.equal(formatDelta(undefined, 1000), 'new');
});

test('computePct returns null on zero or missing baseline', () => {
  assert.equal(computePct(250, 1000), 25);
  assert.equal(computePct(-50, 1000), -5);
  assert.equal(computePct(100, 0), null);
  assert.equal(computePct(100, null), null);
});

test('enrichSizeReport merges baseline deltas and handles missing baseline', () => {
  const current = {
    ok: false,
    files: [
      { file: 'zebra-web_bg.wasm', raw: 670000, gzip: 448000, budget: 447000, over: true },
      { file: 'style.css', raw: 12000, gzip: 3500, budget: 12000, over: false },
    ],
  };

  const withoutBaseline = enrichSizeReport(current, null);
  assert.equal(withoutBaseline.ok, false);
  assert.equal(withoutBaseline.baseline.available, false);
  assert.equal(hasBaseline(withoutBaseline), false);
  assert.equal(withoutBaseline.files[0].gzipDelta, undefined);

  const baseline = {
    ok: true,
    sha: '7f5230755a36ac4e18d281a9164a8ce0c1458aad',
    files: [
      { file: 'zebra-web_bg.wasm', raw: 666702, gzip: 445364, budget: 490000, over: false },
    ],
  };

  const enriched = enrichSizeReport(current, baseline, { sha: 'abc1234' });
  assert.equal(enriched.ok, false);
  assert.equal(enriched.sha, 'abc1234');
  assert.equal(enriched.baseline.available, true);
  assert.equal(enriched.baseline.sha, '7f5230755a36ac4e18d281a9164a8ce0c1458aad');
  assert.equal(hasBaseline(enriched), true);
  assert.equal(enriched.files[0].baselineRaw, 666702);
  assert.equal(enriched.files[0].rawDelta, 3298);
  assert.equal(enriched.files[0].baselineGzip, 445364);
  assert.equal(enriched.files[0].gzipDelta, 2636);
  assert.equal(enriched.files[0].gzipDeltaPct, 0.59);
  assert.equal(enriched.files[0].over, true);
  assert.equal(enriched.files[1].gzipDelta, undefined);
});

test('parseTwiggyTopJson filters metadata and summary rows while retaining rodata and symbols', () => {
  const sample = JSON.stringify([
    { name: '"function names" subsection', shallow_size: 1023483, shallow_size_percent: 31.91 },
    { name: "custom section '__wasm_bindgen_unstable'", shallow_size: 668394, shallow_size_percent: 20.84 },
    { name: 'data segment ".rodata"', shallow_size: 209718, shallow_size_percent: 6.54 },
    { name: 'zebra_web::app::__component_app::h1c13', shallow_size: 54121, shallow_size_percent: 1.69 },
    { name: '... and 11550 more.', shallow_size: 1183195, shallow_size_percent: 36.89 },
    { name: 'Σ [11560 Total Rows]', shallow_size: 3207430, shallow_size_percent: 100 },
  ]);

  const items = parseTwiggyTopJson(sample, 10);
  assert.equal(items.length, 2);
  assert.deepEqual(items[0], { name: 'data segment ".rodata"', size: 209718, percent: 6.54 });
  assert.deepEqual(items[1], { name: 'zebra_web::app::__component_app::h1c13', size: 54121, percent: 1.69 });
  assert.equal(detectHasSymbols(items), true);
  assert.equal(detectHasSymbols([{ name: 'code[188]' }, { name: 'data[719]' }]), false);
});

test('parseTwiggyDiffJson filters zero, metadata, and summary rows', () => {
  const sample = JSON.stringify([
    { name: '"function names" subsection', delta_bytes: 50000 },
    { name: 'zebra_web::new_panel::h123', delta_bytes: 4200 },
    { name: 'zebra_web::unchanged::h456', delta_bytes: 0 },
    { name: 'zebra_web::removed::h789', delta_bytes: -1200 },
    { name: 'Σ [4 Total Rows]', delta_bytes: 53000 },
  ]);

  const items = parseTwiggyDiffJson(sample, 10);
  assert.deepEqual(items, [
    { name: 'zebra_web::new_panel::h123', delta: 4200 },
    { name: 'zebra_web::removed::h789', delta: -1200 },
  ]);
});

test('runTwiggyAttribution enforces strict > threshold and degrades cleanly when twiggy fails', () => {
  const below = runTwiggyAttribution({
    wasmPath: 'fake.wasm',
    wasmGzipDelta: 2048,
    thresholdBytes: 2048,
    existsSyncFn: () => true,
  });
  assert.equal(below.triggered, false);
  assert.equal(below.skippedReason, 'below_threshold');

  const noBaseline = runTwiggyAttribution({
    wasmPath: 'fake.wasm',
    wasmGzipDelta: null,
    thresholdBytes: 2048,
    existsSyncFn: () => true,
  });
  assert.equal(noBaseline.triggered, false);
  assert.equal(noBaseline.skippedReason, 'missing_baseline');

  const unavailable = runTwiggyAttribution({
    wasmPath: 'fake.wasm',
    wasmGzipDelta: 2049,
    thresholdBytes: 2048,
    existsSyncFn: () => true,
    execFileSyncFn: () => {
      throw new Error('ENOENT: twiggy not found');
    },
  });
  assert.equal(unavailable.triggered, false);
  assert.equal(unavailable.skippedReason, 'twiggy_unavailable');
  assert.match(unavailable.error, /ENOENT/);

  const calls = [];
  const ok = runTwiggyAttribution({
    wasmPath: 'new.wasm',
    baselineWasmPath: 'old.wasm',
    wasmGzipDelta: 3000,
    thresholdBytes: 2048,
    source: 'pre-opt',
    existsSyncFn: () => true,
    execFileSyncFn: (_cmd, args) => {
      calls.push(args[0]);
      if (args[0] === 'top') {
        return JSON.stringify([
          { name: 'zebra_web::big::h1', shallow_size: 12000, shallow_size_percent: 12.34 },
        ]);
      }
      return JSON.stringify([
        { name: 'zebra_web::big::h1', delta_bytes: 3500 },
      ]);
    },
  });
  assert.deepEqual(calls, ['top', 'diff']);
  assert.equal(ok.triggered, true);
  assert.equal(ok.mode, 'diff');
  assert.equal(ok.hasSymbols, true);
  assert.equal(ok.top.length, 1);
  assert.equal(ok.diff.length, 1);
});

test('renderSizeSection and renderTwiggyDetails render baseline delta column and collapsible block', () => {
  const noBaseMd = renderSizeSection({
    ok: true,
    baseline: { available: false },
    files: [{ file: 'zebra-web_bg.wasm', raw: 100, gzip: 50, budget: 200, over: false }],
  }).join('\n');
  assert.match(noBaseMd, /\| File \| Raw \(B\) \| Gzip \(B\) \| Budget \(B\) \| Status \|/);
  assert.doesNotMatch(noBaseMd, /Delta/);

  const withBaseAndTwiggy = renderSizeSection({
    ok: false,
    baseline: { available: true, sha: '7f5230755a36ac4e' },
    files: [
      {
        file: 'zebra-web_bg.wasm',
        raw: 670000,
        gzip: 448000,
        baselineGzip: 445364,
        gzipDelta: 2636,
        budget: 447000,
        over: true,
      },
      {
        file: 'style.css',
        raw: 12000,
        gzip: 3500,
        budget: 12000,
        over: false,
      },
    ],
    twiggy: {
      triggered: true,
      wasmGzipDelta: 2636,
      source: 'pre-opt',
      hasSymbols: true,
      diff: [{ name: 'zebra_web::a|b::h1', delta: 3100 }],
      top: [{ name: 'zebra_web::app::h2', size: 54000, percent: 1.69 }],
    },
  }).join('\n');

  assert.match(withBaseAndTwiggy, /\| File \| Raw \(B\) \| Gzip \(B\) \| Delta \| Budget \(B\) \| Status \|/);
  assert.match(withBaseAndTwiggy, /`main` \(`7f52307`\)/);
  assert.match(withBaseAndTwiggy, /\+2636 B \(\+0\.6%\)/);
  assert.match(withBaseAndTwiggy, /\| new \|/);
  assert.match(withBaseAndTwiggy, /\*\*OVER BUDGET\*\*/);
  assert.match(withBaseAndTwiggy, /<details><summary>WASM size attribution \(twiggy\) \(\+2636 B gzip\)<\/summary>/);
  assert.match(withBaseAndTwiggy, /zebra_web::a\\\|b::h1/);
  assert.match(withBaseAndTwiggy, /<\/details>/);

  const strippedNote = renderTwiggyDetails({
    triggered: true,
    wasmGzipDelta: 2500,
    source: 'stripped',
    hasSymbols: false,
    top: [{ name: 'code[188]', size: 58444, percent: 8.77 }],
  }).join('\n');
  assert.match(strippedNote, /stripped WASM binary/);
  assert.match(strippedNote, /code\[188\]/);
});

test('scripts/size-report.sh produces deltas, handles missing baseline, and enforces budgets', () => {
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'zebra-size-test-'));
  try {
    const siteDir = path.join(tmpDir, 'site');
    fs.mkdirSync(siteDir);
    fs.writeFileSync(path.join(siteDir, 'zebra-web_bg.wasm'), Buffer.alloc(4096, 65));
    fs.writeFileSync(path.join(siteDir, 'zebra-web.js'), 'console.log("hello");\n');
    fs.writeFileSync(path.join(siteDir, 'style.css'), 'body { margin: 0; }\n');

    const budgetPath = path.join(tmpDir, 'size-budget.txt');
    fs.writeFileSync(budgetPath, 'zebra-web_bg.wasm 5000\nzebra-web.js 5000\nstyle.css 5000\n');

    const baselinePath = path.join(tmpDir, 'baseline.json');
    fs.writeFileSync(baselinePath, JSON.stringify({
      ok: true,
      sha: 'deadbeef123456',
      files: [
        { file: 'zebra-web_bg.wasm', raw: 3000, gzip: 10 },
        { file: 'zebra-web.js', raw: 22, gzip: 42 },
        { file: 'style.css', raw: 20, gzip: 38 },
      ],
    }));

    const jsonOut = path.join(tmpDir, 'out', 'size-report.json');
    const mdOut = path.join(tmpDir, 'out', 'size-report.md');

    // Run without baseline first.
    execFileSync(sizeReportScript, [siteDir, budgetPath], {
      env: { ...process.env, SIZE_JSON_OUT: jsonOut, SIZE_MD_OUT: mdOut, BASELINE_SIZE_JSON: '' },
      encoding: 'utf8',
    });
    const noBaseJson = JSON.parse(fs.readFileSync(jsonOut, 'utf8'));
    assert.equal(noBaseJson.ok, true);
    assert.equal(noBaseJson.baseline.available, false);
    assert.doesNotMatch(fs.readFileSync(mdOut, 'utf8'), /\| Delta \|/);

    // Run with baseline.
    execFileSync(sizeReportScript, [siteDir, budgetPath], {
      env: {
        ...process.env,
        SIZE_JSON_OUT: jsonOut,
        SIZE_MD_OUT: mdOut,
        BASELINE_SIZE_JSON: baselinePath,
        TWIGGY_DELTA_THRESHOLD: '999999',
      },
      encoding: 'utf8',
    });
    const withBaseJson = JSON.parse(fs.readFileSync(jsonOut, 'utf8'));
    assert.equal(withBaseJson.ok, true);
    assert.equal(withBaseJson.baseline.available, true);
    assert.equal(withBaseJson.baseline.sha, 'deadbeef123456');
    assert.equal(typeof withBaseJson.files[0].gzipDelta, 'number');
    assert.equal(withBaseJson.twiggy.triggered, false);
    assert.match(fs.readFileSync(mdOut, 'utf8'), /\| Delta \|/);

    // Enforce over-budget exit code 1.
    const tightBudget = path.join(tmpDir, 'tight.txt');
    fs.writeFileSync(tightBudget, 'zebra-web_bg.wasm 1\nzebra-web.js 5000\nstyle.css 5000\n');
    let exitCode = 0;
    try {
      execFileSync(sizeReportScript, [siteDir, tightBudget], {
        env: { ...process.env, SIZE_JSON_OUT: jsonOut, SIZE_MD_OUT: mdOut },
        encoding: 'utf8',
      });
    } catch (err) {
      exitCode = err.status;
    }
    assert.equal(exitCode, 1);
    const overJson = JSON.parse(fs.readFileSync(jsonOut, 'utf8'));
    assert.equal(overJson.ok, false);
    assert.equal(overJson.files[0].over, true);
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
});

test('scripts/size-report.sh resolves content-hashed assets under assets/ using logical budget names', () => {
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'zebra-size-hashed-'));
  try {
    const siteDir = path.join(tmpDir, 'site');
    const assetsDir = path.join(siteDir, 'assets');
    fs.mkdirSync(assetsDir, { recursive: true });
    fs.writeFileSync(path.join(assetsDir, 'zebra-web_bg.0123456789ab.wasm'), Buffer.alloc(4096, 65));
    fs.writeFileSync(path.join(assetsDir, 'zebra-web.fedcba987654.js'), 'console.log("hello");\n');
    fs.writeFileSync(path.join(assetsDir, 'style.aabbccddeeff.css'), 'body { margin: 0; }\n');

    const budgetPath = path.join(tmpDir, 'size-budget.txt');
    fs.writeFileSync(budgetPath, 'zebra-web_bg.wasm 5000\nzebra-web.js 5000\nstyle.css 5000\n');

    const jsonOut = path.join(tmpDir, 'out', 'size-report.json');
    execFileSync(sizeReportScript, [siteDir, budgetPath], {
      env: { ...process.env, SIZE_JSON_OUT: jsonOut, BASELINE_SIZE_JSON: '' },
      encoding: 'utf8',
    });
    const report = JSON.parse(fs.readFileSync(jsonOut, 'utf8'));
    assert.equal(report.ok, true);
    assert.deepEqual(
      report.files.map((f) => f.file),
      ['zebra-web_bg.wasm', 'zebra-web.js', 'style.css'],
    );
    assert.equal(report.files[0].raw, 4096);
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
});

// Enriches size-report.json with baseline deltas vs. main and optional
// twiggy WASM size attribution, and writes the Markdown summary table.
import fs from 'node:fs';
import path from 'node:path';
import {
  DEFAULT_TWIGGY_THRESHOLD,
  DEFAULT_TWIGGY_TOP_N,
  enrichSizeReport,
  formatDelta,
  hasBaseline,
  readJsonSafe,
  renderSizeSection,
  runTwiggyAttribution,
} from './size-utils.mjs';

const sizeJsonPath = process.env.SIZE_JSON_PATH ?? '';
const mdOutPath = process.env.SIZE_MD_OUT ?? '';
const baselinePath = process.env.BASELINE_SIZE_JSON ?? '';
const commitSha = process.env.SIZE_COMMIT_SHA ?? '';
const siteDir = process.env.SITE_DIR ?? 'result';
const explicitWasmPath = process.env.TWIGGY_WASM_PATH ?? '';
const baselineWasmPath = process.env.BASELINE_WASM_PATH ?? '';
const twiggyBin = process.env.TWIGGY_BIN ?? 'twiggy';
const forceTwiggy = process.env.TWIGGY_FORCE === '1';

const rawThreshold = Number.parseInt(process.env.TWIGGY_DELTA_THRESHOLD ?? '', 10);
const thresholdBytes = Number.isFinite(rawThreshold) && rawThreshold >= 0
  ? rawThreshold
  : DEFAULT_TWIGGY_THRESHOLD;

const rawTopN = Number.parseInt(process.env.TWIGGY_TOP_N ?? '', 10);
const topN = Number.isFinite(rawTopN) && rawTopN > 0
  ? rawTopN
  : DEFAULT_TWIGGY_TOP_N;

const sizeReport = readJsonSafe(sizeJsonPath);
if (!sizeReport) {
  console.error(`Error: unable to read size report at ${sizeJsonPath}`);
  process.exit(1);
}

const baselineReport = readJsonSafe(baselinePath);
const enriched = enrichSizeReport(sizeReport, baselineReport, {
  sha: commitSha || null,
});

function findFallbackWasm(dir) {
  const direct = path.join(dir, 'zebra-web_bg.wasm');
  if (fs.existsSync(direct)) return direct;
  const assetsDir = path.join(dir, 'assets');
  if (fs.existsSync(assetsDir)) {
    const match = fs.readdirSync(assetsDir).find((name) => /^zebra-web_bg\..+\.wasm$/.test(name));
    if (match) return path.join(assetsDir, match);
  }
  return direct;
}

const wasmEntry = enriched.files.find((f) => f.file === 'zebra-web_bg.wasm');
const fallbackWasmPath = findFallbackWasm(siteDir);
const useExplicit = Boolean(explicitWasmPath && fs.existsSync(explicitWasmPath));
const wasmPath = useExplicit ? explicitWasmPath : fallbackWasmPath;
const source = process.env.TWIGGY_SOURCE
  || (/^zebra-web_bg(\..+)?\.wasm$/.test(path.basename(wasmPath)) ? 'stripped' : 'pre-opt');

const twiggy = runTwiggyAttribution({
  wasmPath,
  baselineWasmPath: source === 'pre-opt' ? baselineWasmPath : '',
  wasmGzipDelta: wasmEntry?.gzipDelta ?? null,
  thresholdBytes,
  topN,
  twiggyBin,
  source,
  force: forceTwiggy,
});

enriched.twiggy = twiggy;

fs.mkdirSync(path.dirname(sizeJsonPath), { recursive: true });
fs.writeFileSync(sizeJsonPath, `${JSON.stringify(enriched, null, 2)}\n`);

if (mdOutPath) {
  const mdLines = renderSizeSection(enriched, { boldOverBudget: false });
  // Drop the leading blank line emitted for PR comment section spacing.
  const trimmed = mdLines[0] === '' ? mdLines.slice(1) : mdLines;
  fs.mkdirSync(path.dirname(mdOutPath), { recursive: true });
  fs.writeFileSync(mdOutPath, `${trimmed.join('\n')}\n`);
}

if (hasBaseline(enriched)) {
  const shaNote = enriched.baseline?.sha ? ` (${enriched.baseline.sha.slice(0, 7)})` : '';
  console.log(`\nDeltas vs. main${shaNote} (gzip):`);
  for (const f of enriched.files) {
    console.log(`  ${f.file.padEnd(22)} ${formatDelta(f.gzipDelta, f.baselineGzip)}`);
  }
}
if (twiggy.triggered) {
  console.log(`twiggy attribution captured (${twiggy.mode}, source=${twiggy.source}, hasSymbols=${twiggy.hasSymbols}).`);
} else if (twiggy.skippedReason === 'twiggy_unavailable') {
  console.log(`twiggy attribution skipped (twiggy unavailable: ${twiggy.error ?? 'unknown error'}).`);
}

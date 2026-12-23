// Pure helpers for bundle size baseline deltas, twiggy WASM attribution,
// and Markdown/JSON rendering shared by size-report.sh and post-pr-comment.mjs.
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';

export const DEFAULT_TWIGGY_THRESHOLD = 2048;
export const DEFAULT_TWIGGY_TOP_N = 10;
export const TWIGGY_FETCH_BUFFER = 30;
const MAX_SYMBOL_DISPLAY_LEN = 120;

const METADATA_ITEM_NAMES = new Set([
  '"function names" subsection',
  'custom section \'__wasm_bindgen_unstable\'',
  'custom section \'__wasm_split_unstable\'',
  'custom section \'producers\'',
  'custom section \'target_features\'',
]);

export function readJsonSafe(filePath) {
  if (!filePath || !fs.existsSync(filePath)) return null;
  try {
    return JSON.parse(fs.readFileSync(filePath, 'utf8'));
  } catch {
    return null;
  }
}

export function escapeCell(text) {
  return String(text ?? '').replace(/\|/g, '\\|').replace(/\r?\n/g, ' ');
}

function truncateSymbol(name, maxLen = MAX_SYMBOL_DISPLAY_LEN) {
  const s = String(name ?? '');
  if (s.length <= maxLen) return s;
  return `${s.slice(0, maxLen - 3)}...`;
}

export function roundTo(value, decimals = 2) {
  const factor = 10 ** decimals;
  return Math.round(value * factor) / factor;
}

export function computePct(delta, baseline) {
  if (typeof baseline !== 'number' || !Number.isFinite(baseline) || baseline <= 0) {
    return null;
  }
  if (typeof delta !== 'number' || !Number.isFinite(delta)) {
    return null;
  }
  return roundTo((delta / baseline) * 100, 2);
}

export function formatDelta(delta, baseline, { decimals = 1 } = {}) {
  if (typeof delta !== 'number' || !Number.isFinite(delta)) {
    return 'new';
  }
  const sign = delta > 0 ? '+' : '';
  const bytesText = `${sign}${delta} B`;
  if (typeof baseline === 'number' && Number.isFinite(baseline) && baseline > 0) {
    const pct = (delta / baseline) * 100;
    const pctSign = pct > 0 ? '+' : '';
    const pctText = `${pctSign}${pct.toFixed(decimals)}%`;
    return `${bytesText} (${pctText})`;
  }
  if (delta === 0) {
    return '0 B (0.0%)';
  }
  return bytesText;
}

export function hasBaseline(size) {
  if (!size) return false;
  if (size.baseline?.available === true) return true;
  return Array.isArray(size.files) && size.files.some((f) => typeof f.gzipDelta === 'number');
}

export function enrichSizeReport(sizeReport, baselineReport, { sha = null } = {}) {
  if (!sizeReport || !Array.isArray(sizeReport.files)) return sizeReport;

  const baseFiles = new Map();
  if (baselineReport && Array.isArray(baselineReport.files)) {
    for (const entry of baselineReport.files) {
      if (entry && typeof entry.file === 'string') {
        baseFiles.set(entry.file, entry);
      }
    }
  }

  const baselineAvailable = baseFiles.size > 0;
  const baselineSha = baselineAvailable
    ? (typeof baselineReport?.sha === 'string' && baselineReport.sha ? baselineReport.sha : null)
    : null;

  const files = sizeReport.files.map((entry) => {
    const base = baseFiles.get(entry.file);
    if (!base) {
      return { ...entry };
    }
    const baselineRaw = typeof base.raw === 'number' ? base.raw : null;
    const baselineGzip = typeof base.gzip === 'number' ? base.gzip : null;
    const rawDelta = baselineRaw !== null ? entry.raw - baselineRaw : null;
    const gzipDelta = baselineGzip !== null ? entry.gzip - baselineGzip : null;
    return {
      ...entry,
      ...(baselineRaw !== null ? { baselineRaw, rawDelta, rawDeltaPct: computePct(rawDelta, baselineRaw) } : {}),
      ...(baselineGzip !== null ? { baselineGzip, gzipDelta, gzipDeltaPct: computePct(gzipDelta, baselineGzip) } : {}),
    };
  });

  const out = {
    ...sizeReport,
    ...(sha ? { sha } : {}),
    baseline: baselineAvailable
      ? {
          available: true,
          ...(baselineSha ? { sha: baselineSha } : {}),
        }
      : sizeReport.baseline ?? { available: false },
    files,
  };

  // If no new baseline was passed and report already carried deltas, preserve them.
  if (!baselineAvailable && Array.isArray(sizeReport.files)) {
    out.files = sizeReport.files.map((entry) => ({ ...entry }));
  }

  return out;
}

export function isNoiseTwiggyItem(name) {
  if (typeof name !== 'string' || !name) return true;
  if (name.startsWith('... and ')) return true;
  if (name.startsWith('Σ [')) return true;
  if (METADATA_ITEM_NAMES.has(name)) return true;
  return false;
}

export function parseTwiggyTopJson(rawJson, limit = DEFAULT_TWIGGY_TOP_N) {
  const parsed = typeof rawJson === 'string' ? JSON.parse(rawJson) : rawJson;
  if (!Array.isArray(parsed)) return [];
  const items = [];
  for (const row of parsed) {
    if (!row || isNoiseTwiggyItem(row.name)) continue;
    const size = typeof row.shallow_size === 'number' ? row.shallow_size : row.size;
    const pct = typeof row.shallow_size_percent === 'number' ? row.shallow_size_percent : row.percent;
    if (typeof size !== 'number' || !Number.isFinite(size)) continue;
    items.push({
      name: row.name,
      size,
      percent: typeof pct === 'number' && Number.isFinite(pct) ? roundTo(pct, 2) : null,
    });
    if (items.length >= limit) break;
  }
  return items;
}

export function parseTwiggyDiffJson(rawJson, limit = DEFAULT_TWIGGY_TOP_N) {
  const parsed = typeof rawJson === 'string' ? JSON.parse(rawJson) : rawJson;
  if (!Array.isArray(parsed)) return [];
  const items = [];
  for (const row of parsed) {
    if (!row || isNoiseTwiggyItem(row.name)) continue;
    const delta = typeof row.delta_bytes === 'number' ? row.delta_bytes : row.delta;
    if (typeof delta !== 'number' || !Number.isFinite(delta) || delta === 0) continue;
    items.push({
      name: row.name,
      delta,
    });
    if (items.length >= limit) break;
  }
  return items;
}

export function detectHasSymbols(items) {
  if (!Array.isArray(items) || items.length === 0) return false;
  const unnamedRe = /^(?:code|data|elem|func|global|table|type|import|export)\[\d+\]$/;
  const unnamedCount = items.filter((item) => unnamedRe.test(item.name)).length;
  return unnamedCount < items.length / 2;
}

export function runTwiggyAttribution({
  wasmPath,
  baselineWasmPath = '',
  wasmGzipDelta = null,
  thresholdBytes = DEFAULT_TWIGGY_THRESHOLD,
  topN = DEFAULT_TWIGGY_TOP_N,
  twiggyBin = 'twiggy',
  source = 'unknown',
  force = false,
  execFileSyncFn = execFileSync,
  existsSyncFn = fs.existsSync,
}) {
  const numericDelta = typeof wasmGzipDelta === 'number' && Number.isFinite(wasmGzipDelta)
    ? wasmGzipDelta
    : null;
  const shouldRun = force || (numericDelta !== null && numericDelta > thresholdBytes);

  if (!shouldRun) {
    return {
      triggered: false,
      thresholdBytes,
      wasmGzipDelta: numericDelta,
      skippedReason: numericDelta === null ? 'missing_baseline' : 'below_threshold',
    };
  }

  if (!wasmPath || !existsSyncFn(wasmPath)) {
    return {
      triggered: false,
      thresholdBytes,
      wasmGzipDelta: numericDelta,
      skippedReason: 'missing_wasm',
    };
  }

  const fetchN = String(Math.max(topN + TWIGGY_FETCH_BUFFER, 30));
  const result = {
    triggered: true,
    thresholdBytes,
    wasmGzipDelta: numericDelta,
    source,
    target: wasmPath,
    mode: 'top',
    hasSymbols: false,
    top: [],
  };

  try {
    const topRaw = execFileSyncFn(
      twiggyBin,
      ['top', '-n', fetchN, '-f', 'json', wasmPath],
      { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] },
    );
    result.top = parseTwiggyTopJson(topRaw, topN);
    result.hasSymbols = detectHasSymbols(result.top);
  } catch (err) {
    const msg = err instanceof Error ? err.message : String(err);
    return {
      triggered: false,
      thresholdBytes,
      wasmGzipDelta: numericDelta,
      skippedReason: 'twiggy_unavailable',
      error: msg.slice(0, 300),
    };
  }

  if (baselineWasmPath && existsSyncFn(baselineWasmPath)) {
    try {
      const diffRaw = execFileSyncFn(
        twiggyBin,
        ['diff', '-n', fetchN, '-f', 'json', baselineWasmPath, wasmPath],
        { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] },
      );
      const diffItems = parseTwiggyDiffJson(diffRaw, topN);
      if (diffItems.length > 0) {
        result.diff = diffItems;
        result.baselineTarget = baselineWasmPath;
        result.mode = 'diff';
        if (!result.hasSymbols) {
          result.hasSymbols = detectHasSymbols(diffItems);
        }
      }
    } catch {
      // Keep top-only attribution when diff fails.
    }
  }

  return result;
}

export function renderTwiggyDetails(twiggy) {
  if (!twiggy || !twiggy.triggered) return [];
  const hasDiff = Array.isArray(twiggy.diff) && twiggy.diff.length > 0;
  const hasTop = Array.isArray(twiggy.top) && twiggy.top.length > 0;
  if (!hasDiff && !hasTop) return [];

  const deltaLabel = typeof twiggy.wasmGzipDelta === 'number'
    ? ` (${twiggy.wasmGzipDelta > 0 ? '+' : ''}${twiggy.wasmGzipDelta} B gzip)`
    : '';
  const summary = `WASM size attribution (twiggy)${deltaLabel}`;
  const lines = ['', `<details><summary>${summary}</summary>`, ''];

  if (twiggy.source === 'pre-opt' && twiggy.hasSymbols) {
    lines.push(
      'Measured on the pre-`wasm-opt` binary (`zebra-web.wasm`) to preserve Rust symbol names; stripped metadata sections (`function names`, `__wasm_bindgen_unstable`, `producers`, `target_features`) are filtered out.',
      '',
    );
  } else if (!twiggy.hasSymbols) {
    lines.push(
      'Measured on a stripped WASM binary (`wasm-opt -Oz` removes the `name` section, so items appear as `code[N]`/`data[N]`).',
      '',
    );
  }

  if (hasDiff) {
    lines.push(
      `**Top ${twiggy.diff.length} size changes vs. master (\`twiggy diff\`)**`,
      '',
      '| Item | Delta (B) |',
      '|---|---:|',
    );
    for (const item of twiggy.diff) {
      const sign = item.delta > 0 ? '+' : '';
      lines.push(`| \`${escapeCell(truncateSymbol(item.name))}\` | ${sign}${item.delta} |`);
    }
    if (hasTop) lines.push('');
  }

  if (hasTop) {
    lines.push(
      `**Top ${twiggy.top.length} size contributors (\`twiggy top\`)**`,
      '',
      '| Item | Shallow (B) | Share |',
      '|---|---:|---:|',
    );
    for (const item of twiggy.top) {
      const pct = typeof item.percent === 'number' ? `${item.percent.toFixed(2)}%` : 'n/a';
      lines.push(`| \`${escapeCell(truncateSymbol(item.name))}\` | ${item.size} | ${pct} |`);
    }
  }

  lines.push('', '</details>');
  return lines;
}

export function renderSizeSection(size, { boldOverBudget = true } = {}) {
  if (!size?.files?.length) return [];
  const showDelta = hasBaseline(size);
  const lines = ['', '### Site size', ''];

  if (showDelta) {
    const shaSuffix = size.baseline?.sha ? ` (\`${size.baseline.sha.slice(0, 7)}\`)` : '';
    lines.push(`Deltas compare gzip bytes against \`master\`${shaSuffix}.`, '');
    lines.push('| File | Raw (B) | Gzip (B) | Delta | Budget (B) | Status |');
    lines.push('|---|---:|---:|---:|---:|---|');
  } else {
    lines.push('| File | Raw (B) | Gzip (B) | Budget (B) | Status |');
    lines.push('|---|---:|---:|---:|---|');
  }

  for (const f of size.files) {
    const statusText = f.over
      ? (boldOverBudget ? '**OVER BUDGET**' : 'OVER BUDGET')
      : 'ok';
    if (showDelta) {
      const deltaCell = formatDelta(f.gzipDelta, f.baselineGzip);
      lines.push(`| \`${f.file}\` | ${f.raw} | ${f.gzip} | ${deltaCell} | ${f.budget} | ${statusText} |`);
    } else {
      lines.push(`| \`${f.file}\` | ${f.raw} | ${f.gzip} | ${f.budget} | ${statusText} |`);
    }
  }

  lines.push(...renderTwiggyDetails(size.twiggy));
  return lines;
}

// Appends a compact dated entry from nightly oracle, coverage, and mutants JSON
// reports to a rolling trend file and renders a Markdown delta summary.
// Usage:
//   node scripts/ci/update-nightly-trends.mjs --trends-in <path> --trends-out <path> \
//     [--oracle <json>] [--coverage <json>] [--mutants <json>] \
//     [--summary-md <path>] [--max-entries 90] [--run-id <id>] [--sha <sha>] [--date <iso>]
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const DEFAULT_MAX_ENTRIES = 90;

function readJsonIfExists(filePath) {
  if (!filePath || !fs.existsSync(filePath)) return null;
  try {
    return JSON.parse(fs.readFileSync(filePath, 'utf8'));
  } catch {
    return null;
  }
}

export function buildTrendEntry({ oracle, coverage, mutants, runId, sha, date }) {
  let oracleEntry = null;
  if (oracle && oracle.ok) {
    const openCeilings = {};
    for (const row of oracle.cap ?? []) {
      openCeilings[row.board] = row.openCeiling;
    }
    const genTimeOpen0Ms = {};
    for (const row of oracle.time ?? []) {
      if (row.open === 0 && row.status === 'ok' && row.durationMs !== null) {
        genTimeOpen0Ms[row.board] = row.durationMs;
      }
    }
    oracleEntry = {
      openCeilings,
      genTimeOpen0Ms,
    };
  }

  let coverageEntry = null;
  if (coverage && coverage.ok && coverage.totals) {
    const crates = {};
    for (const crate of coverage.crates ?? []) {
      crates[crate.name] = {
        linesPct: crate.lines?.percent ?? 0,
      };
    }
    coverageEntry = {
      linesPct: coverage.totals.lines?.percent ?? 0,
      functionsPct: coverage.totals.functions?.percent ?? 0,
      regionsPct: coverage.totals.regions?.percent ?? 0,
      crates,
    };
  }

  let mutantsEntry = null;
  if (mutants && mutants.source && mutants.source !== 'missing') {
    const packages = {};
    for (const pkg of mutants.packages ?? []) {
      packages[pkg.package] = {
        caught: pkg.caught,
        missed: pkg.missed,
        timeout: pkg.timeout,
        catchRatePct: pkg.catchRatePct,
      };
    }
    mutantsEntry = {
      total: mutants.totalMutants ?? 0,
      caught: mutants.caught ?? 0,
      missed: mutants.missed ?? 0,
      timeout: mutants.timeout ?? 0,
      unviable: mutants.unviable ?? 0,
      catchRatePct: mutants.catchRatePct ?? null,
      packages,
    };
  }

  return {
    date: date || new Date().toISOString(),
    runId: runId ? String(runId) : null,
    sha: sha ? String(sha).slice(0, 7) : null,
    oracle: oracleEntry,
    coverage: coverageEntry,
    mutants: mutantsEntry,
  };
}

export function updateTrendsData(existing, entry, maxEntries = DEFAULT_MAX_ENTRIES) {
  const limit = Number.isInteger(maxEntries) && maxEntries > 0 ? maxEntries : DEFAULT_MAX_ENTRIES;
  const prevEntries = Array.isArray(existing?.entries) ? existing.entries : [];

  const filtered = entry.runId
    ? prevEntries.filter((item) => item?.runId !== entry.runId)
    : prevEntries;

  const combined = [...filtered, entry];
  const entries = combined.length > limit ? combined.slice(combined.length - limit) : combined;

  return {
    schemaVersion: 1,
    maxEntries: limit,
    entries,
  };
}

function fmtPct(value) {
  return typeof value === 'number' && Number.isFinite(value) ? `${value.toFixed(2)}%` : '-';
}

function fmtDeltaNumber(curr, prev, suffix = '', lowerIsBetter = false) {
  if (typeof curr !== 'number' || typeof prev !== 'number') return '-';
  const diff = Math.round((curr - prev) * 100) / 100;
  if (diff === 0) return `0${suffix}`;
  const sign = diff > 0 ? '+' : '';
  const isRegression = lowerIsBetter ? diff > 0 : diff < 0;
  const marker = isRegression ? ' (regression)' : '';
  return `${sign}${diff.toFixed(suffix === '%' ? 2 : 0)}${suffix}${marker}`;
}

function fmtInt(value) {
  return typeof value === 'number' && Number.isFinite(value) ? String(value) : '-';
}

export function renderTrendsMarkdown(trendsData) {
  const entries = trendsData?.entries ?? [];
  const latest = entries[entries.length - 1] ?? null;
  const prev = entries.length >= 2 ? entries[entries.length - 2] : null;

  const lines = ['### Nightly Trends Summary', ''];
  if (!latest) {
    lines.push('No trend entries recorded yet.', '');
    return lines.join('\n');
  }

  lines.push(
    `Run: \`${latest.runId ?? 'local'}\` | Commit: \`${latest.sha ?? 'unknown'}\` | Date: \`${latest.date}\` | History: ${entries.length}/${trendsData.maxEntries ?? DEFAULT_MAX_ENTRIES} entries`,
    '',
    '| Metric | Current | Previous | Delta |',
    '| --- | ---: | ---: | ---: |',
  );

  lines.push(
    `| Coverage (lines) | ${fmtPct(latest.coverage?.linesPct)} | ${fmtPct(prev?.coverage?.linesPct)} | ${fmtDeltaNumber(latest.coverage?.linesPct, prev?.coverage?.linesPct, '%')} |`,
    `| Coverage (functions) | ${fmtPct(latest.coverage?.functionsPct)} | ${fmtPct(prev?.coverage?.functionsPct)} | ${fmtDeltaNumber(latest.coverage?.functionsPct, prev?.coverage?.functionsPct, '%')} |`,
    `| Coverage (regions) | ${fmtPct(latest.coverage?.regionsPct)} | ${fmtPct(prev?.coverage?.regionsPct)} | ${fmtDeltaNumber(latest.coverage?.regionsPct, prev?.coverage?.regionsPct, '%')} |`,
    `| Mutants catch rate | ${fmtPct(latest.mutants?.catchRatePct)} | ${fmtPct(prev?.mutants?.catchRatePct)} | ${fmtDeltaNumber(latest.mutants?.catchRatePct, prev?.mutants?.catchRatePct, '%')} |`,
    `| Mutants caught | ${fmtInt(latest.mutants?.caught)} | ${fmtInt(prev?.mutants?.caught)} | ${fmtDeltaNumber(latest.mutants?.caught, prev?.mutants?.caught)} |`,
    `| Mutants missed | ${fmtInt(latest.mutants?.missed)} | ${fmtInt(prev?.mutants?.missed)} | ${fmtDeltaNumber(latest.mutants?.missed, prev?.mutants?.missed, '', true)} |`,
    `| Mutants timeout | ${fmtInt(latest.mutants?.timeout)} | ${fmtInt(prev?.mutants?.timeout)} | ${fmtDeltaNumber(latest.mutants?.timeout, prev?.mutants?.timeout, '', true)} |`,
  );

  const currCeilings = latest.oracle?.openCeilings ?? {};
  const prevCeilings = prev?.oracle?.openCeilings ?? {};
  const boards = [...new Set([...Object.keys(currCeilings), ...Object.keys(prevCeilings)])].sort();
  if (boards.length > 0) {
    lines.push('', '#### Open-clue ceilings (`CAP`)', '');
    lines.push('| Board | Current | Previous | Delta |');
    lines.push('| --- | ---: | ---: | ---: |');
    for (const board of boards) {
      lines.push(
        `| \`${board}\` | ${fmtInt(currCeilings[board])} | ${fmtInt(prevCeilings[board])} | ${fmtDeltaNumber(currCeilings[board], prevCeilings[board])} |`,
      );
    }
  }

  lines.push('');
  return lines.join('\n');
}

function parseCliArgs(argv) {
  const opts = {
    trendsIn: '',
    trendsOut: '',
    oracle: '',
    coverage: '',
    mutants: '',
    summaryMd: '',
    maxEntries: DEFAULT_MAX_ENTRIES,
    runId: '',
    sha: '',
    date: '',
  };

  const valueFlags = new Map([
    ['--trends-in', 'trendsIn'],
    ['--trends-out', 'trendsOut'],
    ['--oracle', 'oracle'],
    ['--coverage', 'coverage'],
    ['--mutants', 'mutants'],
    ['--summary-md', 'summaryMd'],
    ['--run-id', 'runId'],
    ['--sha', 'sha'],
    ['--date', 'date'],
  ]);

  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === '--max-entries') {
      const value = argv[i + 1];
      if (value === undefined) return { error: 'Missing value for --max-entries.' };
      i += 1;
      const parsed = Number(value);
      if (!Number.isInteger(parsed) || parsed <= 0) {
        return { error: `Invalid --max-entries value: ${value}` };
      }
      opts.maxEntries = parsed;
    } else if (valueFlags.has(arg)) {
      const value = argv[i + 1];
      if (value === undefined) return { error: `Missing value for ${arg}.` };
      i += 1;
      opts[valueFlags.get(arg)] = value;
    } else {
      return { error: `Unknown option: ${arg}` };
    }
  }

  if (!opts.trendsOut) {
    return { error: 'Missing required --trends-out <path>.' };
  }
  return opts;
}

function main() {
  const opts = parseCliArgs(process.argv.slice(2));
  if (opts.error) {
    console.error(opts.error);
    process.exit(2);
  }

  const existing = readJsonIfExists(opts.trendsIn);
  const entry = buildTrendEntry({
    oracle: readJsonIfExists(opts.oracle),
    coverage: readJsonIfExists(opts.coverage),
    mutants: readJsonIfExists(opts.mutants),
    runId: opts.runId,
    sha: opts.sha,
    date: opts.date,
  });
  const updated = updateTrendsData(existing, entry, opts.maxEntries);

  fs.mkdirSync(path.dirname(opts.trendsOut), { recursive: true });
  fs.writeFileSync(opts.trendsOut, `${JSON.stringify(updated, null, 2)}\n`);

  if (opts.summaryMd) {
    fs.mkdirSync(path.dirname(opts.summaryMd), { recursive: true });
    fs.writeFileSync(opts.summaryMd, renderTrendsMarkdown(updated));
  }
}

const isMain = process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) {
  main();
}

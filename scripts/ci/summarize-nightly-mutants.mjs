// Summarizes cargo-mutants output (`mutants.out/outcomes.json`, or fallback
// `caught.txt`/`missed.txt`/`timeout.txt`/`unviable.txt`) into a structured
// JSON report and Markdown step summary.
// Usage: node scripts/ci/summarize-nightly-mutants.mjs <mutants-out-dir> <output-json> [summary-md] [--exit-code <n>] [--min-catch-rate <pct>]
// With --min-catch-rate the report's `ok` means the run finished and caught at least that share.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const MAX_MISSED_MUTANTS = 50;
const MAX_TIMEOUT_MUTANTS = 25;

function round2(value) {
  return Math.round(value * 100) / 100;
}

function calcCatchRate(caught, missed, timeout) {
  const viable = caught + missed + timeout;
  if (viable === 0) return null;
  return round2((caught / viable) * 100);
}

// cargo-mutants exits 0 when every mutant was caught, 2 when some were missed
// and 3 when some timed out. Any other code means the run itself went wrong.
const FINISHED_EXIT_CODES = [0, 2, 3];

/**
 * Judges a report against a catch rate floor. Anything that leaves the rate in
 * doubt (a failed run, a failed baseline, nothing tested) fails it.
 */
export function applyFloor(report, minCatchRatePct) {
  const problem = () => {
    if (report.note) return report.note;
    if (!FINISHED_EXIT_CODES.includes(report.exitCode)) return `cargo mutants did not finish (exit code ${report.exitCode ?? 'unknown'})`;
    if (report.baselineOk !== true) return 'the tests did not pass before any mutation';
    if (report.catchRatePct === null) return 'no mutants were tested';
    if (report.catchRatePct < minCatchRatePct) {
      return `the tests caught ${formatRate(report.catchRatePct)} of mutants, below the floor of ${formatRate(minCatchRatePct)}`;
    }
    return null;
  };
  const failure = problem();
  return { ...report, ok: failure === null, minCatchRatePct, failure };
}

function inferPackageFromText(line) {
  const norm = String(line ?? '').replace(/\\/g, '/');
  const match = norm.match(/(?:^|\/)crates\/([^/]+)\//);
  return match ? `zebra-${match[1]}` : 'unknown';
}

function parseDurationSeconds(startIso, endIso) {
  if (!startIso || !endIso) return null;
  const startMs = Date.parse(startIso);
  const endMs = Date.parse(endIso);
  if (!Number.isFinite(startMs) || !Number.isFinite(endMs) || endMs < startMs) return null;
  return Math.round((endMs - startMs) / 1000);
}

function ensurePkg(map, pkgName) {
  const key = pkgName || 'unknown';
  let entry = map.get(key);
  if (!entry) {
    entry = {
      package: key,
      total: 0,
      caught: 0,
      missed: 0,
      timeout: 0,
      unviable: 0,
    };
    map.set(key, entry);
  }
  return entry;
}

function finalizePackages(map) {
  return [...map.values()]
    .map((entry) => ({
      ...entry,
      catchRatePct: calcCatchRate(entry.caught, entry.missed, entry.timeout),
    }))
    .sort((a, b) => a.package.localeCompare(b.package));
}

function compactMutant(mutant) {
  return {
    name: mutant.name ?? '',
    package: mutant.package ?? inferPackageFromText(mutant.file ?? mutant.name),
    file: mutant.file ?? null,
    line: mutant.span?.start?.line ?? null,
    replacement: mutant.replacement ?? null,
  };
}

export function summarizeOutcomesJson(data, exitCode = null) {
  const pkgMap = new Map();
  const missedMutants = [];
  const timeoutMutants = [];
  let baselineOk = null;
  let countedCaught = 0;
  let countedMissed = 0;
  let countedTimeout = 0;
  let countedUnviable = 0;

  for (const outcome of data?.outcomes ?? []) {
    if (outcome?.scenario === 'Baseline') {
      if (outcome.summary === 'Success') baselineOk = baselineOk === false ? false : true;
      else baselineOk = false;
      continue;
    }

    const mutant = outcome?.scenario?.Mutant;
    if (!mutant || typeof mutant !== 'object') continue;

    const pkg = ensurePkg(pkgMap, mutant.package ?? inferPackageFromText(mutant.file ?? mutant.name));
    pkg.total += 1;

    switch (outcome.summary) {
      case 'CaughtMutant':
        pkg.caught += 1;
        countedCaught += 1;
        break;
      case 'MissedMutant':
        pkg.missed += 1;
        countedMissed += 1;
        if (missedMutants.length < MAX_MISSED_MUTANTS) {
          missedMutants.push(compactMutant(mutant));
        }
        break;
      case 'Timeout':
        pkg.timeout += 1;
        countedTimeout += 1;
        if (timeoutMutants.length < MAX_TIMEOUT_MUTANTS) {
          timeoutMutants.push(compactMutant(mutant));
        }
        break;
      case 'Unviable':
        pkg.unviable += 1;
        countedUnviable += 1;
        break;
      default:
        break;
    }
  }

  const caught = Number.isFinite(Number(data?.caught)) ? Number(data.caught) : countedCaught;
  const missed = Number.isFinite(Number(data?.missed)) ? Number(data.missed) : countedMissed;
  const timeout = Number.isFinite(Number(data?.timeout)) ? Number(data.timeout) : countedTimeout;
  const unviable = Number.isFinite(Number(data?.unviable)) ? Number(data.unviable) : countedUnviable;
  const totalMutants = Number.isFinite(Number(data?.total_mutants))
    ? Number(data.total_mutants)
    : caught + missed + timeout + unviable;

  const ok = baselineOk !== false && missed === 0 && timeout === 0 && (exitCode === null || exitCode === 0);

  return {
    schemaVersion: 1,
    tool: 'mutants',
    ok,
    exitCode,
    source: 'outcomes.json',
    cargoMutantsVersion: data?.cargo_mutants_version ?? null,
    durationSeconds: parseDurationSeconds(data?.start_time, data?.end_time),
    baselineOk,
    totalMutants,
    caught,
    missed,
    timeout,
    unviable,
    catchRatePct: calcCatchRate(caught, missed, timeout),
    packages: finalizePackages(pkgMap),
    missedMutants,
    timeoutMutants,
  };
}

function readLines(filePath) {
  if (!fs.existsSync(filePath)) return [];
  return fs
    .readFileSync(filePath, 'utf8')
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter(Boolean);
}

function parseLineFallback(line) {
  const match = line.match(/^([^:]+):(\d+):\d+:\s*(.+)$/);
  if (!match) {
    return {
      name: line,
      package: inferPackageFromText(line),
      file: null,
      line: null,
      replacement: null,
    };
  }
  return {
    name: line,
    package: inferPackageFromText(match[1]),
    file: match[1],
    line: Number(match[2]),
    replacement: match[3],
  };
}

export function summarizeTextFiles(lists, exitCode = null) {
  const pkgMap = new Map();
  const buckets = [
    ['caught', lists.caught ?? []],
    ['missed', lists.missed ?? []],
    ['timeout', lists.timeout ?? []],
    ['unviable', lists.unviable ?? []],
  ];

  const missedMutants = [];
  const timeoutMutants = [];

  for (const [key, entries] of buckets) {
    for (const line of entries) {
      const parsed = parseLineFallback(line);
      const pkg = ensurePkg(pkgMap, parsed.package);
      pkg.total += 1;
      pkg[key] += 1;
      if (key === 'missed' && missedMutants.length < MAX_MISSED_MUTANTS) {
        missedMutants.push(parsed);
      }
      if (key === 'timeout' && timeoutMutants.length < MAX_TIMEOUT_MUTANTS) {
        timeoutMutants.push(parsed);
      }
    }
  }

  const caught = (lists.caught ?? []).length;
  const missed = (lists.missed ?? []).length;
  const timeout = (lists.timeout ?? []).length;
  const unviable = (lists.unviable ?? []).length;
  const totalMutants = caught + missed + timeout + unviable;

  return {
    schemaVersion: 1,
    tool: 'mutants',
    ok: missed === 0 && timeout === 0 && (exitCode === null || exitCode === 0),
    exitCode,
    source: 'text-files',
    cargoMutantsVersion: null,
    durationSeconds: null,
    baselineOk: null,
    totalMutants,
    caught,
    missed,
    timeout,
    unviable,
    catchRatePct: calcCatchRate(caught, missed, timeout),
    packages: finalizePackages(pkgMap),
    missedMutants,
    timeoutMutants,
  };
}

function escapeCell(value) {
  return String(value ?? '').replace(/\|/g, '\\|').replace(/\r?\n/g, ' ');
}

function formatDuration(seconds) {
  if (seconds === null || seconds === undefined) return '-';
  if (seconds < 60) return `${seconds}s`;
  const mins = Math.floor(seconds / 60);
  const secs = seconds % 60;
  return `${mins}m ${secs}s`;
}

function formatRate(rate) {
  if (rate === null || rate === undefined) return '-';
  return `${rate.toFixed(2)}%`;
}

export function renderMutantsMarkdown(report) {
  const lines = ['### Nightly Mutation Testing Report', ''];
  if (report.note) {
    lines.push(`> Status: unavailable (${report.note})`, '');
    return lines.join('\n');
  }

  lines.push('| Total | Caught | Missed | Timeout | Unviable | Catch rate | Duration | Exit |');
  lines.push('| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |');
  lines.push(
    `| ${report.totalMutants} | ${report.caught} | ${report.missed} | ${report.timeout} | ${report.unviable} | ${formatRate(report.catchRatePct)} | ${formatDuration(report.durationSeconds)} | ${report.exitCode ?? '-'} |`,
  );
  lines.push('');

  if (report.failure) {
    lines.push(`> **Failed:** ${report.failure}.`, '');
  } else if (report.minCatchRatePct !== undefined) {
    lines.push(`> Passed: at or above the floor of ${formatRate(report.minCatchRatePct)}.`, '');
  }

  if (report.baselineOk === false) {
    lines.push('> Warning: baseline test suite failed before mutations ran.', '');
  }

  if ((report.packages ?? []).length > 0) {
    lines.push('#### By package', '');
    lines.push('| Package | Total | Caught | Missed | Timeout | Unviable | Catch rate |');
    lines.push('| --- | ---: | ---: | ---: | ---: | ---: | ---: |');
    for (const pkg of report.packages) {
      lines.push(
        `| \`${escapeCell(pkg.package)}\` | ${pkg.total} | ${pkg.caught} | ${pkg.missed} | ${pkg.timeout} | ${pkg.unviable} | ${formatRate(pkg.catchRatePct)} |`,
      );
    }
    lines.push('');
  }

  if ((report.missedMutants ?? []).length > 0) {
    const shown = report.missedMutants.slice(0, 25);
    lines.push(`<details><summary>Missed mutants (showing ${shown.length} of ${report.missed})</summary>`, '');
    for (const m of shown) {
      lines.push(`- \`${m.name}\``);
    }
    lines.push('', '</details>', '');
  }

  if ((report.timeoutMutants ?? []).length > 0) {
    const shown = report.timeoutMutants.slice(0, 10);
    lines.push(`<details><summary>Timeout mutants (showing ${shown.length} of ${report.timeout})</summary>`, '');
    for (const m of shown) {
      lines.push(`- \`${m.name}\``);
    }
    lines.push('', '</details>', '');
  }

  return lines.join('\n');
}

function parseCliArgs(argv) {
  const positional = [];
  let exitCode = null;
  let minCatchRatePct = null;
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === '--exit-code') {
      const value = argv[i + 1];
      if (value === undefined) return { error: 'Missing value for --exit-code.' };
      i += 1;
      const parsed = Number(value);
      exitCode = Number.isFinite(parsed) ? parsed : null;
    } else if (arg === '--min-catch-rate') {
      const value = argv[i + 1];
      i += 1;
      minCatchRatePct = Number.parseFloat(value);
      if (!(minCatchRatePct >= 0 && minCatchRatePct <= 100)) {
        return { error: `--min-catch-rate needs a number from 0 to 100, got: ${value}` };
      }
    } else if (arg.startsWith('--')) {
      return { error: `Unknown option: ${arg}` };
    } else {
      positional.push(arg);
    }
  }
  const [mutantsDir, outputPath, summaryMdPath] = positional;
  if (!mutantsDir || !outputPath) {
    return { error: 'Usage: node scripts/ci/summarize-nightly-mutants.mjs <mutants-out-dir> <output-json> [summary-md] [--exit-code <n>] [--min-catch-rate <pct>]' };
  }
  return { mutantsDir, outputPath, summaryMdPath, exitCode, minCatchRatePct };
}

function emptyReport(exitCode, note) {
  return {
    schemaVersion: 1,
    tool: 'mutants',
    ok: false,
    exitCode,
    source: 'missing',
    cargoMutantsVersion: null,
    durationSeconds: null,
    baselineOk: null,
    totalMutants: 0,
    caught: 0,
    missed: 0,
    timeout: 0,
    unviable: 0,
    catchRatePct: null,
    packages: [],
    missedMutants: [],
    timeoutMutants: [],
    note,
  };
}

function main() {
  const args = parseCliArgs(process.argv.slice(2));
  if (args.error) {
    console.error(args.error);
    process.exit(2);
  }

  let report;
  const outcomesPath = path.join(args.mutantsDir, 'outcomes.json');
  const txtNames = ['caught', 'missed', 'timeout', 'unviable'];
  const hasAnyTxt = txtNames.some((name) => fs.existsSync(path.join(args.mutantsDir, `${name}.txt`)));

  if (fs.existsSync(outcomesPath)) {
    try {
      const raw = JSON.parse(fs.readFileSync(outcomesPath, 'utf8'));
      report = summarizeOutcomesJson(raw, args.exitCode);
    } catch (err) {
      report = emptyReport(args.exitCode, `Failed to parse outcomes.json: ${err.message}`);
    }
  } else if (hasAnyTxt) {
    report = summarizeTextFiles(
      {
        caught: readLines(path.join(args.mutantsDir, 'caught.txt')),
        missed: readLines(path.join(args.mutantsDir, 'missed.txt')),
        timeout: readLines(path.join(args.mutantsDir, 'timeout.txt')),
        unviable: readLines(path.join(args.mutantsDir, 'unviable.txt')),
      },
      args.exitCode,
    );
  } else {
    report = emptyReport(args.exitCode, `No outcomes.json or outcome text files found in ${args.mutantsDir}`);
  }

  if (args.minCatchRatePct !== null) report = applyFloor(report, args.minCatchRatePct);

  fs.mkdirSync(path.dirname(args.outputPath), { recursive: true });
  fs.writeFileSync(args.outputPath, `${JSON.stringify(report, null, 2)}\n`);

  if (args.summaryMdPath) {
    fs.mkdirSync(path.dirname(args.summaryMdPath), { recursive: true });
    fs.writeFileSync(args.summaryMdPath, renderMutantsMarkdown(report));
  }
}

const isMain = process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) {
  main();
}

// Parses output from `cargo test --release -p zebra-core -- --ignored --nocapture`
// into a structured JSON report and concise Markdown step summary.
// Usage: node scripts/ci/summarize-nightly-oracle.mjs <oracle-log> <output-json> [summary-md]
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ANSI_RE = /\u001b\[[0-9;?]*[ -/]*[@-~]/g;

const MIN_RE = /^MIN\s+(\d+x\d+)\s+seed\s+(\d+):\s+greedy\s+(\d+)\s+best-of-(\d+)-restarts\s+(\d+)\s+pool\s+(\d+)\s+oracle\s+(Exact|AtLeastAbove)\((\d+)\)\s+in\s+(\S+)\s*$/;
const TIME_OK_RE = /^TIME\s+(\d+x\d+)\s+open\s+(\d+):\s+Ok\((\d+)\)\s+clues\s+in\s+(\S+)\s*$/;
const TIME_ERR_RE = /^TIME\s+(\d+x\d+)\s+open\s+(\d+):\s+Err\((.+)\)\s+clues\s+in\s+(\S+)\s*$/;
const CAP_RE = /^CAP\s+(\d+x\d+):\s+first\s+failure\s+after\s+open=(\d+)\s*$/;
const BAL_RE = /^BAL\s+(\d+x\d+)\s+open=\s*(\d+):\s+ok=\s*(\d+)\/(\d+)\s+rel=\s*(\d+)\s+V=\s*(\d+)%\((\d+)\)\s+N=\s*(\d+)%\((\d+)\)\s+D=\s*(\d+)%\((\d+)\)\s+B=\s*(\d+)%\((\d+)\)\s+ord\(V:(\d+)\/\d+\s+N:(\d+)\/\d+\s+B:(\d+)\/\d+\)\s+in\s+(\S+)\s*$/;
const STATS_JSON_RE = /^STATS_JSON\s+(\{.+\})\s*$/;
const STATS_KV_RE = /^STATS(?:\s+(\d+x\d+)(?:\s+open[=\s]+(\d+))?)?:\s+(.+)$/;
const TEST_RESULT_RE = /^test result:\s+(ok|FAILED)\.\s+(\d+)\s+passed;\s+(\d+)\s+failed;/;
const DURATION_RE = /^(\d+(?:\.\d+)?)(ns|µs|μs|us|ms|s)$/;

function stripAnsi(text) {
  return String(text ?? '').replace(ANSI_RE, '');
}

function round4(value) {
  return Math.round(value * 10000) / 10000;
}

export function parseDurationMs(raw) {
  if (typeof raw !== 'string') return null;
  const match = raw.trim().match(DURATION_RE);
  if (!match) return null;
  const value = Number(match[1]);
  if (!Number.isFinite(value)) return null;
  const unit = match[2];
  if (unit === 'ns') return round4(value / 1_000_000);
  if (unit === 'µs' || unit === 'μs' || unit === 'us') return round4(value / 1000);
  if (unit === 'ms') return round4(value);
  if (unit === 's') return round4(value * 1000);
  return null;
}

function parseKeyValues(text) {
  const fields = {};
  for (const token of text.trim().split(/\s+/)) {
    const eq = token.indexOf('=');
    if (eq <= 0) continue;
    const key = token.slice(0, eq);
    const rawVal = token.slice(eq + 1);
    const num = Number(rawVal);
    fields[key] = rawVal !== '' && Number.isFinite(num) ? num : rawVal;
  }
  return fields;
}

export function parseOracleLog(rawText) {
  const lines = stripAnsi(rawText).split(/\r?\n/);
  const min = [];
  const time = [];
  const cap = [];
  const balance = [];
  const stats = [];
  let testsPassed = 0;
  let testsFailed = 0;
  let sawTestResult = false;
  let allTestsOk = true;

  for (const rawLine of lines) {
    const line = rawLine.trim();
    if (!line) continue;

    let match = line.match(MIN_RE);
    if (match) {
      min.push({
        board: match[1],
        seed: Number(match[2]),
        greedy: Number(match[3]),
        restarts: Number(match[4]),
        bestOfRestarts: Number(match[5]),
        pool: Number(match[6]),
        oracleKind: match[7],
        oracleValue: Number(match[8]),
        durationMs: parseDurationMs(match[9]),
        durationRaw: match[9],
      });
      continue;
    }

    match = line.match(TIME_OK_RE);
    if (match) {
      time.push({
        board: match[1],
        open: Number(match[2]),
        status: 'ok',
        clues: Number(match[3]),
        error: null,
        durationMs: parseDurationMs(match[4]),
        durationRaw: match[4],
      });
      continue;
    }

    match = line.match(TIME_ERR_RE);
    if (match) {
      time.push({
        board: match[1],
        open: Number(match[2]),
        status: 'err',
        clues: null,
        error: match[3],
        durationMs: parseDurationMs(match[4]),
        durationRaw: match[4],
      });
      continue;
    }

    match = line.match(CAP_RE);
    if (match) {
      cap.push({
        board: match[1],
        openCeiling: Number(match[2]),
      });
      continue;
    }

    match = line.match(BAL_RE);
    if (match) {
      balance.push({
        board: match[1],
        open: Number(match[2]),
        ok: Number(match[3]),
        total: Number(match[4]),
        rel: Number(match[5]),
        vertical: { pct: Number(match[6]), count: Number(match[7]), ordered: Number(match[14]) },
        near: { pct: Number(match[8]), count: Number(match[9]), ordered: Number(match[15]) },
        directional: { pct: Number(match[10]), count: Number(match[11]) },
        between: { pct: Number(match[12]), count: Number(match[13]), ordered: Number(match[16]) },
        durationMs: parseDurationMs(match[17]),
        durationRaw: match[17],
      });
      continue;
    }

    match = line.match(STATS_JSON_RE);
    if (match) {
      try {
        const parsed = JSON.parse(match[1]);
        if (parsed && typeof parsed === 'object') stats.push(parsed);
      } catch {
        // Ignore malformed optional STATS_JSON lines.
      }
      continue;
    }

    match = line.match(STATS_KV_RE);
    if (match) {
      const entry = parseKeyValues(match[3]);
      if (match[1]) entry.board = match[1];
      if (match[2] !== undefined) entry.open = Number(match[2]);
      if (Object.keys(entry).length > 0) stats.push(entry);
      continue;
    }

    match = line.match(TEST_RESULT_RE);
    if (match) {
      sawTestResult = true;
      if (match[1] !== 'ok') allTestsOk = false;
      testsPassed += Number(match[2]);
      testsFailed += Number(match[3]);
    }
  }

  const hasMeasurements = min.length > 0 || time.length > 0 || cap.length > 0 || balance.length > 0 || stats.length > 0;
  return {
    schemaVersion: 1,
    tool: 'oracle',
    ok: hasMeasurements && testsFailed === 0 && (!sawTestResult || allTestsOk),
    min,
    time,
    cap,
    balance,
    stats,
    testsPassed,
    testsFailed,
  };
}

function escapeCell(value) {
  return String(value ?? '').replace(/\|/g, '\\|').replace(/\r?\n/g, ' ');
}

function formatMs(ms, raw) {
  if (raw) return raw;
  if (ms === null || ms === undefined) return '-';
  return `${ms}ms`;
}

export function renderOracleMarkdown(report) {
  const lines = ['### Nightly Oracle Report', ''];
  if (!report.ok) {
    lines.push(`> Status: failed (${report.note ?? `testsFailed=${report.testsFailed ?? 0}`})`, '');
  }

  if (report.cap.length > 0) {
    lines.push('#### Open-clue ceiling (`CAP`)', '');
    lines.push('| Board | Open ceiling |');
    lines.push('| --- | ---: |');
    for (const row of report.cap) {
      lines.push(`| \`${escapeCell(row.board)}\` | ${row.openCeiling} |`);
    }
    lines.push('');
  }

  if (report.time.length > 0) {
    lines.push('#### Generation time (`TIME`)', '');
    lines.push('| Board | Open | Result | Clues | Duration |');
    lines.push('| --- | ---: | --- | ---: | ---: |');
    for (const row of report.time) {
      const result = row.status === 'ok' ? 'ok' : `err (${escapeCell(row.error)})`;
      const clues = row.clues === null ? '-' : String(row.clues);
      lines.push(`| \`${escapeCell(row.board)}\` | ${row.open} | ${result} | ${clues} | ${escapeCell(formatMs(row.durationMs, row.durationRaw))} |`);
    }
    lines.push('');
  }

  if (report.min.length > 0) {
    lines.push('#### Greedy vs. exact minimum (`MIN`)', '');
    lines.push('| Board | Seed | Greedy | Best of restarts | Pool | Oracle | Duration |');
    lines.push('| --- | ---: | ---: | ---: | ---: | --- | ---: |');
    for (const row of report.min) {
      const oracleLabel = `${row.oracleKind}(${row.oracleValue})`;
      lines.push(`| \`${escapeCell(row.board)}\` | ${row.seed} | ${row.greedy} | ${row.bestOfRestarts} | ${row.pool} | \`${escapeCell(oracleLabel)}\` | ${escapeCell(formatMs(row.durationMs, row.durationRaw))} |`);
    }
    lines.push('');
  }

  if (report.balance.length > 0) {
    lines.push('#### Clue balance (`BAL`)', '');
    lines.push('| Board | Open | Ok | Rel | V | N | D | B | Duration |');
    lines.push('| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |');
    for (const row of report.balance) {
      lines.push(
        `| \`${escapeCell(row.board)}\` | ${row.open} | ${row.ok}/${row.total} | ${row.rel}`
          + ` | ${row.vertical.pct}% (${row.vertical.count})`
          + ` | ${row.near.pct}% (${row.near.count})`
          + ` | ${row.directional.pct}% (${row.directional.count})`
          + ` | ${row.between.pct}% (${row.between.count})`
          + ` | ${escapeCell(formatMs(row.durationMs, row.durationRaw))} |`,
      );
    }
    lines.push('');
  }

  if ((report.stats ?? []).length > 0) {
    lines.push('#### Generator stats (`STATS`)', '');
    lines.push('```json');
    lines.push(JSON.stringify(report.stats.slice(0, 20), null, 2));
    lines.push('```', '');
  }

  if (
    report.cap.length === 0
    && report.time.length === 0
    && report.min.length === 0
    && report.balance.length === 0
    && (report.stats ?? []).length === 0
  ) {
    lines.push('No oracle measurement lines were found in the log.', '');
  }

  return lines.join('\n');
}

function main() {
  const [inputPath, outputPath, summaryMdPath] = process.argv.slice(2);
  if (!inputPath || !outputPath) {
    console.error('Usage: node scripts/ci/summarize-nightly-oracle.mjs <oracle-log> <output-json> [summary-md]');
    process.exit(2);
  }

  let report;
  if (!fs.existsSync(inputPath)) {
    report = {
      schemaVersion: 1,
      tool: 'oracle',
      ok: false,
      min: [],
      time: [],
      cap: [],
      balance: [],
      stats: [],
      testsPassed: 0,
      testsFailed: 0,
      note: `Oracle log not found at ${inputPath}`,
    };
  } else {
    report = parseOracleLog(fs.readFileSync(inputPath, 'utf8'));
  }

  fs.mkdirSync(path.dirname(outputPath), { recursive: true });
  fs.writeFileSync(outputPath, `${JSON.stringify(report, null, 2)}\n`);

  if (summaryMdPath) {
    fs.mkdirSync(path.dirname(summaryMdPath), { recursive: true });
    fs.writeFileSync(summaryMdPath, renderOracleMarkdown(report));
  }
}

const isMain = process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) {
  main();
}

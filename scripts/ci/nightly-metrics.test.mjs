// Unit tests for nightly oracle, coverage, mutants, trends, and ci-metrics scripts.
// Run: node --test scripts/ci/nightly-metrics.test.mjs
import assert from 'node:assert/strict';
import test from 'node:test';

import { parseDurationMs, parseOracleLog, renderOracleMarkdown } from './summarize-nightly-oracle.mjs';
import { renderCoverageMarkdown, summarizeCoverageReport } from './summarize-nightly-coverage.mjs';
import {
  renderMutantsMarkdown,
  summarizeOutcomesJson,
  summarizeTextFiles,
  applyFloor,
} from './summarize-nightly-mutants.mjs';
import {
  buildTrendEntry,
  renderTrendsMarkdown,
  updateTrendsData,
} from './update-nightly-trends.mjs';
import { fetchMetricsFile, pushMetricsFile } from './publish-ci-metrics.mjs';

const SAMPLE_ORACLE_LOG = [
  'running 3 tests',
  'TIME 3x4 open 0: Ok(6) clues in 35.453µs',
  'TIME 3x4 open 3: Ok(7) clues in 24.217μs',
  'CAP 3x4: first failure after open=9',
  'BAL 3x4 open= 0: ok=20/20 rel= 134 V=24%(33) N= 7%(10) D=35%(48) B=32%(43) ord(V:19/33 N:9/10 B:17/43) in 563.751µs',
  'TIME 8x8 open 0: Ok(40) clues in 1.536029ms',
  'TIME 8x8 open 3: Err(TooHard) clues in 2.622309ms',
  'CAP 8x8: first failure after open=42',
  'MIN 3x4 seed 1: greedy 7 best-of-200-restarts 4 pool 147 oracle AtLeastAbove(3) in 2.160123374s',
  'MIN 3x4 seed 2: greedy 6 best-of-200-restarts 4 pool 147 oracle Exact(4) in 466.380585ms',
  'STATS_JSON {"board":"3x4","open":0,"retries":2,"rejected":1}',
  'STATS 4x4 open=0: retries=5 rejected=2',
  'test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 115 filtered out; finished in 10.26s',
].join('\n');

test('parseDurationMs handles ns, micro, ms, and s units', () => {
  assert.equal(parseDurationMs('500ns'), 0.0005);
  assert.equal(parseDurationMs('35.453µs'), 0.0355);
  assert.equal(parseDurationMs('24.217μs'), 0.0242);
  assert.equal(parseDurationMs('12.5us'), 0.0125);
  assert.equal(parseDurationMs('1.536029ms'), 1.536);
  assert.equal(parseDurationMs('2.160123374s'), 2160.1234);
  assert.equal(parseDurationMs('invalid'), null);
});

test('parseOracleLog extracts MIN, TIME, CAP, BAL, and optional STATS', () => {
  const report = parseOracleLog(SAMPLE_ORACLE_LOG);
  assert.equal(report.ok, true);
  assert.equal(report.testsPassed, 3);
  assert.equal(report.testsFailed, 0);

  assert.equal(report.cap.length, 2);
  assert.deepEqual(report.cap[0], { board: '3x4', openCeiling: 9 });
  assert.deepEqual(report.cap[1], { board: '8x8', openCeiling: 42 });

  assert.equal(report.time.length, 4);
  assert.equal(report.time[0].status, 'ok');
  assert.equal(report.time[0].clues, 6);
  assert.equal(report.time[3].status, 'err');
  assert.equal(report.time[3].error, 'TooHard');
  assert.equal(report.time[3].clues, null);

  assert.equal(report.min.length, 2);
  assert.deepEqual(report.min[0], {
    board: '3x4',
    seed: 1,
    greedy: 7,
    restarts: 200,
    bestOfRestarts: 4,
    pool: 147,
    oracleKind: 'AtLeastAbove',
    oracleValue: 3,
    durationMs: 2160.1234,
    durationRaw: '2.160123374s',
  });
  assert.equal(report.min[1].oracleKind, 'Exact');
  assert.equal(report.min[1].oracleValue, 4);

  assert.equal(report.balance.length, 1);
  assert.equal(report.balance[0].rel, 134);
  assert.deepEqual(report.balance[0].vertical, { pct: 24, count: 33, ordered: 19 });

  assert.equal(report.stats.length, 2);
  assert.deepEqual(report.stats[0], { board: '3x4', open: 0, retries: 2, rejected: 1 });
  assert.deepEqual(report.stats[1], { board: '4x4', open: 0, retries: 5, rejected: 2 });

  const md = renderOracleMarkdown(report);
  assert.match(md, /### Nightly Oracle Report/);
  assert.match(md, /Open-clue ceiling/);
  assert.match(md, /`3x4` \| 9/);
  assert.match(md, /Exact\(4\)/);
  assert.equal(md.includes('\u2014'), false);
});

test('summarizeCoverageReport aggregates per-crate stats and lowest-coverage files', () => {
  const sample = {
    version: '3.0.1',
    type: 'llvm.coverage.json.export',
    data: [
      {
        files: [
          {
            filename: '/home/runner/work/Zebra-Puzzle/Zebra-Puzzle/crates/core/src/deduce.rs',
            summary: {
              lines: { count: 200, covered: 180, percent: 90.0 },
              functions: { count: 20, covered: 18, percent: 90.0 },
              regions: { count: 300, covered: 270, percent: 90.0 },
            },
          },
          {
            filename: '/home/runner/work/Zebra-Puzzle/Zebra-Puzzle/crates/core/src/oracle.rs',
            summary: {
              lines: { count: 100, covered: 40, percent: 40.0 },
              functions: { count: 10, covered: 4, percent: 40.0 },
              regions: { count: 150, covered: 60, percent: 40.0 },
            },
          },
          {
            filename: 'crates/data/src/lib.rs',
            summary: {
              lines: { count: 50, covered: 45, percent: 90.0 },
              functions: { count: 5, covered: 5, percent: 100.0 },
              regions: { count: 80, covered: 72, percent: 90.0 },
            },
          },
        ],
        totals: {
          lines: { count: 350, covered: 265, percent: 75.714 },
          functions: { count: 35, covered: 27, percent: 77.143 },
          regions: { count: 530, covered: 402, percent: 75.849 },
        },
      },
    ],
  };

  const report = summarizeCoverageReport(sample);
  assert.equal(report.ok, true);
  assert.equal(report.totals.lines.percent, 75.71);
  assert.equal(report.crates.length, 2);
  assert.equal(report.crates[0].name, 'zebra-core');
  assert.equal(report.crates[0].files, 2);
  assert.equal(report.crates[0].lines.covered, 220);
  assert.equal(report.crates[0].lines.count, 300);
  assert.equal(report.crates[0].lines.percent, 73.33);
  assert.equal(report.crates[1].name, 'zebra-data');
  assert.equal(report.lowCoverageFiles[0].file, 'crates/core/src/oracle.rs');

  const md = renderCoverageMarkdown(report);
  assert.match(md, /\| `zebra-core` \| 2 \| 73\.33% \(220\/300\)/);
  assert.match(md, /\| \*\*TOTAL\*\* \| \*\*3\*\* \| \*\*75\.71% \(265\/350\)\*\*/);
  assert.equal(md.includes('\u2014'), false);
});

test('summarizeOutcomesJson computes totals, catch rate, and package breakdown', () => {
  const outcomes = {
    cargo_mutants_version: '25.2.0',
    start_time: '2026-12-23T10:00:00Z',
    end_time: '2026-12-23T10:02:05Z',
    total_mutants: 5,
    caught: 2,
    missed: 1,
    timeout: 1,
    unviable: 1,
    outcomes: [
      { scenario: 'Baseline', summary: 'Success' },
      {
        scenario: {
          Mutant: {
            name: 'crates/core/src/deduce.rs:235:1: replace | with ^ in filter_clue',
            package: 'zebra-core',
            file: 'crates/core/src/deduce.rs',
            span: { start: { line: 235, column: 1 }, end: { line: 235, column: 2 } },
            replacement: '^',
          },
        },
        summary: 'CaughtMutant',
      },
      {
        scenario: {
          Mutant: {
            name: 'crates/core/src/deduce.rs:123:1: replace < with <= in position_bit',
            package: 'zebra-core',
            file: 'crates/core/src/deduce.rs',
            span: { start: { line: 123, column: 1 }, end: { line: 123, column: 2 } },
            replacement: '<=',
          },
        },
        summary: 'MissedMutant',
      },
      {
        scenario: {
          Mutant: {
            name: 'crates/core/src/generate.rs:42:1: replace + with *',
            package: 'zebra-core',
            file: 'crates/core/src/generate.rs',
            span: { start: { line: 42, column: 1 }, end: { line: 42, column: 2 } },
            replacement: '*',
          },
        },
        summary: 'Timeout',
      },
      {
        scenario: {
          Mutant: {
            name: 'crates/data/src/lib.rs:10:1: replace true with false',
            package: 'zebra-data',
            file: 'crates/data/src/lib.rs',
            span: { start: { line: 10, column: 1 }, end: { line: 10, column: 5 } },
            replacement: 'false',
          },
        },
        summary: 'CaughtMutant',
      },
      {
        scenario: {
          Mutant: {
            name: 'crates/text/src/lib.rs:5:1: delete statement',
            package: 'zebra-text',
            file: 'crates/text/src/lib.rs',
            span: { start: { line: 5, column: 1 }, end: { line: 5, column: 10 } },
            replacement: '',
          },
        },
        summary: 'Unviable',
      },
    ],
  };

  const report = summarizeOutcomesJson(outcomes, 3);
  assert.equal(report.ok, false);
  assert.equal(report.exitCode, 3);
  assert.equal(report.baselineOk, true);
  assert.equal(report.durationSeconds, 125);
  assert.equal(report.catchRatePct, 50);
  assert.equal(report.packages.length, 3);
  assert.equal(report.packages[0].package, 'zebra-core');
  assert.equal(report.packages[0].catchRatePct, 33.33);
  assert.equal(report.packages[1].package, 'zebra-data');
  assert.equal(report.packages[1].catchRatePct, 100);
  assert.equal(report.packages[2].package, 'zebra-text');
  assert.equal(report.packages[2].catchRatePct, null);
  assert.equal(report.missedMutants.length, 1);
  assert.equal(report.timeoutMutants.length, 1);

  const md = renderMutantsMarkdown(report);
  assert.match(md, /### Nightly Mutation Testing Report/);
  assert.match(md, /2m 5s/);
  assert.match(md, /`zebra-data`/);
  assert.equal(md.includes('\u2014'), false);
});

test('applyFloor passes a finished run at the floor and fails everything else', () => {
  const report = { exitCode: 2, baselineOk: true, catchRatePct: 85 };
  assert.equal(applyFloor(report, 85).ok, true);
  assert.equal(applyFloor({ ...report, exitCode: 3 }, 85).ok, true);
  assert.equal(applyFloor(report, 85).failure, null);

  const low = applyFloor(report, 85.01);
  assert.equal(low.ok, false);
  assert.match(low.failure, /85\.00% of mutants, below the floor of 85\.01%/);

  for (const broken of [
    { exitCode: 1 },
    { exitCode: 4 },
    { exitCode: null },
    { baselineOk: false },
    { baselineOk: null },
    { catchRatePct: null },
    { note: 'no outcomes found' },
  ]) {
    const judged = applyFloor({ ...report, ...broken }, 0);
    assert.equal(judged.ok, false, JSON.stringify(broken));
    assert.ok(judged.failure, JSON.stringify(broken));
  }
});

test('summarizeTextFiles falls back cleanly when outcomes.json is missing', () => {
  const report = summarizeTextFiles(
    {
      caught: ['crates/core/src/lib.rs:10:1: replace + with -'],
      missed: ['crates/data/src/lib.rs:20:1: replace == with !='],
      timeout: [],
      unviable: ['crates/text/src/lib.rs:30:1: replace true with false'],
    },
    2,
  );
  assert.equal(report.source, 'text-files');
  assert.equal(report.totalMutants, 3);
  assert.equal(report.catchRatePct, 50);
  assert.equal(report.packages.length, 3);
});

test('updateTrendsData enforces rolling window, deduplicates runId, and renders deltas', () => {
  const entry1 = buildTrendEntry({
    oracle: { ok: true, cap: [{ board: '3x4', openCeiling: 9 }], time: [{ board: '3x4', open: 0, status: 'ok', durationMs: 0.04 }] },
    coverage: { ok: true, totals: { lines: { percent: 66.0 }, functions: { percent: 54.0 }, regions: { percent: 65.0 } }, crates: [] },
    mutants: { source: 'outcomes.json', totalMutants: 100, caught: 70, missed: 20, timeout: 2, unviable: 8, catchRatePct: 76.09, packages: [] },
    runId: '100',
    sha: 'aaaaaaa1111',
    date: '2026-12-22T03:17:00.000Z',
  });
  const entry2 = buildTrendEntry({
    oracle: { ok: true, cap: [{ board: '3x4', openCeiling: 8 }], time: [{ board: '3x4', open: 0, status: 'ok', durationMs: 0.05 }] },
    coverage: { ok: true, totals: { lines: { percent: 65.5 }, functions: { percent: 54.5 }, regions: { percent: 65.0 } }, crates: [] },
    mutants: { source: 'outcomes.json', totalMutants: 100, caught: 68, missed: 22, timeout: 2, unviable: 8, catchRatePct: 73.91, packages: [] },
    runId: '101',
    sha: 'bbbbbbb2222',
    date: '2026-12-23T03:17:00.000Z',
  });

  let trends = updateTrendsData(null, entry1, 2);
  trends = updateTrendsData(trends, entry2, 2);
  assert.equal(trends.entries.length, 2);

  // Deduplicate same runId.
  trends = updateTrendsData(trends, { ...entry2, sha: 'ccccccc' }, 2);
  assert.equal(trends.entries.length, 2);
  assert.equal(trends.entries[1].sha, 'ccccccc');

  // Enforce rolling maxEntries window.
  const entry3 = { ...entry2, runId: '102', date: '2026-12-24T03:17:00.000Z' };
  trends = updateTrendsData(trends, entry3, 2);
  assert.equal(trends.entries.length, 2);
  assert.equal(trends.entries[0].runId, '101');
  assert.equal(trends.entries[1].runId, '102');

  const md = renderTrendsMarkdown(updateTrendsData(updateTrendsData(null, entry1, 90), entry2, 90));
  assert.match(md, /-0\.50% \(regression\)/);
  assert.match(md, /\+2 \(regression\)/);
  assert.match(md, /\| `3x4` \| 8 \| 9 \| -1 \(regression\) \|/);
  assert.equal(md.includes('\u2014'), false);
});

test('publish-ci-metrics creates orphan branch, updates via base_tree, and skips no-ops', () => {
  const calls = [];
  const state = { hasBranch: false, fileContent: null, commitCount: 0 };

  const mockApi = (endpoint, opts = {}) => {
    calls.push({ endpoint, method: opts.method ?? 'GET', body: opts.body ?? null });
    if (endpoint.startsWith('repos/o/r/git/ref/heads/ci-metrics')) {
      if (!state.hasBranch) throw new Error('HTTP 404: Not Found');
      return { object: { sha: `commit-${state.commitCount}` } };
    }
    if (endpoint.startsWith('repos/o/r/contents/nightly-trends.json?ref=ci-metrics')) {
      if (!state.hasBranch || state.fileContent === null) throw new Error('HTTP 404: Not Found');
      return { content: Buffer.from(state.fileContent, 'utf8').toString('base64') };
    }
    if (endpoint.startsWith('repos/o/r/git/commits/commit-')) {
      return { tree: { sha: `tree-${state.commitCount}` } };
    }
    if (endpoint === 'repos/o/r/git/blobs') {
      return { sha: `blob-${calls.length}` };
    }
    if (endpoint === 'repos/o/r/git/trees') {
      return { sha: `tree-new-${calls.length}` };
    }
    if (endpoint === 'repos/o/r/git/commits') {
      state.commitCount += 1;
      return { sha: `commit-${state.commitCount}` };
    }
    if (endpoint === 'repos/o/r/git/refs') {
      state.hasBranch = true;
      return {};
    }
    if (endpoint === 'repos/o/r/git/refs/heads/ci-metrics' && opts.method === 'PATCH') {
      return {};
    }
    throw new Error(`Unexpected API call: ${endpoint}`);
  };

  assert.equal(fetchMetricsFile({ repo: 'o/r', branch: 'ci-metrics', remotePath: 'nightly-trends.json', api: mockApi }), null);

  const created = pushMetricsFile({
    repo: 'o/r',
    branch: 'ci-metrics',
    remotePath: 'nightly-trends.json',
    content: '{"entries":[1]}\n',
    message: 'init',
    api: mockApi,
  });
  assert.equal(created.updated, true);
  assert.equal(created.createdBranch, true);
  const createCommitCall = calls.find((c) => c.endpoint === 'repos/o/r/git/commits');
  assert.deepEqual(createCommitCall.body.parents, []);
  state.fileContent = '{"entries":[1]}\n';

  const noop = pushMetricsFile({
    repo: 'o/r',
    branch: 'ci-metrics',
    remotePath: 'nightly-trends.json',
    content: '{"entries":[1]}\n',
    message: 'noop',
    api: mockApi,
  });
  assert.equal(noop.updated, false);
  assert.equal(noop.reason, 'unchanged');

  const updated = pushMetricsFile({
    repo: 'o/r',
    branch: 'ci-metrics',
    remotePath: 'nightly-trends.json',
    content: '{"entries":[1,2]}\n',
    message: 'update',
    api: mockApi,
  });
  assert.equal(updated.updated, true);
  assert.equal(updated.createdBranch, false);
  const treeCalls = calls.filter((c) => c.endpoint === 'repos/o/r/git/trees');
  assert.equal(treeCalls[1].body.base_tree, 'tree-1');
});

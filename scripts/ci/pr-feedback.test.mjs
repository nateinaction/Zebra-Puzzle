// Unit tests for PR CI feedback scripts: parse-cargo, summarize-e2e, and post-pr-comment.
// Run: node --test scripts/ci/pr-feedback.test.mjs
import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';

import {
  formatDurationMs as formatCheckDurationMs,
  parseCheckDir,
  renderMarkdown,
} from './parse-cargo.mjs';
import { summarizePlaywrightReport } from './summarize-e2e.mjs';
import { buildCompactDigest, renderComment } from './post-pr-comment.mjs';

test('formatDurationMs formats sub-second, second, and minute durations', () => {
  assert.equal(formatCheckDurationMs(null), '-');
  assert.equal(formatCheckDurationMs(undefined), '-');
  assert.equal(formatCheckDurationMs(0), '0ms');
  assert.equal(formatCheckDurationMs(420), '420ms');
  assert.equal(formatCheckDurationMs(1250), '1.3s');
  assert.equal(formatCheckDurationMs(61_000), '1m 1s');
  assert.equal(formatCheckDurationMs(119_600), '2m 0s');
});

test('parseCheckDir records per-step durationMs, totalDurationMs, and renders Markdown', () => {
  const tmpDir = fs.mkdtempSync(path.join(os.tmpdir(), 'zebra-parse-cargo-'));
  try {
    fs.writeFileSync(path.join(tmpDir, 'fmt.exit'), '0\n');
    fs.writeFileSync(path.join(tmpDir, 'fmt.duration'), '150\n');
    fs.writeFileSync(path.join(tmpDir, 'clippy_native.exit'), '0\n');
    fs.writeFileSync(path.join(tmpDir, 'clippy_native.duration'), '2400\n');
    fs.writeFileSync(path.join(tmpDir, 'test_native.exit'), '1\n');
    fs.writeFileSync(path.join(tmpDir, 'test_native.duration'), '5100\n');
    fs.writeFileSync(
      path.join(tmpDir, 'test_native.log'),
      'test work_counts::gate ... FAILED\n\n---- work_counts::gate stdout ----\nactual=10 > limit=8\n',
    );
    // Missing duration file stays null without failing.
    fs.writeFileSync(path.join(tmpDir, 'doctests.exit'), '0\n');

    const report = parseCheckDir(tmpDir);
    assert.equal(report.ok, false);
    assert.equal(report.totalDurationMs, 7650);
    assert.equal(report.steps.length, 4);
    assert.deepEqual(
      report.steps.map((s) => ({ id: s.id, ok: s.ok, durationMs: s.durationMs })),
      [
        { id: 'fmt', ok: true, durationMs: 150 },
        { id: 'clippy_native', ok: true, durationMs: 2400 },
        { id: 'test_native', ok: false, durationMs: 5100 },
        { id: 'doctests', ok: true, durationMs: null },
      ],
    );
    assert.equal(report.failedTests.length, 1);
    assert.equal(report.failedTests[0].name, 'work_counts::gate');

    const md = renderMarkdown(report);
    assert.match(md, /Total step duration: 7\.7s/);
    assert.match(md, /\| Step \| Status \| Duration \| Repro \|/);
    assert.match(md, /\| Format \| pass \| 150ms \| - \|/);
    assert.match(md, /\| Test \(native\) \| FAIL \| 5\.1s \|/);
    assert.match(md, /\| Doctests \| pass \| - \| - \|/);
    assert.equal(md.includes('\u2014'), false);
  } finally {
    fs.rmSync(tmpDir, { recursive: true, force: true });
  }
});

test('summarizePlaywrightReport captures console warnings, passing durations, and top 10 slowest specs', () => {
  const b64 = (value) => Buffer.from(JSON.stringify(value), 'utf8').toString('base64');

  const manyPassingSpecs = Array.from({ length: 12 }, (_, idx) => ({
    title: `passing spec ${String(idx + 1).padStart(2, '0')}`,
    file: 'tests/gameplay.spec.mjs',
    line: idx + 1,
    tests: [
      {
        results: [
          {
            status: 'passed',
            duration: (idx + 1) * 100,
            attachments: idx === 11
              ? [
                  {
                    name: 'console-warnings.json',
                    contentType: 'application/json',
                    body: b64([
                      'zebra_web::storage: stored data is unreadable reason=malformed',
                      'zebra: could not read saved theme: SyntaxError',
                    ]),
                  },
                ]
              : [],
          },
        ],
      },
    ],
  }));

  const raw = {
    stats: { duration: 4200 },
    errors: [],
    suites: [
      {
        title: 'gameplay.spec.mjs',
        suites: [],
        specs: [
          ...manyPassingSpecs,
          {
            title: 'skipped spec',
            file: 'tests/gameplay.spec.mjs',
            line: 99,
            tests: [{ results: [{ status: 'skipped', duration: 9999, attachments: [] }] }],
          },
          {
            title: 'failing spec',
            file: 'tests/setup-and-data.spec.mjs',
            line: 42,
            tests: [
              {
                results: [
                  {
                    status: 'failed',
                    duration: 1500,
                    errors: [{ message: 'unexpected console warnings', stack: 'Error: boom' }],
                    attachments: [
                      {
                        name: 'diagnostics.json',
                        contentType: 'application/json',
                        body: b64({
                          consoleMessages: [
                            { type: 'warning', text: 'zebra_web::setup_screen: no puzzle fits' },
                          ],
                          consoleWarnings: ['zebra_web::setup_screen: no puzzle fits'],
                        }),
                      },
                    ],
                  },
                ],
              },
            ],
          },
        ],
      },
    ],
  };

  const summary = summarizePlaywrightReport(raw);
  assert.equal(summary.ok, false);
  assert.equal(summary.passed, 12);
  assert.equal(summary.failed, 1);
  assert.equal(summary.skipped, 1);
  assert.equal(summary.durationMs, 4200);
  // Sum of 100..1200 (=7800) + failing 1500 (=9300), excluding skipped.
  assert.equal(summary.totalTestDurationMs, 9300);
  assert.equal(summary.slowestSpecs.length, 10);
  assert.deepEqual(summary.slowestSpecs[0], {
    title: 'failing spec',
    file: 'tests/setup-and-data.spec.mjs',
    line: 42,
    status: 'failed',
    durationMs: 1500,
  });
  assert.deepEqual(summary.slowestSpecs[1], {
    title: 'passing spec 12',
    file: 'tests/gameplay.spec.mjs',
    line: 12,
    status: 'passed',
    durationMs: 1200,
  });
  assert.equal(summary.slowestSpecs[9].durationMs, 400);

  assert.equal(summary.consoleWarnings.total, 3);
  assert.equal(summary.consoleWarnings.tests, 2);
  assert.equal(summary.consoleWarnings.items[0].title, 'passing spec 12');
  assert.equal(summary.consoleWarnings.items[0].count, 2);
  assert.equal(summary.consoleWarnings.items[1].title, 'failing spec');
  assert.equal(summary.consoleWarnings.items[1].count, 1);
});

test('renderComment and buildCompactDigest include warnings, slowest specs, and check timings', () => {
  const unified = {
    repo: 'nateinaction/Zebra-Puzzle',
    runId: '12345',
    sha: 'abcdef1234567890',
    jobs: { check: 'success', site: 'failure' },
    check: {
      ok: true,
      totalDurationMs: 12_340,
      steps: [
        { id: 'clippy_native', label: 'Lint (native)', ok: true, exitCode: 0, durationMs: 4200 },
        { id: 'test_native', label: 'Test (native)', ok: true, exitCode: 0, durationMs: 8140 },
      ],
      diagnostics: [],
      failedTests: [],
      rawFailures: [],
    },
    e2e: {
      ok: false,
      passed: 89,
      failed: 1,
      durationMs: 24_500,
      totalTestDurationMs: 65_200,
      slowestSpecs: [
        { title: 'slow accessibility audit', file: 'tests/security-offline-a11y.spec.mjs', line: 10, status: 'passed', durationMs: 12_300 },
        { title: 'broken warn check', file: 'tests/gameplay.spec.mjs', line: 20, status: 'failed', durationMs: 1400 },
      ],
      consoleWarnings: {
        total: 2,
        tests: 2,
        items: [
          {
            title: 'unreadable stored data',
            file: 'tests/setup-and-data.spec.mjs',
            line: 305,
            status: 'passed',
            count: 1,
            excerpts: ['zebra_web::storage: stored data is unreadable reason=malformed'],
          },
          {
            title: 'broken warn check',
            file: 'tests/gameplay.spec.mjs',
            line: 20,
            status: 'failed',
            count: 1,
            excerpts: ['zebra_web::session: unexpected warning'],
          },
        ],
      },
      failures: [
        {
          title: 'broken warn check',
          file: 'tests/gameplay.spec.mjs',
          line: 20,
          reproCommand: 'cd e2e && npx playwright test tests/gameplay.spec.mjs:20',
          error: 'unexpected console warnings',
          diagnostics: {
            consoleMessages: [{ type: 'warning', text: 'zebra_web::session: unexpected warning' }],
            consoleWarnings: ['zebra_web::session: unexpected warning'],
          },
        },
      ],
    },
    visual: null,
    size: null,
    hooks: null,
    deny: null,
    fuzz: null,
    reproducible: null,
    mutants: null,
    conformanceNote: null,
  };

  const md = renderComment(unified, {});
  assert.match(md, /### Browser E2E: 89 passed, 1 failed \(24\.5s\), 2 console warning\(s\)/);
  assert.match(md, /Console warnings:/);
  assert.match(md, /<details><summary>Console warnings \(2 across 2 test\(s\)\)<\/summary>/);
  assert.match(md, /<details><summary>Slowest E2E specs \(top 2, wall 24\.5s, cumulative 1m 5s\)<\/summary>/);
  assert.match(md, /\| slow accessibility audit \| passed \| 12\.3s \|/);
  assert.match(md, /<details><summary>Rust check timings \(total 12\.3s\)<\/summary>/);
  assert.match(md, /\| Test \(native\) \(`test_native`\) \| pass \| 8\.1s \|/);
  assert.equal(md.includes('\u2014'), false);

  const digest = JSON.parse(buildCompactDigest(unified));
  assert.equal(digest.check.totalDurationMs, 12_340);
  assert.deepEqual(digest.check.steps, [
    { id: 'clippy_native', ok: true, durationMs: 4200 },
    { id: 'test_native', ok: true, durationMs: 8140 },
  ]);
  assert.equal(digest.e2e.durationMs, 24_500);
  assert.equal(digest.e2e.totalTestDurationMs, 65_200);
  assert.equal(digest.e2e.consoleWarnings.total, 2);
  assert.equal(digest.e2e.slowestSpecs[0].title, 'slow accessibility audit');
  assert.deepEqual(digest.e2e.failures[0].consoleWarnings, ['zebra_web::session: unexpected warning']);
});

test('renderComment and buildCompactDigest render passing and failing Lighthouse reports', () => {
  const baseUnified = {
    repo: 'nateinaction/Zebra-Puzzle',
    runId: '99999',
    sha: '1234567890abcdef',
    jobs: { site: 'success' },
    check: null,
    e2e: null,
    visual: null,
    size: null,
    hooks: null,
    deny: null,
    fuzz: null,
    reproducible: null,
    mutants: null,
    conformanceNote: null,
  };

  const passing = {
    ...baseUnified,
    lighthouse: {
      ok: true,
      formFactor: 'mobile',
      runs: 3,
      categories: { performance: 94, accessibility: 100, 'best-practices': 100, seo: 100 },
      metrics: { fcpMs: 911, lcpMs: 3154, tbtMs: 0, cls: 0, speedIndexMs: 911 },
      gates: {
        categories: { performance: 90, accessibility: 100, 'best-practices': 100, seo: 100 },
        metrics: { tbtMs: 100, cls: 0.01 },
      },
      failures: [],
      notableAudits: [{ id: 'largest-contentful-paint', title: 'Largest Contentful Paint', score: 74, displayValue: '3.2 s' }],
      reproCommand: 'cd e2e && npm run lighthouse',
    },
  };
  const passMd = renderComment(passing, {});
  assert.match(passMd, /### Lighthouse \(mobile, median of 3 runs\): pass/);
  assert.match(passMd, /\| Performance \| 94 \| >= 90 \| pass \|/);
  assert.match(passMd, /\| SEO \| 100 \| >= 100 \| pass \|/);
  assert.match(passMd, /Core Web Vitals: FCP \*\*911ms\*\*, LCP \*\*3\.2s\*\*, TBT \*\*0ms\*\* \(<= 100ms\), CLS \*\*0\*\* \(<= 0\.01\), Speed Index \*\*911ms\*\*/);
  assert.equal(passMd.includes('Gate failures:'), false);
  assert.equal(passMd.includes('\u2014'), false);

  const passDigest = JSON.parse(buildCompactDigest(passing));
  assert.equal(passDigest.lighthouse.ok, true);
  assert.equal(passDigest.lighthouse.categories.performance, 94);
  assert.equal(passDigest.lighthouse.metrics.lcpMs, 3154);

  const failing = {
    ...baseUnified,
    jobs: { site: 'failure' },
    lighthouse: {
      ok: false,
      formFactor: 'mobile',
      runs: 3,
      categories: { performance: 82, accessibility: 100, 'best-practices': 100, seo: 90 },
      metrics: { fcpMs: 1200, lcpMs: 4100, tbtMs: 180, cls: 0, speedIndexMs: 1800 },
      gates: {
        categories: { performance: 90, accessibility: 100, 'best-practices': 100, seo: 100 },
        metrics: { tbtMs: 100, cls: 0.01 },
      },
      failures: [
        { kind: 'category', id: 'performance', actual: 82, threshold: 90, message: 'performance score 82 < 90' },
        { kind: 'category', id: 'seo', actual: 90, threshold: 100, message: 'seo score 90 < 100' },
        { kind: 'metric', id: 'tbtMs', actual: 180, threshold: 100, message: 'TBT 180ms > 100ms' },
      ],
      notableAudits: [
        { id: 'meta-description', title: 'Document does not have a meta description', score: 0, displayValue: null },
      ],
      reproCommand: 'cd e2e && npm run lighthouse',
    },
  };
  const failMd = renderComment(failing, {});
  assert.match(failMd, /### Lighthouse \(mobile, median of 3 runs\): \*\*FAIL\*\*/);
  assert.match(failMd, /\| Performance \| 82 \| >= 90 \| \*\*FAIL\*\* \|/);
  assert.match(failMd, /\| SEO \| 90 \| >= 100 \| \*\*FAIL\*\* \|/);
  assert.match(failMd, /Repro: `cd e2e && npm run lighthouse`/);
  assert.match(failMd, /- performance score 82 < 90/);
  assert.match(failMd, /- `meta-description`: Document does not have a meta description \[0\]/);
  assert.equal(failMd.includes('\u2014'), false);
});

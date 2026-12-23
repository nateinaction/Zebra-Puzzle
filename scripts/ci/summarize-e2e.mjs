// Converts Playwright Test's verbose JSON report into a compact LLM-friendly summary.
// Usage: node scripts/ci/summarize-e2e.mjs <playwright-json> <output-json>
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ANSI_RE = /\u001b\[[0-9;?]*[ -/]*[@-~]/g;
const MAX_FAILURES = 25;
const MAX_SLOWEST_SPECS = 10;
const MAX_CONSOLE_WARNING_TESTS = 25;
const MAX_WARNING_EXCERPTS_PER_TEST = 5;
const MAX_WARNING_TEXT = 300;
const MAX_TEXT = 3000;

function stripAnsi(text) {
  return String(text ?? '').replace(ANSI_RE, '');
}

function truncate(text, limit = MAX_TEXT) {
  const s = stripAnsi(text).trim();
  return s.length <= limit ? s : `${s.slice(0, limit)}\n...(truncated)`;
}

function collectSpecs(suite, prefix, out) {
  const nextPrefix = suite.title ? [...prefix, suite.title] : prefix;
  for (const spec of suite.specs ?? []) {
    out.push({ spec, parents: nextPrefix });
  }
  for (const child of suite.suites ?? []) {
    collectSpecs(child, nextPrefix, out);
  }
}

function readOptionalFile(filePath) {
  if (!filePath || !fs.existsSync(filePath)) return null;
  try {
    return fs.readFileSync(filePath, 'utf8');
  } catch {
    return null;
  }
}

function readAttachmentText(attachment, limit = null) {
  if (!attachment) return null;
  let raw = null;
  if (attachment.body) {
    raw = Buffer.from(attachment.body, 'base64').toString('utf8');
  } else if (attachment.path) {
    raw = readOptionalFile(attachment.path);
  }
  if (raw === null) return null;
  return limit === null ? raw : truncate(raw, limit);
}

function readAttachmentJson(attachment) {
  const raw = readAttachmentText(attachment);
  if (!raw) return null;
  try {
    return JSON.parse(raw);
  } catch {
    return null;
  }
}

function buildReproCommand(file, line) {
  if (!file) return 'cd e2e && npm test';
  const loc = line ? `${file}:${line}` : file;
  return `cd e2e && npx playwright test ${loc}`;
}

function buildTestTitle(spec, parents) {
  return [...parents.filter((p) => p && !p.endsWith('.spec.mjs')), spec.title].join(' > ');
}

function extractConsoleWarnings(result, diagnostics) {
  const attachments = result.attachments ?? [];
  const warningAttachment = attachments.find((a) => a.name === 'console-warnings.json');
  const attached = readAttachmentJson(warningAttachment);
  if (Array.isArray(attached)) {
    return attached.map((entry) => stripAnsi(entry).trim()).filter(Boolean);
  }
  if (Array.isArray(diagnostics?.consoleWarnings)) {
    return diagnostics.consoleWarnings.map((entry) => stripAnsi(entry).trim()).filter(Boolean);
  }
  if (Array.isArray(diagnostics?.consoleMessages)) {
    return diagnostics.consoleMessages
      .filter((m) => m?.type === 'warning')
      .map((m) => stripAnsi(m.text).trim())
      .filter(Boolean);
  }
  return [];
}

function extractFailure(spec, parents, result, diagnostics) {
  const err = result.errors?.[0] ?? result.error ?? {};
  const attachments = result.attachments ?? [];
  const screenshot = attachments.find((a) => a.contentType === 'image/png' && a.path)?.path ?? null;
  const trace = attachments.find((a) => a.name === 'trace' && a.path)?.path ?? null;
  const errorCtxAttachment = attachments.find((a) => a.name === 'error-context');
  const errorContext = readAttachmentText(errorCtxAttachment, MAX_TEXT);

  const file = spec.file ?? null;
  const line = spec.line ?? null;
  return {
    title: buildTestTitle(spec, parents),
    file,
    line,
    column: spec.column ?? null,
    reproCommand: buildReproCommand(file, line),
    status: result.status ?? 'failed',
    durationMs: Math.max(0, Math.round(result.duration ?? 0)),
    error: truncate(err.message ?? 'test failed', 1500),
    stack: truncate(err.stack ?? '', 1500),
    screenshot,
    trace,
    diagnostics,
    errorContext,
  };
}

export function summarizePlaywrightReport(raw) {
  const specs = [];
  for (const suite of raw.suites ?? []) {
    collectSpecs(suite, [], specs);
  }

  let passed = 0;
  let failed = 0;
  let skipped = 0;
  let totalTestDurationMs = 0;
  let totalConsoleWarnings = 0;
  let testsWithWarnings = 0;
  const failures = [];
  const timedSpecs = [];
  const warningItems = [];

  for (const { spec, parents } of specs) {
    for (const testEntry of spec.tests ?? []) {
      const results = testEntry.results ?? [];
      const last = results[results.length - 1];
      if (!last) continue;

      const title = buildTestTitle(spec, parents);
      const file = spec.file ?? null;
      const line = spec.line ?? null;
      const durationMs = Math.max(0, Math.round(last.duration ?? 0));
      const status = last.status ?? 'unknown';

      const diagAttachment = (last.attachments ?? []).find((a) => a.name === 'diagnostics.json');
      const diagnostics = readAttachmentJson(diagAttachment);
      const warnings = extractConsoleWarnings(last, diagnostics);
      if (warnings.length > 0) {
        totalConsoleWarnings += warnings.length;
        testsWithWarnings += 1;
        if (warningItems.length < MAX_CONSOLE_WARNING_TESTS) {
          warningItems.push({
            title,
            file,
            line,
            status,
            count: warnings.length,
            excerpts: warnings
              .slice(0, MAX_WARNING_EXCERPTS_PER_TEST)
              .map((w) => truncate(w, MAX_WARNING_TEXT)),
          });
        }
      }

      if (status === 'passed') {
        passed += 1;
        totalTestDurationMs += durationMs;
        timedSpecs.push({ title, file, line, status, durationMs });
      } else if (status === 'skipped') {
        skipped += 1;
      } else {
        failed += 1;
        totalTestDurationMs += durationMs;
        timedSpecs.push({ title, file, line, status, durationMs });
        if (failures.length < MAX_FAILURES) {
          failures.push(extractFailure(spec, parents, last, diagnostics));
        }
      }
    }
  }

  timedSpecs.sort((a, b) => b.durationMs - a.durationMs || a.title.localeCompare(b.title));

  return {
    ok: failed === 0 && (raw.errors?.length ?? 0) === 0,
    passed,
    failed,
    skipped,
    durationMs: Math.round(raw.stats?.duration ?? 0),
    totalTestDurationMs,
    slowestSpecs: timedSpecs.slice(0, MAX_SLOWEST_SPECS),
    consoleWarnings: {
      total: totalConsoleWarnings,
      tests: testsWithWarnings,
      items: warningItems,
    },
    topLevelErrors: (raw.errors ?? []).slice(0, 5).map((e) => truncate(e.message ?? String(e), 1000)),
    failures,
  };
}

function missingReportSummary(inputPath) {
  return {
    ok: false,
    passed: 0,
    failed: 0,
    skipped: 0,
    durationMs: 0,
    totalTestDurationMs: 0,
    slowestSpecs: [],
    consoleWarnings: { total: 0, tests: 0, items: [] },
    failures: [],
    note: `Playwright JSON report not found at ${inputPath}`,
  };
}

function main() {
  const [inputPath, outputPath] = process.argv.slice(2);
  if (!inputPath || !outputPath) {
    console.error('Usage: node scripts/ci/summarize-e2e.mjs <playwright-json> <output-json>');
    process.exit(2);
  }

  const summary = fs.existsSync(inputPath)
    ? summarizePlaywrightReport(JSON.parse(fs.readFileSync(inputPath, 'utf8')))
    : missingReportSummary(inputPath);

  fs.mkdirSync(path.dirname(outputPath), { recursive: true });
  fs.writeFileSync(outputPath, `${JSON.stringify(summary, null, 2)}\n`);
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main();
}

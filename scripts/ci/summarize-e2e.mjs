// Converts Playwright Test's verbose JSON report into a compact LLM-friendly summary.
// Usage: node scripts/ci/summarize-e2e.mjs <playwright-json> <output-json>
import fs from 'node:fs';
import path from 'node:path';

const ANSI_RE = /\u001b\[[0-9;?]*[ -/]*[@-~]/g;
const MAX_FAILURES = 25;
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

function buildReproCommand(file, line) {
  if (!file) return 'cd e2e && npm test';
  const loc = line ? `${file}:${line}` : file;
  return `cd e2e && npx playwright test ${loc}`;
}

function extractFailure(spec, parents, result) {
  const err = result.errors?.[0] ?? result.error ?? {};
  const attachments = result.attachments ?? [];
  const screenshot = attachments.find((a) => a.contentType === 'image/png' && a.path)?.path ?? null;
  const trace = attachments.find((a) => a.name === 'trace' && a.path)?.path ?? null;
  const diagAttachment = attachments.find((a) => a.name === 'diagnostics.json');
  const errorCtxAttachment = attachments.find((a) => a.name === 'error-context');

  let diagnostics = null;
  if (diagAttachment?.body) {
    try {
      diagnostics = JSON.parse(Buffer.from(diagAttachment.body, 'base64').toString('utf8'));
    } catch {
      diagnostics = null;
    }
  } else if (diagAttachment?.path) {
    const raw = readOptionalFile(diagAttachment.path);
    if (raw) {
      try {
        diagnostics = JSON.parse(raw);
      } catch {
        diagnostics = null;
      }
    }
  }

  let errorContext = null;
  if (errorCtxAttachment?.path) {
    const raw = readOptionalFile(errorCtxAttachment.path);
    if (raw) errorContext = truncate(raw, MAX_TEXT);
  } else if (errorCtxAttachment?.body) {
    errorContext = truncate(Buffer.from(errorCtxAttachment.body, 'base64').toString('utf8'), MAX_TEXT);
  }

  const file = spec.file ?? null;
  const line = spec.line ?? null;
  const titleParts = [...parents.filter((p) => p && !p.endsWith('.spec.mjs')), spec.title];
  return {
    title: titleParts.join(' > '),
    file,
    line,
    column: spec.column ?? null,
    reproCommand: buildReproCommand(file, line),
    status: result.status ?? 'failed',
    durationMs: result.duration ?? 0,
    error: truncate(err.message ?? 'test failed', 1500),
    stack: truncate(err.stack ?? '', 1500),
    screenshot,
    trace,
    diagnostics,
    errorContext,
  };
}

const [inputPath, outputPath] = process.argv.slice(2);
if (!inputPath || !outputPath) {
  console.error('Usage: node scripts/ci/summarize-e2e.mjs <playwright-json> <output-json>');
  process.exit(2);
}

let summary;
if (!fs.existsSync(inputPath)) {
  summary = {
    ok: false,
    passed: 0,
    failed: 0,
    skipped: 0,
    durationMs: 0,
    failures: [],
    note: `Playwright JSON report not found at ${inputPath}`,
  };
} else {
  const raw = JSON.parse(fs.readFileSync(inputPath, 'utf8'));
  const specs = [];
  for (const suite of raw.suites ?? []) {
    collectSpecs(suite, [], specs);
  }

  let passed = 0;
  let failed = 0;
  let skipped = 0;
  const failures = [];

  for (const { spec, parents } of specs) {
    for (const testEntry of spec.tests ?? []) {
      const results = testEntry.results ?? [];
      const last = results[results.length - 1];
      if (!last) continue;
      if (last.status === 'passed') {
        passed += 1;
      } else if (last.status === 'skipped') {
        skipped += 1;
      } else {
        failed += 1;
        if (failures.length < MAX_FAILURES) {
          failures.push(extractFailure(spec, parents, last));
        }
      }
    }
  }

  summary = {
    ok: failed === 0 && (raw.errors?.length ?? 0) === 0,
    passed,
    failed,
    skipped,
    durationMs: Math.round(raw.stats?.duration ?? 0),
    topLevelErrors: (raw.errors ?? []).slice(0, 5).map((e) => truncate(e.message ?? String(e), 1000)),
    failures,
  };
}

fs.mkdirSync(path.dirname(outputPath), { recursive: true });
fs.writeFileSync(outputPath, `${JSON.stringify(summary, null, 2)}\n`);

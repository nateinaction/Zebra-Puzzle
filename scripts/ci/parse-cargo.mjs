// Collects structured Rust clippy/compiler diagnostics and test failures from
// the `check` job into a single JSON file and Markdown step summary.
// Usage: node scripts/ci/parse-cargo.mjs <check-dir> <output-json> [summary-md]
import fs from 'node:fs';
import path from 'node:path';

const MAX_DIAGNOSTICS = 50;
const MAX_FAILED_TESTS = 30;
const MAX_TEST_OUTPUT = 1200;

function parseClippyJson(filePath, stepName, diagnostics, seen) {
  if (!fs.existsSync(filePath)) return;
  const lines = fs.readFileSync(filePath, 'utf8').split('\n');
  for (const line of lines) {
    if (!line.startsWith('{')) continue;
    let obj;
    try {
      obj = JSON.parse(line);
    } catch {
      continue;
    }
    if (obj.reason !== 'compiler-message' || !obj.message) continue;
    const msg = obj.message;
    if (msg.level !== 'error' && msg.level !== 'warning') continue;
    const primary = (msg.spans ?? []).find((s) => s.is_primary) ?? msg.spans?.[0];
    if (!primary && /^aborting due to|^could not compile/i.test(msg.message ?? '')) continue;
    const file = primary?.file_name ?? null;
    const lineNum = primary?.line_start ?? null;
    const code = msg.code?.code ?? null;
    const key = `${msg.level}|${file}|${lineNum}|${code}|${msg.message}`;
    if (seen.has(key)) continue;
    seen.add(key);
    if (diagnostics.length < MAX_DIAGNOSTICS) {
      diagnostics.push({
        step: stepName,
        level: msg.level,
        code,
        file,
        line: lineNum,
        message: msg.message,
      });
    }
  }
}

function parseTestLog(filePath, stepName, failedTests) {
  if (!fs.existsSync(filePath)) return;
  const text = fs.readFileSync(filePath, 'utf8');
  const failedNames = new Set();
  for (const match of text.matchAll(/^test\s+(\S+)\s+\.\.\.\s+FAILED$/gm)) {
    failedNames.add(match[1]);
  }
  const outputs = new Map();
  const blockRe = /^---- (\S+) stdout ----\n([\s\S]*?)(?=^---- \S+ stdout ----|^failures:|\Z)/gm;
  for (const match of text.matchAll(blockRe)) {
    outputs.set(match[1], match[2].trim().slice(0, MAX_TEST_OUTPUT));
  }
  for (const name of failedNames) {
    if (failedTests.length >= MAX_FAILED_TESTS) break;
    failedTests.push({
      step: stepName,
      name,
      output: outputs.get(name) ?? '',
    });
  }
  // Catch wasm-bindgen-test failures or compile errors that do not emit standard test lines.
  for (const match of text.matchAll(/^test\s+(\S+)\s+\.\.\.\s+FAIL$/gm)) {
    if (failedTests.length >= MAX_FAILED_TESTS) break;
    failedTests.push({ step: stepName, name: match[1], output: '' });
  }
}

function renderMarkdown(report) {
  const lines = ['### Rust check summary', ''];
  lines.push('| Step | Status |');
  lines.push('|---|---|');
  for (const step of report.steps) {
    lines.push(`| ${step.label} | ${step.ok ? 'pass' : 'FAIL'} |`);
  }
  if (report.diagnostics.length > 0) {
    lines.push('', '#### Diagnostics', '');
    lines.push('| Location | Code | Message |');
    lines.push('|---|---|---|');
    for (const d of report.diagnostics.slice(0, 20)) {
      const loc = d.file ? `\`${d.file}:${d.line ?? 1}\`` : d.step;
      const code = d.code ? `\`${d.code}\`` : d.level;
      const msg = d.message.replace(/\|/g, '\\|').replace(/\n/g, ' ');
      lines.push(`| ${loc} | ${code} | ${msg} |`);
    }
  }
  if (report.failedTests.length > 0) {
    lines.push('', '#### Failed tests', '');
    for (const t of report.failedTests.slice(0, 15)) {
      lines.push(`- \`${t.name}\` (${t.step})`);
      if (t.output) {
        lines.push('  ```text');
        for (const l of t.output.split('\n').slice(0, 15)) {
          lines.push(`  ${l}`);
        }
        lines.push('  ```');
      }
    }
  }
  lines.push('');
  return lines.join('\n');
}

const [checkDir, outputJson, summaryMd] = process.argv.slice(2);
if (!checkDir || !outputJson) {
  console.error('Usage: node scripts/ci/parse-cargo.mjs <check-dir> <output-json> [summary-md]');
  process.exit(2);
}

const stepDefs = [
  { id: 'clippy_native', label: 'Lint (native)', kind: 'clippy' },
  { id: 'clippy_wasm32', label: 'Lint (wasm32)', kind: 'clippy' },
  { id: 'rustdoc', label: 'Rustdoc', kind: 'test' },
  { id: 'machete', label: 'Unused deps', kind: 'test' },
  { id: 'test_native', label: 'Test (native)', kind: 'test' },
  { id: 'benches', label: 'Benches run', kind: 'test' },
  { id: 'test_wasm32', label: 'Test (wasm32)', kind: 'test' },
];

const steps = [];
const diagnostics = [];
const seen = new Set();
const failedTests = [];

for (const def of stepDefs) {
  const exitFile = path.join(checkDir, `${def.id}.exit`);
  const exitCode = fs.existsSync(exitFile)
    ? Number(fs.readFileSync(exitFile, 'utf8').trim())
    : 1;
  steps.push({ id: def.id, label: def.label, ok: exitCode === 0, exitCode });
  if (def.kind === 'clippy') {
    parseClippyJson(path.join(checkDir, `${def.id}.jsonl`), def.id, diagnostics, seen);
  } else {
    parseClippyJson(path.join(checkDir, `${def.id}.jsonl`), def.id, diagnostics, seen);
    parseTestLog(path.join(checkDir, `${def.id}.log`), def.id, failedTests);
  }
}

const report = {
  ok: steps.every((s) => s.ok),
  steps,
  diagnostics,
  failedTests,
};

fs.mkdirSync(path.dirname(outputJson), { recursive: true });
fs.writeFileSync(outputJson, `${JSON.stringify(report, null, 2)}\n`);

if (summaryMd) {
  fs.mkdirSync(path.dirname(summaryMd), { recursive: true });
  fs.writeFileSync(summaryMd, renderMarkdown(report));
}

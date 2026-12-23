// Collects structured Rust clippy/rustdoc/machete diagnostics, test failures,
// and raw failure tails from the `check` job into a single JSON file and
// Markdown step summary.
// Usage: node scripts/ci/parse-cargo.mjs <check-dir> <output-json> [summary-md]
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const ANSI_RE = /\u001b\[[0-9;?]*[ -/]*[@-~]/g;
const MAX_DIAGNOSTICS = 50;
const MAX_FAILED_TESTS = 30;
const MAX_TEST_OUTPUT = 1200;
const MAX_RAW_TAIL = 2000;

const OPTIONAL_STEP_DEFS = [
  {
    id: 'fmt',
    label: 'Format',
    kind: 'raw',
    reproCommand: 'cargo fmt --all -- --check',
  },
];

const CORE_STEP_DEFS = [
  {
    id: 'clippy_native',
    label: 'Lint (native)',
    kind: 'json',
    reproCommand: 'cargo clippy --workspace --all-targets -- -D warnings',
  },
  {
    id: 'clippy_wasm32',
    label: 'Lint (wasm32)',
    kind: 'json',
    reproCommand: 'cargo clippy -p zebra-core -p zebra-text -p zebra-data -p zebra-web --target wasm32-unknown-unknown -- -D warnings',
  },
  {
    id: 'rustdoc',
    label: 'Rustdoc',
    kind: 'json',
    reproCommand: 'RUSTDOCFLAGS=-Dwarnings cargo doc --workspace --no-deps',
  },
  {
    id: 'machete',
    label: 'Unused deps',
    kind: 'machete',
    reproCommand: 'cargo machete',
  },
  {
    id: 'test_native',
    label: 'Test (native)',
    kind: 'test',
    reproCommand: 'cargo test --workspace --no-fail-fast',
  },
  {
    id: 'doctests',
    label: 'Doctests',
    kind: 'test',
    reproCommand: 'cargo test --workspace --doc',
  },
  {
    id: 'benches',
    label: 'Benches run',
    kind: 'test',
    reproCommand: 'cargo test -p zebra-core -p zebra-text -p zebra-data --benches',
  },
  {
    id: 'test_wasm32',
    label: 'Test (wasm32)',
    kind: 'test',
    reproCommand: 'CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=wasm-bindgen-test-runner cargo test -p zebra-core -p zebra-text -p zebra-data --target wasm32-unknown-unknown',
  },
];

function stripAnsi(text) {
  return String(text ?? '').replace(ANSI_RE, '');
}

function readOptionalText(filePath) {
  if (!filePath || !fs.existsSync(filePath)) return '';
  return fs.readFileSync(filePath, 'utf8');
}

function readOptionalDurationMs(filePath) {
  if (!filePath || !fs.existsSync(filePath)) return null;
  const raw = fs.readFileSync(filePath, 'utf8').trim();
  if (!raw) return null;
  const val = Number(raw);
  return Number.isFinite(val) && val >= 0 ? Math.round(val) : null;
}

export function formatDurationMs(ms) {
  if (ms === null || ms === undefined || !Number.isFinite(ms)) return '-';
  const rounded = Math.max(0, Math.round(ms));
  if (rounded < 1000) return `${rounded}ms`;
  if (rounded < 60_000) return `${(rounded / 1000).toFixed(1)}s`;
  const minutes = Math.floor(rounded / 60_000);
  const seconds = Math.round((rounded % 60_000) / 1000);
  return seconds === 60 ? `${minutes + 1}m 0s` : `${minutes}m ${seconds}s`;
}

function boundTail(text, limit = MAX_RAW_TAIL) {
  const clean = stripAnsi(text).trim();
  if (clean.length <= limit) return clean;
  return `...(truncated)\n${clean.slice(clean.length - limit)}`;
}

function parseCompilerJson(filePath, stepName, diagnostics, seen) {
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

function parseMacheteLog(filePath, stepName, diagnostics, seen) {
  const raw = readOptionalText(filePath);
  if (!raw) return;
  const lines = stripAnsi(raw).split(/\r?\n/);
  let currentCrate = null;
  let currentManifest = null;
  for (const line of lines) {
    const header = line.match(/^([^\s]+)\s+--\s+(.+Cargo\.toml):$/);
    if (header) {
      currentCrate = header[1];
      currentManifest = header[2].replace(/^\.\//, '');
      continue;
    }
    if (currentCrate && /^\s{2,}([a-zA-Z0-9_-]+)\s*$/.test(line)) {
      const dep = line.trim();
      const message = `unused dependency \`${dep}\` in ${currentCrate}`;
      const key = `error|${currentManifest}|null|unused-dependency|${message}`;
      if (!seen.has(key)) {
        seen.add(key);
        if (diagnostics.length < MAX_DIAGNOSTICS) {
          diagnostics.push({
            step: stepName,
            level: 'error',
            code: 'unused-dependency',
            file: currentManifest,
            line: null,
            message,
          });
        }
      }
      continue;
    }
    if (line.trim() === '' || !/^\s/.test(line)) {
      currentCrate = null;
      currentManifest = null;
    }
  }
}

function parseNextestBlocks(text) {
  const outputs = new Map();
  const blockRe = /^---\s+(STDOUT|STDERR):\s+(.+?)\s+---\n([\s\S]*?)(?=^---\s+(?:STDOUT|STDERR):|^Cancelling\b|^Summary\s+\[|^\s*(?:PASS|FAIL|LEAK|TIMEOUT|SKIP)\s+\[|(?![\s\S]))/gm;
  for (const match of text.matchAll(blockRe)) {
    const stream = match[1];
    const key = match[2].trim();
    const body = match[3].trim();
    if (!body) continue;
    const prev = outputs.get(key) ?? '';
    const labeled = `${stream}:\n${body}`;
    const combined = prev ? `${prev}\n${labeled}` : labeled;
    outputs.set(key, combined.slice(0, MAX_TEST_OUTPUT));
  }
  return outputs;
}

function parseWasmBindgenOutputs(text) {
  const outputs = new Map();
  // Summary blocks: `---- name output ----`
  const summaryRe = /^---- (\S+) output ----\n([\s\S]*?)(?=^---- \S+ output ----|^failures:|^test result:|(?![\s\S]))/gm;
  for (const match of text.matchAll(summaryRe)) {
    outputs.set(match[1], match[2].trim().slice(0, MAX_TEST_OUTPUT));
  }
  // Inline output immediately following `test <name> ... FAIL`
  const lines = text.split(/\r?\n/);
  for (let i = 0; i < lines.length; i += 1) {
    const m = lines[i].match(/^test\s+(\S+)\s+\.\.\.\s+FAIL$/);
    if (!m) continue;
    const name = m[1];
    if (outputs.has(name)) continue;
    const collected = [];
    for (let j = i + 1; j < lines.length && collected.length < 40; j += 1) {
      const next = lines[j];
      if (/^test\s+\S+\s+\.\.\.\s+(?:ok|FAIL|FAILED|ignored)$/.test(next)) break;
      if (/^(?:failures:|test result:|running \d+ test)/.test(next)) break;
      if (collected.length === 0 && next.trim() === '') continue;
      if (next.trim() === '' && collected.length > 0) {
        const peek = lines[j + 1] ?? '';
        if (!/^\s|panicked at|error output:|output:/i.test(peek)) break;
      }
      collected.push(next);
    }
    const inline = collected.join('\n').trim();
    if (inline) {
      outputs.set(name, inline.slice(0, MAX_TEST_OUTPUT));
    }
  }
  return outputs;
}

function parseTestLog(filePath, stepName, failedTests) {
  const raw = readOptionalText(filePath);
  if (!raw) return;
  const text = stripAnsi(raw);
  const recorded = new Set();

  // 1. Standard cargo test / doctest failures (`test <name> ... FAILED`).
  const stdFailed = new Set();
  for (const match of text.matchAll(/^test\s+(.+?)\s+\.\.\.\s+FAILED$/gm)) {
    stdFailed.add(match[1].trim());
  }
  const stdOutputs = new Map();
  const stdBlockRe = /^---- (.+?) stdout ----\n([\s\S]*?)(?=^---- .+? stdout ----|^failures:|(?![\s\S]))/gm;
  for (const match of text.matchAll(stdBlockRe)) {
    stdOutputs.set(match[1].trim(), match[2].trim().slice(0, MAX_TEST_OUTPUT));
  }
  for (const name of stdFailed) {
    if (failedTests.length >= MAX_FAILED_TESTS) break;
    recorded.add(name);
    failedTests.push({
      step: stepName,
      name,
      output: stdOutputs.get(name) ?? '',
    });
  }

  // 2. cargo-nextest failures (`FAIL [ 0.012s] (1/10) crate::bin test_name`).
  const nextestOutputs = parseNextestBlocks(text);
  const nextestFailRe = /^\s*(?:FAIL|TIMEOUT|LEAK)\s+\[[^\]]+\]\s+(?:\(\d+\/\d+\)\s+)?(.+?)\s*$/gm;
  for (const match of text.matchAll(nextestFailRe)) {
    if (failedTests.length >= MAX_FAILED_TESTS) break;
    const name = match[1].trim();
    if (!name || recorded.has(name)) continue;
    recorded.add(name);
    failedTests.push({
      step: stepName,
      name,
      output: nextestOutputs.get(name) ?? '',
    });
  }

  // 3. wasm-bindgen-test failures (`test <name> ... FAIL`).
  const wasmOutputs = parseWasmBindgenOutputs(text);
  for (const match of text.matchAll(/^test\s+(\S+)\s+\.\.\.\s+FAIL$/gm)) {
    if (failedTests.length >= MAX_FAILED_TESTS) break;
    const name = match[1];
    if (recorded.has(name)) continue;
    recorded.add(name);
    failedTests.push({
      step: stepName,
      name,
      output: wasmOutputs.get(name) ?? '',
    });
  }
}

function extractRawTail(checkDir, stepId) {
  const parts = [];
  const logText = readOptionalText(path.join(checkDir, `${stepId}.log`));
  if (logText.trim()) parts.push(logText);
  const stderrText = readOptionalText(path.join(checkDir, `${stepId}.stderr`));
  if (stderrText.trim()) parts.push(stderrText);
  if (parts.length === 0) {
    const jsonlText = readOptionalText(path.join(checkDir, `${stepId}.jsonl`));
    if (jsonlText.trim()) {
      const rendered = [];
      for (const line of jsonlText.split('\n')) {
        if (!line.trim()) continue;
        if (line.startsWith('{')) {
          try {
            const obj = JSON.parse(line);
            if (obj.reason === 'compiler-message' && obj.message?.rendered) {
              rendered.push(obj.message.rendered);
            }
          } catch {
            rendered.push(line);
          }
        } else {
          rendered.push(line);
        }
      }
      parts.push(rendered.length > 0 ? rendered.join('\n') : jsonlText);
    }
  }
  const combined = parts.join('\n');
  return boundTail(combined || '(no output captured)', MAX_RAW_TAIL);
}

function selectStepDefs(checkDir) {
  const allDefs = [...OPTIONAL_STEP_DEFS, ...CORE_STEP_DEFS];
  const present = allDefs.filter((def) => fs.existsSync(path.join(checkDir, `${def.id}.exit`)));
  return present.length > 0 ? present : CORE_STEP_DEFS;
}

export function renderMarkdown(report) {
  const lines = ['### Rust check summary', ''];
  if (report.totalDurationMs !== null && report.totalDurationMs !== undefined) {
    lines.push(`Total step duration: ${formatDurationMs(report.totalDurationMs)}`, '');
  }
  lines.push('| Step | Status | Duration | Repro |');
  lines.push('|---|---|---:|---|');
  for (const step of report.steps) {
    const repro = step.ok ? '-' : `\`${step.reproCommand}\``;
    const duration = formatDurationMs(step.durationMs);
    lines.push(`| ${step.label} | ${step.ok ? 'pass' : 'FAIL'} | ${duration} | ${repro} |`);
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
  if ((report.rawFailures ?? []).length > 0) {
    lines.push('', '#### Other failures', '');
    for (const f of report.rawFailures) {
      lines.push(`- **${f.label}** (\`${f.step}\`, exit ${f.exitCode})`);
      lines.push(`  Repro: \`${f.reproCommand}\``);
      if (f.tail) {
        lines.push('  ```text');
        for (const l of f.tail.split('\n').slice(0, 30)) {
          lines.push(`  ${l}`);
        }
        lines.push('  ```');
      }
    }
  }
  lines.push('');
  return lines.join('\n');
}

export function parseCheckDir(checkDir) {
  const stepDefs = selectStepDefs(checkDir);
  const steps = [];
  const diagnostics = [];
  const seen = new Set();
  const failedTests = [];
  const rawFailures = [];
  let durationSum = 0;
  let hasDuration = false;

  for (const def of stepDefs) {
    const exitFile = path.join(checkDir, `${def.id}.exit`);
    const exitCode = fs.existsSync(exitFile)
      ? Number(fs.readFileSync(exitFile, 'utf8').trim())
      : 1;
    const ok = Number.isFinite(exitCode) && exitCode === 0;
    const normalizedExit = Number.isFinite(exitCode) ? exitCode : 1;
    const durationMs = readOptionalDurationMs(path.join(checkDir, `${def.id}.duration`));
    if (durationMs !== null) {
      hasDuration = true;
      durationSum += durationMs;
    }

    steps.push({
      id: def.id,
      label: def.label,
      ok,
      exitCode: normalizedExit,
      durationMs,
      reproCommand: def.reproCommand,
    });

    const diagBefore = diagnostics.length;
    const testsBefore = failedTests.length;

    parseCompilerJson(path.join(checkDir, `${def.id}.jsonl`), def.id, diagnostics, seen);
    if (def.kind === 'machete') {
      parseMacheteLog(path.join(checkDir, `${def.id}.log`), def.id, diagnostics, seen);
    } else if (def.kind === 'test') {
      parseTestLog(path.join(checkDir, `${def.id}.log`), def.id, failedTests);
    }

    const extractedAny = diagnostics.length > diagBefore || failedTests.length > testsBefore;
    if (!ok && !extractedAny) {
      rawFailures.push({
        step: def.id,
        label: def.label,
        exitCode: normalizedExit,
        reproCommand: def.reproCommand,
        tail: extractRawTail(checkDir, def.id),
      });
    }
  }

  return {
    ok: steps.every((s) => s.ok),
    totalDurationMs: hasDuration ? durationSum : null,
    steps,
    diagnostics,
    failedTests,
    rawFailures,
  };
}

function main() {
  const [checkDir, outputJson, summaryMd] = process.argv.slice(2);
  if (!checkDir || !outputJson) {
    console.error('Usage: node scripts/ci/parse-cargo.mjs <check-dir> <output-json> [summary-md]');
    process.exit(2);
  }

  const report = parseCheckDir(checkDir);

  fs.mkdirSync(path.dirname(outputJson), { recursive: true });
  fs.writeFileSync(outputJson, `${JSON.stringify(report, null, 2)}\n`);

  if (summaryMd) {
    fs.mkdirSync(path.dirname(summaryMd), { recursive: true });
    fs.writeFileSync(summaryMd, renderMarkdown(report));
  }
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main();
}

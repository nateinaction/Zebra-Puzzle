// Wraps a CI command, streaming stdout/stderr directly to the parent while
// recording a bounded ANSI-stripped tail and metadata into a structured JSON
// report. Exits with the child process's exit code.
//
// Usage:
//   node scripts/ci/wrap-job-report.mjs --job <name> --out <json-path> \
//     --repro "<cmd>" [--check <label>] [--append] -- <cmd> [args...]
import fs from 'node:fs';
import path from 'node:path';
import { spawn } from 'node:child_process';

const ANSI_RE = /\u001b\[[0-9;?]*[ -/]*[@-~]/g;
const MAX_BUFFER_BYTES = 16 * 1024;
const MAX_LINES = 150;

function usage() {
  console.error(
    'Usage: node scripts/ci/wrap-job-report.mjs --job <name> --out <json-path> '
      + '--repro "<cmd>" [--check <label>] [--append] -- <cmd> [args...]',
  );
}

function parseArgs(argv) {
  const sep = argv.indexOf('--');
  if (sep === -1) return { error: 'Missing `--` separator before child command.' };

  const flagArgs = argv.slice(0, sep);
  const childArgs = argv.slice(sep + 1);
  if (childArgs.length === 0) return { error: 'Missing child command after `--`.' };

  let job = '';
  let outPath = '';
  let repro = '';
  let check = '';
  let append = false;

  for (let i = 0; i < flagArgs.length; i += 1) {
    const arg = flagArgs[i];
    if (arg === '--append') {
      append = true;
    } else if (arg === '--job' || arg === '--out' || arg === '--repro' || arg === '--check') {
      const value = flagArgs[i + 1];
      if (value === undefined) return { error: `Missing value for ${arg}.` };
      i += 1;
      if (arg === '--job') job = value;
      else if (arg === '--out') outPath = value;
      else if (arg === '--repro') repro = value;
      else if (arg === '--check') check = value;
    } else {
      return { error: `Unknown flag: ${arg}` };
    }
  }

  if (!job) return { error: 'Missing required --job <name>.' };
  if (!outPath) return { error: 'Missing required --out <json-path>.' };

  return {
    job,
    outPath,
    repro: repro || childArgs.join(' '),
    check: check || null,
    append,
    cmd: childArgs[0],
    cmdArgs: childArgs.slice(1),
  };
}

function stripAnsi(text) {
  return String(text ?? '').replace(ANSI_RE, '');
}

function createBoundedTail(maxBytes, maxLines) {
  let buf = '';
  return {
    push(chunk) {
      const text = stripAnsi(chunk.toString('utf8'));
      buf += text;
      if (buf.length > maxBytes * 2) {
        buf = buf.slice(buf.length - maxBytes);
      }
      const lines = buf.split(/\r?\n/);
      if (lines.length > maxLines * 2) {
        buf = lines.slice(lines.length - maxLines).join('\n');
      }
    },
    finish() {
      const trimmed = buf.trim();
      if (!trimmed) return '';
      const lines = trimmed.split(/\r?\n/);
      const tailLines = lines.length > maxLines ? lines.slice(lines.length - maxLines) : lines;
      const joined = tailLines.join('\n');
      return joined.length > maxBytes ? joined.slice(joined.length - maxBytes) : joined;
    },
  };
}

function readExistingJson(filePath) {
  if (!fs.existsSync(filePath)) return null;
  try {
    return JSON.parse(fs.readFileSync(filePath, 'utf8'));
  } catch {
    return null;
  }
}

function mergeAppendedReport(existing, stepRecord, job) {
  let prevSteps = [];
  if (existing) {
    if (Array.isArray(existing.steps)) {
      prevSteps = existing.steps;
    } else {
      prevSteps = [
        {
          check: existing.check ?? existing.job ?? 'step',
          ok: Boolean(existing.ok),
          exitCode: existing.exitCode ?? (existing.ok ? 0 : 1),
          reproCommand: existing.reproCommand ?? '',
          durationMs: existing.durationMs ?? 0,
          excerpt: existing.excerpt ?? '',
        },
      ];
    }
  }
  const steps = [...prevSteps, stepRecord];
  const firstFailed = steps.find((s) => !s.ok);
  const lastStep = steps[steps.length - 1];
  return {
    ok: steps.every((s) => s.ok),
    job: existing?.job ?? job,
    exitCode: firstFailed ? firstFailed.exitCode : 0,
    reproCommand: firstFailed ? firstFailed.reproCommand : stepRecord.reproCommand,
    durationMs: steps.reduce((sum, s) => sum + (s.durationMs ?? 0), 0),
    excerpt: firstFailed ? firstFailed.excerpt : lastStep.excerpt,
    steps,
  };
}

function writeReport(config, exitCode, durationMs, excerpt) {
  const ok = exitCode === 0;
  let report;
  if (config.append) {
    const stepRecord = {
      check: config.check ?? config.job,
      ok,
      exitCode,
      reproCommand: config.repro,
      durationMs,
      excerpt,
    };
    const existing = readExistingJson(config.outPath);
    report = mergeAppendedReport(existing, stepRecord, config.job);
  } else {
    report = {
      ok,
      job: config.job,
      ...(config.check ? { check: config.check } : {}),
      exitCode,
      reproCommand: config.repro,
      durationMs,
      excerpt,
    };
  }
  fs.mkdirSync(path.dirname(config.outPath), { recursive: true });
  fs.writeFileSync(config.outPath, `${JSON.stringify(report, null, 2)}\n`);
}

const parsed = parseArgs(process.argv.slice(2));
if (parsed.error) {
  console.error(`Error: ${parsed.error}`);
  usage();
  process.exit(2);
}

const tail = createBoundedTail(MAX_BUFFER_BYTES, MAX_LINES);
const startMs = Date.now();

const child = spawn(parsed.cmd, parsed.cmdArgs, {
  stdio: ['inherit', 'pipe', 'pipe'],
});

child.stdout.on('data', (chunk) => {
  process.stdout.write(chunk);
  tail.push(chunk);
});

child.stderr.on('data', (chunk) => {
  process.stderr.write(chunk);
  tail.push(chunk);
});

child.on('error', (err) => {
  const msg = `Failed to spawn ${parsed.cmd}: ${err.message}`;
  console.error(msg);
  writeReport(parsed, 127, Date.now() - startMs, msg);
  process.exit(127);
});

child.on('close', (code, signal) => {
  const exitCode = code ?? (signal ? 128 : 1);
  writeReport(parsed, exitCode, Date.now() - startMs, tail.finish());
  process.exit(exitCode);
});

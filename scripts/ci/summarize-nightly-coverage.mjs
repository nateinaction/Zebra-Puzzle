// Converts `cargo llvm-cov nextest --workspace --json` output into a compact
// per-crate coverage JSON report and Markdown step summary.
// Usage: node scripts/ci/summarize-nightly-coverage.mjs <llvm-cov-json> <output-json> [summary-md]
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const MAX_LOW_COVERAGE_FILES = 10;

function round2(value) {
  return Math.round(value * 100) / 100;
}

function normalizeMetric(raw) {
  if (!raw || typeof raw !== 'object') {
    return { count: 0, covered: 0, percent: 0 };
  }
  const count = Number(raw.count ?? 0);
  const covered = Number(raw.covered ?? 0);
  const percent = Number.isFinite(Number(raw.percent))
    ? round2(Number(raw.percent))
    : count > 0
      ? round2((covered / count) * 100)
      : 0;
  return { count, covered, percent };
}

function addMetric(target, delta) {
  const count = target.count + Number(delta?.count ?? 0);
  const covered = target.covered + Number(delta?.covered ?? 0);
  return {
    count,
    covered,
    percent: count > 0 ? round2((covered / count) * 100) : 0,
  };
}

function extractCrateAndRelPath(filename) {
  const norm = String(filename ?? '').replace(/\\/g, '/');
  const match = norm.match(/(?:^|\/)crates\/([^/]+)\/(.+)$/);
  if (match) {
    const dir = match[1];
    return {
      crateName: `zebra-${dir}`,
      relPath: `crates/${dir}/${match[2]}`,
    };
  }
  return {
    crateName: 'other',
    relPath: norm,
  };
}

export function summarizeCoverageReport(rawJson) {
  const session = Array.isArray(rawJson?.data) ? rawJson.data[0] : null;
  if (!session || typeof session !== 'object') {
    return {
      schemaVersion: 1,
      tool: 'coverage',
      ok: false,
      llvmCovVersion: rawJson?.version ?? null,
      totals: {
        lines: { count: 0, covered: 0, percent: 0 },
        functions: { count: 0, covered: 0, percent: 0 },
        regions: { count: 0, covered: 0, percent: 0 },
      },
      crates: [],
      lowCoverageFiles: [],
      note: 'Missing data[0] in llvm-cov JSON output',
    };
  }

  const rawTotals = session.totals ?? {};
  const hasBranches = Number(rawTotals.branches?.count ?? 0) > 0;
  const totals = {
    lines: normalizeMetric(rawTotals.lines),
    functions: normalizeMetric(rawTotals.functions),
    regions: normalizeMetric(rawTotals.regions),
    ...(hasBranches ? { branches: normalizeMetric(rawTotals.branches) } : {}),
  };

  const byCrate = new Map();
  const fileEntries = [];

  for (const file of session.files ?? []) {
    const summary = file?.summary ?? {};
    const { crateName, relPath } = extractCrateAndRelPath(file?.filename);
    const lines = normalizeMetric(summary.lines);
    const functions = normalizeMetric(summary.functions);
    const regions = normalizeMetric(summary.regions);
    const branches = normalizeMetric(summary.branches);

    const existing = byCrate.get(crateName) ?? {
      name: crateName,
      files: 0,
      lines: { count: 0, covered: 0, percent: 0 },
      functions: { count: 0, covered: 0, percent: 0 },
      regions: { count: 0, covered: 0, percent: 0 },
      ...(hasBranches ? { branches: { count: 0, covered: 0, percent: 0 } } : {}),
    };

    const updated = {
      name: crateName,
      files: existing.files + 1,
      lines: addMetric(existing.lines, lines),
      functions: addMetric(existing.functions, functions),
      regions: addMetric(existing.regions, regions),
      ...(hasBranches ? { branches: addMetric(existing.branches, branches) } : {}),
    };
    byCrate.set(crateName, updated);

    if (lines.count > 0) {
      fileEntries.push({
        file: relPath,
        crate: crateName,
        linesPct: lines.percent,
        linesCovered: lines.covered,
        linesCount: lines.count,
      });
    }
  }

  const crates = [...byCrate.values()].sort((a, b) => a.name.localeCompare(b.name));
  const lowCoverageFiles = fileEntries
    .sort((a, b) => a.linesPct - b.linesPct || b.linesCount - a.linesCount || a.file.localeCompare(b.file))
    .slice(0, MAX_LOW_COVERAGE_FILES);

  return {
    schemaVersion: 1,
    tool: 'coverage',
    ok: true,
    llvmCovVersion: rawJson?.version ?? null,
    totals,
    crates,
    lowCoverageFiles,
  };
}

function fmtMetric(metric) {
  if (!metric) return '-';
  return `${metric.percent.toFixed(2)}% (${metric.covered}/${metric.count})`;
}

export function renderCoverageMarkdown(report) {
  const lines = ['### Nightly Coverage Report', ''];
  if (!report.ok) {
    lines.push(`> Status: failed (${report.note ?? 'invalid coverage JSON'})`, '');
    return lines.join('\n');
  }

  const hasBranches = Boolean(report.totals.branches);
  if (hasBranches) {
    lines.push('| Crate | Files | Lines | Functions | Regions | Branches |');
    lines.push('| --- | ---: | ---: | ---: | ---: | ---: |');
  } else {
    lines.push('| Crate | Files | Lines | Functions | Regions |');
    lines.push('| --- | ---: | ---: | ---: | ---: |');
  }

  for (const crate of report.crates) {
    const branchCell = hasBranches ? ` | ${fmtMetric(crate.branches)}` : '';
    lines.push(
      `| \`${crate.name}\` | ${crate.files} | ${fmtMetric(crate.lines)} | ${fmtMetric(crate.functions)} | ${fmtMetric(crate.regions)}${branchCell} |`,
    );
  }

  const totalFiles = report.crates.reduce((sum, c) => sum + c.files, 0);
  const totalBranchCell = hasBranches ? ` | **${fmtMetric(report.totals.branches)}**` : '';
  lines.push(
    `| **TOTAL** | **${totalFiles}** | **${fmtMetric(report.totals.lines)}** | **${fmtMetric(report.totals.functions)}** | **${fmtMetric(report.totals.regions)}**${totalBranchCell} |`,
  );
  lines.push('');

  if ((report.lowCoverageFiles ?? []).length > 0) {
    lines.push('<details><summary>Lowest line-coverage files</summary>', '');
    lines.push('| File | Lines |');
    lines.push('| --- | ---: |');
    for (const f of report.lowCoverageFiles) {
      lines.push(`| \`${f.file}\` | ${f.linesPct.toFixed(2)}% (${f.linesCovered}/${f.linesCount}) |`);
    }
    lines.push('', '</details>', '');
  }

  return lines.join('\n');
}

function main() {
  const [inputPath, outputPath, summaryMdPath] = process.argv.slice(2);
  if (!inputPath || !outputPath) {
    console.error('Usage: node scripts/ci/summarize-nightly-coverage.mjs <llvm-cov-json> <output-json> [summary-md]');
    process.exit(2);
  }

  let report;
  if (!fs.existsSync(inputPath)) {
    report = {
      schemaVersion: 1,
      tool: 'coverage',
      ok: false,
      llvmCovVersion: null,
      totals: {
        lines: { count: 0, covered: 0, percent: 0 },
        functions: { count: 0, covered: 0, percent: 0 },
        regions: { count: 0, covered: 0, percent: 0 },
      },
      crates: [],
      lowCoverageFiles: [],
      note: `Coverage JSON not found at ${inputPath}`,
    };
  } else {
    try {
      const raw = JSON.parse(fs.readFileSync(inputPath, 'utf8'));
      report = summarizeCoverageReport(raw);
    } catch (err) {
      report = {
        schemaVersion: 1,
        tool: 'coverage',
        ok: false,
        llvmCovVersion: null,
        totals: {
          lines: { count: 0, covered: 0, percent: 0 },
          functions: { count: 0, covered: 0, percent: 0 },
          regions: { count: 0, covered: 0, percent: 0 },
        },
        crates: [],
        lowCoverageFiles: [],
        note: `Failed to parse coverage JSON: ${err.message}`,
      };
    }
  }

  fs.mkdirSync(path.dirname(outputPath), { recursive: true });
  fs.writeFileSync(outputPath, `${JSON.stringify(report, null, 2)}\n`);

  if (summaryMdPath) {
    fs.mkdirSync(path.dirname(summaryMdPath), { recursive: true });
    fs.writeFileSync(summaryMdPath, renderCoverageMarkdown(report));
  }
}

const isMain = process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) {
  main();
}

// Merges CI reports across jobs into a single unified `ci-report.json` artifact
// and posts/updates a sticky PR comment with inline visual diffs, E2E failures,
// Rust diagnostics, hooks/deny/fuzz/reproducible/mutants reports, size budget
// table, and an agent JSON digest.
import fs from 'node:fs';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { enrichSizeReport, hasBaseline, renderSizeSection } from './size-utils.mjs';

const MARKER = '<!-- zebra-ci-report -->';
const MAX_DIGEST_CHARS = 8000;
const MAX_EXCERPT_LINES = 30;
const MAX_STATE_CHARS = 2000;

function readJson(filePath) {
  if (!filePath || !fs.existsSync(filePath)) return null;
  try {
    return JSON.parse(fs.readFileSync(filePath, 'utf8'));
  } catch {
    return null;
  }
}

function escapeCell(text) {
  return String(text ?? '').replace(/\|/g, '\\|').replace(/\r?\n/g, ' ');
}

function imgCell(url, alt, width = 220) {
  if (!url) return '_n/a_';
  return `<a href="${url}"><img src="${url}" alt="${escapeCell(alt)}" width="${width}"></a>`;
}

function statusBadge(result) {
  if (result === 'success') return 'pass';
  if (result === 'failure') return '**FAIL**';
  if (result === 'skipped') return 'skipped';
  if (result === 'cancelled') return 'cancelled';
  return result || 'unknown';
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

export function checkConformance(prBody, changedFiles) {
  const touchesApp = changedFiles.some((f) => f.startsWith('crates/web/') || f.startsWith('crates/core/'));
  if (!touchesApp) return null;
  const body = prBody ?? '';
  const hasHeading = /^##\s+Conformance\b/m.test(body);
  const templateUnedited = body.includes('Every feature answers this. A blank answer blocks the merge.');
  if (!hasHeading) {
    return 'PR touches `crates/core` or `crates/web` without a `## Conformance` section (ADR 0001-0014).';
  }
  if (templateUnedited) {
    return 'The `## Conformance` section still contains the template placeholder for ADR 0002 ("How is this taught?").';
  }
  return null;
}

function parseMissedFromExcerpt(excerpt) {
  if (!excerpt) return [];
  const found = [];
  for (const line of String(excerpt).split(/\r?\n/)) {
    const m = line.match(/\bMISSED\s+(\S+):(\d+)(?::\d+)?:\s*(.+)$/);
    if (!m) continue;
    found.push({
      file: m[1],
      line: Number(m[2]),
      function: null,
      replacement: m[3].trim(),
    });
    if (found.length >= 15) break;
  }
  return found;
}

function normalizeMutants(mutants) {
  if (!mutants) return null;
  let missedList = [];
  if (Array.isArray(mutants.missedMutants)) {
    missedList = mutants.missedMutants;
  } else if (Array.isArray(mutants.missed)) {
    missedList = mutants.missed;
  } else if (Array.isArray(mutants.outcomes)) {
    missedList = mutants.outcomes
      .filter((o) => o.summary === 'MissedMutant' || o.status === 'missed')
      .map((o) => {
        const m = o.scenario?.Mutant ?? o;
        return {
          file: m.file ?? null,
          line: m.span?.start?.line ?? m.line ?? null,
          function: m.function?.function_name ?? m.function ?? null,
          replacement: m.replacement ?? null,
        };
      });
  } else if (mutants.excerpt) {
    missedList = parseMissedFromExcerpt(mutants.excerpt);
  }
  const missedCount = typeof mutants.missed === 'number' ? mutants.missed : missedList.length;
  const caughtCount = typeof mutants.caught === 'number'
    ? mutants.caught
    : Array.isArray(mutants.outcomes)
      ? mutants.outcomes.filter((o) => o.summary === 'CaughtMutant' || o.status === 'caught').length
      : null;
  return {
    ok: mutants.ok ?? missedCount === 0,
    missedCount,
    caughtCount,
    missedMutants: missedList.slice(0, 15),
    reproCommand: mutants.reproCommand ?? null,
    excerpt: mutants.excerpt ?? null,
  };
}

function compactWrappedReport(report) {
  if (!report) return null;
  const failedSteps = Array.isArray(report.steps)
    ? report.steps
        .filter((s) => !s.ok)
        .map((s) => ({
          check: s.check,
          exitCode: s.exitCode,
          reproCommand: s.reproCommand,
          excerpt: (s.excerpt ?? '').slice(0, 400),
        }))
    : undefined;
  return {
    ok: report.ok,
    exitCode: report.exitCode,
    reproCommand: report.reproCommand,
    ...(failedSteps ? { failedSteps } : {}),
    ...(!report.ok && !failedSteps ? { excerpt: (report.excerpt ?? '').slice(0, 400) } : {}),
  };
}

function compactFuzzReport(fuzz) {
  if (!fuzz) return null;
  return {
    ok: fuzz.ok,
    durationSeconds: fuzz.durationSeconds,
    failedTargets: (fuzz.targets ?? [])
      .filter((t) => !t.ok)
      .map((t) => ({
        name: t.name,
        exitCode: t.exitCode,
        artifacts: (t.artifacts ?? []).slice(0, 5),
        reproCommand: t.reproCommand,
        excerpt: (t.excerpt ?? '').slice(0, 400),
      })),
  };
}

function compactMutantsReport(mutants) {
  const norm = normalizeMutants(mutants);
  if (!norm) return null;
  return {
    ok: norm.ok,
    caught: norm.caughtCount,
    missed: norm.missedCount,
    missedMutants: norm.missedMutants.slice(0, 10),
    ...(norm.reproCommand ? { reproCommand: norm.reproCommand } : {}),
  };
}

function failureWarnings(failure) {
  if (Array.isArray(failure.diagnostics?.consoleWarnings) && failure.diagnostics.consoleWarnings.length > 0) {
    return failure.diagnostics.consoleWarnings;
  }
  return (failure.diagnostics?.consoleMessages ?? [])
    .filter((m) => m.type === 'warning')
    .map((m) => m.text);
}

export function buildCompactDigest(unified) {
  const compact = {
    sha: unified.sha,
    runId: unified.runId,
    jobs: unified.jobs,
    check: unified.check
      ? {
          ok: unified.check.ok,
          ...(unified.check.totalDurationMs !== null && unified.check.totalDurationMs !== undefined
            ? { totalDurationMs: unified.check.totalDurationMs }
            : {}),
          steps: (unified.check.steps ?? []).map((s) => ({
            id: s.id,
            ok: s.ok,
            ...(s.durationMs !== null && s.durationMs !== undefined ? { durationMs: s.durationMs } : {}),
          })),
          failedSteps: (unified.check.steps ?? [])
            .filter((s) => !s.ok)
            .map((s) => ({
              id: s.id,
              exitCode: s.exitCode,
              ...(s.durationMs !== null && s.durationMs !== undefined ? { durationMs: s.durationMs } : {}),
              reproCommand: s.reproCommand,
            })),
          diagnostics: (unified.check.diagnostics ?? []).slice(0, 15),
          failedTests: (unified.check.failedTests ?? []).slice(0, 10).map((t) => ({
            step: t.step,
            name: t.name,
            output: (t.output ?? '').slice(0, 400),
          })),
          rawFailures: (unified.check.rawFailures ?? []).slice(0, 5).map((f) => ({
            step: f.step,
            exitCode: f.exitCode,
            reproCommand: f.reproCommand,
            tail: (f.tail ?? '').slice(0, 400),
          })),
        }
      : null,
    e2e: unified.e2e
      ? {
          ok: unified.e2e.ok,
          passed: unified.e2e.passed,
          failed: unified.e2e.failed,
          durationMs: unified.e2e.durationMs,
          ...(unified.e2e.totalTestDurationMs !== undefined
            ? { totalTestDurationMs: unified.e2e.totalTestDurationMs }
            : {}),
          ...(unified.e2e.consoleWarnings && unified.e2e.consoleWarnings.total > 0
            ? {
                consoleWarnings: {
                  total: unified.e2e.consoleWarnings.total,
                  tests: unified.e2e.consoleWarnings.tests,
                  items: (unified.e2e.consoleWarnings.items ?? []).slice(0, 5).map((w) => ({
                    title: w.title,
                    count: w.count,
                    excerpts: (w.excerpts ?? []).slice(0, 2).map((e) => String(e).slice(0, 200)),
                  })),
                },
              }
            : {}),
          ...(Array.isArray(unified.e2e.slowestSpecs) && unified.e2e.slowestSpecs.length > 0
            ? {
                slowestSpecs: unified.e2e.slowestSpecs.slice(0, 5).map((s) => ({
                  title: s.title,
                  status: s.status,
                  durationMs: s.durationMs,
                })),
              }
            : {}),
          failures: (unified.e2e.failures ?? []).slice(0, 10).map((f) => ({
            title: f.title,
            file: f.file,
            line: f.line,
            reproCommand: f.reproCommand ?? null,
            error: (f.error ?? '').slice(0, 400),
            consoleErrors: (f.diagnostics?.consoleMessages ?? [])
              .filter((m) => m.type === 'error')
              .map((m) => m.text),
            ...(failureWarnings(f).length > 0 ? { consoleWarnings: failureWarnings(f).slice(0, 5) } : {}),
            ...(f.diagnostics?.domState ? { domState: f.diagnostics.domState } : {}),
          })),
        }
      : null,
    visual: unified.visual
      ? {
          platform: unified.visual.platform,
          passed: unified.visual.passed,
          failed: unified.visual.failed,
          failures: (unified.visual.scenarios ?? [])
            .filter((s) => s.status !== 'ok' && s.status !== 'updated')
            .map((s) => ({
              name: s.name,
              status: s.status,
              width: s.width,
              height: s.height,
              expectedWidth: s.expectedWidth,
              expectedHeight: s.expectedHeight,
              diffPixels: s.diffPixels,
              diffShare: s.diffShare,
              ...(s.diffBBox ? { diffBBox: s.diffBBox } : {}),
              ...(s.layout ? { layout: s.layout } : {}),
              message: s.message,
            })),
        }
      : null,
    lighthouse: unified.lighthouse
      ? {
          ok: unified.lighthouse.ok,
          formFactor: unified.lighthouse.formFactor,
          runs: unified.lighthouse.runs,
          categories: unified.lighthouse.categories,
          metrics: unified.lighthouse.metrics,
          failures: (unified.lighthouse.failures ?? []).slice(0, 10),
        }
      : null,
    size: unified.size,
    hooks: compactWrappedReport(unified.hooks),
    deny: compactWrappedReport(unified.deny),
    fuzz: compactFuzzReport(unified.fuzz),
    reproducible: compactWrappedReport(unified.reproducible),
    mutants: compactMutantsReport(unified.mutants),
  };
  let json = JSON.stringify(compact, null, 2);
  if (json.length > MAX_DIGEST_CHARS) {
    json = `${json.slice(0, MAX_DIGEST_CHARS)}\n... (download ci-diagnostics artifact for full report)`;
  }
  return json;
}

function appendBoundedExcerpt(lines, excerpt, summaryLabel = 'output', indent = '') {
  if (!excerpt) return;
  const excerptLines = String(excerpt).split(/\r?\n/).slice(-MAX_EXCERPT_LINES);
  lines.push(
    `${indent}<details><summary>${summaryLabel}</summary>`,
    '',
    `${indent}\`\`\`text`,
    ...excerptLines.map((l) => `${indent}${l}`),
    `${indent}\`\`\``,
    '',
    `${indent}</details>`,
  );
}

function renderWrappedFailureSection(lines, title, report) {
  if (!report || report.ok) return;
  lines.push('', `### ${title}`);
  if (Array.isArray(report.steps) && report.steps.length > 0) {
    const failedSteps = report.steps.filter((s) => !s.ok);
    for (const s of failedSteps) {
      lines.push(`- **${s.check}** (exit ${s.exitCode})`);
      if (s.reproCommand) lines.push(`  Repro: \`${s.reproCommand}\``);
      appendBoundedExcerpt(lines, s.excerpt, 'output', '  ');
    }
    return;
  }
  if (report.reproCommand) {
    lines.push(`Repro: \`${report.reproCommand}\``);
  }
  appendBoundedExcerpt(lines, report.excerpt);
}

function renderFuzzFailureSection(lines, fuzz) {
  if (!fuzz || fuzz.ok) return;
  lines.push('', '### Fuzz checks failed');
  for (const t of (fuzz.targets ?? []).filter((entry) => !entry.ok)) {
    const artNote = t.artifacts?.length ? ` · artifacts: ${t.artifacts.map((a) => `\`${a}\``).join(', ')}` : '';
    lines.push(`- \`${t.name}\` (exit ${t.exitCode})${artNote}`);
    if (t.reproCommand) lines.push(`  Repro: \`${t.reproCommand}\``);
    appendBoundedExcerpt(lines, t.excerpt, 'output', '  ');
  }
}

function renderMutantsAdvisory(lines, mutants) {
  const norm = normalizeMutants(mutants);
  if (!norm || (norm.ok && norm.missedCount <= 0)) return;
  const caughtText = norm.caughtCount !== null ? ` (${norm.caughtCount} caught)` : '';
  const summaryText = norm.missedCount > 0
    ? `${norm.missedCount} surviving mutant(s) in PR diff${caughtText}.`
    : 'diff-scoped mutation check exited non-zero (non-blocking).';
  lines.push(
    '',
    `> **Mutation testing (advisory):** ${summaryText}`,
  );
  if (norm.reproCommand) {
    lines.push(`> Repro: \`${norm.reproCommand}\``);
  }
  if (norm.missedMutants.length > 0) {
    lines.push('', `<details><summary>Surviving mutants (${norm.missedCount})</summary>`, '');
    for (const m of norm.missedMutants) {
      const loc = m.file ? `\`${m.file}${m.line ? `:${m.line}` : ''}\`` : 'unknown';
      const fn = m.function ? ` in \`${m.function}\`` : '';
      const repl = m.replacement ? `: ${escapeCell(m.replacement)}` : '';
      lines.push(`- ${loc}${fn}${repl}`);
    }
    lines.push('', '</details>');
  } else if (norm.excerpt) {
    appendBoundedExcerpt(lines, norm.excerpt, 'mutation output');
  }
}

function formatVisualChange(s) {
  let change = s.status === 'missing_baseline'
    ? `missing baseline (${s.width}x${s.height})`
    : s.status === 'size_changed'
      ? `size ${s.expectedWidth}x${s.expectedHeight} -> ${s.width}x${s.height} (${(s.diffShare * 100).toFixed(2)}%)`
      : s.status === 'diff'
        ? `${s.diffPixels} px (${(s.diffShare * 100).toFixed(2)}%)`
        : escapeCell(s.message);

  if (s.diffBBox && typeof s.diffBBox.width === 'number' && typeof s.diffBBox.height === 'number') {
    change += `<br>bbox (${s.diffBBox.x},${s.diffBBox.y} ${s.diffBBox.width}x${s.diffBBox.height})`;
  }
  const overflow = s.layout?.horizontalOverflow;
  if (overflow) {
    const extra = typeof overflow === 'number' ? ` (${overflow}px)` : '';
    change += `<br>**horizontal overflow${extra}**`;
  }
  return change;
}

function renderLighthouseSection(lines, lighthouse) {
  if (!lighthouse) return;
  const label = lighthouse.runs === 1 ? '1 run' : `median of ${lighthouse.runs} runs`;
  lines.push(
    '',
    `### Lighthouse (${lighthouse.formFactor ?? 'mobile'}, ${label}): ${lighthouse.ok ? 'pass' : '**FAIL**'}`,
    '',
    '| Category | Score | Gate | Status |',
    '|---|---:|---:|---|',
  );
  const categoryOrder = [
    ['performance', 'Performance'],
    ['accessibility', 'Accessibility'],
    ['best-practices', 'Best Practices'],
    ['seo', 'SEO'],
  ];
  const catScores = lighthouse.categories ?? {};
  const catGates = lighthouse.gates?.categories ?? {};
  for (const [id, title] of categoryOrder) {
    const score = catScores[id];
    const min = catGates[id];
    const pass = score !== null && score !== undefined && (min === undefined || score >= min);
    lines.push(
      `| ${title} | ${score ?? '-'} | ${min !== undefined ? `>= ${min}` : '-'} | ${pass ? 'pass' : '**FAIL**'} |`,
    );
  }
  const m = lighthouse.metrics ?? {};
  const metricGates = lighthouse.gates?.metrics ?? {};
  const tbtLimit = metricGates.tbtMs !== undefined ? ` (<= ${formatDurationMs(metricGates.tbtMs)})` : '';
  const clsLimit = metricGates.cls !== undefined ? ` (<= ${metricGates.cls})` : '';
  lines.push(
    '',
    `Core Web Vitals: FCP **${formatDurationMs(m.fcpMs)}**, LCP **${formatDurationMs(m.lcpMs)}**, TBT **${formatDurationMs(m.tbtMs)}**${tbtLimit}, CLS **${m.cls ?? '-'}**${clsLimit}, Speed Index **${formatDurationMs(m.speedIndexMs)}**`,
  );
  if (!lighthouse.ok) {
    if (lighthouse.reproCommand) {
      lines.push('', `Repro: \`${lighthouse.reproCommand}\``);
    }
    if ((lighthouse.failures ?? []).length > 0) {
      lines.push('', 'Gate failures:');
      for (const f of lighthouse.failures.slice(0, 10)) {
        lines.push(`- ${escapeCell(f.message ?? f.id)}`);
      }
    }
    if ((lighthouse.notableAudits ?? []).length > 0) {
      lines.push('', '<details><summary>Non-100 Lighthouse audits</summary>', '');
      for (const a of lighthouse.notableAudits.slice(0, 15)) {
        const detail = a.displayValue ? ` (${escapeCell(a.displayValue)})` : '';
        lines.push(`- \`${a.id}\`: ${escapeCell(a.title)} [${a.score}]${detail}`);
      }
      lines.push('', '</details>');
    }
  }
}

export function renderComment(unified, urls = {}) {
  const {
    repo, runId, sha, jobs, check, e2e, visual, lighthouse, size,
    hooks, deny, fuzz, reproducible, mutants, conformanceNote,
  } = unified;
  const runUrl = repo && runId ? `https://github.com/${repo}/actions/runs/${runId}` : null;
  const shortSha = (sha ?? 'unknown').slice(0, 7);
  const allOk = Object.entries(jobs).every(([name, v]) => name === 'mutants-diff' || v === 'success' || v === 'skipped');

  const lines = [
    MARKER,
    `## CI Report (${allOk ? 'pass' : 'FAIL'})`,
    '',
    `Commit \`${shortSha}\`${runUrl ? ` · [workflow run](${runUrl})` : ''}`,
    '',
    '| Job | Status |',
    '|---|---|',
  ];
  for (const [name, result] of Object.entries(jobs)) {
    lines.push(`| \`${name}\` | ${statusBadge(result)} |`);
  }

  // Visual regression section
  if (visual) {
    const failedShots = (visual.scenarios ?? []).filter((s) => s.status !== 'ok' && s.status !== 'updated');
    const passedShots = (visual.scenarios ?? []).filter((s) => s.status === 'ok');
    lines.push('', `### Visual regression (${visual.platform}): ${visual.passed} passed, ${visual.failed} failed`);
    if (failedShots.length > 0) {
      lines.push(
        '',
        'To accept these Linux screenshots on this branch, comment `/update-baselines`.',
        runId ? `To inspect locally: \`gh run download ${runId} -n visual-linux -D /tmp/visual-linux\`` : '',
        '',
        '| Scenario | Change | Baseline | Actual | Diff |',
        '|---|---|---|---|---|',
      );
      for (const s of failedShots) {
        const change = formatVisualChange(s);
        lines.push(
          `| \`${s.name}\` | ${change} | ${imgCell(urls[`visual:${s.name}:baseline`], `${s.name} baseline`)} | ${imgCell(urls[`visual:${s.name}:actual`], `${s.name} actual`)} | ${imgCell(urls[`visual:${s.name}:diff`], `${s.name} diff`)} |`,
        );
      }
      if (passedShots.length > 0) {
        lines.push(
          '',
          `<details><summary>${passedShots.length} passing visual scenarios</summary>`,
          '',
          passedShots.map((s) => `\`${s.name}\``).join(', '),
          '',
          '</details>',
        );
      }
    }
  }

  // Browser E2E section
  if (e2e) {
    const warnCount = e2e.consoleWarnings?.total ?? 0;
    const warnNote = warnCount > 0 ? `, ${warnCount} console warning(s)` : '';
    lines.push('', `### Browser E2E: ${e2e.passed} passed, ${e2e.failed} failed (${(e2e.durationMs / 1000).toFixed(1)}s)${warnNote}`);
    if ((e2e.failures ?? []).length > 0) {
      e2e.failures.slice(0, 10).forEach((f, idx) => {
        const loc = f.file ? ` (${f.file}:${f.line ?? 1})` : '';
        const repro = f.reproCommand ?? (f.file ? `cd e2e && npx playwright test ${f.file}:${f.line ?? 1}` : 'cd e2e && npm test');
        lines.push('', `#### FAIL: ${f.title}${loc}`);
        lines.push(`Repro: \`${repro}\``);
        lines.push('```text', f.error || 'test failed', '```');
        const consoleErrors = (f.diagnostics?.consoleMessages ?? []).filter((m) => m.type === 'error');
        if (consoleErrors.length > 0) {
          lines.push('Console errors:', ...consoleErrors.slice(0, 5).map((m) => `- \`${m.text}\``));
        }
        const consoleWarns = failureWarnings(f);
        if (consoleWarns.length > 0) {
          lines.push('Console warnings:', ...consoleWarns.slice(0, 5).map((w) => `- \`${w}\``));
        }
        const shotUrl = urls[`e2e:${idx}`];
        if (shotUrl) {
          lines.push('', `<a href="${shotUrl}"><img src="${shotUrl}" alt="Failure screenshot" width="320"></a>`);
        }
        const localStorage = f.diagnostics?.localStorage;
        const hasStorage = localStorage && typeof localStorage === 'object' && Object.keys(localStorage).length > 0;
        const domState = f.diagnostics?.domState;
        const hasDomState = domState !== undefined && domState !== null
          && (typeof domState !== 'object' || Object.keys(domState).length > 0);
        if (hasStorage || hasDomState) {
          const statePayload = {};
          if (hasDomState) statePayload.domState = domState;
          if (hasStorage) statePayload.localStorage = localStorage;
          const serialized = JSON.stringify(statePayload, null, 2).slice(0, MAX_STATE_CHARS);
          lines.push('', '<details><summary>Game state & storage</summary>', '', '```json', serialized, '```', '', '</details>');
        }
        const aria = f.diagnostics?.ariaSnapshot || f.errorContext;
        if (aria) {
          lines.push('', '<details><summary>ARIA snapshot</summary>', '', '```yaml', aria.slice(0, 2000), '```', '', '</details>');
        }
      });
    }
    if (warnCount > 0) {
      const warnTests = e2e.consoleWarnings.tests ?? (e2e.consoleWarnings.items?.length ?? 0);
      lines.push('', `<details><summary>Console warnings (${warnCount} across ${warnTests} test(s))</summary>`, '');
      for (const item of (e2e.consoleWarnings.items ?? []).slice(0, 15)) {
        const loc = item.file ? ` (${item.file}:${item.line ?? 1})` : '';
        lines.push(`- **${escapeCell(item.title)}**${loc} [${item.status}, ${item.count}]`);
        for (const excerpt of (item.excerpts ?? []).slice(0, 3)) {
          lines.push(`  - \`${escapeCell(excerpt).slice(0, 240)}\``);
        }
      }
      lines.push('', '</details>');
    }
    if (Array.isArray(e2e.slowestSpecs) && e2e.slowestSpecs.length > 0) {
      const totalLabel = e2e.totalTestDurationMs !== undefined
        ? `, cumulative ${formatDurationMs(e2e.totalTestDurationMs)}`
        : '';
      lines.push(
        '',
        `<details><summary>Slowest E2E specs (top ${e2e.slowestSpecs.length}, wall ${(e2e.durationMs / 1000).toFixed(1)}s${totalLabel})</summary>`,
        '',
        '| Spec | Status | Duration |',
        '|---|---|---:|',
      );
      for (const s of e2e.slowestSpecs) {
        lines.push(`| ${escapeCell(s.title)} | ${s.status} | ${formatDurationMs(s.durationMs)} |`);
      }
      lines.push('', '</details>');
    }
  }

  // Rust / policy diagnostics section
  if (check && !check.ok) {
    lines.push('', '### Rust and policy checks');
    const failedSteps = (check.steps ?? []).filter((s) => !s.ok);
    if (failedSteps.length > 0) {
      lines.push('', '| Failed step | Exit | Duration | Repro |', '|---|---:|---:|---|');
      for (const s of failedSteps) {
        const repro = s.reproCommand ? `\`${s.reproCommand}\`` : '-';
        lines.push(`| ${s.label} (\`${s.id}\`) | ${s.exitCode} | ${formatDurationMs(s.durationMs)} | ${repro} |`);
      }
    }
    if ((check.diagnostics ?? []).length > 0) {
      lines.push('', '| Location | Code | Message |', '|---|---|---|');
      for (const d of check.diagnostics.slice(0, 20)) {
        const loc = d.file ? `\`${d.file}:${d.line ?? 1}\`` : d.step;
        const code = d.code ? `\`${d.code}\`` : d.level;
        lines.push(`| ${loc} | ${code} | ${escapeCell(d.message)} |`);
      }
    }
    if ((check.failedTests ?? []).length > 0) {
      lines.push('', 'Failed tests:');
      for (const t of check.failedTests.slice(0, 15)) {
        lines.push(`- \`${t.name}\` (${t.step})`);
        if (t.output) {
          lines.push('  <details><summary>output</summary>', '', '  ```text', ...t.output.split('\n').slice(0, 15).map((l) => `  ${l}`), '  ```', '', '  </details>');
        }
      }
    }
    if ((check.rawFailures ?? []).length > 0) {
      lines.push('', 'Other Rust failures:');
      for (const f of check.rawFailures) {
        lines.push(`- **${f.label}** (\`${f.step}\`, exit ${f.exitCode})`);
        if (f.reproCommand) lines.push(`  Repro: \`${f.reproCommand}\``);
        appendBoundedExcerpt(lines, f.tail, 'output', '  ');
      }
    }
  }

  const timedCheckSteps = (check?.steps ?? []).filter((s) => s.durationMs !== null && s.durationMs !== undefined);
  if (timedCheckSteps.length > 0) {
    const totalMs = check.totalDurationMs ?? timedCheckSteps.reduce((acc, s) => acc + s.durationMs, 0);
    lines.push(
      '',
      `<details><summary>Rust check timings (total ${formatDurationMs(totalMs)})</summary>`,
      '',
      '| Step | Status | Duration |',
      '|---|---|---:|',
    );
    for (const s of check.steps) {
      lines.push(`| ${s.label} (\`${s.id}\`) | ${s.ok ? 'pass' : 'FAIL'} | ${formatDurationMs(s.durationMs)} |`);
    }
    lines.push('', '</details>');
  }

  // Extra job failure sections
  renderWrappedFailureSection(lines, 'Hooks check failed', hooks);
  renderWrappedFailureSection(lines, 'Dependency audit (deny) failed', deny);
  renderFuzzFailureSection(lines, fuzz);
  renderWrappedFailureSection(lines, 'Reproducible build failed', reproducible);

  // Lighthouse mobile audit section
  renderLighthouseSection(lines, lighthouse);

  // Size budget section (with optional main delta and twiggy attribution)
  lines.push(...renderSizeSection(size, { boldOverBudget: true }));

  // Mutation testing advisory (non-blocking)
  renderMutantsAdvisory(lines, mutants);

  // Conformance reminder (non-blocking)
  if (conformanceNote) {
    lines.push('', `> **Conformance reminder:** ${conformanceNote}`);
  }

  // Agent diagnostics footer
  lines.push('', '---');
  if (runId) {
    lines.push(`Full machine-readable bundle: \`gh run download ${runId} -n ci-diagnostics\``);
  }
  lines.push(
    '<details><summary>Agent JSON digest</summary>',
    '',
    '```json',
    buildCompactDigest(unified),
    '```',
    '',
    '</details>',
  );

  return `${lines.filter((l) => l !== undefined).join('\n')}\n`;
}

function upsertComment(repo, prNumber, body) {
  const commentsJson = execFileSync(
    'gh',
    ['api', '--paginate', '--slurp', `repos/${repo}/issues/${prNumber}/comments`],
    { encoding: 'utf8' },
  );
  const comments = JSON.parse(commentsJson.trim() || '[]').flat();
  const existing = comments.find((c) => typeof c.body === 'string' && c.body.includes(MARKER));
  const payload = JSON.stringify({ body });
  if (existing) {
    execFileSync(
      'gh',
      ['api', '--method', 'PATCH', `repos/${repo}/issues/comments/${existing.id}`, '--input', '-'],
      { input: payload, encoding: 'utf8' },
    );
    console.log(`Updated sticky PR comment #${existing.id}`);
  } else {
    execFileSync(
      'gh',
      ['api', '--method', 'POST', `repos/${repo}/issues/${prNumber}/comments`, '--input', '-'],
      { input: payload, encoding: 'utf8' },
    );
    console.log(`Created sticky PR comment on #${prNumber}`);
  }
}

function main() {
  const repo = process.env.GITHUB_REPOSITORY ?? '';
  const prNumber = process.env.PR_NUMBER ?? '';
  const runId = process.env.RUN_ID ?? '';
  const sha = process.env.HEAD_SHA ?? '';
  const jobs = JSON.parse(process.env.JOB_STATUSES ?? '{}');
  const changedFiles = (process.env.CHANGED_FILES ?? '').split('\n').filter(Boolean);
  const prBody = process.env.PR_BODY ?? '';

  const check = readJson(process.env.CHECK_REPORT_PATH ?? 'artifacts/check-report/check-report.json');
  const e2e = readJson(process.env.E2E_SUMMARY_PATH ?? 'artifacts/site-report/e2e-summary.json');
  const visual = readJson(process.env.VISUAL_REPORT_PATH ?? 'artifacts/visual-linux/report.json');
  const lighthouse = readJson(process.env.LIGHTHOUSE_REPORT_PATH ?? 'artifacts/site-report/lighthouse-summary.json');
  const rawSize = readJson(process.env.SIZE_REPORT_PATH ?? 'artifacts/site-report/size-report.json');
  const baselineSize = readJson(process.env.BASELINE_SIZE_JSON ?? '');
  const size = rawSize && !hasBaseline(rawSize) && baselineSize
    ? enrichSizeReport(rawSize, baselineSize)
    : rawSize;
  const hooks = readJson(process.env.HOOKS_REPORT_PATH ?? 'artifacts/hooks-report/hooks-report.json');
  const deny = readJson(process.env.DENY_REPORT_PATH ?? 'artifacts/deny-report/deny-report.json');
  const fuzz = readJson(process.env.FUZZ_REPORT_PATH ?? 'artifacts/fuzz-report/fuzz-report.json');
  const reproducible = readJson(process.env.REPRODUCIBLE_REPORT_PATH ?? 'artifacts/reproducible-report/reproducible-report.json');
  const mutants = readJson(process.env.MUTANTS_REPORT_PATH ?? 'artifacts/mutants-report/mutants-report.json');
  const urls = readJson(process.env.ASSET_URLS_PATH ?? 'ci-out/asset-urls.json') ?? {};

  const unified = {
    repo,
    prNumber: prNumber ? Number(prNumber) : null,
    runId,
    sha,
    jobs,
    check,
    e2e,
    visual,
    lighthouse,
    size,
    hooks,
    deny,
    fuzz,
    reproducible,
    mutants,
    assetUrls: urls,
    conformanceNote: checkConformance(prBody, changedFiles),
  };

  const reportOut = process.env.CI_REPORT_OUT ?? 'ci-out/ci-report.json';
  fs.mkdirSync(path.dirname(reportOut), { recursive: true });
  fs.writeFileSync(reportOut, `${JSON.stringify(unified, null, 2)}\n`);

  const markdown = renderComment(unified, urls);
  const summaryFile = process.env.GITHUB_STEP_SUMMARY;
  if (summaryFile) {
    fs.appendFileSync(summaryFile, `${markdown}\n`);
  }

  if (process.env.POST_COMMENT === '1' && repo && prNumber) {
    upsertComment(repo, prNumber, markdown);
  } else {
    console.log('Skipping PR comment (POST_COMMENT != 1 or missing PR metadata).');
  }
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main();
}

// Merges CI reports across jobs into a single unified `ci-report.json` artifact
// and posts/updates a sticky PR comment with inline visual diffs, E2E failures,
// Rust diagnostics, size budget table, and an agent JSON digest.
import fs from 'node:fs';
import path from 'node:path';
import { execFileSync } from 'node:child_process';

const MARKER = '<!-- zebra-ci-report -->';
const MAX_DIGEST_CHARS = 8000;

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

function checkConformance(prBody, changedFiles) {
  const touchesApp = changedFiles.some((f) => f.startsWith('crates/web/') || f.startsWith('crates/core/'));
  if (!touchesApp) return null;
  const body = prBody ?? '';
  const hasHeading = /^##\s+Conformance\b/m.test(body);
  const templateUnedited = body.includes('Every feature answers this. A blank answer blocks the merge.');
  if (!hasHeading) {
    return 'PR touches `crates/core` or `crates/web` without a `## Conformance` section (ADR 0001-0007).';
  }
  if (templateUnedited) {
    return 'The `## Conformance` section still contains the template placeholder for ADR 0002 ("How is this taught?").';
  }
  return null;
}

function buildCompactDigest(unified) {
  const compact = {
    sha: unified.sha,
    runId: unified.runId,
    jobs: unified.jobs,
    check: unified.check
      ? {
          ok: unified.check.ok,
          failedSteps: (unified.check.steps ?? []).filter((s) => !s.ok).map((s) => s.id),
          diagnostics: (unified.check.diagnostics ?? []).slice(0, 15),
          failedTests: (unified.check.failedTests ?? []).slice(0, 10).map((t) => ({
            step: t.step,
            name: t.name,
            output: (t.output ?? '').slice(0, 400),
          })),
        }
      : null,
    e2e: unified.e2e
      ? {
          ok: unified.e2e.ok,
          passed: unified.e2e.passed,
          failed: unified.e2e.failed,
          failures: (unified.e2e.failures ?? []).slice(0, 10).map((f) => ({
            title: f.title,
            file: f.file,
            line: f.line,
            error: (f.error ?? '').slice(0, 400),
            consoleErrors: (f.diagnostics?.consoleMessages ?? []).filter((m) => m.type === 'error').map((m) => m.text),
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
              message: s.message,
            })),
        }
      : null,
    size: unified.size,
  };
  let json = JSON.stringify(compact, null, 2);
  if (json.length > MAX_DIGEST_CHARS) {
    json = `${json.slice(0, MAX_DIGEST_CHARS)}\n... (download ci-diagnostics artifact for full report)`;
  }
  return json;
}

function renderComment(unified, urls) {
  const { repo, runId, sha, jobs, check, e2e, visual, size, conformanceNote } = unified;
  const runUrl = repo && runId ? `https://github.com/${repo}/actions/runs/${runId}` : null;
  const shortSha = (sha ?? 'unknown').slice(0, 7);
  const allOk = Object.values(jobs).every((v) => v === 'success' || v === 'skipped');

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
        const change = s.status === 'missing_baseline'
          ? `missing baseline (${s.width}x${s.height})`
          : s.status === 'size_changed'
            ? `size ${s.expectedWidth}x${s.expectedHeight} -> ${s.width}x${s.height} (${(s.diffShare * 100).toFixed(2)}%)`
            : s.status === 'diff'
              ? `${s.diffPixels} px (${(s.diffShare * 100).toFixed(2)}%)`
              : escapeCell(s.message);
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
    lines.push('', `### Browser E2E: ${e2e.passed} passed, ${e2e.failed} failed (${(e2e.durationMs / 1000).toFixed(1)}s)`);
    if ((e2e.failures ?? []).length > 0) {
      e2e.failures.slice(0, 10).forEach((f, idx) => {
        const loc = f.file ? ` (${f.file}:${f.line ?? 1})` : '';
        lines.push('', `#### FAIL: ${f.title}${loc}`);
        lines.push('```text', f.error || 'test failed', '```');
        const consoleErrors = (f.diagnostics?.consoleMessages ?? []).filter((m) => m.type === 'error');
        if (consoleErrors.length > 0) {
          lines.push('Console errors:', ...consoleErrors.slice(0, 5).map((m) => `- \`${m.text}\``));
        }
        const shotUrl = urls[`e2e:${idx}`];
        if (shotUrl) {
          lines.push('', `<a href="${shotUrl}"><img src="${shotUrl}" alt="Failure screenshot" width="320"></a>`);
        }
        const aria = f.diagnostics?.ariaSnapshot || f.errorContext;
        if (aria) {
          lines.push('', '<details><summary>ARIA snapshot</summary>', '', '```yaml', aria.slice(0, 2000), '```', '', '</details>');
        }
      });
    }
  }

  // Rust / policy diagnostics section
  if (check && !check.ok) {
    lines.push('', '### Rust and policy checks');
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
  }

  // Size budget section
  if (size?.files?.length) {
    lines.push('', '### Site size', '', '| File | Raw (B) | Gzip (B) | Budget (B) | Status |', '|---|---:|---:|---:|---|');
    for (const f of size.files) {
      lines.push(`| \`${f.file}\` | ${f.raw} | ${f.gzip} | ${f.budget} | ${f.over ? '**OVER BUDGET**' : 'ok'} |`);
    }
  }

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
    ['api', '--paginate', `repos/${repo}/issues/${prNumber}/comments`],
    { encoding: 'utf8' },
  );
  // --paginate may emit multiple JSON arrays when there are multiple pages.
  const comments = commentsJson
    .trim()
    .split(/\]\s*\[/)
    .flatMap((chunk, i, arr) => {
      const normalized = (i > 0 ? '[' : '') + chunk + (i < arr.length - 1 ? ']' : '');
      return normalized ? JSON.parse(normalized) : [];
    });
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
const size = readJson(process.env.SIZE_REPORT_PATH ?? 'artifacts/site-report/size-report.json');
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
  size,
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

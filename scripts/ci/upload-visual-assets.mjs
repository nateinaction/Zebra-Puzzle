// Uploads failing visual regression images and E2E failure screenshots to a
// rolling GitHub prerelease (`ci-assets`) so the PR comment can render them
// inline without adding binary blobs to git history.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { execFile, execFileSync } from 'node:child_process';
import { promisify } from 'node:util';

const execFileAsync = promisify(execFile);
const PRUNE_CONCURRENCY = 6;

const repo = process.env.GITHUB_REPOSITORY;
const prNumber = process.env.PR_NUMBER;
const headSha = (process.env.HEAD_SHA ?? 'unknown').slice(0, 7);
const releaseTag = process.env.RELEASE_TAG ?? 'ci-assets';
const visualDir = process.env.VISUAL_DIR ?? 'artifacts/visual-linux';
const e2eSummaryPath = process.env.E2E_SUMMARY_PATH ?? 'artifacts/site-report/e2e-summary.json';
const e2eArtifactsDir = process.env.E2E_ARTIFACTS_DIR ?? 'artifacts/e2e-artifacts';
const outputPath = process.env.ASSET_URLS_OUT ?? 'ci-out/asset-urls.json';

function gh(args, opts = {}) {
  return execFileSync('gh', args, {
    encoding: 'utf8',
    stdio: ['ignore', 'pipe', 'pipe'],
    ...opts,
  });
}

async function ghAsync(args, opts = {}) {
  const { stdout } = await execFileAsync('gh', args, {
    encoding: 'utf8',
    ...opts,
  });
  return stdout;
}

async function runWithConcurrency(items, limit, worker) {
  const workerCount = Math.min(limit, items.length);
  let nextIndex = 0;
  const workers = Array.from({ length: workerCount }, async () => {
    while (nextIndex < items.length) {
      const idx = nextIndex;
      nextIndex += 1;
      await worker(items[idx]);
    }
  });
  await Promise.all(workers);
}

function safeName(raw) {
  return raw.replace(/[^a-zA-Z0-9._-]/g, '-');
}

function resolveE2eScreenshot(rawPath) {
  if (!rawPath) return null;
  if (fs.existsSync(rawPath)) return rawPath;
  const marker = 'test-results/';
  const idx = rawPath.indexOf(marker);
  if (idx !== -1) {
    const rel = rawPath.slice(idx);
    const candidate = path.join(e2eArtifactsDir, rel);
    if (fs.existsSync(candidate)) return candidate;
  }
  return null;
}

function collectUploads() {
  const uploads = [];
  const visualReportPath = path.join(visualDir, 'report.json');
  if (fs.existsSync(visualReportPath)) {
    const visual = JSON.parse(fs.readFileSync(visualReportPath, 'utf8'));
    for (const s of visual.scenarios ?? []) {
      if (s.status === 'ok' || s.status === 'updated') continue;
      for (const kind of ['baseline', 'actual', 'diff']) {
        const file = s[kind];
        if (!file) continue;
        const full = path.join(visualDir, file);
        if (!fs.existsSync(full)) continue;
        const assetName = safeName(`pr-${prNumber}-${headSha}-visual-${s.name}-${kind}.png`);
        uploads.push({ key: `visual:${s.name}:${kind}`, src: full, assetName });
      }
    }
  }

  if (fs.existsSync(e2eSummaryPath)) {
    const e2e = JSON.parse(fs.readFileSync(e2eSummaryPath, 'utf8'));
    (e2e.failures ?? []).slice(0, 10).forEach((f, idx) => {
      const full = resolveE2eScreenshot(f.screenshot);
      if (!full) return;
      const assetName = safeName(`pr-${prNumber}-${headSha}-e2e-${idx}.png`);
      uploads.push({ key: `e2e:${idx}`, src: full, assetName });
    });
  }
  return uploads;
}

function ensureRelease() {
  try {
    gh(['release', 'view', releaseTag, '--repo', repo, '--json', 'tagName']);
  } catch {
    gh([
      'release', 'create', releaseTag,
      '--repo', repo,
      '--prerelease',
      '--target', 'master',
      '--title', 'CI Visual Assets',
      '--notes', 'Temporary PR visual regression diffs and E2E failure screenshots. Managed automatically by CI.',
    ]);
  }
}

async function pruneOldPrAssets() {
  const prefix = `pr-${prNumber}-`;
  let assets = [];
  try {
    const json = await ghAsync(['release', 'view', releaseTag, '--repo', repo, '--json', 'assets']);
    assets = JSON.parse(json).assets ?? [];
  } catch {
    return;
  }
  const matching = assets.filter((asset) => typeof asset.name === 'string' && asset.name.startsWith(prefix));
  await runWithConcurrency(matching, PRUNE_CONCURRENCY, async (asset) => {
    try {
      await ghAsync(['release', 'delete-asset', releaseTag, asset.name, '--repo', repo, '--yes']);
    } catch {
      // Ignore already-deleted assets during concurrent runs.
    }
  });
}

async function main() {
  const urls = {};
  if (repo && prNumber) {
    const uploads = collectUploads();
    if (uploads.length > 0) {
      ensureRelease();
      await pruneOldPrAssets();
      const stageDir = fs.mkdtempSync(path.join(os.tmpdir(), 'zebra-ci-assets-'));
      try {
        const stagedPaths = [];
        for (const item of uploads) {
          const dest = path.join(stageDir, item.assetName);
          fs.copyFileSync(item.src, dest);
          stagedPaths.push(dest);
          urls[item.key] = `https://github.com/${repo}/releases/download/${releaseTag}/${encodeURIComponent(item.assetName)}`;
        }
        gh(['release', 'upload', releaseTag, '--repo', repo, '--clobber', ...stagedPaths]);
        console.log(`Uploaded ${stagedPaths.length} asset(s) to ${releaseTag}`);
      } finally {
        fs.rmSync(stageDir, { recursive: true, force: true });
      }
    } else {
      await pruneOldPrAssets();
      console.log('No failing visual or E2E images to upload.');
    }
  }

  fs.mkdirSync(path.dirname(outputPath), { recursive: true });
  fs.writeFileSync(outputPath, `${JSON.stringify(urls, null, 2)}\n`);
}

await main();

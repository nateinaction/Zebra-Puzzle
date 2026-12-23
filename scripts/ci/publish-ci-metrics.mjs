// Fetches and publishes a JSON metrics file on an orphan branch (default
// `ci-metrics`) via GitHub's Git Data REST API using `gh api`, so workflows
// never need stored git credentials on disk.
//
// Usage:
//   node scripts/ci/publish-ci-metrics.mjs fetch --repo <owner/repo> --branch <name> --path <remote-path> --out <local-path>
//   node scripts/ci/publish-ci-metrics.mjs push  --repo <owner/repo> --branch <name> --path <remote-path> --file <local-path> --message <msg>
import fs from 'node:fs';
import path from 'node:path';
import { execFileSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const EMPTY_TRENDS = {
  schemaVersion: 1,
  maxEntries: 90,
  entries: [],
};

function isValidRefSegment(value) {
  return typeof value === 'string' && value.length > 0 && !value.includes('..') && /^[a-zA-Z0-9._/-]+$/.test(value);
}

function isNotFoundError(err) {
  const detail = `${err?.stderr ?? ''}\n${err?.stdout ?? ''}\n${err?.message ?? ''}`;
  return /HTTP 404|\b404\b|Not Found/i.test(detail);
}

function defaultGhApi(endpoint, { method = 'GET', body = null } = {}) {
  const args = ['api', '--method', method, endpoint];
  let input;
  if (body !== null) {
    args.push('--input', '-');
    input = JSON.stringify(body);
  }
  const stdout = execFileSync('gh', args, {
    encoding: 'utf8',
    input,
    stdio: ['pipe', 'pipe', 'pipe'],
  });
  return stdout ? JSON.parse(stdout) : null;
}

export function fetchMetricsFile({ repo, branch, remotePath, api = defaultGhApi }) {
  if (!isValidRefSegment(branch) || !isValidRefSegment(remotePath)) {
    throw new Error('Invalid branch or remote path.');
  }
  try {
    const encodedPath = remotePath.split('/').map(encodeURIComponent).join('/');
    const res = api(`repos/${repo}/contents/${encodedPath}?ref=${encodeURIComponent(branch)}`);
    if (!res?.content) return null;
    return Buffer.from(res.content, 'base64').toString('utf8');
  } catch (err) {
    if (isNotFoundError(err)) return null;
    throw err;
  }
}

export function pushMetricsFile({ repo, branch, remotePath, content, message, api = defaultGhApi }) {
  if (!isValidRefSegment(branch) || !isValidRefSegment(remotePath)) {
    throw new Error('Invalid branch or remote path.');
  }

  let parentCommitSha = null;
  let baseTreeSha = null;
  try {
    const ref = api(`repos/${repo}/git/ref/heads/${encodeURIComponent(branch)}`);
    parentCommitSha = ref?.object?.sha ?? null;
  } catch (err) {
    if (!isNotFoundError(err)) throw err;
  }

  if (parentCommitSha) {
    const existing = fetchMetricsFile({ repo, branch, remotePath, api });
    if (existing !== null && existing === content) {
      return { updated: false, reason: 'unchanged', branch, remotePath };
    }
    const parentCommit = api(`repos/${repo}/git/commits/${parentCommitSha}`);
    baseTreeSha = parentCommit?.tree?.sha ?? null;
  }

  const blob = api(`repos/${repo}/git/blobs`, {
    method: 'POST',
    body: {
      content: Buffer.from(content, 'utf8').toString('base64'),
      encoding: 'base64',
    },
  });

  const treeBody = {
    tree: [
      {
        path: remotePath,
        mode: '100644',
        type: 'blob',
        sha: blob.sha,
      },
    ],
  };
  if (baseTreeSha) {
    treeBody.base_tree = baseTreeSha;
  }
  const tree = api(`repos/${repo}/git/trees`, {
    method: 'POST',
    body: treeBody,
  });

  const commit = api(`repos/${repo}/git/commits`, {
    method: 'POST',
    body: {
      message,
      tree: tree.sha,
      parents: parentCommitSha ? [parentCommitSha] : [],
    },
  });

  if (parentCommitSha) {
    api(`repos/${repo}/git/refs/heads/${encodeURIComponent(branch)}`, {
      method: 'PATCH',
      body: { sha: commit.sha, force: false },
    });
  } else {
    api(`repos/${repo}/git/refs`, {
      method: 'POST',
      body: { ref: `refs/heads/${branch}`, sha: commit.sha },
    });
  }

  return {
    updated: true,
    createdBranch: parentCommitSha === null,
    commitSha: commit.sha,
    branch,
    remotePath,
  };
}

function parseArgs(argv) {
  const [command, ...rest] = argv;
  if (command !== 'fetch' && command !== 'push') {
    return { error: 'Expected subcommand `fetch` or `push`.' };
  }
  const opts = {
    command,
    repo: '',
    branch: 'ci-metrics',
    remotePath: 'nightly-trends.json',
    out: '',
    file: '',
    message: 'chore(ci): update nightly metrics trends',
  };
  const flags = new Map([
    ['--repo', 'repo'],
    ['--branch', 'branch'],
    ['--path', 'remotePath'],
    ['--out', 'out'],
    ['--file', 'file'],
    ['--message', 'message'],
  ]);
  for (let i = 0; i < rest.length; i += 1) {
    const flag = rest[i];
    if (!flags.has(flag)) return { error: `Unknown option: ${flag}` };
    const value = rest[i + 1];
    if (value === undefined) return { error: `Missing value for ${flag}.` };
    i += 1;
    opts[flags.get(flag)] = value;
  }
  if (!opts.repo) return { error: 'Missing required --repo <owner/repo>.' };
  if (command === 'fetch' && !opts.out) return { error: 'Missing required --out <local-path>.' };
  if (command === 'push' && !opts.file) return { error: 'Missing required --file <local-path>.' };
  return opts;
}

function main() {
  const opts = parseArgs(process.argv.slice(2));
  if (opts.error) {
    console.error(opts.error);
    process.exit(2);
  }

  if (opts.command === 'fetch') {
    const existing = fetchMetricsFile({
      repo: opts.repo,
      branch: opts.branch,
      remotePath: opts.remotePath,
    });
    const content = existing ?? `${JSON.stringify(EMPTY_TRENDS, null, 2)}\n`;
    fs.mkdirSync(path.dirname(opts.out), { recursive: true });
    fs.writeFileSync(opts.out, content);
    console.log(existing === null ? `Initialized empty trends at ${opts.out}` : `Fetched ${opts.branch}:${opts.remotePath} to ${opts.out}`);
    return;
  }

  const content = fs.readFileSync(opts.file, 'utf8');
  const result = pushMetricsFile({
    repo: opts.repo,
    branch: opts.branch,
    remotePath: opts.remotePath,
    content,
    message: opts.message,
  });
  if (!result.updated) {
    console.log(`No changes for ${opts.branch}:${opts.remotePath}; skipped commit.`);
  } else {
    const action = result.createdBranch ? 'Created orphan branch and committed' : 'Updated';
    console.log(`${action} ${opts.branch}:${opts.remotePath} at ${result.commitSha.slice(0, 7)}`);
  }
}

const isMain = process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) {
  main();
}

// Starts `trunk serve` on a local port, waits until it responds, runs Playwright
// Test against it, and tears `trunk` down on exit or interrupt.
//
//   node run-dev.mjs [playwright test args...]
//   DEV_PORT=9000 node run-dev.mjs tests/game.spec.mjs
import { spawn } from 'node:child_process';
import net from 'node:net';
import path from 'node:path';
import { setTimeout as delay } from 'node:timers/promises';
import { fileURLToPath } from 'node:url';

const POLL_INTERVAL_MS = 500;
const MAX_POLL_ATTEMPTS = 240;
const REQUEST_TIMEOUT_MS = 2000;
const KILL_GRACE_MS = 3000;

const here = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(here, '..');

function parsePort(raw) {
  const port = Number(raw);
  if (!Number.isInteger(port) || port < 1 || port > 65535) {
    throw new Error(`invalid DEV_PORT: ${raw}`);
  }
  return port;
}

function findFreePort() {
  return new Promise((resolve, reject) => {
    const server = net.createServer();
    server.once('error', reject);
    server.listen(0, '127.0.0.1', () => {
      const addr = server.address();
      if (!addr || typeof addr === 'string') {
        server.close(() => reject(new Error('failed to determine free port')));
        return;
      }
      const { port } = addr;
      server.close((err) => (err ? reject(err) : resolve(port)));
    });
  });
}

async function waitForServer(url, trunkState, isInterrupted) {
  for (let attempt = 0; attempt < MAX_POLL_ATTEMPTS; attempt += 1) {
    if (isInterrupted()) return false;
    if (trunkState.error) throw trunkState.error;
    if (trunkState.done) {
      throw new Error(`trunk exited before serving (code=${trunkState.code}, signal=${trunkState.signal})`);
    }
    try {
      const res = await fetch(url, { signal: AbortSignal.timeout(REQUEST_TIMEOUT_MS) });
      if (res.ok) return true;
    } catch {
      // Server is still compiling or not listening yet.
    }
    await delay(POLL_INTERVAL_MS);
  }
  const timeoutSec = Math.round((MAX_POLL_ATTEMPTS * POLL_INTERVAL_MS) / 1000);
  throw new Error(`timed out waiting for ${url} after ${timeoutSec}s`);
}

function runPlaywright(baseURL, args) {
  const child = spawn('npx', ['playwright', 'test', ...args], {
    cwd: here,
    env: { ...process.env, BASE_URL: baseURL },
    stdio: 'inherit',
  });
  const done = new Promise((resolve, reject) => {
    child.once('error', reject);
    child.once('exit', (code, signal) => resolve({ code, signal }));
  });
  return { child, done };
}

async function stopChild(child) {
  if (child.exitCode !== null || child.signalCode !== null) return;
  const exited = new Promise((resolve) => child.once('exit', resolve));
  child.kill('SIGTERM');
  const result = await Promise.race([
    exited.then(() => 'exited'),
    delay(KILL_GRACE_MS).then(() => 'timeout'),
  ]);
  if (result === 'timeout' && child.exitCode === null && child.signalCode === null) {
    child.kill('SIGKILL');
    await exited;
  }
}

async function main() {
  const port = process.env.DEV_PORT ? parsePort(process.env.DEV_PORT) : await findFreePort();
  const baseURL = `http://127.0.0.1:${port}`;
  const trunkState = { done: false, code: null, signal: null, error: null };
  const trunk = spawn(
    'trunk',
    ['serve', 'crates/web/index.html', '--address', '127.0.0.1', '--port', String(port), '--no-autoreload'],
    { cwd: repoRoot, stdio: 'inherit' },
  );
  trunk.once('exit', (code, signal) => {
    trunkState.done = true;
    trunkState.code = code;
    trunkState.signal = signal;
  });
  trunk.once('error', (err) => {
    trunkState.error = err;
    trunkState.done = true;
  });

  let activePlaywright = null;
  let interrupted = false;
  const onSignal = (sig) => {
    interrupted = true;
    if (activePlaywright && activePlaywright.exitCode === null && activePlaywright.signalCode === null) {
      activePlaywright.kill(sig);
    }
    if (trunk.exitCode === null && trunk.signalCode === null) {
      trunk.kill(sig);
    }
  };
  process.once('SIGINT', onSignal);
  process.once('SIGTERM', onSignal);

  try {
    const ready = await waitForServer(`${baseURL}/`, trunkState, () => interrupted);
    if (!ready || interrupted) return 130;

    const { child, done } = runPlaywright(baseURL, process.argv.slice(2));
    activePlaywright = child;
    const { code } = await done;
    return code ?? 1;
  } finally {
    process.removeListener('SIGINT', onSignal);
    process.removeListener('SIGTERM', onSignal);
    await stopChild(trunk);
  }
}

try {
  process.exitCode = await main();
} catch (err) {
  console.error(err.message);
  process.exitCode = 1;
}

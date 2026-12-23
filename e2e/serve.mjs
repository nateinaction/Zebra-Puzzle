// Silent static HTTP server for the built site, shared by Playwright Test and visual.mjs.
import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const MIME_TYPES = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.wasm': 'application/wasm',
  '.json': 'application/json; charset=utf-8',
  '.png': 'image/png',
  '.svg': 'image/svg+xml',
  '.webmanifest': 'application/manifest+json',
};

export function startServer(siteDir, port = 0) {
  const root = path.resolve(siteDir);
  const server = http.createServer((req, res) => {
    const rel = new URL(req.url ?? '/', 'http://127.0.0.1').pathname;
    const file = path.resolve(root, `.${rel === '/' ? '/index.html' : rel}`);
    // Refuse any path that leaves the site directory.
    if (file !== root && !file.startsWith(root + path.sep)) {
      res.writeHead(403);
      res.end();
      return;
    }
    fs.readFile(file, (err, data) => {
      if (err) {
        res.writeHead(404);
        res.end();
        return;
      }
      res.writeHead(200, { 'content-type': MIME_TYPES[path.extname(file)] ?? 'application/octet-stream' });
      res.end(data);
    });
  });
  return new Promise((resolve, reject) => {
    server.once('error', reject);
    server.listen(port, '127.0.0.1', () => resolve(server));
  });
}

const isMain = process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url);
if (isMain) {
  const here = path.dirname(fileURLToPath(import.meta.url));
  const siteDir = path.resolve(here, process.env.SITE_DIR ?? '../result');
  const port = Number(process.env.PORT ?? 8765);
  const server = await startServer(siteDir, port);
  const shutdown = () => server.close(() => process.exit(0));
  process.on('SIGINT', shutdown);
  process.on('SIGTERM', shutdown);
  console.log(`serving ${siteDir} on http://127.0.0.1:${server.address().port}`);
}

// Offline cache. The version is the hash of the built files, filled in by the
// build, so a new build gets a new cache and the old one is deleted.
const VERSION = '__VERSION__';
const CACHE = `zebra-${VERSION}`;
const FILES = ['./', './index.html', './style.css', './start.js', './zebra-web.js', './zebra-web_bg.wasm'];

self.addEventListener('install', (event) => {
  event.waitUntil(caches.open(CACHE).then((cache) => cache.addAll(FILES)));
});

self.addEventListener('activate', (event) => {
  event.waitUntil(
    caches.keys().then((keys) =>
      Promise.all(keys.filter((key) => key.startsWith('zebra-') && key !== CACHE).map((key) => caches.delete(key))),
    ),
  );
});

self.addEventListener('fetch', (event) => {
  const request = event.request;
  const url = new URL(request.url);
  if (request.method !== 'GET' || url.origin !== self.location.origin) return;
  // Every puzzle address (?c=...&seed=...) is the same page.
  const key = request.mode === 'navigate' ? new Request('./index.html') : request;
  event.respondWith(
    caches.match(key, { ignoreSearch: request.mode === 'navigate' }).then((hit) => hit ?? fetch(request)),
  );
});

// Offline cache, network first. The version is the hash of the built files, filled in by the
// build, so a new build gets a new cache and the old one is deleted.
const VERSION = '__VERSION__';
const CACHE = `zebra-${VERSION}`;
const NETWORK_TIMEOUT_MS = 4000;
const FILES = [
  './',
  './index.html',
  './style.css',
  './start.js',
  './manifest.webmanifest',
  './favicon.svg',
  './zebra-web.js',
  './zebra-web_bg.wasm',
];

self.addEventListener('install', (event) => {
  // Populate the new versioned cache without skipWaiting(): because the JS and
  // WASM filenames are unhashed, activating mid-session could mix assets across
  // deploys or delete the cache a running tab still relies on. On a first visit
  // (no active worker) the browser activates immediately; on an update it waits
  // until existing clients release.
  event.waitUntil(caches.open(CACHE).then((cache) => cache.addAll(FILES)));
});

self.addEventListener('activate', (event) => {
  event.waitUntil(
    caches.keys().then((keys) =>
      Promise.all(
        keys
          .filter((key) => key.startsWith('zebra-') && key !== CACHE)
          .map((key) => caches.delete(key)),
      ),
    ),
  );
});

function fetchWithTimeout(request, timeoutMs) {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), timeoutMs);
  return fetch(request, { cache: 'no-cache', signal: controller.signal }).finally(() => {
    clearTimeout(timer);
  });
}

function cachedFallback(key, isNavigate, fallbackResponse) {
  return caches
    .open(CACHE)
    .then((cache) => cache.match(key, { ignoreSearch: isNavigate }))
    .then((hit) => hit ?? fallbackResponse ?? Response.error())
    .catch((error) => {
      console.warn('zebra-sw: cache fallback lookup failed:', error?.name ?? 'Error');
      return fallbackResponse ?? Response.error();
    });
}

// Network first: online, every load asks the server (revalidating, so the
// browser's own cache cannot serve a stale build) and keeps the answer for
// later. Offline, on a timed-out/flaky connection, or on a 5xx server error,
// the worker's own versioned cache answers instead.
self.addEventListener('fetch', (event) => {
  const request = event.request;
  const url = new URL(request.url);
  if (request.method !== 'GET' || url.origin !== self.location.origin) return;
  if (url.href === self.location.href) return;
  // Every puzzle address (?c=...&seed=...) is the same page.
  const isNavigate = request.mode === 'navigate';
  const key = isNavigate ? new Request('./index.html') : request;
  event.respondWith(
    fetchWithTimeout(request, NETWORK_TIMEOUT_MS)
      .then((response) => {
        if (response.status >= 500) {
          console.warn('zebra-sw: server error, falling back to cache:', response.status);
          return cachedFallback(key, isNavigate, response);
        }
        if (response.ok) {
          const copy = response.clone();
          event.waitUntil(
            caches
              .open(CACHE)
              .then((cache) => cache.put(key, copy))
              .catch((error) => {
                // Storage quota or cache write failures must not break responses.
                console.warn('zebra-sw: could not update cache:', error?.name ?? 'Error');
              }),
          );
        }
        return response;
      })
      .catch((error) => {
        console.debug(
          'zebra-sw: network request failed, falling back to cache:',
          error?.name ?? 'Error',
        );
        return cachedFallback(key, isNavigate, null);
      }),
  );
});

// Offline cache with split strategy:
// - Navigations (index.html): network-first with short timeout so every online
//   load/reload picks up the latest deploy immediately, falling back to cache
//   when offline or on flaky connections.
// - Content-hashed assets (assets/*.<hash>.{css,js,wasm}): immutable and
//   cache-first, so repeat visits load from local storage with zero network
//   revalidation while new deploys fetch only changed hashes without mixing
//   versions.
// - Unhashed shell files (manifest, favicon): cache-first from the versioned
//   shell cache, updated atomically with each worker version.
const VERSION = '__VERSION__';
const SHELL_CACHE = `zebra-shell-${VERSION}`;
const ASSET_CACHE = 'zebra-assets';
const NAV_TIMEOUT_MS = 2000;
const HASHED_ASSET_RE = /\/assets\/[^/]+\.[0-9a-f]{12}\.(?:css|js|wasm)$/;

const SHELL_FILES = [
  './',
  './index.html',
  './manifest.webmanifest',
  './favicon.svg',
];
const ASSETS = [
  './__STYLE_CSS__',
  './__START_JS__',
  './__ZEBRA_WEB_JS__',
  './__ZEBRA_WEB_WASM__',
];

self.addEventListener('install', (event) => {
  // Populate the versioned shell cache and add any missing content-hashed
  // assets without skipWaiting(): an already-open tab keeps its current shell
  // while any new navigation gets the latest index.html network-first and
  // fetches any new hashed assets on demand without mixing versions.
  event.waitUntil(
    Promise.all([
      caches.open(SHELL_CACHE).then((cache) => cache.addAll(SHELL_FILES)),
      caches.open(ASSET_CACHE).then((cache) =>
        Promise.all(
          ASSETS.map((asset) =>
            cache.match(asset).then((hit) => (hit ? undefined : cache.add(asset))),
          ),
        ),
      ),
    ]),
  );
});

self.addEventListener('activate', (event) => {
  const keepAssets = new Set(ASSETS.map((asset) => new URL(asset, self.registration.scope).href));
  event.waitUntil(
    Promise.all([
      caches.keys().then((keys) =>
        Promise.all(
          keys
            .filter((key) => key.startsWith('zebra-') && key !== SHELL_CACHE && key !== ASSET_CACHE)
            .map((key) => caches.delete(key)),
        ),
      ),
      caches.open(ASSET_CACHE).then((cache) =>
        cache.keys().then((requests) =>
          Promise.all(
            requests
              .filter((req) => !keepAssets.has(req.url))
              .map((req) => cache.delete(req)),
          ),
        ),
      ),
    ]),
  );
});

function fetchWithTimeout(request, timeoutMs) {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), timeoutMs);
  return fetch(request, { cache: 'no-cache', signal: controller.signal }).finally(() => {
    clearTimeout(timer);
  });
}

function cachedShellFallback(key, isNavigate, fallbackResponse) {
  return caches
    .open(SHELL_CACHE)
    .then((cache) => cache.match(key, { ignoreSearch: isNavigate }))
    .then((hit) => hit ?? fallbackResponse ?? Response.error())
    .catch((error) => {
      console.warn('zebra-sw: cache fallback lookup failed:', error?.name ?? 'Error');
      return fallbackResponse ?? Response.error();
    });
}

function cacheFirst(event, cacheName, request) {
  return caches.open(cacheName).then((cache) =>
    cache.match(request).then((hit) => {
      if (hit) return hit;
      return fetch(request).then((response) => {
        if (response.ok) {
          const copy = response.clone();
          event.waitUntil(
            cache.put(request, copy).catch((error) => {
              // Storage quota or cache write failures must not break responses.
              console.warn('zebra-sw: could not update cache:', error?.name ?? 'Error');
            }),
          );
        }
        return response;
      });
    }),
  );
}

self.addEventListener('fetch', (event) => {
  const request = event.request;
  const url = new URL(request.url);
  if (request.method !== 'GET' || url.origin !== self.location.origin) return;
  if (url.href === self.location.href) return;

  if (HASHED_ASSET_RE.test(url.pathname)) {
    event.respondWith(cacheFirst(event, ASSET_CACHE, request));
    return;
  }

  // Every puzzle address (?c=...&seed=...) is the same page.
  if (request.mode === 'navigate') {
    const key = new Request('./index.html');
    event.respondWith(
      fetchWithTimeout(request, NAV_TIMEOUT_MS)
        .then((response) => {
          if (response.status >= 500) {
            console.warn('zebra-sw: server error, falling back to cache:', response.status);
            return cachedShellFallback(key, true, response);
          }
          if (response.ok) {
            const copy = response.clone();
            event.waitUntil(
              caches
                .open(SHELL_CACHE)
                .then((cache) => cache.put(key, copy))
                .catch((error) => {
                  console.warn('zebra-sw: could not update cache:', error?.name ?? 'Error');
                }),
            );
          }
          return response;
        })
        .catch((error) => {
          console.debug(
            'zebra-sw: navigation request failed, falling back to cache:',
            error?.name ?? 'Error',
          );
          return cachedShellFallback(key, true, null);
        }),
    );
    return;
  }

  event.respondWith(cacheFirst(event, SHELL_CACHE, request));
});

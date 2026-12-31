// Applies the saved theme before first paint, loads the game, and registers
// the offline service worker. Kept as its own file so the page needs no inline
// script under its Content Security Policy.
(() => {
  'use strict';

  const perfMark = (name) => {
    try {
      performance.mark(name);
    } catch {
      // User Timing may be unavailable in restricted contexts.
    }
  };
  const perfMeasure = (name, start, end) => {
    try {
      performance.measure(name, start, end);
    } catch {
      // Ignore if User Timing is unavailable or a mark is missing.
    }
  };
  perfMark('zebra:boot-start');

  const root = document.documentElement;
  // Marks that scripting is active so the initial loading message shows while
  // WebAssembly boots, while staying hidden if JavaScript is disabled.
  root.dataset.js = '';

  // Read the saved light/dark theme synchronously before body paints so reloads
  // do not flash the OS theme while WebAssembly loads.
  try {
    const raw = window.localStorage.getItem('zebra.player');
    if (raw) {
      const doc = JSON.parse(raw);
      const settings = doc && doc.format === 'zebra-player-data' ? doc.sections?.settings : null;
      const theme = settings?.version === 1 ? settings.data?.theme : null;
      if (theme === 'light' || theme === 'dark') {
        root.dataset.theme = theme;
        for (const meta of document.querySelectorAll('meta[name="theme-color"][data-scheme]')) {
          meta.media = meta.dataset.scheme === theme ? 'all' : 'not all';
        }
      }
    }
  } catch (error) {
    // Storage may be blocked or corrupt; fall back to the OS theme until boot.
    // Log only the error name because JSON.parse messages can quote stored text.
    console.warn('zebra: could not read saved theme:', error?.name ?? 'Error');
  }

  const scriptUrl = document.currentScript ? document.currentScript.src : document.baseURI;
  const siteRoot = document.currentScript ? new URL('../', scriptUrl).href : document.baseURI;
  const moduleUrl = new URL('./__ZEBRA_WEB_JS__', siteRoot).href;
  const wasmUrl = new URL('./__ZEBRA_WEB_WASM__', siteRoot).href;
  const swUrl = new URL('./sw.js', siteRoot).href;

  const moduleReady = import(moduleUrl).then((mod) => {
    perfMark('zebra:module-ready');
    return mod;
  });
  const domReady =
    document.readyState === 'loading'
      ? new Promise((resolve) => {
          document.addEventListener('DOMContentLoaded', resolve, { once: true });
        })
      : Promise.resolve();

  const clearLoading = () => {
    document.getElementById('boot-loading')?.remove();
  };

  Promise.all([moduleReady, domReady])
    .then(([{ default: init }]) => {
      perfMark('zebra:wasm-init-start');
      return init({ module_or_path: wasmUrl });
    })
    .then(() => {
      perfMark('zebra:wasm-ready');
      perfMeasure('zebra:module-load', 'zebra:boot-start', 'zebra:module-ready');
      perfMeasure('zebra:wasm-init', 'zebra:wasm-init-start', 'zebra:wasm-ready');
      perfMeasure('zebra:boot', 'zebra:boot-start', 'zebra:wasm-ready');
      clearLoading();
    })
    .catch((error) => {
      console.error('zebra: game could not start:', error);
      domReady.then(() => {
        clearLoading();
        const message = document.createElement('p');
        message.setAttribute('role', 'alert');
        message.textContent = `The game could not start: ${error}`;
        document.body.append(message);
      });
    });

  if ('serviceWorker' in navigator) {
    const register = () => {
      navigator.serviceWorker.register(swUrl).catch((error) => {
        // Offline play is an extra: without a service worker the game still works online.
        console.warn('zebra: service worker registration failed:', error?.name ?? 'Error');
      });
    };
    if (document.readyState === 'complete') {
      register();
    } else {
      window.addEventListener('load', register, { once: true });
    }
  }
})();

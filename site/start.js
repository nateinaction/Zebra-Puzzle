// Loads the game and registers the offline service worker. Kept as its own
// file so the page needs no inline script under its Content Security Policy.
import init from './zebra-web.js';

init({ module_or_path: './zebra-web_bg.wasm' }).catch((error) => {
  const message = document.createElement('p');
  message.setAttribute('role', 'alert');
  message.textContent = `The game could not start: ${error}`;
  document.body.append(message);
});

if ('serviceWorker' in navigator) {
  window.addEventListener('load', () => {
    navigator.serviceWorker.register('./sw.js').catch(() => {
      // Offline play is an extra: without a service worker the game still works online.
    });
  });
}

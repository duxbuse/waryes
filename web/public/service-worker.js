const APP_SHELL_CACHE_NAME = 'stellar-siege-app-shell-v1';
const TEXTURE_CACHE_NAME = 'stellar-siege-texture-pack-v1';
const APP_SHELL_URLS = ['/', '/index.html', '/manifest.webmanifest', '/favicon.png'];

// Texture caches are intentionally kept separate from the shell cache so app updates cannot evict them.
void TEXTURE_CACHE_NAME;

function isAppShellRequest(request) {
  const url = new URL(request.url);

  return url.origin === self.location.origin && APP_SHELL_URLS.includes(url.pathname);
}

self.addEventListener('install', (event) => {
  event.waitUntil(
    caches
      .open(APP_SHELL_CACHE_NAME)
      .then((cache) => cache.addAll(APP_SHELL_URLS))
      .catch(() => undefined)
  );

  self.skipWaiting();
});

self.addEventListener('activate', (event) => {
  event.waitUntil(
    caches.keys().then((keys) =>
      Promise.all(
        keys
          .filter((key) => key.startsWith('stellar-siege-app-shell-') && key !== APP_SHELL_CACHE_NAME)
          .map((key) => caches.delete(key))
      ).then(() => self.clients.claim())
    )
  );
});

self.addEventListener('fetch', (event) => {
  if (event.request.method !== 'GET') {
    return;
  }

  event.respondWith(
    caches.match(event.request).then((cachedResponse) => {
      if (cachedResponse) {
        return cachedResponse;
      }

      return fetch(event.request)
        .then((response) => {
          if (response.ok && isAppShellRequest(event.request)) {
            const responseClone = response.clone();

            caches.open(APP_SHELL_CACHE_NAME).then((cache) => cache.put(event.request, responseClone));
          }

          return response;
        })
        .catch(() => caches.match('/index.html'));
    })
  );
});

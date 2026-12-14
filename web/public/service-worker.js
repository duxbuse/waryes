const APP_SHELL_CACHE_NAME = 'stellar-siege-app-shell-v1';
const TEXTURE_CACHE_NAME = 'stellar-siege-texture-pack-v1';
const APP_SHELL_URLS = ['/', '/index.html', '/manifest.webmanifest', '/favicon.png'];

self.addEventListener('install', (event) => {
  event.waitUntil(
    caches
      .open(APP_SHELL_CACHE_NAME)
      .then((cache) => cache.addAll(APP_SHELL_URLS))
      .catch(() => undefined)
  );

  self.skipWaiting();
});

self.addEventListener('fetch', (event) => {
  const request = event.request;
  const url = new URL(request.url);
  if (request.method !== 'GET' || url.origin !== self.location.origin) {
    return;
  }

  // Keep exact versioned Medium URLs working for clients running an older bundle.
  if (/^\/assets\/textures\/(low|medium|high)\//.test(url.pathname)
    && /^[0-9a-f]{64}$/.test(url.searchParams.get('v') ?? '')) {
    event.respondWith(loadTexture(request));
    return;
  }

  if (request.mode === 'navigate' && (url.pathname === '/' || url.pathname === '/index.html')) {
    event.respondWith(loadAppDocument(request));
    return;
  }

  if (APP_SHELL_URLS.includes(url.pathname)) {
    event.respondWith(loadShellAsset(request));
  }
});

async function loadTexture(request) {
  if (request.cache === 'reload' || request.cache === 'no-store') {
    return fetch(request);
  }

  const cached = await caches.match(request, { cacheName: TEXTURE_CACHE_NAME }).catch(() => undefined);
  return cached ?? fetch(request);
}

async function saveShellAsset(key, response) {
  if (response.ok) {
    const copy = response.clone();
    await caches.open(APP_SHELL_CACHE_NAME).then((cache) => cache.put(key, copy)).catch(() => undefined);
  }
}

async function loadAppDocument(request) {
  // A new deployment can ship an updated manifest in its app bundle without changing this worker.
  try {
    const response = await fetch(request, { cache: 'no-cache' });
    await saveShellAsset('/index.html', response);
    return response;
  } catch {
    const cached = await caches.match('/index.html', { cacheName: APP_SHELL_CACHE_NAME });
    return cached ?? Response.error();
  }
}

async function loadShellAsset(request) {
  const cached = await caches.match(request, { cacheName: APP_SHELL_CACHE_NAME }).catch(() => undefined);
  if (cached) {
    return cached;
  }

  const response = await fetch(request);
  await saveShellAsset(request, response);
  return response;
}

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

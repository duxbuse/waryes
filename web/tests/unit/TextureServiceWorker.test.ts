import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { runInNewContext } from 'node:vm';
import { describe, expect, it, vi } from 'vitest';
import { APP_SHELL_CACHE_NAME, TEXTURE_CACHE_NAME } from '../../src/pwa/pwa';

const origin = 'https://game.test';
const oldTexture = `${origin}/assets/textures/high/grass.webp?v=${'1'.repeat(64)}`;
const newTexture = `${origin}/assets/textures/high/grass.webp?v=${'2'.repeat(64)}`;

function setupWorker() {
  const fetch = vi.fn(async () => new Response('network'));
  const match = vi.fn(async (request: Request | string, options?: { cacheName: string }) => {
    const url = typeof request === 'string' ? request : request.url;
    if (url === oldTexture && options?.cacheName === TEXTURE_CACHE_NAME) {
      return new Response('cached texture', { headers: { 'content-type': 'image/webp' } });
    }
    if (url === '/index.html') {
      return new Response('offline shell');
    }
  });
  const put = vi.fn();
  type FetchHandler = (event: { request: Request; respondWith: (value: Promise<Response>) => void }) => void;
  let handleFetch: FetchHandler;
  const workerFile = resolve(dirname(fileURLToPath(import.meta.url)), '../../public/service-worker.js');
  runInNewContext(readFileSync(workerFile, 'utf8'), {
    Response,
    URL,
    fetch,
    caches: { match, open: async () => ({ put }) },
    self: {
      location: { origin },
      addEventListener(name: string, handler: FetchHandler) {
        if (name === 'fetch') {
          handleFetch = handler;
        }
      },
    },
  });

  function request(url: string, init?: RequestInit, mode?: RequestMode): Promise<Response> | undefined {
    const request = new Request(url, init);
    if (mode) {
      Object.defineProperty(request, 'mode', { value: mode });
    }
    let result;
    handleFetch({ request, respondWith: (response) => { result = response; } });
    return result;
  }
  return { request, fetch, match, put };
}

describe('texture service worker', () => {
  it('reuses only the exact versioned texture response and keeps its MIME type', async () => {
    const { request, fetch } = setupWorker();
    const cached = await request(oldTexture);
    expect(await cached?.text()).toBe('cached texture');
    expect(cached?.headers.get('content-type')).toBe('image/webp');
    expect(fetch).not.toHaveBeenCalled();

    const updated = await request(newTexture);
    expect(await updated?.text()).toBe('network');
    expect(fetch).toHaveBeenCalledTimes(1);
  });

  it.each(['reload', 'no-store'] as const)('bypasses the managed cache for %s and for unrelated requests', async (cache) => {
    const { request, fetch, match } = setupWorker();
    const reloaded = await request(oldTexture, { cache });
    expect(await reloaded?.text()).toBe('network');
    expect(fetch).toHaveBeenCalledTimes(1);
    expect(match).not.toHaveBeenCalled();

    expect(request(oldTexture.replace(origin, 'https://elsewhere.test'))).toBeUndefined();
    expect(request(`${origin}/assets/textures/high/grass.webp`)).toBeUndefined();
    expect(match).not.toHaveBeenCalled();
  });

  it('loads the current app document on a later visit, retaining the offline fallback', async () => {
    const { request, fetch, match, put } = setupWorker();
    const online = await request(`${origin}/index.html`, undefined, 'navigate');
    expect(await online?.text()).toBe('network');
    expect(put).toHaveBeenCalled();

    fetch.mockRejectedValueOnce(new Error('offline'));
    const offline = await request(`${origin}/index.html`, undefined, 'navigate');
    expect(await offline?.text()).toBe('offline shell');
    expect(match).toHaveBeenCalledWith('/index.html', { cacheName: APP_SHELL_CACHE_NAME });
  });
});

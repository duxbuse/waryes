import { createHash, webcrypto } from 'node:crypto';
import { describe, expect, it, vi } from 'vitest';
import type { TextureManifest, TextureManifestEntry } from '../../src/game/textures/textureManifest';
import { clearDownloadedTextureCache } from '../../src/game/textures/textureSettings';
import {
  createBrowserTextureWarmupService,
  describeLowTierTextureWarmupState,
  type TextureWarmupState,
} from '../../src/game/textures/textureWarmup';

describe('describeLowTierTextureWarmupState', () => {
  it('maps a ready warmup state to a ready label and allows match start', () => {
    const view = describeLowTierTextureWarmupState({
      tier: 'low',
      status: 'ready',
      manifestVersion: '2026.06.25-1',
      requiredBytes: 12345,
      cachedBytes: 12345,
      downloadBytes: 0,
      message: 'Low-tier textures are ready.',
    });

    expect(view.headline).toBe('LOW-TIER TEXTURES ARE READY');
    expect(view.canStartMatch).toBe(true);
    expect(view.detail).toContain('match can start now');
  });

  it('maps a warming state to a progress label and keeps match start blocked', () => {
    const view = describeLowTierTextureWarmupState({
      tier: 'low',
      status: 'warming',
      manifestVersion: '2026.06.25-1',
      requiredBytes: 12345,
      cachedBytes: 4000,
      downloadBytes: 8345,
      message: 'Downloading low-tier textures.',
    });

    expect(view.headline).toBe('WARMING LOW-TIER TEXTURES');
    expect(view.canStartMatch).toBe(false);
    expect(view.detail).toContain('warming in the background');
    expect(view.detail).toContain('4,000');
  });

  it('maps a missing state to a blocked label', () => {
    const view = describeLowTierTextureWarmupState({
      tier: 'low',
      status: 'missing',
      manifestVersion: '2026.06.25-1',
      requiredBytes: 12345,
      cachedBytes: 0,
      downloadBytes: 12345,
      message: 'Low-tier textures are missing.',
    });

    expect(view.headline).toBe('LOW-TIER TEXTURES ARE MISSING');
    expect(view.canStartMatch).toBe(false);
    expect(view.detail).toContain('match start stays blocked');
  });

  it('maps a failed state to a blocked label and preserves the error message', () => {
    const view = describeLowTierTextureWarmupState({
      tier: 'low',
      status: 'failed',
      manifestVersion: '2026.06.25-1',
      requiredBytes: 12345,
      cachedBytes: 0,
      downloadBytes: 12345,
      message: 'Texture cache fetch failed.',
    });

    expect(view.headline).toBe('LOW-TIER TEXTURE WARMUP FAILED');
    expect(view.canStartMatch).toBe(false);
    expect(view.detail).toContain('Texture cache fetch failed.');
  });
});

function asset(path: string, body: string): TextureManifestEntry {
  const sha256 = createHash('sha256').update(body).digest('hex');
  return { id: path.split('/')[1]!, url: `/assets/textures/${path}.webp?v=${sha256}`, bytes: Buffer.byteLength(body), sha256 };
}

function createWarmupEnvironment(fixtures: readonly (readonly [TextureManifestEntry, string])[]) {
  const responses = new Map<string, Response>();
  const content = new Map(fixtures.map(([entry, body]) => [entry.url, body]));
  const cache = {
    keys: async () => [...responses.keys()].map((url) => new Request(new URL(url, 'https://game.test'))),
    match: async (request: Request | string) => {
      const url = new URL(typeof request === 'string' ? request : request.url, 'https://game.test');
      return responses.get(url.pathname + url.search)?.clone();
    },
    put: async (url: string, response: Response) => { responses.set(url, response); },
  };
  const fetch = vi.fn(async (url: string, _options?: RequestInit) => (
    new Response(content.get(url), { status: content.has(url) ? 200 : 404 })
  ));
  const storage = { estimate: vi.fn(async () => ({ usage: 0, quota: 1000 })) };
  const environment = {
    caches: {
      open: async () => cache,
      delete: async () => {
        responses.clear();
        return true;
      },
    } as unknown as CacheStorage,
    crypto: webcrypto as unknown as Crypto,
    fetch: fetch as unknown as typeof globalThis.fetch,
    storage,
  };
  return { cache, environment, fetch, storage };
}

function pauseTextureDownload() {
  let complete!: (response: Response) => void;
  const response = new Promise<Response>((resolve) => { complete = resolve; });
  return { response, complete };
}

describe('browser texture pack downloads', () => {
  it('downloads the requested tier once, reuses it across service instances, and fetches only updated URLs', async () => {
    const low = asset('low/grass', 'low');
    const high = asset('high/grass', 'first high');
    const highUpdate = asset('high/grass', 'updated high');
    const rock = asset('high/rock', 'unchanged high rock');
    const manifest: TextureManifest = { version: 'one', tiers: { low: [low], high: [high, rock] } };
    const { environment, fetch } = createWarmupEnvironment([
      [low, 'low'], [high, 'first high'], [highUpdate, 'updated high'], [rock, 'unchanged high rock'],
    ]);
    const service = createBrowserTextureWarmupService({ manifest, environment });
    const progress: TextureWarmupState[] = [];

    const [first, second] = await Promise.all([
      service.warmupTextureTier('high', (state) => progress.push(state)),
      service.warmupTextureTier('high'),
    ]);
    expect(first).toMatchObject({ tier: 'high', status: 'ready', cachedBytes: high.bytes + rock.bytes });
    expect(second).toEqual(first);
    expect(progress.map((state) => state.cachedBytes)).toEqual([0, high.bytes, high.bytes + rock.bytes]);
    expect(fetch.mock.calls.map(([url]) => url)).toEqual([high.url, rock.url]);
    expect(fetch).toHaveBeenCalledWith(high.url, { cache: 'no-store' });

    const returning = createBrowserTextureWarmupService({ manifest, environment });
    expect((await returning.warmupTextureTier('high')).status).toBe('ready');
    expect(fetch).toHaveBeenCalledTimes(2);

    const updated = createBrowserTextureWarmupService({
      manifest: { version: 'two', tiers: { ...manifest.tiers, high: [highUpdate, rock] } },
      environment,
    });
    expect((await updated.warmupTextureTier('high')).status).toBe('ready');
    expect((await updated.warmupTextureTier('low')).status).toBe('ready');
    expect(fetch.mock.calls.map(([url]) => url)).toEqual([high.url, rock.url, highUpdate.url, low.url]);
  });

  it('rechecks the requested tier after a concurrent service finishes downloading it', async () => {
    const high = asset('high/grass', 'grass');
    const manifest: TextureManifest = { version: 'one', tiers: { low: [], high: [high] } };
    const { environment, fetch } = createWarmupEnvironment([[high, 'grass']]);
    const firstDownload = pauseTextureDownload();
    fetch.mockReturnValueOnce(firstDownload.response);

    const first = createBrowserTextureWarmupService({ manifest, environment }).warmupTextureTier('high');
    const second = createBrowserTextureWarmupService({ manifest, environment }).warmupTextureTier('high');
    await vi.waitFor(() => expect(fetch).toHaveBeenCalled());
    firstDownload.complete(new Response('grass'));

    expect((await first).status).toBe('ready');
    expect((await second).status).toBe('ready');
    expect(fetch).toHaveBeenCalledTimes(1);
  });

  it('clears only after an in-flight download completes and leaves the cache empty', async () => {
    const high = asset('high/grass', 'grass');
    const manifest: TextureManifest = { version: 'one', tiers: { low: [], high: [high] } };
    const { cache, environment, fetch } = createWarmupEnvironment([[high, 'grass']]);
    const download = pauseTextureDownload();
    fetch.mockReturnValueOnce(download.response);

    const progress: string[] = [];
    const warming = createBrowserTextureWarmupService({ manifest, environment }).warmupTextureTier('high', (state) => {
      if (state.status === 'ready') progress.push('ready');
    });
    await vi.waitFor(() => expect(fetch).toHaveBeenCalled());
    const clearing = clearDownloadedTextureCache(environment).then((result) => { progress.push(result.status); });
    download.complete(new Response('grass'));

    await Promise.all([warming, clearing]);
    expect(progress).toEqual(['ready', 'cleared']);
    expect(await cache.match(high.url)).toBeUndefined();
  });

  it('uses a shared origin lock for tier warmups and takes it exclusively when clearing', async () => {
    const high = asset('high/grass', 'grass');
    const manifest: TextureManifest = { version: 'one', tiers: { low: [], high: [high] } };
    const { environment } = createWarmupEnvironment([[high, 'grass']]);
    const request = vi.fn(async (_name: string, _options: LockOptions, operation: () => Promise<unknown>) => operation());
    vi.stubGlobal('navigator', { locks: { request } });

    try {
      expect((await createBrowserTextureWarmupService({ manifest, environment }).warmupTextureTier('high')).status).toBe('ready');
      expect((await clearDownloadedTextureCache(environment)).status).toBe('cleared');

      const [[warmupLock, warmupOptions], [tierLock, tierOptions], [clearLock, clearOptions]] = request.mock.calls;
      expect(warmupLock).toBe(clearLock);
      expect(tierLock).not.toBe(warmupLock);
      expect(warmupOptions.mode).toBe('shared');
      expect(tierOptions.mode).toBe('exclusive');
      expect(clearOptions.mode).toBe('exclusive');
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it('rejects a wrong response, keeps completed files, and resumes with the remaining file', async () => {
    const grass = asset('high/grass', 'grass');
    const rock = asset('high/rock', 'rock');
    const manifest: TextureManifest = { version: 'one', tiers: { low: [], high: [grass, rock] } };
    const { cache, environment, fetch } = createWarmupEnvironment([[grass, 'grass'], [rock, 'rock']]);
    fetch.mockResolvedValueOnce(new Response('grass')).mockResolvedValueOnce(new Response('sand'));
    const service = createBrowserTextureWarmupService({ manifest, environment });

    const failed = await service.warmupTextureTier('high');
    expect(failed).toMatchObject({ status: 'failed', cachedBytes: grass.bytes, downloadBytes: rock.bytes });
    expect(failed.message).toContain('integrity');
    expect(await cache.match(rock.url)).toBeUndefined();
    expect((await service.warmupTextureTier('high')).status).toBe('ready');
    expect(fetch.mock.calls.map(([url]) => url)).toEqual([grass.url, rock.url, rock.url]);
  });

  it('reports insufficient browser storage before starting a download', async () => {
    const high = asset('high/grass', 'high resolution grass');
    const manifest: TextureManifest = { version: 'one', tiers: { low: [], high: [high] } };
    const { environment, fetch, storage } = createWarmupEnvironment([[high, 'high resolution grass']]);
    storage.estimate.mockResolvedValue({ usage: 990, quota: 1000 });

    const state = await createBrowserTextureWarmupService({ manifest, environment }).warmupTextureTier('high');
    expect(state).toMatchObject({ status: 'failed', tier: 'high', downloadBytes: high.bytes });
    expect(state.message).toContain('storage');
    expect(fetch).not.toHaveBeenCalled();
  });
});

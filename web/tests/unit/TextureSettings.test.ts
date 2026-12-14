import { describe, expect, it, vi } from 'vitest';
import { TEXTURE_CACHE_NAME } from '../../src/pwa/pwa';
import { TEXTURE_MANIFEST } from '../../src/game/textures/textureManifest';
import {
  clearDownloadedTextureCache,
  getPreferredTextureTier,
  loadTextureQualitySelection,
  readTextureStorageSummary,
  saveTextureQualitySelection,
} from '../../src/game/textures/textureSettings';

function createStorageAdapter(selection?: string) {
  const store = new Map<string, string>();
  if (selection) store.set('stellarSiegeTextureSettings', JSON.stringify({ selection }));
  return {
    getItem: (key: string) => store.get(key) ?? null,
    setItem: (key: string, value: string) => { store.set(key, value); },
    removeItem: (key: string) => { store.delete(key); },
  };
}

describe('texture settings helpers', () => {
  it('defaults to High for a fresh profile', async () => {
    vi.stubGlobal('localStorage', createStorageAdapter());
    try {
      expect(await getPreferredTextureTier()).toBe('high');
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it.each(['medium', 'recommended'])('migrates a saved %s preference to High', (selection) => {
    const storage = createStorageAdapter(selection);
    expect(loadTextureQualitySelection(storage)).toBe('high');
    expect(storage.getItem('stellarSiegeTextureSettings')).toBe(JSON.stringify({ selection: 'high' }));
  });

  it('shows actual downloaded bytes for the selected High pack', async () => {
    const textures = TEXTURE_MANIFEST.tiers.high;
    const responses = new Map(textures.map(({ url, bytes, sha256 }) => [
      new Request(new URL(url, 'https://game.example')),
      new Response(null, { headers: { 'x-texture-bytes': String(bytes), 'x-texture-sha256': sha256 } }),
    ]));

    const summary = await readTextureStorageSummary({
      selection: 'high',
      storage: { estimate: async () => ({ quota: 10_000_000, usage: 3_000_000 }) },
      caches: {
        open: vi.fn().mockResolvedValue({
          keys: async () => [...responses.keys()],
          match: async (request: Request) => responses.get(request),
        }),
      },
    });

    expect(summary).toMatchObject({
      activeTier: 'high',
      cacheHealth: 'ready',
      approxDownloadedBytes: textures.reduce((total, { bytes }) => total + bytes, 0),
    });
  });

  it('persists an explicit Low selection', () => {
    const storage = createStorageAdapter();
    saveTextureQualitySelection('low', storage);
    expect(loadTextureQualitySelection(storage)).toBe('low');
  });

  it.each([undefined, 'high'])('honors Low when preference storage is read-only (old value %s)', async (previous) => {
    const storage = createStorageAdapter(previous);
    const write = vi.spyOn(storage, 'setItem').mockImplementation(() => {
      throw new Error('Storage is read-only');
    });
    vi.stubGlobal('localStorage', storage);
    try {
      saveTextureQualitySelection('low');
      expect(await getPreferredTextureTier()).toBe('low');
    } finally {
      write.mockRestore();
      saveTextureQualitySelection('high');
      vi.unstubAllGlobals();
    }
  });

  it('clears the texture cache and reports the deleted cache name', async () => {
    const deleteCache = vi.fn().mockResolvedValue(true);
    const result = await clearDownloadedTextureCache({
      caches: {
        delete: deleteCache,
      },
    });

    expect(deleteCache).toHaveBeenCalledWith(TEXTURE_CACHE_NAME);
    expect(result.deleted).toBe(true);
    expect(result.cacheName).toBe(TEXTURE_CACHE_NAME);
    expect(result.status).toBe('cleared');
  });
});

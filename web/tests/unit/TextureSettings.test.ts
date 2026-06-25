import { describe, expect, it, vi } from 'vitest';
import { TEXTURE_CACHE_NAME } from '../../src/pwa/pwa';
import {
  clearDownloadedTextureCache,
  loadTextureQualitySelection,
  resolveRecommendedTextureTier,
  saveTextureQualitySelection,
} from '../../src/game/textures/textureSettings';

describe('texture settings helpers', () => {
  it('keeps an explicit texture preference even when automatic recommendation would be lower', () => {
    const recommendedTier = resolveRecommendedTextureTier({
      preference: 'high',
      connection: {
        saveData: true,
        effectiveType: '2g',
      },
      deviceMemory: 1,
      storage: {
        usage: 0,
        quota: 10,
      },
      cachedTiers: ['low'],
    });

    expect(recommendedTier).toBe('high');
  });

  it('falls back conservatively to low when signals are missing', () => {
    expect(resolveRecommendedTextureTier({})).toBe('low');
  });

  it('recommends low when storage is too small for higher tiers', () => {
    const recommendedTier = resolveRecommendedTextureTier({
      connection: {
        effectiveType: '4g',
      },
      deviceMemory: 8,
      storage: {
        usage: 10_000,
        quota: 60_000,
      },
      cachedTiers: [],
    });

    expect(recommendedTier).toBe('low');
  });

  it('uses cached lower tiers instead of recommending an uncached upgrade', () => {
    const recommendedTier = resolveRecommendedTextureTier({
      connection: {
        effectiveType: '4g',
      },
      deviceMemory: 8,
      storage: {
        usage: 10_000,
        quota: 200_000,
      },
      cachedTiers: ['medium'],
    });

    expect(recommendedTier).toBe('medium');
  });

  it('persists the explicit texture selection locally', () => {
    const storage = new Map<string, string>();
    const storageAdapter = {
      getItem: (key: string) => storage.get(key) ?? null,
      setItem: (key: string, value: string) => {
        storage.set(key, value);
      },
      removeItem: (key: string) => {
        storage.delete(key);
      },
    };

    saveTextureQualitySelection('medium', storageAdapter);

    expect(loadTextureQualitySelection(storageAdapter)).toBe('medium');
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

import { describe, expect, it } from 'vitest';
import {
  REQUIRED_TEXTURE_IDS,
  TEXTURE_MANIFEST_FIXTURE,
  resolveTextureEntry,
  validateTextureManifest,
} from '../../src/game/textures/textureManifest';

describe('Texture manifest contract', () => {
  it('accepts the sample manifest fixture when every required tier entry is present', () => {
    expect(() => validateTextureManifest(TEXTURE_MANIFEST_FIXTURE, REQUIRED_TEXTURE_IDS)).not.toThrow();
  });

  it('rejects a manifest that is missing a required tier entry', () => {
    const invalidManifest = {
      ...TEXTURE_MANIFEST_FIXTURE,
      tiers: {
        ...TEXTURE_MANIFEST_FIXTURE.tiers,
        low: TEXTURE_MANIFEST_FIXTURE.tiers.low.filter((entry) => entry.id !== 'terrain.grass.albedo'),
      },
    };

    expect(() => validateTextureManifest(invalidManifest, REQUIRED_TEXTURE_IDS)).toThrow(
      /missing required texture ids/i
    );
  });

  it('resolves the requested tier when present and falls back conservatively when it is missing', () => {
    const highGrass = resolveTextureEntry(TEXTURE_MANIFEST_FIXTURE, 'terrain.grass.albedo', 'high');
    expect(highGrass?.resolvedTier).toBe('high');
    expect(highGrass?.entry.url).toBe('/assets/textures/high/terrain/grass-albedo.webp');

    const fallbackWater = resolveTextureEntry(TEXTURE_MANIFEST_FIXTURE, 'terrain.water.albedo', 'high');
    expect(fallbackWater?.resolvedTier).toBe('low');
    expect(fallbackWater?.entry.url).toBe('/assets/textures/low/terrain/water-albedo.webp');
  });

  it('returns undefined for an unknown logical texture id', () => {
    expect(resolveTextureEntry(TEXTURE_MANIFEST_FIXTURE, 'terrain.does-not-exist', 'medium')).toBeUndefined();
  });
});

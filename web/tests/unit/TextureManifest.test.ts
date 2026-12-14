import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath, URL } from 'node:url';
import { describe, expect, it } from 'vitest';
import {
  REQUIRED_TEXTURE_IDS,
  TEXTURE_MANIFEST,
  TEXTURE_MANIFEST_FIXTURE,
  TEXTURE_TIERS,
  resolveTextureEntry,
  validateTextureManifest,
} from '../../src/game/textures/textureManifest';

describe('Production texture manifest', () => {
  it('publishes only Low and High texture packs', () => {
    expect(TEXTURE_TIERS).toEqual(['low', 'high']);
    expect(Object.keys(TEXTURE_MANIFEST.tiers)).toEqual(['low', 'high']);
  });

  it('maps each tier to its own water texture with an exact size and content-versioned URL', () => {
    const publicDirectory = join(dirname(fileURLToPath(import.meta.url)), '../../public');
    expect(() => validateTextureManifest(TEXTURE_MANIFEST)).not.toThrow();
    for (const tier of TEXTURE_TIERS) {
      const water = resolveTextureEntry(TEXTURE_MANIFEST, 'terrain.water.albedo', tier);
      expect(water?.resolvedTier).toBe(tier);
      const assetUrl = new URL(water!.entry.url, 'https://textures.test');
      expect(assetUrl.pathname).toContain(`/assets/textures/${tier}/terrain/water-albedo.`);
      const contents = readFileSync(join(publicDirectory, decodeURIComponent(assetUrl.pathname)));
      const hash = createHash('sha256').update(contents).digest('hex');
      expect(water?.entry.bytes).toBe(contents.byteLength);
      expect(water?.entry.sha256).toBe(hash);
      expect(assetUrl.searchParams.get('v')).toBe(hash);
    }
  });
});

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
    expect(resolveTextureEntry(TEXTURE_MANIFEST_FIXTURE, 'terrain.does-not-exist', 'high')).toBeUndefined();
  });
});

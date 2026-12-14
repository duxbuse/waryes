import { describe, expect, it } from 'vitest';
import { type TextureManifest } from '../../src/game/textures/textureManifest';
import {
  planTextureCache,
  planTextureCacheFromSource,
  type TextureCacheSource,
} from '../../src/game/textures/textureCachePlanner';

const TEST_MANIFEST: TextureManifest = {
  version: '2026.06.25-cache-planner',
  tiers: {
    low: [
      {
        id: 'terrain.grass.albedo',
        url: '/assets/textures/low/terrain/grass.webp',
        bytes: 100,
        sha256: 'grass-low',
      },
      {
        id: 'terrain.water.albedo',
        url: '/assets/textures/low/terrain/water.webp',
        bytes: 60,
        sha256: 'water-low',
      },
      {
        id: 'unit.infantry.albedo',
        url: '/assets/textures/low/units/infantry.webp',
        bytes: 80,
        sha256: 'infantry-low',
      },
    ],
    high: [
      {
        id: 'terrain.grass.albedo',
        url: '/assets/textures/high/terrain/grass.webp',
        bytes: 210,
        sha256: 'grass-high',
      },
      {
        id: 'terrain.water.albedo',
        url: '/assets/textures/high/terrain/water.webp',
        bytes: 130,
        sha256: 'water-high',
      },
      {
        id: 'unit.infantry.albedo',
        url: '/assets/textures/high/units/infantry.webp',
        bytes: 160,
        sha256: 'infantry-high',
      },
    ],
  },
};

describe('Texture cache planner', () => {
  it('identifies cached, missing, changed, and obsolete files while reporting byte totals', () => {
    const plan = planTextureCache(
      TEST_MANIFEST,
      'low',
      [
        {
          url: '/assets/textures/low/terrain/grass.webp',
          bytes: 100,
          sha256: 'grass-low',
        },
        {
          url: '/assets/textures/low/terrain/water.webp',
          bytes: 60,
          sha256: 'water-old',
        },
        {
          url: '/assets/textures/low/units/old-infantry.webp',
          bytes: 50,
          sha256: 'obsolete',
        },
      ],
      999
    );

    expect(plan.status).toBe('warming');
    expect(plan.requiredBytes).toBe(240);
    expect(plan.cachedBytes).toBe(100);
    expect(plan.downloadBytes).toBe(140);
    expect(plan.obsoleteBytes).toBe(50);

    expect(plan.entries).toEqual(
      expect.arrayContaining([
        expect.objectContaining({
          logicalTextureId: 'terrain.grass.albedo',
          state: 'cached',
        }),
        expect.objectContaining({
          logicalTextureId: 'terrain.water.albedo',
          state: 'changed',
          cachedSha256: 'water-old',
        }),
        expect.objectContaining({
          logicalTextureId: 'unit.infantry.albedo',
          state: 'missing',
        }),
        expect.objectContaining({
          state: 'obsolete',
          url: '/assets/textures/low/units/old-infantry.webp',
        }),
      ])
    );
  });

  it('returns ready when all required files are cached even if obsolete files remain', () => {
    const plan = planTextureCache(
      TEST_MANIFEST,
      'low',
      [
        {
          url: '/assets/textures/low/terrain/grass.webp',
          bytes: 100,
          sha256: 'grass-low',
        },
        {
          url: '/assets/textures/low/terrain/water.webp',
          bytes: 60,
          sha256: 'water-low',
        },
        {
          url: '/assets/textures/low/units/infantry.webp',
          bytes: 80,
          sha256: 'infantry-low',
        },
        {
          url: '/assets/textures/low/units/unused.webp',
          bytes: 40,
          sha256: 'unused',
        },
      ],
      0
    );

    expect(plan.status).toBe('ready');
    expect(plan.downloadBytes).toBe(0);
    expect(plan.cachedBytes).toBe(240);
    expect(plan.obsoleteBytes).toBe(40);
  });

  it('falls back directly from High to Low even when a legacy Medium texture is cached', () => {
    const legacyWater = {
      id: 'terrain.water.albedo',
      url: '/assets/textures/medium/terrain/water.webp?v=water-medium',
      bytes: 90,
      sha256: 'water-medium',
    };
    const manifest = {
      ...TEST_MANIFEST,
      tiers: {
        low: TEST_MANIFEST.tiers.low,
        medium: [legacyWater],
        high: TEST_MANIFEST.tiers.high.filter(({ id }) => id === 'terrain.grass.albedo'),
      },
    };

    const plan = planTextureCache(manifest, 'high', [legacyWater]);

    expect(plan.entries.filter(({ state }) => state === 'missing').map(({ url }) => url)).toEqual([
      '/assets/textures/high/terrain/grass.webp',
      '/assets/textures/low/terrain/water.webp',
      '/assets/textures/low/units/infantry.webp',
    ]);
    expect(plan.cachedBytes).toBe(0);
    expect(plan.downloadBytes).toBe(350);
    expect(plan.entries).toContainEqual(expect.objectContaining({ url: legacyWater.url, state: 'obsolete' }));
  });

  it('degrades conservatively to incomplete when download work is needed and storage is unknown', () => {
    const plan = planTextureCache(
      TEST_MANIFEST,
      'low',
      [
        {
          url: '/assets/textures/low/terrain/grass.webp',
          bytes: 100,
          sha256: 'grass-low',
        },
      ]
    );

    expect(plan.status).toBe('incomplete');
    expect(plan.downloadBytes).toBe(140);
  });

  it('reports storage-limited when available storage is smaller than the required download bytes', () => {
    const plan = planTextureCache(
      TEST_MANIFEST,
      'low',
      [
        {
          url: '/assets/textures/low/terrain/grass.webp',
          bytes: 100,
          sha256: 'grass-low',
        },
      ],
      139
    );

    expect(plan.status).toBe('storage-limited');
  });

  it('returns a failed status when the cache source cannot be read', () => {
    const source: TextureCacheSource = {
      listCachedEntries() {
        throw new Error('cache unavailable');
      },
    };

    const plan = planTextureCacheFromSource(TEST_MANIFEST, 'low', source);

    expect(plan.status).toBe('failed');
    expect(plan.errorMessage).toContain('cache unavailable');
  });
});

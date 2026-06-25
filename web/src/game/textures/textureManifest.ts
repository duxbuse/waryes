export type TextureTier = 'low' | 'medium' | 'high';

export const TEXTURE_TIERS: readonly TextureTier[] = ['low', 'medium', 'high'];

export interface TextureManifestEntry {
  id: string;
  url: string;
  bytes: number;
  sha256: string;
}

export interface TextureManifest {
  version: string;
  tiers: Record<TextureTier, TextureManifestEntry[]>;
}

export interface ResolvedTextureEntry {
  requestedTier: TextureTier;
  resolvedTier: TextureTier;
  entry: TextureManifestEntry;
}

export const REQUIRED_TEXTURE_IDS = ['terrain.grass.albedo', 'terrain.rock.albedo', 'unit.infantry.albedo'] as const;

const fallbackTierOrder: Record<TextureTier, readonly TextureTier[]> = {
  low: ['low'],
  medium: ['medium', 'low'],
  high: ['high', 'medium', 'low'],
};

function isNonEmptyString(value: unknown): value is string {
  return typeof value === 'string' && value.trim().length > 0;
}

function isValidBytes(value: unknown): value is number {
  return typeof value === 'number' && Number.isInteger(value) && value > 0;
}

function validateEntry(entry: TextureManifestEntry, tier: TextureTier, index: number): void {
  if (!isNonEmptyString(entry.id)) {
    throw new Error(`Texture manifest tier ${tier}[${index}] is missing a logical texture id.`);
  }
  if (!isNonEmptyString(entry.url)) {
    throw new Error(`Texture manifest entry ${entry.id} in tier ${tier} is missing a url.`);
  }
  if (!isValidBytes(entry.bytes)) {
    throw new Error(`Texture manifest entry ${entry.id} in tier ${tier} has invalid bytes.`);
  }
  if (!isNonEmptyString(entry.sha256)) {
    throw new Error(`Texture manifest entry ${entry.id} in tier ${tier} is missing a sha256 hash.`);
  }
}

export function validateTextureManifest(
  manifest: TextureManifest,
  requiredTextureIds: readonly string[] = REQUIRED_TEXTURE_IDS
): void {
  if (!isNonEmptyString(manifest.version)) {
    throw new Error('Texture manifest version must be a non-empty string.');
  }

  for (const tier of TEXTURE_TIERS) {
    const entries = manifest.tiers[tier];
    if (!Array.isArray(entries)) {
      throw new Error(`Texture manifest is missing the ${tier} tier.`);
    }

    const seenIds = new Set<string>();
    for (const [index, entry] of entries.entries()) {
      validateEntry(entry, tier, index);
      if (seenIds.has(entry.id)) {
        throw new Error(`Texture manifest tier ${tier} contains duplicate logical texture id ${entry.id}.`);
      }
      seenIds.add(entry.id);
    }
  }

  const missing: string[] = [];
  for (const requiredTextureId of requiredTextureIds) {
    for (const tier of TEXTURE_TIERS) {
      const tierEntries = manifest.tiers[tier];
      if (!tierEntries.some((entry) => entry.id === requiredTextureId)) {
        missing.push(`${tier}:${requiredTextureId}`);
      }
    }
  }

  if (missing.length > 0) {
    throw new Error(`Missing required texture ids in manifest: ${missing.join(', ')}`);
  }
}

function findEntry(manifest: TextureManifest, tier: TextureTier, logicalTextureId: string): TextureManifestEntry | undefined {
  return manifest.tiers[tier].find((entry) => entry.id === logicalTextureId);
}

export function resolveTextureEntry(
  manifest: TextureManifest,
  logicalTextureId: string,
  requestedTier: TextureTier
): ResolvedTextureEntry | undefined {
  for (const tier of fallbackTierOrder[requestedTier]) {
    const entry = findEntry(manifest, tier, logicalTextureId);
    if (entry) {
      return {
        requestedTier,
        resolvedTier: tier,
        entry,
      };
    }
  }

  return undefined;
}

export const TEXTURE_MANIFEST_FIXTURE: TextureManifest = {
  version: '2026.06.25-1',
  tiers: {
    low: [
      {
        id: 'terrain.grass.albedo',
        url: '/assets/textures/low/terrain/grass-albedo.webp',
        bytes: 12_345,
        sha256: 'low-grass-sha256',
      },
      {
        id: 'terrain.rock.albedo',
        url: '/assets/textures/low/terrain/rock-albedo.webp',
        bytes: 10_111,
        sha256: 'low-rock-sha256',
      },
      {
        id: 'terrain.water.albedo',
        url: '/assets/textures/low/terrain/water-albedo.webp',
        bytes: 9_001,
        sha256: 'low-water-sha256',
      },
      {
        id: 'surface.road.albedo',
        url: '/assets/textures/low/surfaces/road-albedo.webp',
        bytes: 11_250,
        sha256: 'low-road-sha256',
      },
      {
        id: 'surface.bridge.albedo',
        url: '/assets/textures/low/surfaces/bridge-albedo.webp',
        bytes: 11_875,
        sha256: 'low-bridge-sha256',
      },
      {
        id: 'building.wall.albedo',
        url: '/assets/textures/low/buildings/wall-albedo.webp',
        bytes: 13_500,
        sha256: 'low-building-wall-sha256',
      },
      {
        id: 'building.roof.albedo',
        url: '/assets/textures/low/buildings/roof-albedo.webp',
        bytes: 12_925,
        sha256: 'low-building-roof-sha256',
      },
      {
        id: 'unit.infantry.albedo',
        url: '/assets/textures/low/units/infantry-albedo.webp',
        bytes: 8_765,
        sha256: 'low-infantry-sha256',
      },
      {
        id: 'unit.tank.albedo',
        url: '/assets/textures/low/units/tank-albedo.webp',
        bytes: 9_265,
        sha256: 'low-tank-sha256',
      },
      {
        id: 'unit.apc.albedo',
        url: '/assets/textures/low/units/apc-albedo.webp',
        bytes: 9_115,
        sha256: 'low-apc-sha256',
      },
      {
        id: 'unit.artillery.albedo',
        url: '/assets/textures/low/units/artillery-albedo.webp',
        bytes: 9_440,
        sha256: 'low-artillery-sha256',
      },
      {
        id: 'unit.aircraft.albedo',
        url: '/assets/textures/low/units/aircraft-albedo.webp',
        bytes: 9_780,
        sha256: 'low-aircraft-sha256',
      },
      {
        id: 'unit.recon.albedo',
        url: '/assets/textures/low/units/recon-albedo.webp',
        bytes: 8_940,
        sha256: 'low-recon-sha256',
      },
      {
        id: 'unit.transport.albedo',
        url: '/assets/textures/low/units/transport-albedo.webp',
        bytes: 9_120,
        sha256: 'low-transport-sha256',
      },
      {
        id: 'unit.support.albedo',
        url: '/assets/textures/low/units/support-albedo.webp',
        bytes: 8_990,
        sha256: 'low-support-sha256',
      },
      {
        id: 'unit.anti-air.albedo',
        url: '/assets/textures/low/units/anti-air-albedo.webp',
        bytes: 9_150,
        sha256: 'low-anti-air-sha256',
      },
    ],
    medium: [
      {
        id: 'terrain.grass.albedo',
        url: '/assets/textures/medium/terrain/grass-albedo.webp',
        bytes: 22_345,
        sha256: 'medium-grass-sha256',
      },
      {
        id: 'terrain.rock.albedo',
        url: '/assets/textures/medium/terrain/rock-albedo.webp',
        bytes: 20_111,
        sha256: 'medium-rock-sha256',
      },
      {
        id: 'unit.infantry.albedo',
        url: '/assets/textures/medium/units/infantry-albedo.webp',
        bytes: 18_765,
        sha256: 'medium-infantry-sha256',
      },
      {
        id: 'unit.tank.albedo',
        url: '/assets/textures/medium/units/tank-albedo.webp',
        bytes: 19_265,
        sha256: 'medium-tank-sha256',
      },
      {
        id: 'unit.apc.albedo',
        url: '/assets/textures/medium/units/apc-albedo.webp',
        bytes: 19_115,
        sha256: 'medium-apc-sha256',
      },
      {
        id: 'unit.artillery.albedo',
        url: '/assets/textures/medium/units/artillery-albedo.webp',
        bytes: 19_440,
        sha256: 'medium-artillery-sha256',
      },
      {
        id: 'unit.aircraft.albedo',
        url: '/assets/textures/medium/units/aircraft-albedo.webp',
        bytes: 19_780,
        sha256: 'medium-aircraft-sha256',
      },
      {
        id: 'unit.recon.albedo',
        url: '/assets/textures/medium/units/recon-albedo.webp',
        bytes: 18_940,
        sha256: 'medium-recon-sha256',
      },
      {
        id: 'unit.transport.albedo',
        url: '/assets/textures/medium/units/transport-albedo.webp',
        bytes: 19_120,
        sha256: 'medium-transport-sha256',
      },
      {
        id: 'unit.support.albedo',
        url: '/assets/textures/medium/units/support-albedo.webp',
        bytes: 18_990,
        sha256: 'medium-support-sha256',
      },
      {
        id: 'unit.anti-air.albedo',
        url: '/assets/textures/medium/units/anti-air-albedo.webp',
        bytes: 19_150,
        sha256: 'medium-anti-air-sha256',
      },
      {
        id: 'surface.road.albedo',
        url: '/assets/textures/medium/surfaces/road-albedo.webp',
        bytes: 21_250,
        sha256: 'medium-road-sha256',
      },
      {
        id: 'surface.bridge.albedo',
        url: '/assets/textures/medium/surfaces/bridge-albedo.webp',
        bytes: 21_875,
        sha256: 'medium-bridge-sha256',
      },
      {
        id: 'building.wall.albedo',
        url: '/assets/textures/medium/buildings/wall-albedo.webp',
        bytes: 23_500,
        sha256: 'medium-building-wall-sha256',
      },
      {
        id: 'building.roof.albedo',
        url: '/assets/textures/medium/buildings/roof-albedo.webp',
        bytes: 22_925,
        sha256: 'medium-building-roof-sha256',
      },
    ],
    high: [
      {
        id: 'terrain.grass.albedo',
        url: '/assets/textures/high/terrain/grass-albedo.webp',
        bytes: 32_345,
        sha256: 'high-grass-sha256',
      },
      {
        id: 'terrain.rock.albedo',
        url: '/assets/textures/high/terrain/rock-albedo.webp',
        bytes: 30_111,
        sha256: 'high-rock-sha256',
      },
      {
        id: 'unit.infantry.albedo',
        url: '/assets/textures/high/units/infantry-albedo.webp',
        bytes: 28_765,
        sha256: 'high-infantry-sha256',
      },
      {
        id: 'unit.tank.albedo',
        url: '/assets/textures/high/units/tank-albedo.webp',
        bytes: 29_265,
        sha256: 'high-tank-sha256',
      },
      {
        id: 'unit.apc.albedo',
        url: '/assets/textures/high/units/apc-albedo.webp',
        bytes: 29_115,
        sha256: 'high-apc-sha256',
      },
      {
        id: 'unit.artillery.albedo',
        url: '/assets/textures/high/units/artillery-albedo.webp',
        bytes: 29_440,
        sha256: 'high-artillery-sha256',
      },
      {
        id: 'unit.aircraft.albedo',
        url: '/assets/textures/high/units/aircraft-albedo.webp',
        bytes: 29_780,
        sha256: 'high-aircraft-sha256',
      },
      {
        id: 'unit.recon.albedo',
        url: '/assets/textures/high/units/recon-albedo.webp',
        bytes: 28_940,
        sha256: 'high-recon-sha256',
      },
      {
        id: 'unit.transport.albedo',
        url: '/assets/textures/high/units/transport-albedo.webp',
        bytes: 29_120,
        sha256: 'high-transport-sha256',
      },
      {
        id: 'unit.support.albedo',
        url: '/assets/textures/high/units/support-albedo.webp',
        bytes: 28_990,
        sha256: 'high-support-sha256',
      },
      {
        id: 'unit.anti-air.albedo',
        url: '/assets/textures/high/units/anti-air-albedo.webp',
        bytes: 29_150,
        sha256: 'high-anti-air-sha256',
      },
      {
        id: 'surface.road.albedo',
        url: '/assets/textures/high/surfaces/road-albedo.webp',
        bytes: 31_250,
        sha256: 'high-road-sha256',
      },
      {
        id: 'surface.bridge.albedo',
        url: '/assets/textures/high/surfaces/bridge-albedo.webp',
        bytes: 31_875,
        sha256: 'high-bridge-sha256',
      },
      {
        id: 'building.wall.albedo',
        url: '/assets/textures/high/buildings/wall-albedo.webp',
        bytes: 33_500,
        sha256: 'high-building-wall-sha256',
      },
      {
        id: 'building.roof.albedo',
        url: '/assets/textures/high/buildings/roof-albedo.webp',
        bytes: 32_925,
        sha256: 'high-building-roof-sha256',
      },
    ],
  },
};

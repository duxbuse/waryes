import type { BiomeType, Building, RoadType } from '../../data/types';
import {
  resolveTextureEntry,
  type ResolvedTextureEntry,
  type TextureManifest,
  type TextureTier,
} from './textureManifest';

export type MapTextureBindingStatus = 'resolved' | 'missing';

export interface MapTextureBinding {
  logicalTextureId: string;
  requestedTier: TextureTier;
  status: MapTextureBindingStatus;
  resolvedTier?: TextureTier;
  entry?: ResolvedTextureEntry['entry'];
}

const BIOME_SURFACE_TEXTURE_IDS: Record<BiomeType, string> = {
  rainforest: 'terrain.grass.albedo',
  tundra: 'terrain.rock.albedo',
  mesa: 'terrain.rock.albedo',
  mountains: 'terrain.rock.albedo',
  plains: 'terrain.grass.albedo',
  cities: 'terrain.rock.albedo',
};

export function getBiomeSurfaceTextureId(biome: BiomeType): string {
  return BIOME_SURFACE_TEXTURE_IDS[biome];
}

export function getRoadSurfaceTextureId(_roadType: RoadType): string {
  return 'surface.road.albedo';
}

export function getBridgeSurfaceTextureId(): string {
  return 'surface.bridge.albedo';
}

export function getWaterSurfaceTextureId(): string {
  return 'terrain.water.albedo';
}

export function getBuildingWallTextureId(_building: Building): string {
  return 'building.wall.albedo';
}

export function getBuildingRoofTextureId(building: Building): string | undefined {
  if (building.subtype === 'skyscraper' || building.subtype === 'l_building' || building.subtype === 'silo_cluster') {
    return undefined;
  }

  return 'building.roof.albedo';
}

export function resolveMapTextureBinding(
  manifest: TextureManifest,
  logicalTextureId: string,
  requestedTier: TextureTier
): MapTextureBinding {
  const resolved = resolveTextureEntry(manifest, logicalTextureId, requestedTier);
  if (!resolved) {
    return {
      logicalTextureId,
      requestedTier,
      status: 'missing',
    };
  }

  return {
    logicalTextureId,
    requestedTier,
    status: 'resolved',
    resolvedTier: resolved.resolvedTier,
    entry: resolved.entry,
  };
}

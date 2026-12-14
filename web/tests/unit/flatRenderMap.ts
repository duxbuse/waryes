import type { GameMap } from '@shared/data/types';

/** Small, independent terrain grids for tests that exercise individual scenery layers. */
export function flatRenderMap(biome: GameMap['biome'], seed = 42, width = 32, cellSize = 16): GameMap {
  const length = width / cellSize;
  return {
    seed, size: 'small', biome, width, height: width, cellSize, baseElevation: 0, maxElevation: 0,
    terrain: Array.from({ length }, () => Array.from({ length }, () => ({
      type: 'field', elevation: 0, cover: 'none',
    }))),
    roads: [], intersections: [], buildings: [], settlements: [], captureZones: [], deploymentZones: [],
    resupplyPoints: [], entryPoints: [], waterBodies: [], bridges: [], terrainFeatures: [],
  };
}

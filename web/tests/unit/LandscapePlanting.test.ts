import { describe, expect, it, vi } from 'vitest';
import type { Building, GameMap } from '../../src/data/types';
import { surveyLandscapePlanting } from '../../src/game/map/countryside/landscapePlanting';

describe('countryside planting clearance', () => {
  it('reads wide building bounds once and preserves clearance across tile boundaries', () => {
    const map: GameMap = {
      seed: 46, size: 'large', biome: 'plains', width: 600, height: 600, cellSize: 40,
      terrain: Array.from({ length: 15 }, () => Array.from({ length: 15 }, () => ({
        type: 'forest', cover: 'heavy', elevation: 0,
      }))),
      roads: [], intersections: [], buildings: [], settlements: [], captureZones: [], deploymentZones: [],
      entryPoints: [], resupplyPoints: [], waterBodies: [], bridges: [], terrainFeatures: [], baseElevation: 0, maxElevation: 0,
    };
    const countryside = {
      paddocks: [], fences: [], windbreaks: [], river: [],
      farmAccess: { gates: [], tracks: [], farmsteads: [], roadConnections: [] },
    };
    const footprintWidth = vi.fn(() => 247);
    const building: Building = {
      x: -119, z: 122, depth: 20, height: 8, type: 'house', garrisonCapacity: 0,
      get width() { return footprintWidth(); },
    };
    const openWoodland = surveyLandscapePlanting(map, countryside, () => 0);
    const developed = surveyLandscapePlanting({ ...map, buildings: [building] }, countryside, () => 0);

    const footprintRadius = Math.hypot(247, building.depth) / 2;
    expect(developed.trees.length).toBeLessThan(openWoodland.trees.length);
    expect(developed.trees).toEqual(openWoodland.trees.filter(tree =>
      Math.hypot(tree.x - building.x, tree.z - building.z) >= footprintRadius + tree.radius + 5));
    expect(footprintWidth).toHaveBeenCalledTimes(1);
  });
});

import { describe, expect, it } from 'vitest';
import type { DeploymentZone, TerrainCell, TerrainFeature, WaterBody } from '../../src/data/types';
import {
  runTerrainAndWaterGeographyPasses,
  type MapTerrainWaterOperations,
} from '../../src/game/map/MapTerrainWaterPasses';

describe('MapTerrainWaterPasses', () => {
  it('runs terrain and water geography passes in order and stores the typed outputs', () => {
    const calls: string[] = [];
    const draft = {
      terrain: [],
      deploymentZones: [],
      terrainFeatures: [],
      waterBodies: [],
    };

    const operations: MapTerrainWaterOperations = {
      initializeTerrain: () => {
        calls.push('terrain');
        return [['terrain-cell']] as unknown as TerrainCell[][];
      },
      generateDeploymentZones: () => {
        calls.push('deployment');
        return [{ id: 'zone-1' }] as unknown as DeploymentZone[];
      },
      generateTerrainFeatures: (deploymentZones) => {
        calls.push(`features:${deploymentZones.length}`);
        return [{ id: 'feature-1' }] as unknown as TerrainFeature[];
      },
      generateElevation: () => {
        calls.push('elevation');
        return [['elevation-cell']] as unknown as TerrainCell[][];
      },
      smoothElevationTransitions: () => {
        calls.push('smooth');
        return [['smoothed-cell']] as unknown as TerrainCell[][];
      },
      generateWaterBodies: (deploymentZones) => {
        calls.push(`water:${deploymentZones.length}`);
        return [{ id: 'water-1' }] as unknown as WaterBody[];
      },
    };

    const result = runTerrainAndWaterGeographyPasses(operations, draft);

    expect(calls).toEqual(['terrain', 'deployment', 'features:1', 'elevation', 'smooth', 'water:1']);
    expect(result).toBe(draft);
    expect(result.terrain).toEqual([['smoothed-cell']]);
    expect(result.deploymentZones).toEqual([{ id: 'zone-1' }]);
    expect(result.terrainFeatures).toEqual([{ id: 'feature-1' }]);
    expect(result.waterBodies).toEqual([{ id: 'water-1' }]);
  });
});

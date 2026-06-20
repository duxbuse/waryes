import type { DeploymentZone, TerrainCell, TerrainFeature, WaterBody } from '../../data/types';
import type { MapGenerationDraft } from './MapGenerationPipeline';

export type MapTerrainWaterDraft = Pick<
  MapGenerationDraft,
  'terrain' | 'deploymentZones' | 'terrainFeatures' | 'waterBodies'
>;

export interface MapTerrainWaterOperations {
  initializeTerrain(): TerrainCell[][];
  generateDeploymentZones(): DeploymentZone[];
  generateTerrainFeatures(deploymentZones: DeploymentZone[]): TerrainFeature[];
  generateElevation(): TerrainCell[][];
  smoothElevationTransitions(): TerrainCell[][];
  generateWaterBodies(deploymentZones: DeploymentZone[]): WaterBody[];
}

export function runTerrainAndWaterGeographyPasses(
  operations: MapTerrainWaterOperations,
  draft: MapTerrainWaterDraft
): MapTerrainWaterDraft {
  draft.terrain = operations.initializeTerrain();
  draft.deploymentZones = operations.generateDeploymentZones();
  draft.terrainFeatures = operations.generateTerrainFeatures(draft.deploymentZones);
  draft.terrain = operations.generateElevation();
  draft.terrain = operations.smoothElevationTransitions();
  draft.waterBodies = operations.generateWaterBodies(draft.deploymentZones);

  return draft;
}

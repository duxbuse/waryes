import type {
  BiomeType,
  Building,
  CaptureZone,
  DeploymentZone,
  EntryPoint,
  GameMap,
  MapSize,
  Road,
  ResupplyPoint,
  Settlement,
  TerrainCell,
} from '../../data/types';
import type { MapGenerationDraft } from './MapGenerationPipeline';

export type MapOverlayFinalizationDraft = MapGenerationDraft & {
  seed: number;
  size: MapSize;
  biome: BiomeType;
  width: number;
  height: number;
  cellSize: number;
};

export interface MapOverlayFinalizationOperations {
  flattenSettlementBuildings(settlements: Settlement[]): Building[];
  generateCaptureZones(deploymentZones: DeploymentZone[]): CaptureZone[];
  linkCaptureZonesToSettlements(captureZones: CaptureZone[]): void;
  generateRoadBuildings(roads: Road[], existingBuildings: Building[]): Building[];
  generatePonds(buildings: Building[]): void;
  generateFarmFields(buildings: Building[]): void;
  generateNaturalTerrain(roads: Road[], buildings: Building[]): void;
  updateTerrainWithFeatures(roads: Road[], buildings: Building[]): void;
  generateEntryPoints(deploymentZones: DeploymentZone[], roads: Road[]): EntryPoint[];
  generateResupplyPoints(deploymentZones: DeploymentZone[], roads: Road[]): ResupplyPoint[];
  smoothWaterBankElevations(): void;
  validateMapBalance(): { openSpace: number; coverSpace: number; roadPaths: number };
}

function calculateElevationRange(terrain: TerrainCell[][]): { baseElevation: number; maxElevation: number } {
  let baseElevation = 0;
  let maxElevation = 0;

  for (const row of terrain) {
    for (const cell of row) {
      baseElevation = Math.min(baseElevation, cell.elevation);
      maxElevation = Math.max(maxElevation, cell.elevation);
    }
  }

  return { baseElevation, maxElevation };
}

export function runOverlayAndFinalizationPasses(
  operations: MapOverlayFinalizationOperations,
  draft: MapOverlayFinalizationDraft
): GameMap {
  draft.captureZones = operations.generateCaptureZones(draft.deploymentZones);
  operations.linkCaptureZonesToSettlements(draft.captureZones);

  draft.settlementBuildings = operations.flattenSettlementBuildings(draft.settlements);
  draft.roadBuildings = operations.generateRoadBuildings(draft.roads, draft.settlementBuildings);
  draft.buildings = [...draft.settlementBuildings, ...draft.roadBuildings];

  operations.generatePonds(draft.buildings);
  operations.generateFarmFields(draft.buildings);
  operations.generateNaturalTerrain(draft.roads, draft.buildings);
  operations.updateTerrainWithFeatures(draft.roads, draft.buildings);

  draft.entryPoints = operations.generateEntryPoints(draft.deploymentZones, draft.roads);
  draft.resupplyPoints = operations.generateResupplyPoints(draft.deploymentZones, draft.roads);

  const { baseElevation, maxElevation } = calculateElevationRange(draft.terrain);

  operations.smoothWaterBankElevations();
  operations.validateMapBalance();

  return {
    seed: draft.seed,
    size: draft.size,
    biome: draft.biome,
    width: draft.width,
    height: draft.height,
    cellSize: draft.cellSize,
    terrain: draft.terrain,
    roads: draft.roads,
    intersections: draft.intersections,
    buildings: draft.buildings,
    settlements: draft.settlements,
    captureZones: draft.captureZones,
    deploymentZones: draft.deploymentZones,
    entryPoints: draft.entryPoints,
    resupplyPoints: draft.resupplyPoints,
    waterBodies: draft.waterBodies,
    bridges: draft.bridges,
    terrainFeatures: draft.terrainFeatures,
    baseElevation,
    maxElevation,
  };
}

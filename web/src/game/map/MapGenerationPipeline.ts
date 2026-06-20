import type {
  Building,
  Bridge,
  CaptureZone,
  DeploymentZone,
  EntryPoint,
  Intersection,
  Road,
  ResupplyPoint,
  Settlement,
  TerrainCell,
  TerrainFeature,
  WaterBody,
} from '../../data/types';

export interface MapGenerationDraft {
  terrain: TerrainCell[][];
  deploymentZones: DeploymentZone[];
  settlements: Settlement[];
  roads: Road[];
  intersections: Intersection[];
  captureZones: CaptureZone[];
  entryPoints: EntryPoint[];
  resupplyPoints: ResupplyPoint[];
  waterBodies: WaterBody[];
  bridges: Bridge[];
  terrainFeatures: TerrainFeature[];
  settlementBuildings: Building[];
  roadBuildings: Building[];
  buildings: Building[];
}

export type MapGenerationPass<TDraft extends object = MapGenerationDraft> = (draft: TDraft) => void;

export function createMapGenerationDraft(): MapGenerationDraft {
  return {
    terrain: [],
    deploymentZones: [],
    settlements: [],
    roads: [],
    intersections: [],
    captureZones: [],
    entryPoints: [],
    resupplyPoints: [],
    waterBodies: [],
    bridges: [],
    terrainFeatures: [],
    settlementBuildings: [],
    roadBuildings: [],
    buildings: [],
  };
}

export function runMapGenerationPasses<TDraft extends object>(
  draft: TDraft,
  passes: readonly MapGenerationPass<TDraft>[]
): TDraft {
  for (const pass of passes) {
    pass(draft);
  }

  return draft;
}

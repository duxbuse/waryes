import type { Bridge, Intersection, Road, Settlement } from '../../data/types';
import type { MapGenerationDraft } from './MapGenerationPipeline';

export type MapSettlementRoadBridgeDraft = Pick<
  MapGenerationDraft,
  'settlements' | 'roads' | 'intersections' | 'bridges'
>;

export interface MapSettlementRoadBridgeOperations {
  generateSettlements(): Settlement[];
  filterBuildingsOnWater(): void;
  generateRoads(): Road[];
  createBridgesForRoads(roads: Road[]): void;
  createBridgesForRoadCrossings(roads: Road[]): void;
  gradeTerrainAroundRoads(roads: Road[]): void;
  flattenSettlementStreets(settlements: Settlement[]): Road[];
  filterOverlappingStreets(streets: Road[], mainRoads: Road[]): Road[];
  filterBuildingsOnRoads(roads: Road[]): void;
  getIntersections(): Intersection[];
  getBridges(): Bridge[];
}

export function runSettlementRoadBridgeGeographyPasses(
  operations: MapSettlementRoadBridgeOperations,
  draft: MapSettlementRoadBridgeDraft
): MapSettlementRoadBridgeDraft {
  draft.settlements = operations.generateSettlements();
  operations.filterBuildingsOnWater();

  draft.roads = operations.generateRoads();
  operations.createBridgesForRoads(draft.roads);
  operations.createBridgesForRoadCrossings(draft.roads);
  operations.gradeTerrainAroundRoads(draft.roads);

  const settlementStreets = operations.flattenSettlementStreets(draft.settlements);
  const filteredStreets = operations.filterOverlappingStreets(settlementStreets, draft.roads);
  draft.roads.push(...filteredStreets);

  operations.filterBuildingsOnRoads(draft.roads);

  draft.intersections = operations.getIntersections();
  draft.bridges = operations.getBridges();

  return draft;
}

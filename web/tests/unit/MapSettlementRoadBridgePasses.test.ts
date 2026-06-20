import { describe, expect, it } from 'vitest';
import type { Bridge, Intersection, Road, Settlement } from '../../src/data/types';
import {
  runSettlementRoadBridgeGeographyPasses,
  type MapSettlementRoadBridgeOperations,
} from '../../src/game/map/MapSettlementRoadBridgePasses';

describe('MapSettlementRoadBridgePasses', () => {
  it('runs settlement, road, and bridge geography passes in order and stores the outputs', () => {
    const calls: string[] = [];
    const draft = {
      terrain: [],
      waterBodies: [],
      settlements: [],
      roads: [],
      intersections: [],
      bridges: [],
    };

    const settlement = { id: 'settlement-1' } as unknown as Settlement;
    const mainRoad = { id: 'road-1' } as unknown as Road;
    const street = { id: 'street-1' } as unknown as Road;
    const bridge = { id: 'bridge-1' } as unknown as Bridge;
    const intersection = { id: 'intersection-1' } as unknown as Intersection;

    const operations: MapSettlementRoadBridgeOperations = {
      generateSettlements: () => {
        calls.push('settlements');
        return [settlement];
      },
      filterBuildingsOnWater: () => {
        calls.push('water');
      },
      generateRoads: () => {
        calls.push('roads');
        return [mainRoad];
      },
      createBridgesForRoads: (roads) => {
        calls.push(`river-bridges:${roads.length}`);
      },
      createBridgesForRoadCrossings: (roads) => {
        calls.push(`cross-bridges:${roads.length}`);
      },
      gradeTerrainAroundRoads: (roads) => {
        calls.push(`grade:${roads.length}`);
      },
      flattenSettlementStreets: (settlements) => {
        calls.push(`streets:${settlements.length}`);
        return [street];
      },
      filterOverlappingStreets: (streets, roads) => {
        calls.push(`filter-streets:${streets.length}:${roads.length}`);
        return streets;
      },
      filterBuildingsOnRoads: (roads) => {
        calls.push(`road-buildings:${roads.length}`);
      },
      getIntersections: () => {
        calls.push('intersections');
        return [intersection];
      },
      getBridges: () => {
        calls.push('bridges');
        return [bridge];
      },
    };

    const result = runSettlementRoadBridgeGeographyPasses(operations, draft);

    expect(calls).toEqual([
      'settlements',
      'water',
      'roads',
      'river-bridges:1',
      'cross-bridges:1',
      'grade:1',
      'streets:1',
      'filter-streets:1:1',
      'road-buildings:2',
      'intersections',
      'bridges',
    ]);
    expect(result).toBe(draft);
    expect(result.settlements).toEqual([settlement]);
    expect(result.roads).toEqual([mainRoad, street]);
    expect(result.intersections).toEqual([intersection]);
    expect(result.bridges).toEqual([bridge]);
  });
});

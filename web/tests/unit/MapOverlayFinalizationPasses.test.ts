import { describe, expect, it } from 'vitest';
import type {
  Building,
  CaptureZone,
  DeploymentZone,
  EntryPoint,
  Road,
  ResupplyPoint,
  Settlement,
  TerrainCell,
  TerrainFeature,
  WaterBody,
} from '../../src/data/types';
import {
  runOverlayAndFinalizationPasses,
  type MapOverlayFinalizationOperations,
} from '../../src/game/map/MapOverlayFinalizationPasses';

describe('MapOverlayFinalizationPasses', () => {
  it('runs overlay and finalization passes in order and returns the assembled GameMap', () => {
    const calls: string[] = [];
    const draft = {
      seed: 123,
      size: 'medium' as const,
      biome: 'plains' as const,
      width: 100,
      height: 200,
      cellSize: 4,
      terrain: [
        [
          { type: 'field', elevation: 4, cover: 'none' },
          { type: 'road', elevation: 9, cover: 'light' },
        ],
      ] as TerrainCell[][],
      deploymentZones: [{ id: 'zone-1' }] as unknown as DeploymentZone[],
      settlements: [{ id: 'settlement-1' }] as unknown as Settlement[],
      roads: [{ id: 'road-1' }] as unknown as Road[],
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

    const settlementBuilding = { id: 'settlement-building-1' } as unknown as Building;
    const roadBuilding = { id: 'road-building-1' } as unknown as Building;
    const captureZone = { id: 'capture-zone-1' } as unknown as CaptureZone;
    const entryPoint = { id: 'entry-point-1' } as unknown as EntryPoint;
    const resupplyPoint = { id: 'resupply-point-1' } as unknown as ResupplyPoint;
    const waterBody = { id: 'water-1' } as unknown as WaterBody;
    const terrainFeature = { id: 'feature-1' } as unknown as TerrainFeature;

    const operations: MapOverlayFinalizationOperations = {
      flattenSettlementBuildings: (settlements) => {
        calls.push(`settlement-buildings:${settlements.length}`);
        return [settlementBuilding];
      },
      generateCaptureZones: (deploymentZones) => {
        calls.push(`capture:${deploymentZones.length}`);
        return [captureZone];
      },
      linkCaptureZonesToSettlements: (captureZones) => {
        calls.push(`link:${captureZones.length}`);
      },
      generateRoadBuildings: (roads, existingBuildings) => {
        calls.push(`road-buildings:${roads.length}:${existingBuildings.length}`);
        return [roadBuilding];
      },
      generatePonds: (buildings) => {
        calls.push(`ponds:${buildings.length}`);
      },
      generateFarmFields: (buildings) => {
        calls.push(`farm-fields:${buildings.length}`);
      },
      generateNaturalTerrain: (roads, buildings) => {
        calls.push(`natural-terrain:${roads.length}:${buildings.length}`);
      },
      updateTerrainWithFeatures: (roads, buildings) => {
        calls.push(`update-terrain:${roads.length}:${buildings.length}`);
      },
      generateEntryPoints: (deploymentZones, roads) => {
        calls.push(`entry-points:${deploymentZones.length}:${roads.length}`);
        return [entryPoint];
      },
      generateResupplyPoints: (deploymentZones, roads) => {
        calls.push(`resupply:${deploymentZones.length}:${roads.length}`);
        return [resupplyPoint];
      },
      smoothWaterBankElevations: () => {
        calls.push('smooth');
      },
      validateMapBalance: () => {
        calls.push('validate');
        return { openSpace: 1, coverSpace: 2, roadPaths: 3 };
      },
    };

    const result = runOverlayAndFinalizationPasses(operations, draft);

    expect(calls).toEqual([
      'capture:1',
      'link:1',
      'settlement-buildings:1',
      'road-buildings:1:1',
      'ponds:2',
      'farm-fields:2',
      'natural-terrain:1:2',
      'update-terrain:1:2',
      'entry-points:1:1',
      'resupply:1:1',
      'smooth',
      'validate',
    ]);
    expect(result).toEqual({
      seed: 123,
      size: 'medium',
      biome: 'plains',
      width: 100,
      height: 200,
      cellSize: 4,
      terrain: draft.terrain,
      roads: draft.roads,
      intersections: draft.intersections,
      buildings: [settlementBuilding, roadBuilding],
      settlements: draft.settlements,
      captureZones: [captureZone],
      deploymentZones: draft.deploymentZones,
      entryPoints: [entryPoint],
      resupplyPoints: [resupplyPoint],
      waterBodies: draft.waterBodies,
      bridges: draft.bridges,
      terrainFeatures: draft.terrainFeatures,
      baseElevation: 0,
      maxElevation: 9,
    });
    expect(result.captureZones).toEqual([captureZone]);
    expect(result.entryPoints).toEqual([entryPoint]);
    expect(result.resupplyPoints).toEqual([resupplyPoint]);
    expect(draft.settlementBuildings).toEqual([settlementBuilding]);
    expect(draft.roadBuildings).toEqual([roadBuilding]);
    expect(result.terrainFeatures).toBe(draft.terrainFeatures);
  });
});

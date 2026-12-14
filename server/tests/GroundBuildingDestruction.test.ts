import { describe, expect, it } from 'bun:test';
import { Vector3 } from 'three';
import type { Building, GameMap } from '@shared/data/types';
import { getGroundNavigation, removeGroundBuilding } from '@shared/simulation/GroundNavigation';
import { hasTerrainLineOfSight } from '@shared/simulation/TerrainLineOfSight';

function building(z: number, depth: number, rotation = 0): Building {
  return { x: 0, z, width: 8, depth, height: 6, rotation, type: 'factory', garrisonCapacity: 4 };
}

function city(buildings: Building[]): GameMap {
  return {
    seed: 1, size: 'small', biome: 'cities', width: 48, height: 48, cellSize: 4,
    terrain: Array.from({ length: 12 }, () => Array.from({ length: 12 }, () => ({
      elevation: 0, type: 'field', cover: 'none',
    }))),
    urban: { blocks: [] },
    buildings, roads: [], intersections: [], waterBodies: [], bridges: [], settlements: [],
    captureZones: [], deploymentZones: [], entryPoints: [], resupplyPoints: [],
    terrainFeatures: [], baseElevation: 0, maxElevation: 0,
  };
}

describe('Urban building destruction', () => {
  it('opens the removed footprint in an existing grid while leaving adjacent buildings blocked', () => {
    const middle = building(0, 8, Math.PI / 8);
    const map = city([building(-14, 20), middle, building(14, 20)]);
    const navigation = getGroundNavigation(map);
    const start = new Vector3(-16, 0, -12);
    const goal = new Vector3(16, 0, -12);
    expect(navigation.findPath(start, goal)).toBeNull();

    middle.destroyed = true;
    removeGroundBuilding(map, middle);
    removeGroundBuilding(map, middle);

    expect(getGroundNavigation(map)).toBe(navigation);
    expect(navigation.contains(middle)).toBe(true);
    expect(navigation.canMoveDirectly(start, goal)).toBe(false);
    const path = navigation.findPath(start, goal);
    expect(path?.at(-1)).toEqual(goal);
    expect(path?.every((point, i) => navigation.canMoveDirectly(path[i - 1] ?? start, point))).toBe(true);
  });

  it('uses only standing buildings for newly created ground navigation and line of sight', () => {
    const hall = building(0, 8, Math.PI / 4);
    const map = city([hall]);
    map.terrain[6]![6]!.type = 'building';
    const start = new Vector3(-16, 0, 0);
    const goal = new Vector3(16, 0, 0);
    expect(hasTerrainLineOfSight(map, start, goal)).toBe(false);

    hall.destroyed = true;
    removeGroundBuilding(map, hall);

    expect(getGroundNavigation(map).findPath(start, goal)).toEqual([goal]);
    expect(hasTerrainLineOfSight(map, start, goal)).toBe(true);
  });

  it('reuses the street network when demolition reopens a previously blocked edge', () => {
    const middle = building(0, 8);
    const map = city([building(-14, 20), middle, building(14, 20)]);
    const start = new Vector3(-16, 0, -12);
    const west = new Vector3(-16, 0, 0);
    const east = new Vector3(16, 0, 0);
    const goal = new Vector3(16, 0, -12);
    map.roads = [{ id: 'crossing', points: [start, west, east, goal], type: 'town', width: 4 }];
    const navigation = getGroundNavigation(map);
    expect(navigation.findPath(start, goal)).toBeNull();

    middle.destroyed = true;
    removeGroundBuilding(map, middle);

    expect(navigation.findPath(start, goal)).toEqual([west, east, goal]);
  });
});

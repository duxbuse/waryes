import { describe, expect, it, vi } from 'vitest';
import * as THREE from 'three';
import { PathfindingManager } from '../../src/game/managers/PathfindingManager';
import type { Game } from '../../src/core/Game';
import type { GameMap, TerrainCell } from '@shared/data/types';

const createTerrainCell = (type: TerrainCell['type']): TerrainCell => ({
  type,
  elevation: 0,
  cover: 'none',
});

const createMap = (): GameMap =>
  ({
    id: 'pathfinding-boundary',
    seed: 1,
    size: 'small',
    biome: 'plains',
    width: 20,
    height: 20,
    cellSize: 4,
    terrain: [[createTerrainCell('field')]],
    roads: [],
    intersections: [],
    buildings: [],
    settlements: [],
    captureZones: [],
    deploymentZones: [],
    entryPoints: [],
    resupplyPoints: [],
    waterBodies: [],
    bridges: [],
    terrainFeatures: [],
    baseElevation: 0,
    maxElevation: 0,
  }) as GameMap;

const createMockGame = (): Game => {
  const blockedCell = createTerrainCell('water');
  const fieldCell = createTerrainCell('field');

  return {
    currentMap: createMap(),
    getTerrainAt: vi.fn((x: number, z: number) => {
      const gridX = Math.floor((x + 10) / 4);
      const gridZ = Math.floor((z + 10) / 4);

      return gridX === 2 && gridZ === 2 ? blockedCell : fieldCell;
    }),
    getElevationAt: vi.fn().mockReturnValue(0),
  } as unknown as Game;
};

describe('PathfindingManager boundary characterization', () => {
  it('returns a stable world path around a blocked center cell', () => {
    const game = createMockGame();
    const manager = new PathfindingManager(game);
    manager.initialize();

    const start = new THREE.Vector3(-8, 0, -8);
    const goal = new THREE.Vector3(8, 0, 8);

    const firstPath = manager.findPath(start, goal);
    const secondPath = manager.findPath(start.clone(), goal.clone());

    expect(firstPath).not.toBeNull();
    expect(secondPath).toEqual(firstPath);
    expect(firstPath?.[0]).toEqual(start);
    expect(firstPath?.at(-1)).toEqual(goal);
    expect(firstPath?.length).toBeGreaterThan(2);
    expect(firstPath?.some(step => Math.abs(step.x) < 1 && Math.abs(step.z) < 1)).toBe(false);
  });

  it('returns the same nearest reachable position for the same blocked goal', () => {
    const game = createMockGame();
    const manager = new PathfindingManager(game);
    manager.initialize();

    const start = new THREE.Vector3(-8, 0, -8);
    const blockedGoal = new THREE.Vector3(0, 0, 0);

    const firstChoice = manager.findNearestReachablePosition(start, blockedGoal, 12);
    const secondChoice = manager.findNearestReachablePosition(start, blockedGoal, 12);

    expect(firstChoice).toEqual(new THREE.Vector3(-4, 0, -4));
    expect(secondChoice).toEqual(firstChoice);
  });
});

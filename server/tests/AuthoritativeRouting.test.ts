import { describe, expect, it } from 'bun:test';
import { Vector3 } from 'three';
import type { Building, GameMap } from '@shared/data/types';
import { CommandType, createMoveCommand } from '@shared/multiplayer/CommandProtocol';
import { AuthoritativeGame } from '../game/AuthoritativeGame';

function createGame({
  buildings = [],
  elevation = () => 0,
}: {
  buildings?: Building[];
  elevation?: (x: number, z: number) => number;
} = {}): AuthoritativeGame {
  const map: GameMap = {
    seed: 1,
    size: 'small',
    biome: 'plains',
    width: 48,
    height: 48,
    cellSize: 4,
    terrain: Array.from({ length: 12 }, (_, z) => Array.from({ length: 12 }, (_, x) => ({
      type: 'road', cover: 'none', elevation: elevation(x, z),
    }))),
    buildings,
    waterBodies: [],
    roads: [],
    intersections: [],
    settlements: [],
    captureZones: [],
    deploymentZones: [],
    entryPoints: [],
    resupplyPoints: [],
    bridges: [],
    terrainFeatures: [],
    baseElevation: 0,
    maxElevation: 16,
  };
  const game = new AuthoritativeGame({ mapSeed: map.seed, mapSize: map.size, broadcast: () => undefined });
  game.initialize(map, { liveMatch: true });
  return game;
}

const warehouse: Building = {
  x: 0, z: 0, width: 8, depth: 12, height: 5, type: 'factory', garrisonCapacity: 0,
};

describe('authoritative ground routing', () => {
  const start = new Vector3(-16, 0, 0);
  const goal = new Vector3(16, 0, 0);

  it('routes around a building even if the underlying tile is marked as a road', () => {
    const game = createGame({ buildings: [warehouse] });
    const path = game.findPath(start, goal);
    expect(path?.length).toBeGreaterThan(1);
    expect(path?.at(-1)).toEqual(goal);
    expect(path?.some(point => Math.abs(point.z) > warehouse.depth / 2)).toBe(true);
    expect(game.findPath(start, goal)).toEqual(path);
  });

  it('moves the unit around the footprint and reaches the requested point', () => {
    const game = createGame({ buildings: [warehouse] });
    const unit = game.spawnUnit({
      id: 'unit_1', unitType: 'test', name: 'Routing fixture', team: 'player', ownerId: 'pilot',
      position: start.clone(), maxHealth: 10, speed: 10, rotationSpeed: 10,
    });
    game.finishDeployment();
    game.advanceTicks(1);
    expect(game.receiveCommand(createMoveCommand(2, 'pilot', [unit.id], goal.x, goal.z))).toBe(true);

    for (let i = 0; i < 360; i++) {
      game.advanceTicks(1);
      if (!game.isPositionOnNavMesh(unit.simPosition.x, unit.simPosition.z)) {
        throw new Error(`Unit entered the building at ${unit.simPosition.x}, ${unit.simPosition.z}`);
      }
    }
    expect(unit.simPosition).toEqual(goal);
  });

  it.each([
    { type: CommandType.Move, queue: true, name: 'queued move' },
    { type: CommandType.FastMove, queue: true, name: 'queued fast move' },
    { type: CommandType.Reverse, queue: true, name: 'queued reverse' },
    { type: CommandType.AttackMove, queue: true, name: 'queued attack move' },
    { type: CommandType.Reverse, queue: false, name: 'direct reverse order' },
  ])('routes every waypoint of a $name around the warehouse', ({ type, queue }) => {
    const game = createGame({ buildings: [warehouse] });
    const unit = game.spawnUnit({
      id: 'unit_1', unitType: 'test', name: 'Routing fixture', team: 'player', ownerId: 'pilot',
      position: start.clone(), maxHealth: 10, speed: 10, rotationSpeed: 10,
    });
    game.finishDeployment();
    game.advanceTicks(1);
    if (queue) expect(game.receiveCommand(createMoveCommand(2, 'pilot', [unit.id], -12, 0))).toBe(true);
    expect(game.receiveCommand({ ...createMoveCommand(2, 'pilot', [unit.id], goal.x, goal.z, queue), type })).toBe(true);
    const tail = new Vector3(20, 0, 0);
    if (queue) expect(game.receiveCommand(createMoveCommand(2, 'pilot', [unit.id], tail.x, tail.z, true))).toBe(true);

    let reachedGoal = false;
    for (let tick = 0; tick < 720; tick++) {
      game.advanceTicks(1);
      if (!game.isPositionOnNavMesh(unit.simPosition.x, unit.simPosition.z)) {
        throw new Error(`Unit entered the building at ${unit.simPosition.x}, ${unit.simPosition.z}`);
      }
      reachedGoal ||= unit.simPosition.equals(goal);
    }
    expect(reachedGoal).toBe(true);
    expect(unit.simPosition).toEqual(queue ? tail : goal);
  });

  it('routes around steep terrain and keeps a direct path on clear ground', () => {
    const game = createGame({ elevation: (x, z) => x === 6 && z >= 3 && z <= 8 ? 16 : 0 });
    const path = game.findPath(start, goal);
    expect(path?.length).toBeGreaterThan(1);
    expect(path?.at(-1)).toEqual(goal);
    expect(path?.some(point => Math.abs(point.z) > 12)).toBe(true);
    expect(createGame().findPath(start, goal)).toEqual([goal]);
  });

  it('finds a connected fallback near an obstructed destination within the allowed radius', () => {
    const game = createGame({ buildings: [warehouse] });
    const blocked = new Vector3(0, 0, 0);
    expect(game.isPositionOnNavMesh(blocked.x, blocked.z)).toBe(false);
    expect(game.findPath(start, blocked)).toBeNull();
    expect(game.findNearestReachablePosition(start, blocked, 2)).toBeNull();

    const fallback = game.findNearestReachablePosition(start, blocked, 8);
    expect(fallback).not.toBeNull();
    expect(fallback!.distanceTo(blocked)).toBeLessThanOrEqual(8);
    expect(game.isPositionOnNavMesh(fallback!.x, fallback!.z)).toBe(true);
    expect(game.findPath(start, fallback!)?.at(-1)).toEqual(fallback!);
  });
});

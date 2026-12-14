import { describe, expect, it } from 'bun:test';
import { Vector3 } from 'three';
import type { Bridge, Building, GameMap, UrbanFeatures } from '@shared/data/types';
import { CommandType, createMoveCommand } from '@shared/multiplayer/CommandProtocol';
import { getGroundNavigation } from '@shared/simulation/GroundNavigation';
import { AuthoritativeGame } from '../game/AuthoritativeGame';

function createGame({
  bridges = [],
  buildings = [],
  elevation = () => 0,
  urban,
}: {
  bridges?: Bridge[];
  buildings?: Building[];
  elevation?: (x: number, z: number) => number;
  urban?: UrbanFeatures;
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
    bridges,
    ...(urban ? { urban } : {}),
    terrainFeatures: [],
    baseElevation: 0,
    maxElevation: 16,
  };
  const game = new AuthoritativeGame({ mapSeed: map.seed, mapSize: map.size, broadcast: () => undefined });
  game.initialize(map);
  return game;
}

const warehouse: Building = {
  x: 0, z: 0, width: 8, depth: 12, height: 5, type: 'factory', garrisonCapacity: 0,
};

describe('authoritative ground routing', () => {
  const start = new Vector3(-16, 0, 0);
  const goal = new Vector3(16, 0, 0);

  it('keeps a routed unit on the battlefield so it can move again after recovery', () => {
    const game = createGame();
    const unit = game.spawnUnit({
      id: 'retreat', unitType: 'test', name: 'Retreat fixture', team: 'player', ownerId: 'pilot',
      position: new Vector3(-23, 0, 0), maxHealth: 10, speed: 60, rotationSpeed: 10,
    });
    game.spawnUnit({
      id: 'opponent', unitType: 'test', name: 'Opponent', team: 'enemy', ownerId: 'rival',
      position: goal.clone(), maxHealth: 10, speed: 60, rotationSpeed: 10,
    });
    game.finishDeployment();
    game.advanceTicks(1);
    unit.suppressMorale(100);
    game.advanceTicks(60);
    expect(unit.isRouting).toBe(true);
    expect(unit.simPosition.x).toBeGreaterThanOrEqual(-24);
    game.advanceTicks(960);
    expect(unit.isRouting).toBe(false);
    expect(game.isPositionOnNavMesh(unit.simPosition.x, unit.simPosition.z)).toBe(true);
    unit.setMoveCommand(new Vector3());
    game.advanceTicks(60);
    expect(unit.simPosition).toEqual(new Vector3());
  });

  it('keeps idle units in bounds when a neighbor crowds the deployment edge', () => {
    const game = createGame();
    const spawn = (x: number) => game.spawnUnit({
      id: String(x), unitType: 'test', name: 'Edge fixture', team: 'player', ownerId: 'pilot',
      position: new Vector3(x, 0, 0), maxHealth: 10, speed: 60, rotationSpeed: 10,
    });
    const edge = spawn(24);
    spawn(23);
    game.finishDeployment();
    game.advanceTicks(30);
    expect(edge.simPosition.x).toBeLessThanOrEqual(24);
  });

  it('routes around a building even if the underlying tile is marked as a road', () => {
    const game = createGame({ buildings: [warehouse] });
    const path = game.findPath(start, goal);
    expect(path?.length).toBeGreaterThan(1);
    expect(path?.at(-1)).toEqual(goal);
    expect(path?.some(point => Math.abs(point.z) > warehouse.depth / 2)).toBe(true);
    expect(game.findPath(start, goal)).toEqual(path);
  });

  it('distinguishes clear single legs from legs that require a detour', () => {
    const game = createGame({ buildings: [warehouse] });
    const navigation = getGroundNavigation(game.currentMap!);
    expect(navigation.canMoveDirectly(start, new Vector3(-8, 0, 0))).toBe(true);
    expect(navigation.canMoveDirectly(start, goal)).toBe(false);
    expect(navigation.canMoveDirectly(start, new Vector3(-25, 0, 0))).toBe(false);
    expect(navigation.findPath(start, goal)).not.toBeNull();
  });

  it('diverts a small rural river crossing onto a bridge', () => {
    const game = createGame({
      bridges: [{ id: 'deck', x: 0, z: 12, length: 16, width: 8, angle: 0, elevation: 1 }],
    });
    const map = game.currentMap!;
    map.waterBodies = [{ id: 'creek', type: 'river', width: 8, points: [{ x: 0, z: -24 }, { x: 0, z: 24 }] }];
    for (const row of map.terrain) {
      row[5]!.type = 'river';
      row[6]!.type = 'river';
    }
    const nav = getGroundNavigation(map);
    expect(nav.contains({ x: 0, z: 0 })).toBe(false);
    expect(nav.contains({ x: 0, z: 12 })).toBe(true);
    expect(nav.canMoveDirectly(start, goal)).toBe(false);
    const path = nav.findPath(start, goal);
    expect(path?.at(-1)).toEqual(goal);
    expect(path?.some(point => point.z >= 8)).toBe(true);
    const unit = game.spawnUnit({
      id: 'crossing', unitType: 'test', name: 'Bridge fixture', team: 'player', ownerId: 'pilot',
      position: start.clone(), maxHealth: 10, speed: 60, rotationSpeed: 10,
    });
    game.finishDeployment();
    game.advanceTicks(1);
    unit.setMoveCommand(goal);
    for (let i = 0; i < 90; i++) {
      game.advanceTicks(1);
      expect(nav.contains(unit.simPosition)).toBe(true);
    }
    expect(unit.simPosition).toEqual(goal);
  });

  it('keeps nearby units from pushing each other off an Urban bridge', () => {
    const game = createGame({
      urban: { blocks: [], river: { sections: [{ x: -24, north: -6, south: 6 }, { x: 24, north: -6, south: 6 }], stage: -1 } },
      bridges: [{ id: 'crossing', x: 0, z: 0, length: 18, width: 8, angle: Math.PI / 2, deckElevations: [0, 0] }],
    });
    const spawn = (id: string, x: number) => game.spawnUnit({
      id, unitType: 'test', name: 'Bridge fixture', team: 'player', ownerId: 'pilot',
      position: new Vector3(x, 0, 0), maxHealth: 10, speed: 60, rotationSpeed: 10,
    });
    const edge = spawn('edge', 3.5);
    spawn('neighbor', 2);
    game.finishDeployment();
    game.advanceTicks(30);

    expect(edge.simPosition.x).toBeLessThanOrEqual(4);
    expect(game.isPositionOnNavMesh(edge.simPosition.x, edge.simPosition.z)).toBe(true);
  });

  it.each([
    { type: CommandType.Move, name: 'forward' },
    { type: CommandType.Reverse, name: 'in reverse' },
  ])('crosses a raised urban bridge from the dry shoulder $name', ({ type }) => {
    const game = createGame({
      urban: { blocks: [], river: { sections: [{ x: -24, north: -6, south: 6 }, { x: 24, north: -6, south: 6 }], stage: -1 } },
      bridges: [{ id: 'crossing', x: 0, z: 0, length: 18, width: 8, angle: Math.PI / 2, deckElevations: [1.5, 1.5] }],
    });
    const startX = -4.05;
    const bankZ = -7;
    const unit = game.spawnUnit({
      id: 'shoulder', unitType: 'test', name: 'Bridge fixture', team: 'player', ownerId: 'pilot',
      position: new Vector3(startX, game.getElevationAt(startX, bankZ), bankZ), maxHealth: 10, speed: 12, rotationSpeed: 10,
    });
    game.finishDeployment();
    game.advanceTicks(1);
    expect(game.receiveCommand({ ...createMoveCommand(2, 'pilot', [unit.id], 1, bankZ), type })).toBe(true);
    game.advanceTicks(180);

    expect(unit.simPosition).toEqual(new Vector3(1, 1.5, bankZ));
    expect(game.isPositionOnNavMesh(startX, 0)).toBe(false);
  });

  it('keeps a direct garrison approach on the dry bank', () => {
    const building = { ...warehouse, x: 0, z: 17, depth: 5, garrisonCapacity: 1 };
    const game = createGame({
      buildings: [building],
      urban: { blocks: [], river: { sections: [{ x: -24, north: -6, south: 6 }, { x: 24, north: -6, south: 6 }], stage: -1 } },
    });
    const unit = game.spawnUnit({
      id: 'unit_1', unitType: 'test', name: 'Garrison fixture', team: 'player', ownerId: 'pilot',
      position: new Vector3(0, 0, -12), maxHealth: 10, speed: 10, rotationSpeed: 10,
    });
    game.finishDeployment();
    game.advanceTicks(1);
    unit.setGarrisonCommand(building);
    game.advanceTicks(120);

    expect(unit.simPosition.z).toBeLessThan(-6);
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

  it('reaches a constrained waypoint before turning toward the next leg', () => {
    const game = createGame();
    const corner = new Vector3(-4, 0, 0);
    const destination = new Vector3(-4, 0, 16);
    Object.assign(game, {
      followExactWaypoints: true,
      findPath: () => [corner.clone(), destination.clone()],
    });
    const unit = game.spawnUnit({
      id: 'unit_1', unitType: 'test', name: 'Gate fixture', team: 'player', ownerId: 'pilot',
      position: start.clone(), maxHealth: 10, speed: 160, rotationSpeed: 10,
    });
    game.finishDeployment();
    game.advanceTicks(1);
    expect(game.receiveCommand(createMoveCommand(2, 'pilot', [unit.id], destination.x, destination.z))).toBe(true);

    let reachedCorner = false;
    for (let i = 0; i < 30; i++) {
      game.advanceTicks(1);
      reachedCorner ||= unit.simPosition.distanceTo(corner) < 1e-6;
      if (unit.simPosition.z > 1e-6) expect(reachedCorner).toBe(true);
    }
    expect(unit.simPosition).toEqual(destination);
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

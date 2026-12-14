import { describe, expect, it } from 'bun:test';
import { Vector3 } from 'three';
import type { GameMap } from '@shared/data/types';
import { generateCountrysideMap } from '@shared/maps/countryside/generateCountrysideMap';
import { createMoveCommand } from '@shared/multiplayer/CommandProtocol';
import { getBridgeTravelProfiles, getTravelElevation } from '@shared/simulation/BridgeTravelElevation';
import { getGroundNavigation } from '@shared/simulation/GroundNavigation';
import { getTerrainElevation } from '@shared/simulation/TerrainElevation';
import { AuthoritativeGame } from '../game/AuthoritativeGame';

function createMap(): GameMap {
  const gate = { x: 90, z: 0 };
  const track = { id: 'farm-drive', points: [{ x: 70, z: 0 }, gate, { x: 120, z: 0 }], width: 6 };
  return {
    seed: 46, size: 'large', biome: 'plains', width: 360, height: 360, cellSize: 30,
    terrain: Array.from({ length: 12 }, () => Array.from({ length: 12 }, () => ({
      type: 'field', cover: 'none', elevation: 10,
    }))),
    baseElevation: 10, maxElevation: 10, terrainFeatures: [], waterBodies: [],
    entryPoints: [], resupplyPoints: [], captureZones: [], deploymentZones: [],
    intersections: [], buildings: [], settlements: [],
    roads: [
      { id: 'west-road', points: [{ x: -165, z: 0 }, { x: -40, z: 0 }, { x: -25, z: 0 }], type: 'highway', width: 8 },
      { id: 'east-road', points: [{ x: 25, z: 0 }, { x: 70, z: 0 }], type: 'highway', width: 8 },
      { ...track, type: 'dirt' },
    ],
    bridges: [{ id: 'bridge', x: 0, z: 0, angle: 0, length: 50, width: 8, deckElevations: [13, 15] }],
    countryside: {
      river: [{ z: -180, west: -20, east: 20, stage: 9 }, { z: 180, west: -20, east: 20, stage: 9 }],
      farmAccess: { tracks: [track], gates: [], roadConnections: [], farmsteads: [] },
      paddocks: [{ rowAngle: 0, points: [{ x: 90, z: -38 }, { x: 150, z: -38 }, { x: 150, z: 38 }, { x: 90, z: 38 }] }],
      fences: [
        { start: { x: 90, z: -38 }, end: { x: 150, z: -38 } },
        { start: { x: 150, z: -38 }, end: { x: 150, z: 38 } },
        { start: { x: 150, z: 38 }, end: { x: 90, z: 38 } },
        { start: { x: 90, z: 38 }, end: { x: 90, z: 5 } },
        { start: { x: 90, z: -5 }, end: { x: 90, z: -38 } },
      ],
      windbreaks: [],
    },
  };
}

describe('countryside movement', () => {
  it('follows the fitted bridge deck and bank ramp while leaving the natural terrain elevation intact', () => {
    const map = createMap();
    expect(getTravelElevation(map, -25, 0)).toBe(13);
    expect(getTravelElevation(map, 0, 0)).toBe(14);
    expect(getTravelElevation(map, 25, 0)).toBe(15);
    expect(getTravelElevation(map, 60, 0)).toBeCloseTo(12.5);
    expect(getTravelElevation(map, 95, 0)).toBe(10);
    expect(getTravelElevation(map, 0, 4.5)).toBe(10);
    expect(getTerrainElevation(map, 0, 0)).toBe(10);
  });

  it('uses the rendered terrain triangles for countryside maps and preserves legacy interpolation', () => {
    const map = createMap();
    map.terrain[1]![1]!.elevation = 30;
    expect(getTerrainElevation(map, -172.5, -172.5)).toBe(10);
    expect(getTerrainElevation({ ...map, countryside: undefined }, -172.5, -172.5)).toBe(11.25);
  });

  it('routes a cross-bank order on the bridge and through the farm gate', () => {
    const map = createMap();
    const navigation = getGroundNavigation(map);
    const from = new Vector3(-150, 10, 20);
    const to = new Vector3(120, 10, 20);
    const path = navigation.findPath(from, to);
    expect(path).not.toBeNull();
    expect(path).toContainEqual(new Vector3(-25, 13, 0));
    expect(path).toContainEqual(new Vector3(25, 15, 0));
    expect(path).toContainEqual(new Vector3(90, getTravelElevation(map, 90, 0), 0));
    expect(path?.at(-1)).toEqual(to);
    expect(path?.every((point, i) => navigation.canMoveDirectly(path[i - 1] ?? from, point))).toBe(true);
    expect(navigation.contains({ x: 0, z: 10 })).toBe(false);
    expect(navigation.canMoveDirectly({ x: 80, z: 20 }, to)).toBe(false);
  });

  it('snaps a click just inside a fence to the nearest reachable side within the same paddock', () => {
    const map = createMap();
    const navigation = getGroundNavigation(map);
    const from = new Vector3(120, 10, 0);
    const requested = new Vector3(90.2, 10, 20);
    const destination = navigation.findPath(from, requested)?.at(-1);
    expect(destination?.distanceTo(requested)).toBeLessThan(2);
    expect(destination!.x).toBeGreaterThan(90);
    expect(navigation.contains(destination!)).toBe(true);
    expect(navigation.findNearestReachablePosition(from, requested, 1)).toBeNull();
  });

  it('moves both teams from deployment across a fitted deck and through an opposing farm gate', () => {
    for (const team of ['player', 'enemy'] as const) {
      const map = generateCountrysideMap(46);
      const zone = map.deploymentZones.find(zone => zone.team === team)!;
      const startX = (zone.minX + zone.maxX) / 2;
      const startZ = (zone.minZ + zone.maxZ) / 2;
      const { farmAccess, paddocks } = map.countryside!;
      const farm = farmAccess.farmsteads.find(farm => Math.sign(farm.point.x) !== Math.sign(startX))!;
      const gate = farmAccess.gates.find(gate => gate.fields.length === 1 && gate.fields[0] === farm.field)!;
      const points = paddocks[farm.field]!.points;
      const x = points.reduce((total, point) => total + point.x, 0) / points.length;
      const z = points.reduce((total, point) => total + point.z, 0) / points.length;

      const game = new AuthoritativeGame({ mapSeed: map.seed, mapSize: map.size, broadcast: () => undefined });
      game.initialize(map);
      const unit = game.spawnUnit({
        id: `unit-${team}`, ownerId: team, team, unitType: 'test', name: 'Ground routing fixture',
        position: new Vector3(startX, game.getElevationAt(startX, startZ), startZ),
        maxHealth: 10, speed: 60, rotationSpeed: 10,
      });
      game.finishDeployment();
      game.advanceTicks(1);
      expect(game.receiveCommand(createMoveCommand(2, team, [unit.id], x, z))).toBe(true);

      let traversedDeck = false;
      let passedGate = false;
      const profiles = getBridgeTravelProfiles(map);
      for (let tick = 0; tick < 18_000; tick++) {
        game.advanceTicks(1);
        const position = unit.simPosition;
        if (!game.isPositionOnNavMesh(position.x, position.z)) throw new Error(`${team} left the navigable ground at ${position.x}, ${position.z}`);
        traversedDeck ||= profiles.some(bridge => Math.hypot(position.x - bridge.x, position.z - bridge.z) < 1);
        passedGate ||= Math.hypot(position.x - gate.point.x, position.z - gate.point.z) < 1;
        if (Math.hypot(position.x - x, position.z - z) < 1e-6) break;
      }
      expect(traversedDeck).toBe(true);
      expect(passedGate).toBe(true);
      expect(Math.hypot(unit.simPosition.x - x, unit.simPosition.z - z)).toBeLessThan(0.02);
    }
  });

  it('keeps nearby ground units from pushing each other through fences or off a bridge', () => {
    const map = createMap();
    const game = new AuthoritativeGame({ mapSeed: map.seed, mapSize: map.size, broadcast: () => undefined });
    game.initialize(map);
    const spawn = (id: string, x: number, z: number) => game.spawnUnit({
      id, ownerId: 'player', team: 'player', unitType: 'test', name: 'Vehicle clearance fixture',
      position: new Vector3(x, game.getElevationAt(x, z), z), maxHealth: 10, speed: 60, rotationSpeed: 10,
    });
    const besideFence = spawn('fence-edge', 88.3, 20);
    const behindFence = spawn('fence-neighbor', 86.8, 20);
    const besideBridgeEdge = spawn('bridge-edge', 0, 2.4);
    const besideBridgeCenter = spawn('bridge-neighbor', 0, 0.9);
    for (const unit of [besideFence, behindFence, besideBridgeEdge, besideBridgeCenter]) {
      expect(game.isPositionOnNavMesh(unit.simPosition.x, unit.simPosition.z)).toBe(true);
    }
    game.finishDeployment();
    game.advanceTicks(1);
    for (let tick = 0; tick < 30; tick++) {
      game.advanceTicks(1);
      for (const unit of [besideFence, besideBridgeEdge]) {
        expect(game.isPositionOnNavMesh(unit.simPosition.x, unit.simPosition.z), unit.id).toBe(true);
      }
    }
    expect(besideBridgeEdge.simPosition.y).toBeCloseTo(14 + besideBridgeEdge.simPosition.x / 25);
  });
});

import { describe, expect, it } from 'vitest';
import * as THREE from 'three';
import { getGroundNavigation } from '@shared/simulation/GroundNavigation';
import { getTravelElevation } from '@shared/simulation/BridgeTravelElevation';
import { flatRenderMap } from './flatRenderMap';
import { simContext, simUnit, unitData } from './simContext';

function createMap() {
  const map = flatRenderMap('plains', 1, 20, 4);
  map.terrain[2]![2]!.type = 'water';
  map.waterBodies.push({ id: 'pond', type: 'pond', width: 4, points: [{ x: 0, z: 0 }] });
  return map;
}

describe('Valley crossings', () => {
  const map = flatRenderMap('plains', 1, 1200, 100);
  map.size = 'xl';
  map.waterBodies.push({ id: 'main', type: 'river', width: 50, sectionStep: 100,
    points: Array.from({ length: 13 }, (_, i) => ({ x: i * 100 - 600, z: i === 6 ? 80 : 0 })) });
  map.bridges.push({ id: 'span', x: -250, z: 0, length: 300, width: 22, angle: Math.PI / 2, deckElevations: [3, 3] });
  const nav = getGroundNavigation(map);
  const point = (x: number, z: number) => new THREE.Vector3(x, 0, z);

  it('clips each leg to the exact banks and requires the whole wet interval to lie on a deck', () => {
    expect(nav.contains(point(-50, 14))).toBe(true);
    expect(nav.contains(point(-50, 16))).toBe(false);
    expect(nav.canMoveDirectly(point(-145, 100), point(145, 100))).toBe(false);
    expect(nav.canMoveDirectly(point(145, 100), point(-145, 100))).toBe(false);
    expect(nav.canMoveDirectly(point(-280, -150), point(-220, 150))).toBe(true);
    expect(nav.canMoveDirectly(point(-290, -30), point(-210, 30))).toBe(false);
  });

  it('takes short local detours around a building and onto the nearest bridge', () => {
    const village = { ...map, buildings: [{ x: 0, z: -300, width: 12, depth: 10, rotation: 0.3 }] } as typeof map;
    const ground = getGroundNavigation(village);
    for (const [from, to, limit] of [
      [point(-15, -300), point(15, -300), 45],
      [point(-230, -35), point(-230, 35), 100],
    ] as const) {
      const path = ground.findPath(from, to)!;
      expect(path.at(-1)).toEqual(to);
      expect(path.every((p, i) => ground.canMoveDirectly(path[i - 1] ?? from, p))).toBe(true);
      const length = path.reduce((sum, p, i) => sum + p.distanceTo(path[i - 1] ?? from), 0);
      expect(length).toBeLessThan(limit);
    }
  });

  it('carries a ground unit across on the raised deck while a flying unit takes the direct route', () => {
    const context = simContext({ currentMap: map, getElevationAt: (x, z) => getTravelElevation(map, x, z),
      findPath: (from, to) => nav.findPath(from, to) });
    const start = point(-230, -180), goal = point(-230, 180);
    const air = simUnit(context, { position: start.clone(), unitData: unitData({ category: 'HEL' }) });
    air.setMoveCommand(goal);
    expect(air.getRemainingPath()).toEqual([goal]);
    const ground = simUnit(context, { position: start.clone(), speed: 30 });
    ground.setFrozen(false);
    ground.setMoveCommand(goal);
    let crossed = false;
    for (let tick = 0; tick < 1200; tick++) {
      ground.fixedUpdate(1 / 60);
      const { x, y, z } = ground.simPosition;
      if (Math.abs(z) < 1 && Math.abs(x + 250) <= 11 && y === 3) crossed = true;
    }
    expect(crossed).toBe(true);
    expect(ground.simPosition).toEqual(goal);
  });
});

describe('Client ground navigation', () => {
  const start = new THREE.Vector3(-8, 0, -8);

  it('returns a stable world path around a blocked center cell', () => {
    const navigation = getGroundNavigation(createMap());

    const goal = new THREE.Vector3(8, 0, 8);

    const firstPath = navigation.findPath(start, goal);
    const secondPath = navigation.findPath(start.clone(), goal.clone());

    expect(firstPath).not.toBeNull();
    expect(secondPath).toEqual(firstPath);
    expect(navigation.contains({ x: 0, z: 0 })).toBe(false);
    expect(firstPath?.at(-1)).toEqual(goal);
    expect(firstPath?.length).toBeGreaterThan(1);
    expect(firstPath?.some(step => Math.abs(step.x) < 1 && Math.abs(step.z) < 1)).toBe(false);
  });

  it('returns the same nearest reachable position for the same blocked goal', () => {
    const navigation = getGroundNavigation(createMap());

    const blockedGoal = new THREE.Vector3(0, 0, 0);

    const firstChoice = navigation.findNearestReachablePosition(start, blockedGoal, 12);
    const secondChoice = navigation.findNearestReachablePosition(start, blockedGoal, 12);

    expect(firstChoice?.distanceTo(blockedGoal)).toBe(4);
    expect(navigation.contains(firstChoice!)).toBe(true);
    expect(secondChoice).toEqual(firstChoice);
  });

  it('isolates cached routes between maps with identical seeds', () => {
    const blocked = getGroundNavigation(createMap());
    const replaced = createMap();
    replaced.terrain[2]![2]!.type = 'field';
    expect(blocked.contains({ x: 0, z: 0 })).toBe(false);
    expect(getGroundNavigation(replaced).contains({ x: 0, z: 0 })).toBe(true);
  });
});

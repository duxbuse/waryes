import { describe, expect, it } from 'vitest';
import * as THREE from 'three';
import { getGroundNavigation } from '@shared/simulation/GroundNavigation';
import { flatRenderMap } from './flatRenderMap';

function createMap() {
  const map = flatRenderMap('plains', 1, 20, 4);
  map.terrain[2]![2]!.type = 'water';
  map.waterBodies.push({ id: 'pond', type: 'pond', width: 4, points: [{ x: 0, z: 0 }] });
  return map;
}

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

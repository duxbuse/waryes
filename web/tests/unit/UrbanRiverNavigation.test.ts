import type { Bridge, GameMap, Road, UrbanRiver } from '@shared/data/types';
import { getTravelElevation } from '@shared/simulation/BridgeTravelElevation';
import { getGroundNavigation } from '@shared/simulation/GroundNavigation';
import { Vector3 } from 'three';
import { describe, expect, it } from 'vitest';

function riverMap(sections: UrbanRiver['sections'], bridges: Bridge[] = [], roads: Road[] = []): GameMap {
  return {
    width: 200, height: 200, cellSize: 20,
    terrain: Array.from({ length: 11 }, () => Array.from({ length: 11 }, () => ({ elevation: 4, type: 'road', cover: 'none' }))),
    roads, bridges, intersections: [], buildings: [], captureZones: [],
    urban: { blocks: [], river: { sections, stage: 3 } },
  } as GameMap;
}

const position = (x: number, z: number) => new Vector3(x, 4, z);

describe('Urban river navigation', () => {
  it('blocks ground movement across a narrow piece of a meander between terrain samples', () => {
    const map = riverMap([
      { x: -100, north: -8, south: -6 },
      { x: 2, north: -8, south: -6 },
      { x: 4, north: 2, south: 4 },
      { x: 6, north: -8, south: -6 },
      { x: 100, north: -8, south: -6 },
    ]);
    const navigation = getGroundNavigation(map);
    const from = position(0, 0);
    const to = position(20, 0);

    expect(navigation.contains(position(3.5, 0))).toBe(false);
    expect(navigation.canMoveDirectly(from, to)).toBe(false);
    expect(navigation.canMoveDirectly(to, from)).toBe(false);
    expect(navigation.canMoveDirectly(position(0, 5), position(20, 5))).toBe(true);
  });

  it('crosses only the bridge deck and uses its height for the street route', () => {
    const crossing = { id: 'bridge-road', points: [position(30, -90), position(30, 0), position(30, 90)], type: 'town', width: 8 } satisfies Road;
    const bridge = { id: 'bridge', x: 30, z: 0, angle: Math.PI / 2, width: 8, length: 30, deckElevations: [4.5, 5.5], roadId: crossing.id } satisfies Bridge;
    const map = riverMap([{ x: -100, north: -8, south: 8 }, { x: 100, north: -8, south: 8 }], [bridge], [crossing]);
    const navigation = getGroundNavigation(map);
    const from = position(0, -60);
    const to = position(0, 60);

    expect(navigation.contains(position(30, 0))).toBe(true);
    expect(navigation.contains(position(35, 0))).toBe(false);
    expect(navigation.canMoveDirectly(position(30, -60), position(30, 60))).toBe(true);
    expect(navigation.canMoveDirectly(position(40, -60), position(30, 60))).toBe(false);
    expect(getTravelElevation(map, 30, 0)).toBe(5);
    expect(getTravelElevation(map, 30, 15)).toBe(5.5);
    expect(getTravelElevation(map, 30, 21)).toBeCloseTo(4.75);
    expect(getTravelElevation(map, 30, 28)).toBe(4);

    const route = navigation.findPath(from, to);
    expect(route).toContainEqual(new Vector3(30, 5, 0));
    expect(route?.at(-1)).toEqual(to);
    expect(route!.every((target, i) => navigation.canMoveDirectly(route![i - 1] ?? from, target))).toBe(true);
  });
});

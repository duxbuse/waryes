import { createUrbanStreetRouter } from '@shared/simulation/UrbanStreetNavigation';
import { getGroundNavigation } from '@shared/simulation/GroundNavigation';
import type { GameMap, Intersection, Road } from '@shared/data/types';
import { Vector3 } from 'three';
import { describe, expect, it } from 'vitest';
import { generateUrbanMap } from '@shared/maps/generation/generateUrbanMap';

type Point = { x: number; z: number };

function routeAlongStreets(roads: Road[], intersections: Intersection[] = [], blocked?: (point: Point) => boolean) {
  const map = { roads, intersections, terrain: [[{ elevation: 0, type: 'road', cover: 'none' }]], width: 250, height: 250, cellSize: 250 } as GameMap;
  function onSegment(point: Point, a: Point, b: Point) {
    const dx = b.x - a.x;
    const dz = b.z - a.z;
    const offset = (point.x - a.x) * dx + (point.z - a.z) * dz;
    return Math.abs((point.x - a.x) * dz - (point.z - a.z) * dx) < 1e-6
      && offset >= -1e-6 && offset <= dx * dx + dz * dz + 1e-6;
  }
  const clear = (a: Point, b: Point) => !blocked?.({ x: (a.x + b.x) / 2, z: (a.z + b.z) / 2 })
    && roads.some(road => road.points.slice(1).some((end, i) =>
      onSegment(a, road.points[i]!, end) && onSegment(b, road.points[i]!, end)));
  return { route: createUrbanStreetRouter(map, clear), clear };
}

const point = (x: number, z: number): Point => ({ x, z });
const position = ({ x, z }: Point) => new Vector3(x, 0, z);
const street = (id: string, ...points: Point[]): Road => ({ id, points, type: 'town', width: 8 });

describe('Urban street navigation', () => {
  it('follows bent streets through a staggered junction without cutting across a block', () => {
    const start = point(-100, -60);
    const bend = point(-40, -60);
    const junction = point(0, -20);
    const secondBend = point(30, 35);
    const end = point(90, 55);
    const { route, clear } = routeAlongStreets([
      street('market', start, bend, junction),
      street('gardens', junction, secondBend, end),
    ]);

    const path = route(position(start), position(end));
    expect(path).toEqual([bend, junction, secondBend, end].map(position));
    expect(path!.every((target, i) => clear(path![i - 1] ?? start, target))).toBe(true);
  });

  it('joins a reported junction inside a road segment while preserving earlier orthogonal maps', () => {
    const start = point(-80, 0);
    const intersection = point(-20, 0);
    const end = point(-20, 85);
    const roads = [street('exchange', start, point(40, 0)), street('library', point(-20, -35), end)];
    const junction: Intersection = { id: 'square', type: 'cross', ...intersection, roadIds: ['exchange', 'library'] };
    expect(routeAlongStreets(roads, [junction]).route(position(start), position(end)))
      .toEqual([intersection, end].map(position));
    expect(routeAlongStreets(roads).route(position(start), position(end)))
      .toEqual([intersection, end].map(position));
  });

  it('reroutes around an obstructed street segment', () => {
    const start = point(-80, 0);
    const end = point(80, 0);
    const west = point(-60, 40);
    const east = point(60, 40);
    const { route } = routeAlongStreets([
      street('market', start, end),
      street('outer', start, west, east, end),
    ], [], p => p.z === 0 && Math.abs(p.x) < 40);

    expect(route(position(start), position(end))).toEqual([west, east, end].map(position));
  });

  it('crosses a large district without spending a search visit on every street bend', () => {
    const map = generateUrbanMap(46, 'large');
    const navigation = getGroundNavigation(map);
    const start = position(map.resupplyPoints.find(depot => depot.id === 'player_avenue')!);
    const exchange = map.captureZones.find(zone => zone.name === 'Old Exchange')!;
    const goal = position({ x: exchange.objectiveX ?? exchange.x, z: exchange.objectiveZ ?? exchange.z });
    const route = navigation.findPath(start, goal);
    expect(route?.at(-1)).toEqual(goal);
    expect(route!.every((target, i) => navigation.canMoveDirectly(route![i - 1] ?? start, target))).toBe(true);
  });
});

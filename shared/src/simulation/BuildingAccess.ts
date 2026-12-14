import { Vector3 } from 'three';
import type { Building, GameMap } from '../data/types';
import { getTravelElevation } from './BridgeTravelElevation';
import { getGroundNavigation, type GroundPoint } from './GroundNavigation';

/** Try the street-facing wall first, followed by the other sides of the building. */
export function getBuildingAccessPoints(building: Building): GroundPoint[] {
  const rotation = building.rotation ?? 0;
  const sin = Math.sin(rotation);
  const cos = Math.cos(rotation);
  const width = building.width / 2;
  const depth = building.depth / 2;
  const setback = 0.75;
  const front = depth + setback;
  const side = width + setback;
  const quarterWidth = width / 2;
  const quarterDepth = depth / 2;

  const points: [number, number][] = [
    [0, front], [-quarterWidth, front], [quarterWidth, front],
    [-side, 0], [side, 0], [0, -front],
    [-side, quarterDepth], [side, quarterDepth], [-side, -quarterDepth], [side, -quarterDepth],
    [-quarterWidth, -front], [quarterWidth, -front],
  ];
  return points.map(([x, z]) => ({
    x: building.x + cos * x + sin * z,
    z: building.z - sin * x + cos * z,
  }));
}

export function findBuildingExitPosition(map: GameMap | null, building: Building, preferred?: GroundPoint): Vector3 | null {
  const points = getBuildingAccessPoints(building);
  if (preferred) {
    const distance = (point: GroundPoint) => (point.x - preferred.x) ** 2 + (point.z - preferred.z) ** 2;
    points.sort((a, b) => distance(a) - distance(b));
  }
  const navigation = map && getGroundNavigation(map);
  const exit = points.find(point => !navigation || navigation.contains(point));
  return exit ? new Vector3(exit.x, map ? getTravelElevation(map, exit.x, exit.z) : 0, exit.z) : null;
}

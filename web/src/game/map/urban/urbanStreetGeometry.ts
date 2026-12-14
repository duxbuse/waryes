import * as THREE from 'three';
import type { Road, UrbanBlock } from '../../../data/types';
import { polygonContains } from './urbanGeometry';
import { urbanStreetEdges, type UrbanPoint as Point } from './urbanStreetShape';

export interface StreetSection {
  start: number;
  end: number;
  a: Point;
  b: Point;
  dx: number;
  dz: number;
  leftA: Point;
  leftB: Point;
  rightA: Point;
  rightB: Point;
}

export function streetSections(road: Road): StreetSection[] {
  const { left, right } = urbanStreetEdges(road.points, road.width);
  let start = 0;
  return road.points.slice(1).flatMap((b, i) => {
    const a = road.points[i]!;
    const length = Math.hypot(b.x - a.x, b.z - a.z);
    if (length < 0.01) return [];
    const part = {
      start, end: start + length, a, b, dx: (b.x - a.x) / length, dz: (b.z - a.z) / length,
      leftA: left[i]!, leftB: left[i + 1]!, rightA: right[i]!, rightB: right[i + 1]!,
    };
    start += length;
    return [part];
  });
}

export function streetPoint(section: StreetSection, station: number, fraction: number): Point {
  const along = (station - section.start) / (section.end - section.start);
  const lerp = THREE.MathUtils.lerp;
  return {
    x: lerp(lerp(section.rightA.x, section.leftA.x, fraction), lerp(section.rightB.x, section.leftB.x, fraction), along),
    z: lerp(lerp(section.rightA.z, section.leftA.z, fraction), lerp(section.rightB.z, section.leftB.z, fraction), along),
  };
}

export function projectJunction(junction: Point, parts: readonly StreetSection[]) {
  for (const part of parts) {
    const x = junction.x - part.a.x;
    const z = junction.z - part.a.z;
    const along = x * part.dx + z * part.dz;
    if (along < -0.05 || along > part.end - part.start + 0.05 || Math.abs(z * part.dx - x * part.dz) > 0.20) continue;
    return { station: part.start + along, part };
  }
}

export function plazaBeds({ minX, maxX, minZ, maxZ, outline }: UrbanBlock): Point[] {
  const edge = Math.min(7.0, (maxX - minX) * 0.18, (maxZ - minZ) * 0.18);
  if (edge < 4.3) return [];
  const candidates = [
    { x: minX + edge, z: minZ + edge }, { x: maxX - edge, z: minZ + edge },
    { x: maxX - edge, z: maxZ - edge }, { x: minX + edge, z: maxZ - edge },
  ];
  if (!outline?.length) return candidates;
  return candidates.filter(({ x, z }) => [-3.4, 3.4].every(dx => [-2.6, 2.6].every(dz =>
    polygonContains(outline, { x: x + dx, z: z + dz }))));
}

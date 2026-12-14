import { sampleUrbanRiver } from '@shared/maps/urban/urbanRiver';
import type { Bridge, UrbanRiver } from '../../../data/types';
import { type Point3, UrbanGeometry } from './urbanGeometry';

const parapet = [
  { inset: 0, height: -0.48, color: 0x888880 },
  { inset: 0, height: 0.93, color: 0xb7ac99 },
  { inset: 0, height: 1.08, color: 0xd2c7b4 },
  { inset: 0.64, height: 1.08, color: 0xb7ac99 },
  { inset: 0.64, height: 0.93, color: 0xa7a192 },
  { inset: 0.64, height: 0.17, color: 0x9b978c },
  { inset: 1.70, height: 0.17, color: 0xb5ada0 },
  { inset: 1.70, height: 0.0, color: 0 },
];

export function createUrbanBridgeRailings(bridge: Bridge, elevations: readonly [number, number], river: UrbanRiver) {
  const dx = Math.cos(bridge.angle);
  const dz = Math.sin(bridge.angle);
  const banks = sampleUrbanRiver(river, bridge.x);
  // Leave the dry quay street clear where it meets the bridge approaches.
  const limits = banks && Math.abs(dz) > 0.5
    ? [(banks.north - bridge.z) / dz, (banks.south - bridge.z) / dz]
    : [-bridge.length / 2, bridge.length / 2];
  const from = Math.max(-bridge.length / 2, Math.min(...limits) - 1.25);
  const to = Math.min(bridge.length / 2, Math.max(...limits) + 1.25);
  const geometry = new UrbanGeometry();

  for (const side of [-1, 1]) {
    const profileAt = (distance: number): Point3[] => {
      const t = distance / bridge.length + 0.5;
      const y = elevations[0] + (elevations[1] - elevations[0]) * t;
      return parapet.map(({ inset, height }) => {
        const across = Math.max(0, bridge.width / 2 - inset) * side;
        return [bridge.x + dx * distance - dz * across, y + height, bridge.z + dz * distance + dx * across];
      });
    };
    const start = profileAt(from);
    const end = profileAt(to);
    const face = (points: Point3[], color: number) => geometry.face(side > 0 ? points : points.reverse(), color);
    for (let i = 0; i + 1 < parapet.length; i++) {
      face([start[i]!, end[i]!, end[i + 1]!, start[i + 1]!], parapet[i]!.color);
    }
    for (const cap of [start, end]) {
      const [foot, , outer, inner, , walkway, curb, road] = cap as [Point3, Point3, Point3, Point3, Point3, Point3, Point3, Point3];
      const capFace = (points: Point3[], color: number) => face(cap === start ? points : points.reverse(), color);
      capFace([foot, outer, inner, [walkway[0], foot[1], walkway[2]]], 0xa7a192);
      capFace([[walkway[0], road[1], walkway[2]], walkway, curb, road], 0xb5ada0);
    }
  }

  return geometry.build();
}

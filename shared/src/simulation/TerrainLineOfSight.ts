import type { GameMap } from '../data/types';
import { getTerrainElevation } from './TerrainElevation';

interface Position {
  x: number;
  y: number;
  z: number;
}

const EYE_HEIGHT = 2;

// Return the section of the ray that lies within a centered slab on this axis.
function overlap(start: number, end: number, halfSize: number): [number, number] {
  const delta = end - start;
  if (delta === 0) return Math.abs(start) <= halfSize ? [0, 1] : [1, 0];
  const first = (-halfSize - start) / delta;
  const second = (halfSize - start) / delta;
  return [Math.min(first, second), Math.max(first, second)];
}

export function hasTerrainLineOfSight(map: GameMap | null, from: Position, to: Position): boolean {
  if (!map) return true;

  const dx = to.x - from.x;
  const dy = to.y - from.y;
  const dz = to.z - from.z;
  const eyeY = from.y + EYE_HEIGHT;
  const samples = Math.max(2, Math.ceil(Math.hypot(dx, dz) / Math.max(1, map.cellSize / 2)));
  for (let index = 1; index < samples; index++) {
    const t = index / samples;
    if (getTerrainElevation(map, from.x + dx * t, from.z + dz * t) > eyeY + dy * t) return false;
  }

  for (const building of map.buildings) {
    if (building.destroyed) continue;
    const halfWidth = building.width / 2;
    const halfDepth = building.depth / 2;
    const reach = halfWidth + halfDepth;
    if (building.x + reach < Math.min(from.x, to.x) || building.x - reach > Math.max(from.x, to.x) ||
        building.z + reach < Math.min(from.z, to.z) || building.z - reach > Math.max(from.z, to.z)) continue;

    const cosine = Math.cos(building.rotation ?? 0);
    const sine = Math.sin(building.rotation ?? 0);
    const x = from.x - building.x;
    const z = from.z - building.z;
    const startX = cosine * x - sine * z;
    const startZ = sine * x + cosine * z;
    const endX = startX + cosine * dx - sine * dz;
    const endZ = startZ + sine * dx + cosine * dz;

    // A unit in a building can see from that building; only intervening buildings block.
    if ((Math.abs(startX) <= halfWidth && Math.abs(startZ) <= halfDepth) ||
        (Math.abs(endX) <= halfWidth && Math.abs(endZ) <= halfDepth)) continue;

    const [enterX, exitX] = overlap(startX, endX, halfWidth);
    const [enterZ, exitZ] = overlap(startZ, endZ, halfDepth);
    const enter = Math.max(0, enterX, enterZ);
    const exit = Math.min(1, exitX, exitZ);
    if (enter > exit) continue;

    const roofY = getTerrainElevation(map, building.x, building.z) + building.height;
    if (Math.min(eyeY + dy * enter, eyeY + dy * exit) < roofY) return false;
  }

  return true;
}

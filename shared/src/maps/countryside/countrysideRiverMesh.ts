import type { Bridge, GameMap } from '../../data/types';
import { getTerrainElevation } from '../../simulation/TerrainElevation';

const columns = 17;
const terrainClearance = 0.22;

interface RiverMesh {
  positions: Float32Array;
  indices: number[];
}

export function buildCountrysideRiverMesh(map: GameMap): RiverMesh {
  const river = map.countryside?.river ?? [];
  const positions = new Float32Array(river.length * columns * 3);
  const indices: number[] = [];

  for (const [row, { z, west, east, stage }] of river.entries()) {
    for (let column = 0; column < columns; column++) {
      const x = Math.fround(west + (east - west) * column / (columns - 1));
      const index = (row * columns + column) * 3;
      positions[index] = x;
      positions[index + 1] = Math.max(stage, getTerrainElevation(map, x, z) + terrainClearance);
      positions[index + 2] = z;
    }
  }

  function groundDeficit(...points: number[]) {
    const [x, y, z] = [0, 1, 2].map(axis =>
      points.reduce((sum, index) => sum + positions[index + axis]!, 0) / points.length);
    return getTerrainElevation(map, x!, z!) + terrainClearance - y!;
  }

  function addTriangle(a: number, b: number, c: number) {
    const first = a * 3;
    const second = b * 3;
    const third = c * 3;
    // A narrow patch can cross a shallow terrain ridge between its vertices.
    const lift = Math.max(0, groundDeficit(first, second, third), groundDeficit(first, second),
      groundDeficit(second, third), groundDeficit(third, first));
    for (const index of [first, second, third]) positions[index + 1] = positions[index + 1]! + lift;
    indices.push(a, b, c);
  }

  for (let row = 1; row < river.length; row++) {
    for (let column = 1; column < columns; column++) {
      const northwest = (row - 1) * columns + column - 1;
      const southwest = northwest + columns;
      addTriangle(northwest, southwest, northwest + 1);
      addTriangle(northwest + 1, southwest, southwest + 1);
    }
  }
  return { positions, indices };
}

interface ClearancePoint {
  along: number;
  across: number;
  clearance: number;
}

function clip(points: ClearancePoint[], axis: 'along' | 'across', sign: number, limit: number): ClearancePoint[] {
  const inside: ClearancePoint[] = [];
  for (const [i, current] of points.entries()) {
    const previous = points[(i + points.length - 1) % points.length]!;
    const currentDistance = current[axis] * sign - limit;
    const previousDistance = previous[axis] * sign - limit;
    if ((currentDistance <= 0) !== (previousDistance <= 0)) {
      const fraction = previousDistance / (previousDistance - currentDistance);
      inside.push({
        along: previous.along + (current.along - previous.along) * fraction,
        across: previous.across + (current.across - previous.across) * fraction,
        clearance: previous.clearance + (current.clearance - previous.clearance) * fraction,
      });
    }
    if (currentDistance <= 0) inside.push(current);
  }
  return inside;
}

export function getBridgeWaterClearance(bridge: Bridge, deck: [number, number], { positions, indices }: RiverMesh): number {
  const dx = Math.cos(bridge.angle);
  const dz = Math.sin(bridge.angle);
  const halfLength = bridge.length / 2;
  const halfWidth = bridge.width / 2;
  const minZ = bridge.z - Math.abs(dz) * halfLength - Math.abs(dx) * halfWidth;
  const maxZ = bridge.z + Math.abs(dz) * halfLength + Math.abs(dx) * halfWidth;
  const deckSlope = (deck[1] - deck[0]) / bridge.length;
  let clearance = Infinity;

  for (let i = 0; i < indices.length; i += 3) {
    const indicesInTriangle = [indices[i]!, indices[i + 1]!, indices[i + 2]!].map(index => index * 3);
    const zCoordinates = indicesInTriangle.map(index => positions[index + 2]!);
    if (Math.max(...zCoordinates) < minZ || Math.min(...zCoordinates) > maxZ) continue;

    const triangle = indicesInTriangle.map(index => {
      const x = positions[index]! - bridge.x;
      const z = positions[index + 2]! - bridge.z;
      const along = x * dx + z * dz;
      return {
        along,
        across: z * dx - x * dz,
        clearance: deck[0] + (along + halfLength) * deckSlope - positions[index + 1]!,
      };
    });
    // Both surfaces are planar here, so the minimum gap lies at an overlap corner.
    const span = clip(clip(triangle, 'along', -1, halfLength), 'along', 1, halfLength);
    const overlap = clip(clip(span, 'across', -1, halfWidth), 'across', 1, halfWidth);
    for (const point of overlap) clearance = Math.min(clearance, point.clearance);
  }
  return clearance;
}

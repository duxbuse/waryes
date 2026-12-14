import type { WorldPoint } from './types';

export type Triangle = [WorldPoint, WorldPoint, WorldPoint];

export interface TerrainGrid {
  x: number;
  z: number;
  stepX: number;
  stepZ: number;
}

function clip(points: WorldPoint[], signedDistance: (point: WorldPoint) => number): WorldPoint[] {
  const result: WorldPoint[] = [];
  let previous = points.at(-1);
  if (!previous) return result;
  let previousDistance = signedDistance(previous);
  for (const point of points) {
    const distance = signedDistance(point);
    if ((previousDistance > 0 && distance < 0) || (previousDistance < 0 && distance > 0)) {
      const t = previousDistance / (previousDistance - distance);
      result.push({ x: previous.x + (point.x - previous.x) * t, z: previous.z + (point.z - previous.z) * t });
    }
    if (distance >= 0) result.push(point);
    previous = point;
    previousDistance = distance;
  }
  return result;
}

function appendTriangles(polygon: WorldPoint[], triangles: Triangle[]) {
  const [a] = polygon;
  if (!a) return;
  for (let i = 1; i + 1 < polygon.length; i++) {
    const b = polygon[i]!;
    const c = polygon[i + 1]!;
    const twiceArea = (b.x - a.x) * (c.z - a.z) - (b.z - a.z) * (c.x - a.x);
    if (Math.abs(twiceArea) > 1e-7) triangles.push([a, b, c]);
  }
}

export function fitPaddockTriangles(triangles: Triangle[], { x, z, stepX, stepZ }: TerrainGrid): Triangle[] {
  const fitted: Triangle[] = [];
  for (const triangle of triangles) {
    const columns = triangle.map(point => Math.floor((point.x - x) / stepX));
    const rows = triangle.map(point => Math.floor((point.z - z) / stepZ));
    for (let col = Math.min(...columns); col <= Math.max(...columns); col++) {
      const left = x + col * stepX;
      const strip = clip(clip(triangle, point => point.x - left), point => left + stepX - point.x);
      for (let row = Math.min(...rows); row <= Math.max(...rows); row++) {
        const top = z + row * stepZ;
        const cell = clip(clip(strip, point => point.z - top), point => top + stepZ - point.z);
        // Match the diagonal of the rendered terrain so each field triangle lies on one terrain plane.
        const diagonal = (point: WorldPoint) => 1 - (point.x - left) / stepX - (point.z - top) / stepZ;
        appendTriangles(clip(cell, diagonal), fitted);
        appendTriangles(clip(cell, point => -diagonal(point)), fitted);
      }
    }
  }
  return fitted;
}

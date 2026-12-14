import type { BufferGeometry } from 'three';
import type { UrbanRiver } from '../../../data/types';
import { cutSurfaceOpenings, type SurfacePoint } from '../cutSurfaceOpenings';

interface RiverSlice {
  start: UrbanRiver['sections'][number];
  end: UrbanRiver['sections'][number];
  northSlope: number;
  southSlope: number;
  minZ: number;
  maxZ: number;
}

function project({ x, z }: SurfacePoint, slice: RiverSlice, edge: number): number {
  const dx = x - slice.start.x;
  switch (edge) {
    case 0: return dx;
    case 1: return slice.end.x - x;
    case 2: return z - slice.start.north - dx * slice.northSlope;
    default: return slice.start.south + dx * slice.southSlope - z;
  }
}

/** Keep the coarse ground mesh outside the surveyed channel and let the quay meet the water exactly. */
export function createUrbanRiverTerrainCut(river: UrbanRiver) {
  const slices = river.sections.slice(1).flatMap((end, i): RiverSlice[] => {
    const start = river.sections[i]!;
    const distance = end.x - start.x;
    if (distance <= 0) return [];
    return [{
      start, end,
      northSlope: (end.north - start.north) / distance,
      southSlope: (end.south - start.south) / distance,
      minZ: Math.min(start.north, end.north),
      maxZ: Math.max(start.south, end.south),
    }];
  });
  const north = Math.min(...slices.map(slice => slice.minZ));
  const south = Math.max(...slices.map(slice => slice.maxZ));
  const empty: readonly RiverSlice[] = [];
  const candidates = (minX: number, minZ: number, maxX: number, maxZ: number): readonly RiverSlice[] => {
    if (maxZ <= north || minZ >= south) return empty;
    let first = 0;
    let stop = slices.length;
    while (first < stop) {
      const mid = Math.floor((first + stop) / 2);
      if (slices[mid]!.end.x <= minX) first = mid + 1;
      else stop = mid;
    }
    const nearby: RiverSlice[] = [];
    for (let i = first; i < slices.length; i++) {
      const slice = slices[i]!;
      if (slice.start.x >= maxX) break;
      if (slice.minZ < maxZ && slice.maxZ > minZ) nearby.push(slice);
    }
    return nearby;
  };
  return (geometry: BufferGeometry, x: number, z: number, width: number, depth: number) => {
    if (!candidates(x - width / 2, z - depth / 2, x + width / 2, z + depth / 2).length) return;
    cutSurfaceOpenings(geometry, candidates, project, x, z);
  };
}

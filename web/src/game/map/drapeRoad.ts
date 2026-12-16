import * as THREE from 'three';
import type { Bridge, GameMap, Road } from '../../data/types';
import { urbanRampLength } from '@shared/simulation/BridgeTravelElevation';
import { fitPaddockTriangles } from './countryside/paddockDrape';
import type { TerrainSampler } from './countryside/types';

// Surveyed crossings run north to south. Their ramps are much shorter than
// the survey spacing, so preserve those few metres at either end of a deck.
export function includeRamps(points: Road['points'], bridges: readonly { bridge: Bridge }[]): Road['points'] {
  const samples: number[] = [];
  for (const { bridge } of bridges) {
    for (const side of [-1, 1]) for (let i = 0; i <= 4; i++) {
      samples.push(bridge.z + side * (bridge.length / 2 + i * urbanRampLength / 4));
    }
  }
  return points.flatMap((a, i) => {
    const b = points[i + 1];
    if (!b || a.x !== b.x) return [a];
    const zs = samples.filter(z => (z - a.z) * (z - b.z) < 0);
    zs.sort((x, y) => (x - y) * Math.sign(b.z - a.z));
    return [a, ...zs.map(z => ({ x: a.x, z }))];
  });
}

// Split asphalt and markings at each terrain facet. Sampling only the strip
// edges would leave even a short road floating or buried at a sharp crest.
export function drapeRoad(geometry: THREE.BufferGeometry, map: GameMap, height: TerrainSampler, offset: number): void {
  const pos = geometry.getAttribute('position');
  const uv = geometry.getAttribute('uv');
  const index = geometry.index!;
  const grid = { x: -map.width / 2, z: -map.height / 2, stepX: map.cellSize, stepZ: map.cellSize };
  const coords: number[] = [], uvs: number[] = [];
  const point = (i: number) => ({ x: pos.getX(i), z: pos.getZ(i) });
  for (let i = 0; i < index.count; i += 3) {
    const ia = index.getX(i), ib = index.getX(i + 1), ic = index.getX(i + 2);
    const a = point(ia), b = point(ib), c = point(ic);
    const bx = b.x - a.x, bz = b.z - a.z, cx = c.x - a.x, cz = c.z - a.z;
    const det = bx * cz - bz * cx;
    if (Math.abs(det) < 1e-8) continue;
    for (const triangle of fitPaddockTriangles([[a, b, c]], grid)) {
      for (const { x, z } of triangle) {
        coords.push(x, height(x, z) + offset, z);
        if (!uv) continue;
        // Preserve the road texture coordinates when cutting a triangle.
        const u = ((x - a.x) * cz - (z - a.z) * cx) / det;
        const v = (bx * (z - a.z) - bz * (x - a.x)) / det;
        uvs.push(
          (1 - u - v) * uv.getX(ia) + u * uv.getX(ib) + v * uv.getX(ic),
          (1 - u - v) * uv.getY(ia) + u * uv.getY(ib) + v * uv.getY(ic),
        );
      }
    }
  }
  geometry.setIndex(null);
  geometry.setAttribute('position', new THREE.Float32BufferAttribute(coords, 3));
  if (uv) geometry.setAttribute('uv', new THREE.Float32BufferAttribute(uvs, 2));
  geometry.deleteAttribute('normal');
  geometry.computeVertexNormals();
}

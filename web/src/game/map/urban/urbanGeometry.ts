import * as THREE from 'three';
import { mergeGeometries } from 'three/examples/jsm/utils/BufferGeometryUtils.js';
import type { TextureTier } from '../../textures/textureManifest';
import { landscapeRandom } from '../countryside/landscape';

export type Point3 = readonly [x: number, y: number, z: number];
type Uv = readonly [u: number, v: number];
type MapPoint = { x: number; z: number };

export function polygonSignedArea(points: readonly MapPoint[]): number {
  return points.reduce((area, point, i) => {
    const next = points[(i + 1) % points.length]!;
    return area + point.x * next.z - point.z * next.x;
  }, 0) / 2;
}

export function polygonContains(points: readonly MapPoint[], { x, z }: MapPoint): boolean {
  let inside = false;
  for (let i = 0; i < points.length; i++) {
    const a = points[i]!;
    const b = points[(i + 1) % points.length]!;
    if ((a.z > z) !== (b.z > z) && x < a.x + (b.x - a.x) * (z - a.z) / (b.z - a.z)) inside = !inside;
  }
  return inside;
}

/** Offset a clockwise block inward while preserving correspondence between street edges. */
export function insetUrbanPolygon(points: readonly MapPoint[], width: number): MapPoint[] {
  const inward = (a: MapPoint, b: MapPoint) => {
    const length = Math.hypot(b.x - a.x, b.z - a.z) || 1;
    return { x: (b.z - a.z) / length, z: (a.x - b.x) / length };
  };
  const bisectors = points.map((point, i) => {
    const first = inward(points[(i + points.length - 1) % points.length]!, point);
    const second = inward(point, points[(i + 1) % points.length]!);
    const divisor = Math.max(0.44, 1 + first.x * second.x + first.z * second.z);
    return { x: (first.x + second.x) / divisor, z: (first.z + second.z) / divisor };
  });
  for (const fraction of [1, 0.60, 0.30]) {
    const result = points.map((point, i) => ({
      x: point.x + width * fraction * bisectors[i]!.x,
      z: point.z + width * fraction * bisectors[i]!.z,
    }));
    if (polygonSignedArea(result) < -0.5 && result.every(point => polygonContains(points, point))) return result;
  }
  return [...points];
}

export class UrbanGeometry {
  private positions: number[] = [];
  private colors: number[] = [];
  private uvs: number[] = [];
  private indices: number[] = [];
  private color = new THREE.Color();

  face(points: readonly Point3[], tint: number, uv?: readonly Uv[]): void {
    const index = this.positions.length / 3;
    this.color.setHex(tint);
    const [a, b, c] = points as readonly [Point3, Point3, Point3, ...Point3[]];
    const ab = [b[0] - a[0], b[1] - a[1], b[2] - a[2]] as const;
    const ac = [c[0] - a[0], c[1] - a[1], c[2] - a[2]] as const;
    const normalY = Math.abs(ab[2] * ac[0] - ab[0] * ac[2]);
    const normalX = Math.abs(ab[1] * ac[2] - ab[2] * ac[1]);
    const normalZ = Math.abs(ab[0] * ac[1] - ab[1] * ac[0]);
    const horizontal = normalY > Math.max(normalX, normalZ);
    const axis = Math.abs(a[0] - b[0]) + Math.abs(a[0] - c[0]) > 0.01 ? 0 : 2;
    points.forEach((p, i) => {
      this.positions.push(...p);
      this.colors.push(this.color.r, this.color.g, this.color.b);
      this.uvs.push(...(uv?.[i] ?? (horizontal ? [p[0] / 2, p[2] / 2] : [p[axis] / 2, p[1] / 2])));
    });
    this.indices.push(index, index + 1, index + 2);
    if (points.length === 4) this.indices.push(index, index + 2, index + 3);
  }

  get empty(): boolean {
    return this.indices.length === 0;
  }

  get indexCount(): number {
    return this.indices.length;
  }

  build(): THREE.BufferGeometry {
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute('position', new THREE.Float32BufferAttribute(this.positions, 3));
    geometry.setAttribute('color', new THREE.Float32BufferAttribute(this.colors, 3));
    geometry.setAttribute('uv', new THREE.Float32BufferAttribute(this.uvs, 2));
    geometry.setIndex(this.indices);
    geometry.computeVertexNormals();
    return geometry;
  }
}

/** Each view culls and raycasts its range of the shared overview buffers. */
export function mergeUrbanGeometryViews(tiles: THREE.BufferGeometry[]): {
  merged: THREE.BufferGeometry;
  views: THREE.BufferGeometry[];
} {
  const merged = mergeGeometries(tiles)!;
  merged.computeBoundingBox();
  let firstIndex = 0;
  const views = tiles.map(tile => {
    const view = new THREE.BufferGeometry();
    for (const [name, attribute] of Object.entries(merged.attributes)) view.setAttribute(name, attribute);
    view.setIndex(merged.index);
    const count = tile.index!.count;
    view.setDrawRange(firstIndex, count);
    firstIndex += count;
    tile.computeBoundingBox();
    tile.computeBoundingSphere();
    view.boundingBox = tile.boundingBox;
    view.boundingSphere = tile.boundingSphere;
    return view;
  });
  return { merged, views };
}

/** Coarsen city batches when the camera is high enough to see several neighbourhoods. */
export class UrbanOverviewLOD extends THREE.LOD {
  override getCurrentLevel(): number {
    return Math.max(0, this.levels.findIndex(({ object }) => object.visible));
  }

  override update(camera: THREE.Camera): void {
    const cameraY = camera.matrixWorld.elements[13]!;
    const groundY = this.matrixWorld.elements[13]!;
    const zoom = camera instanceof THREE.PerspectiveCamera || camera instanceof THREE.OrthographicCamera ? camera.zoom : 1;
    const selected = this.getObjectForDistance((cameraY - groundY) / zoom);
    for (const { object } of this.levels) object.visible = object === selected;
  }
}

type Surface = 'asphalt' | 'concrete' | 'masonry' | 'setts';

export function createUrbanTexture(seed: number, tier: TextureTier, surface: Surface): THREE.DataTexture {
  const size = tier === 'high' ? 256 : 64;
  const tile = new Uint8Array(size * size * 4);
  const masonry = surface === 'masonry';
  const setts = surface === 'setts';
  const rows = setts ? 6 : 12;
  const columns = setts ? 5 : 8;
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const z = (y + 0.5) / size;
      const u = (x + 0.5) / size;
      const brickRow = Math.floor(z * rows);
      const brickX = u * columns + (brickRow % 2) * 0.5;
      const jointWidth = setts ? 0.14 : 0.078;
      const joints = masonry || setts ? Math.min((z * rows) % 1, brickX % 1) < jointWidth : Math.min(u, z) < 0.015;
      const coarseGrain = landscapeRandom(seed, Math.floor(u * 48), Math.floor(z * 48));
      const grit = landscapeRandom(seed ^ 0x26c2, x, y);
      const stone = setts ? landscapeRandom(seed ^ 0x94c9, Math.floor(brickX) % columns, brickRow) : 0;
      const color = surface === 'asphalt' ? 183 + coarseGrain * 25 + grit * 23
        : surface === 'concrete' ? 218 + coarseGrain * 12 + grit * 11 - (joints ? 39 : 0)
          : setts ? 195 + stone * 28 + grit * 11 - (joints ? 44 : 0)
            : 227 + coarseGrain * 10 + grit * 8 - (joints ? 30 : 0);
      const i = (y * size + x) * 4;
      tile[i] = tile[i + 1] = tile[i + 2] = Math.round(color);
      tile[i + 3] = 255;
    }
  }
  const texture = new THREE.DataTexture(tile, size, size);
  texture.name = `urban-${surface}-grain`;
  texture.colorSpace = THREE.SRGBColorSpace;
  texture.wrapS = texture.wrapT = THREE.RepeatWrapping;
  texture.minFilter = THREE.LinearMipmapLinearFilter;
  texture.magFilter = THREE.LinearFilter;
  texture.generateMipmaps = true;
  texture.anisotropy = 4;
  texture.needsUpdate = true;
  return texture;
}

import { sceneryScale } from '../sceneryScale';
import { isWideMap } from '@shared/data/mapSizes';
import * as THREE from 'three';
import { getUrbanCityProfile } from '@shared/maps/urban/urbanCityProfiles';
import { MELBOURNE_STREETSCAPE, type UrbanStreetscape } from '@shared/maps/urban/urbanStreetscapes';
import type { GameMap } from '../../../data/types';
import type { TextureTier } from '../../textures/textureManifest';
import type { SurfaceResources, TerrainSampler } from '../countryside/types';
import { renderUrbanParking } from './renderUrbanParking';
import { polygonContains, polygonSignedArea, UrbanGeometry } from './urbanGeometry';
import { plazaBeds } from './urbanStreetGeometry';

type Point = { x: number; z: number };
type Shape = 'box' | 'tent' | 'lean-to' | 'umbrella';
type FurniturePiece = Point & { y: number; width: number; height: number; depth: number; yaw: number; color: number };
type PlacePiece = (x: number, y: number, z: number, width: number, height: number, depth: number,
  color: number, shape?: Shape, footed?: boolean) => void;

function marketStall(place: PlacePiece, style: UrbanStreetscape, index: number, high: boolean): void {
  const fabric = style.marketColors[index % 2]!;
  if (style.market === 'umbrella') {
    place(0, 1.17, 0, 0.075, 2.34, 0.075, 0x796b55, 'box', true);
    place(0, 2.30, 0, 2.95, 0.45, 2.75, fabric, 'umbrella');
  } else {
    for (const x of [-1.31, 1.31]) for (const z of [-1.02, 1.02]) {
      const pole = style.market === 'canvas' && z < 0 ? 2.61 : 2.34;
      place(x, pole / 2, z, 0.09, pole, 0.09, 0x655c48, 'box', true);
    }
    if (style.market === 'striped') {
      const bands = high ? 6 : 2;
      for (let i = 0; i < bands; i++) {
        const width = 2.98 / bands;
        const color = style.marketColors[(index + i) % 2]!;
        place((i + 0.5) * width - 1.49, 2.32, 0, width, 0.54, 2.56, color, 'tent');
        if (high) place((i + 0.5) * width - 1.49, 2.265, 1.25, width, 0.14, 0.06, color);
      }
    } else {
      place(0, 2.32, 0, 2.98, 0.51, 2.56, fabric, 'lean-to');
      place(0, 2.265, 1.25, 2.98, 0.14, 0.06, style.marketColors[(index + 1) % 2]!);
    }
  }
  place(0, 0.43, -0.43, 2.27, 0.82, 0.63, 0x8a7050);
  place(0, 0.86, -0.43, 2.47, 0.12, 0.78, 0xc0a680);
  if (high) {
    const goods = [0xb66d28, 0x858940, 0x9d4e37, 0xcc9a57];
    for (let i = 0; i < goods.length; i++) {
      const x = (i - 1.5) * 0.53;
      place(x, 0.98, -0.42, 0.48, 0.13, 0.43, 0x7a6246);
      place(x, 1.075, -0.42, 0.36, 0.10, 0.33, goods[(i + index) % goods.length]!);
    }
    place(-0.91, 0.18, -0.96, 0.55, 0.37, 0.48, 0x946d42);
    place(0.96, 0.143, -0.97, 0.51, 0.29, 0.46, 0x587058);
  }
}

function bench(place: PlacePiece): void {
  for (const x of [-0.76, 0.76]) {
    place(x, 0.24, 0, 0.11, 0.52, 0.50, 0x555d50);
    place(x, 0.67, 0.24, 0.09, 0.69, 0.10, 0x555d50);
  }
  place(0, 0.49, 0, 1.95, 0.10, 0.54, 0x9c7955);
  place(0, 0.82, 0.24, 1.95, 0.22, 0.08, 0xa38359);
}

function marketGeometry(shape: Shape, high: boolean): THREE.BufferGeometry {
  if (shape === 'box') return new THREE.BoxGeometry();
  if (shape === 'umbrella') {
    const cone = new THREE.ConeGeometry(0.5, 1, high ? 10 : 6);
    cone.setAttribute('color', new THREE.BufferAttribute(new Float32Array(cone.getAttribute('position').count * 3).fill(1), 3));
    return cone;
  }
  const geometry = new UrbanGeometry();
  if (shape === 'tent') {
    geometry.face([[-0.5, 0, -0.5], [-0.5, 0.5, 0], [0.5, 0.5, 0], [0.5, 0, -0.5]], 0xffffff);
    geometry.face([[-0.5, 0.5, 0], [-0.5, 0, 0.5], [0.5, 0, 0.5], [0.5, 0.5, 0]], 0xf5f4f1);
  } else {
    geometry.face([[-0.5, 0.62, -0.5], [-0.5, 0, 0.5], [0.5, 0, 0.5], [0.5, 0.62, -0.5]], 0xffffff);
  }
  return geometry.build();
}

export function renderUrbanFurniture(parent: THREE.Group, map: GameMap, groundAt: TerrainSampler,
  resources: SurfaceResources, tier: TextureTier = 'high'): void {
  const city = map.urban?.cityId;
  const style = (city && getUrbanCityProfile(city)?.streetscape) || MELBOURNE_STREETSCAPE;
  if (map.roads?.length) renderUrbanParking(parent, map, groundAt, resources, tier, style);
  const chunks = new Map<string, Map<Shape, FurniturePiece[]>>();
  const chunkSize = isWideMap(map.size) ? 360 * sceneryScale(map) : 150;
  // A wide district can contain several parks and markets. Keep the flag
  // and any objective building clear while furnishing the rest of the area.
  const clearances = isWideMap(map.size) ? map.captureZones.map(zone => {
    const size = zone.objectiveType ? 24 : 10;
    return { x: zone.objectiveX ?? zone.x, z: zone.objectiveZ ?? zone.z, width: size, height: size };
  }) : map.captureZones;
  const high = tier === 'high';
  for (const [blockIndex, block] of (map.urban?.blocks ?? []).entries()) {
    const outline = block.outline;
    if (!outline || outline.length < 3) continue;
    const stall = block.kind === 'plaza' && (block.neighborhood === 'old-town' || block.neighborhood === 'commercial');
    if (!stall && block.kind !== 'park') continue;
    const inward = polygonSignedArea(outline) < 0 ? -1 : 1;
    const planted = stall ? plazaBeds(block) : [];
    const anchors: Point[] = [];
    const edges = outline.map((a, i) => {
      const b = outline[(i + 1) % outline.length]!;
      return { a, b, length: Math.hypot(b.x - a.x, b.z - a.z) };
    }).sort((a, b) => b.length - a.length);
    for (const edge of edges) {
      if (edge.length < (stall ? 11 : 6)) break;
      const { a, b, length } = edge;
      const tx = (b.x - a.x) / length;
      const tz = (b.z - a.z) / length;
      const nx = -tz * inward;
      const nz = tx * inward;
      const yaw = Math.atan2(-tz * inward, tx * inward);
      const candidates = stall ? Math.max(1, Math.min(5, Math.floor((length - 7) / 4.45))) : 1;

      for (let i = 0; i < candidates; i++) {
        const along = length / 2 + (i - (candidates - 1) / 2) * 4.45;
        const setback = stall ? 4.52 : 5;
        const x = a.x + tx * along + nx * setback;
        const z = a.z + tz * along + nz * setback;
        const halfWidth = stall ? 1.66 : 1.05;
        const halfDepth = stall ? 1.45 : 0.32;
        const corners = [-halfWidth, halfWidth].flatMap(u => [-halfDepth, halfDepth].map(v => ({
          x: x + tx * u + nx * v, z: z + tz * u + nz * v,
        })));
        if (corners.some(point => !polygonContains(outline, point))) continue;
        const reachX = Math.abs(tx) * halfWidth + Math.abs(nx) * halfDepth;
        const reachZ = Math.abs(tz) * halfWidth + Math.abs(nz) * halfDepth;
        if (clearances.some(zone => Math.abs(x - zone.x) < zone.width / 2 + reachX + 0.4
          && Math.abs(z - zone.z) < zone.height / 2 + reachZ + 0.4)) continue;
        if (map.deploymentZones?.some(zone => x + reachX > zone.minX && x - reachX < zone.maxX
          && z + reachZ > zone.minZ && z - reachZ < zone.maxZ)) continue;
        if (planted.some(bed => Math.abs(x - bed.x) < reachX + 2.2 && Math.abs(z - bed.z) < reachZ + 1.4)) continue;
        if (anchors.some(point => Math.hypot(x - point.x, z - point.z) < 3.85)) continue;
        const base = groundAt(x, z) + 0.18;
        const key = `${Math.floor(x / chunkSize)},${Math.floor(z / chunkSize)}`;
        const furniture = chunks.get(key) ?? new Map<Shape, FurniturePiece[]>();
        const place: PlacePiece = (localX, y, localZ, width, height, depth, color, shape = 'box', footed = false) => {
          const pieces = furniture.get(shape) ?? [];
          const pieceX = x + tx * localX * inward + nx * localZ;
          const pieceZ = z + tz * localX * inward + nz * localZ;
          const top = base + y + height / 2;
          const bottom = footed ? groundAt(pieceX, pieceZ) + 0.18 : top - height;
          if (bottom >= top) return;
          pieces.push({ x: pieceX, y: (top + bottom) / 2, z: pieceZ, width, height: top - bottom, depth, yaw, color });
          furniture.set(shape, pieces);
        };
        if (stall) marketStall(place, style, blockIndex + anchors.length, high);
        else bench(place);
        chunks.set(key, furniture);
        anchors.push({ x, z });
        if (anchors.length >= (stall ? 5 : 1)) break;
      }
      if (anchors.length >= (stall ? 5 : 1)) break;
    }
  }
  if (!chunks.size) return;

  const geometries = new Map<Shape, THREE.BufferGeometry>();
  const wood = new THREE.MeshStandardMaterial({ roughness: 0.94 });
  const cloth = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.96, side: THREE.DoubleSide });
  const transform = new THREE.Object3D();
  const color = new THREE.Color();
  resources.materials.add(wood).add(cloth);
  for (const chunk of chunks.values()) {
    for (const [shape, items] of chunk) {
      const geometry = geometries.get(shape) ?? marketGeometry(shape, high);
      geometries.set(shape, geometry);
      const mesh = new THREE.InstancedMesh(geometry, shape === 'box' ? wood : cloth, items.length);
      mesh.name = shape === 'box' ? 'urban-public-furniture' : 'urban-market-canopies';
      mesh.castShadow = high || shape !== 'box';
      mesh.receiveShadow = true;
      mesh.raycast = () => {};
      items.forEach(({ x, y, z, width, height, depth, yaw, color: tint }, i) => {
        transform.position.set(x, y, z);
        transform.rotation.y = yaw;
        transform.scale.set(width, height, depth);
        transform.updateMatrix();
        mesh.setMatrixAt(i, transform.matrix);
        mesh.setColorAt(i, color.setHex(tint));
      });
      mesh.computeBoundingSphere();
      parent.add(mesh);
    }
  }
}

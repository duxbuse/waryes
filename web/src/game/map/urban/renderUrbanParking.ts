import { sceneryScale } from '../sceneryScale';
import { isWideMap } from '@shared/data/mapSizes';
import * as THREE from 'three';
import type { UrbanStreetscape } from '@shared/maps/urban/urbanStreetscapes';
import type { GameMap } from '../../../data/types';
import type { TextureTier } from '../../textures/textureManifest';
import type { SurfaceResources, TerrainSampler } from '../countryside/types';
import { planUrbanParking, type ParkedCar } from './planUrbanParking';
import { UrbanGeometry, type Point3 } from './urbanGeometry';

function bodyRing(width: number, depth: number, y: number, bevel: number): Point3[] {
  return bevel === 0 ? [[-width, y, -depth], [-width, y, depth], [width, y, depth], [width, y, -depth]] : [
    [-width, y, -depth + bevel], [-width, y, depth - bevel],
    [-width + bevel, y, depth], [width - bevel, y, depth],
    [width, y, depth - bevel], [width, y, -depth + bevel],
    [width - bevel, y, -depth], [-width + bevel, y, -depth],
  ];
}

function shell(batch: UrbanGeometry, lower: readonly Point3[], upper: readonly Point3[], colors: readonly number[]) {
  for (let i = 0; i < lower.length; i++) {
    const next = (i + 1) % lower.length;
    batch.face([lower[i]!, lower[next]!, upper[next]!, upper[i]!], colors[i % colors.length]!);
  }
}

function fillRoof(batch: UrbanGeometry, ring: readonly Point3[], color: number) {
  for (let i = 1; i < ring.length - 1; i++) batch.face([ring[0]!, ring[i]!, ring[i + 1]!], color);
}

function vehicleGeometry(style: ParkedCar['style'], detailed: boolean): THREE.BufferGeometry {
  const batch = new UrbanGeometry();
  const squared = style === 'utility';
  const shoulderHeight = squared ? 0.60 : 0.56;
  const bevel = detailed ? 0.079 : 0;
  const lower = bodyRing(0.47, 0.46, 0.18, bevel);
  const upper = bodyRing(0.48, 0.50, shoulderHeight, bevel);
  shell(batch, lower, upper, [0xd5d7d9]);
  fillRoof(batch, upper, 0xeceeee);

  const body = (x: number, y: number, back: number, front: number): Point3[] =>
    [[-x, y, back], [-x, y, front], [x, y, front], [x, y, back]];
  const cabin = body(0.405, shoulderHeight, style === 'compact' ? -0.46 : -0.38, 0.22);
  const roof = body(squared ? 0.35 : 0.32, 1, squared ? -0.35 : -0.27, 0.09);
  shell(batch, cabin, roof, [0x546770, 0x43555b, 0x546770, 0x50616b]);
  fillRoof(batch, roof, 0xf2f3f2);

  if (detailed) {
    for (const side of [-1, 1]) {
      for (const z of [-0.30, 0.30]) {
        const outside = side * 0.495;
        const inside = side * 0.395;
        const wheel = (angle: number, x: number): Point3 => [x, 0.19 + Math.cos(angle) * 0.19, z + Math.sin(angle) * 0.076];
        for (let i = 0; i < 8; i++) {
          const a = Math.PI * i / 4;
          const b = Math.PI * (i + 1) / 4;
          let tread = [wheel(a, outside), wheel(a, inside), wheel(b, inside), wheel(b, outside)];
          let hub = [[outside, 0.19, z] as Point3, wheel(a, outside), wheel(b, outside)];
          if (side < 0) {
            tread = tread.reverse();
            hub = hub.reverse();
          }
          batch.face(tread, 0x282829);
          batch.face(hub, 0x353533);
        }
      }
      for (const z of [-0.50, 0.50]) {
        const x = side * 0.31;
        const plane = z * 0.993;
        const lens: Point3[] = [
          [x - 0.076, 0.395, plane], [x + 0.076, 0.395, plane],
          [x + 0.076, 0.51, plane], [x - 0.076, 0.51, plane],
        ];
        if (z < 0) lens.reverse();
        batch.face(lens, z > 0 ? 0xcfd2be : 0xb74234);
      }
      const x = side * 0.365;
      const frame: Point3[] = [
        [x, shoulderHeight + 0.015, -0.16], [x, shoulderHeight + 0.015, -0.12],
        [side * 0.339, 0.988, -0.10], [side * 0.339, 0.988, -0.14],
      ];
      if (side > 0) frame.reverse();
      batch.face(frame, 0xc7c8c6);
    }
  }
  return batch.build();
}

function vehicleInstances(cars: readonly ParkedCar[], geometry: THREE.BufferGeometry, material: THREE.Material, name: string,
  offsetX: number, offsetZ: number, castShadow: boolean) {
  const mesh = new THREE.InstancedMesh(geometry, material, cars.length);
  mesh.name = name;
  mesh.castShadow = castShadow;
  mesh.receiveShadow = true;
  mesh.raycast = () => {};
  const transform = new THREE.Object3D();
  const color = new THREE.Color();
  for (const [i, car] of cars.entries()) {
    transform.position.set(car.x - offsetX, car.elevation, car.z - offsetZ);
    transform.rotation.set(car.pitch, car.yaw, 0, 'YXZ');
    transform.scale.set(car.width, car.height, car.length);
    transform.updateMatrix();
    mesh.setMatrixAt(i, transform.matrix);
    mesh.setColorAt(i, color.setHex(car.color));
  }
  mesh.computeBoundingSphere();
  return mesh;
}

export function renderUrbanParking(parent: THREE.Group, map: GameMap, groundAt: TerrainSampler,
  resources: SurfaceResources, tier: TextureTier, style: UrbanStreetscape): void {
  const cars = planUrbanParking(map, style, groundAt);
  if (!cars.length) return;
  const chunks = new Map<string, { x: number; z: number; cars: ParkedCar[] }>();
  const scale = sceneryScale(map);
  const size = isWideMap(map.size) ? 240 * scale : 130;
  for (const car of cars) {
    const column = Math.floor(car.x / size);
    const row = Math.floor(car.z / size);
    const key = `${column},${row}`;
    const chunk = chunks.get(key);
    if (chunk) chunk.cars.push(car);
    else chunks.set(key, { x: (column + 0.5) * size, z: (row + 0.5) * size, cars: [car] });
  }

  const material = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.53, metalness: 0.12 });
  resources.materials.add(material);
  const geometries = new Map<string, THREE.BufferGeometry>();
  function geometry(type: ParkedCar['style'], detailed: boolean): THREE.BufferGeometry {
    const key = `${type}-${detailed}`;
    const previous = geometries.get(key);
    if (previous) return previous;
    const model = vehicleGeometry(type, detailed);
    geometries.set(key, model);
    return model;
  }

  const high = tier === 'high';
  for (const { x, z, cars: chunkCars } of chunks.values()) {
    const lod = new THREE.LOD();
    lod.position.set(x, 0, z);
    const near = new THREE.Group();
    const far = new THREE.Group();
    const byStyle = new Map<ParkedCar['style'], ParkedCar[]>();
    for (const car of chunkCars) {
      const group = byStyle.get(car.style);
      if (group) group.push(car);
      else byStyle.set(car.style, [car]);
    }
    for (const [type, vehicles] of byStyle) {
      near.add(vehicleInstances(vehicles, geometry(type, high), material, 'urban-parked-cars', x, z, high));
      if (high) far.add(vehicleInstances(vehicles, geometry(type, false), material, 'urban-parked-car-silhouettes', x, z, false));
    }
    lod.addLevel(near, 0);
    if (high) lod.addLevel(far, 230 * scale, 0.12);
    lod.addLevel(new THREE.Group(), 565 * scale, 0.12);
    parent.add(lod);
  }
}

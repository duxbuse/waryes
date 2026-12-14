import * as THREE from 'three';
import { mergeGeometries } from 'three/examples/jsm/utils/BufferGeometryUtils.js';
import type { Building, GameMap } from '../../../data/types';
import { appendWorldSpaceUvs } from '../surfaceUvs';
import { riverSectionAt } from './landscape';
import { fitPaddockTriangles, type TerrainGrid, type Triangle } from './paddockDrape';
import type { Countryside, SurfaceResources, TerrainSampler, WorldPoint } from './types';

interface Segment {
  start: WorldPoint;
  end: WorldPoint;
}

interface Lane extends Segment {
  width: number;
}

type PropKind = 'bale' | 'tank' | 'trough';

interface FarmProp extends WorldPoint {
  kind: PropKind;
  rotation: number;
}

const apronClearance = 0.105;
const propRadii: Record<PropKind, number> = { bale: 1.25, tank: 1.6, trough: 1.9 };

function closestPoint({ x, z }: WorldPoint, { start, end }: Segment): WorldPoint {
  const dx = end.x - start.x;
  const dz = end.z - start.z;
  const t = THREE.MathUtils.clamp(((x - start.x) * dx + (z - start.z) * dz) / (dx * dx + dz * dz || 1), 0, 1);
  return { x: start.x + t * dx, z: start.z + t * dz };
}

const distance = (a: WorldPoint, b: WorldPoint) => Math.hypot(a.x - b.x, a.z - b.z);

function nearestLane(point: WorldPoint, lanes: Lane[]) {
  let nearest: { point: WorldPoint; width: number; distance: number } | undefined;
  for (const lane of lanes) {
    const projected = closestPoint(point, lane);
    const clearance = distance(point, projected);
    if (clearance < (nearest?.distance ?? Infinity)) nearest = { point: projected, width: lane.width, distance: clearance };
  }
  return nearest;
}

function nearBuilding(point: WorldPoint, building: Building, radius: number): boolean {
  const rotation = building.rotation ?? 0;
  const dx = point.x - building.x;
  const dz = point.z - building.z;
  const across = Math.abs(dx * Math.cos(rotation) - dz * Math.sin(rotation));
  const along = Math.abs(dx * Math.sin(rotation) + dz * Math.cos(rotation));
  return Math.hypot(Math.max(0, across - building.width / 2), Math.max(0, along - building.depth / 2)) < radius;
}

function onDryLand(map: GameMap, river: Countryside['river'], { x, z }: WorldPoint, margin: number): boolean {
  if (Math.abs(x) + margin >= map.width / 2 || Math.abs(z) + margin >= map.height / 2) return false;
  const section = riverSectionAt(river, z);
  return !section || x < section.west - margin || x > section.east + margin;
}

function makeYardPlan(map: GameMap, { river, fences, farmAccess: { gates } }: Countryside) {
  const lanes = map.roads.flatMap(({ points, width }) => points.slice(1).map((end, i) => ({ start: points[i]!, end, width })));
  const patches: { outline: WorldPoint[]; center: WorldPoint }[] = [];
  const props: FarmProp[] = [];

  function canPlace(prop: FarmProp) {
    const radius = propRadii[prop.kind];
    return onDryLand(map, river, prop, radius + 3)
      && !map.buildings.some(building => nearBuilding(prop, building, radius + 0.8))
      && !lanes.some(lane => distance(prop, closestPoint(prop, lane)) < lane.width / 2 + radius + 3)
      && !fences.some(fence => distance(prop, closestPoint(prop, fence)) < radius + 1)
      && !gates.some(gate => distance(prop, gate.point) < radius + 7)
      && !props.some(other => distance(prop, other) < radius + propRadii[other.kind] + 0.45);
  }

  for (const barn of map.buildings.filter(building => building.subtype === 'barn')) {
    const rotation = barn.rotation ?? 0;
    const cos = Math.cos(rotation);
    const sin = Math.sin(rotation);
    const lane = nearestLane(barn, lanes);
    if (!lane || lane.distance > 55) continue;
    const facing = (lane.point.x - barn.x) * sin + (lane.point.z - barn.z) * cos >= 0 ? 1 : -1;
    const pointAt = (across: number, toward: number) => ({
      x: barn.x + across * cos + toward * facing * sin,
      z: barn.z - across * sin + toward * facing * cos,
    });
    const w = barn.width / 2;
    const d = barn.depth / 2;
    const outline = [pointAt(-w - 1, d - 2), pointAt(-w - 4, d + 2), pointAt(-w - 4, d + 7),
      pointAt(-w + 1, d + 11), pointAt(w + 1, d + 10), pointAt(w + 5, d + 6), pointAt(w + 3, d + 1), pointAt(w, d - 2)];

    if (outline.every(point => onDryLand(map, river, point, 2))) {
      patches.push({ outline, center: pointAt(0, d + 3.8) });
      const apronEnd = pointAt(0, d + 8);
      const connection = nearestLane(apronEnd, lanes);
      if (connection && connection.distance > connection.width / 2 && connection.distance < 22) {
        const dx = (connection.point.x - apronEnd.x) / connection.distance;
        const dz = (connection.point.z - apronEnd.z) / connection.distance;
        const length = connection.distance - connection.width / 2;
        const connector = (run: number, across: number) => ({
          x: apronEnd.x + run * dx - across * dz,
          z: apronEnd.z + run * dz + across * dx,
        });
        const drive = [connector(-3, -3.8), connector(length, -2.35), connector(length, 2.35), connector(-3, 3.8)];
        if (drive.every(point => onDryLand(map, river, point, 2))) {
          patches.push({ outline: drive, center: connector(length * 0.35, 0) });
        }
      }
    }

    // A service lane stays open in front of the barn. Storage and water sit beside the walls.
    const firstProp = props.length;
    const preferredSide = Math.sin(map.seed + barn.x + barn.z) > 0 ? 1 : -1;
    for (const side of [preferredSide, -preferredSide]) {
      const bales: FarmProp[] = [-5.3, -2.1, 1.1].map((along, i) => ({
        ...pointAt(side * (w + 3 + i % 2 * 0.25), along), rotation: rotation + 0.13 * i, kind: 'bale',
      }));
      const clear = bales.filter(canPlace);
      if (clear.length < 2) continue;
      props.push(...clear);
      break;
    }
    for (const kind of ['tank', 'trough'] as const) {
      const along = kind === 'tank' ? 3.8 : -6.8;
      const prop = [-preferredSide, preferredSide].map(side => ({
        ...pointAt(side * (w + 3.5), along), rotation, kind,
      })).find(canPlace);
      if (prop) props.push(prop);
    }

    const farmProps = props.slice(firstProp);
    for (const side of [-1, 1]) {
      const stored = farmProps.filter(prop => side * ((prop.x - barn.x) * cos - (prop.z - barn.z) * sin) > 0);
      if (!stored.length) continue;
      const offsets = stored.map(prop => facing * ((prop.x - barn.x) * sin + (prop.z - barn.z) * cos));
      const start = Math.min(...offsets) - 3.2;
      const end = Math.max(...offsets) + 3.2;
      const pad = (across: number, along: number) => pointAt(side * (w + across), along);
      const outline = [pad(0.3, start), pad(4.7, start - 0.55), pad(6.8, start + 1.8),
        pad(6.5, end - 1.15), pad(4.6, end), pad(0.4, end - 0.25)];
      if (outline.every(point => onDryLand(map, river, point, 2))) {
        patches.push({ outline, center: pad(2.95, (start + end) / 2) });
      }
    }
  }
  return { patches, props };
}

function gravelTexture() {
  const size = 32;
  const pixels = new Uint8Array(size * size * 4);
  let random = 53;
  for (let i = 0; i < pixels.length; i += 4) {
    random = (Math.imul(random, 1664525) + 1013904223) >>> 0;
    const gravel = 180 + (random >>> 26);
    pixels.set([gravel, gravel, gravel, 255], i);
  }
  const texture = new THREE.DataTexture(pixels, size, size);
  texture.colorSpace = THREE.SRGBColorSpace;
  texture.wrapS = texture.wrapT = THREE.RepeatWrapping;
  texture.magFilter = THREE.LinearFilter;
  texture.minFilter = THREE.LinearMipmapLinearFilter;
  texture.generateMipmaps = true;
  texture.needsUpdate = true;
  return texture;
}

function renderAprons(
  group: THREE.Group, patches: ReturnType<typeof makeYardPlan>['patches'], grid: TerrainGrid,
  groundAt: TerrainSampler, resources: SurfaceResources,
) {
  if (!patches.length) return;
  const positions = [];
  const colors = [];
  const color = new THREE.Color(0xb9a687);
  for (const { outline, center } of patches) {
    for (const [i, a] of outline.entries()) {
      const b = outline[(i + 1) % outline.length]!;
      const dx = b.x - a.x;
      const dz = b.z - a.z;
      const cross = (point: WorldPoint) => dx * (point.z - a.z) - dz * (point.x - a.x);
      const span = cross(center);
      const triangle: Triangle = span > 0 ? [center, b, a] : [center, a, b];
      for (const part of fitPaddockTriangles([triangle], grid)) {
        for (const point of part) {
          positions.push(point.x, groundAt(point.x, point.z) + apronClearance, point.z);
          const alpha = 0.88 * THREE.MathUtils.smoothstep(cross(point) / span, 0, 0.5);
          colors.push(color.r, color.g, color.b, alpha);
        }
      }
    }
  }
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute('position', new THREE.Float32BufferAttribute(positions, 3));
  geometry.setAttribute('color', new THREE.Float32BufferAttribute(colors, 4));
  geometry.computeVertexNormals();
  appendWorldSpaceUvs(geometry, 2.8);
  const map = gravelTexture();
  const material = new THREE.MeshStandardMaterial({
    vertexColors: true, map, transparent: true, depthWrite: false, roughness: 1,
    polygonOffset: true, polygonOffsetFactor: -1, polygonOffsetUnits: -3,
  });
  resources.materials.add(material);
  resources.textures.add(map);
  const mesh = new THREE.Mesh(geometry, material);
  mesh.name = 'countryside-farm-aprons';
  mesh.receiveShadow = true;
  mesh.raycast = () => {};
  group.add(mesh);
}

function cylinder(top: number, bottom: number, height: number, color: number, x: number, y: number, horizontal = false) {
  const geometry = new THREE.CylinderGeometry(top, bottom, height, 12);
  if (horizontal) geometry.rotateZ(Math.PI / 2);
  return tint(geometry.translate(x, y, 0), color);
}

function box(width: number, height: number, depth: number, color: number, x: number, y: number, z: number) {
  return tint(new THREE.BoxGeometry(width, height, depth).translate(x, y, z), color);
}

function tint(geometry: THREE.BufferGeometry, hex: number) {
  const color = new THREE.Color(hex);
  const count = geometry.getAttribute('position').count;
  const colors = new Float32Array(count * 3);
  for (let i = 0; i < count; i++) color.toArray(colors, i * 3);
  geometry.setAttribute('color', new THREE.BufferAttribute(colors, 3));
  return geometry;
}

const models: Record<PropKind, { name: string; parts: () => THREE.BufferGeometry[] }> = {
  bale: { name: 'countryside-hay-bales', parts: () => [
    cylinder(0.9, 0.9, 1.48, 0xbd9855, 0, 0.9, true),
    cylinder(0.64, 0.64, 0.035, 0xd0ac66, -0.74, 0.9, true),
    cylinder(0.64, 0.64, 0.035, 0xd0ac66, 0.74, 0.9, true),
  ] },
  tank: { name: 'countryside-farm-water-tanks', parts: () => [
    cylinder(1.19, 1.19, 0.2, 0x8a8980, 0, 0.1),
    cylinder(1.31, 1.31, 1.9, 0x526965, 0, 1.1),
    cylinder(0.85, 1.33, 0.19, 0x7a9189, 0, 2.14),
    cylinder(1.34, 1.34, 0.09, 0x425856, 0, 0.54),
    cylinder(1.34, 1.34, 0.09, 0x425856, 0, 1.6),
  ] },
  trough: { name: 'countryside-farm-troughs', parts: () => [
    box(3.35, 0.51, 1.25, 0x9a9a89, 0, 0.255, 0),
    box(3.35, 0.17, 0.13, 0xaaa99b, 0, 0.57, -0.56),
    box(3.35, 0.17, 0.13, 0xaaa99b, 0, 0.57, 0.56),
    box(0.13, 0.17, 1.04, 0xaaa99b, -1.61, 0.57, 0),
    box(0.13, 0.17, 1.04, 0xaaa99b, 1.61, 0.57, 0),
    box(3.08, 0.04, 1.03, 0x597975, 0, 0.525, 0),
  ] },
};

function renderProps(group: THREE.Group, props: FarmProp[], groundAt: TerrainSampler, resources: SurfaceResources) {
  if (!props.length) return;
  const material = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.92 });
  resources.materials.add(material);
  const instance = new THREE.Object3D();
  const tint = new THREE.Color();
  for (const [kind, model] of Object.entries(models)) {
    const placements = props.filter(prop => prop.kind === kind);
    if (!placements.length) continue;
    const parts = model.parts();
    const geometry = mergeGeometries(parts)!;
    parts.forEach(part => part.dispose());
    const mesh = new THREE.InstancedMesh(geometry, material, placements.length);
    mesh.name = model.name;
    mesh.castShadow = true;
    mesh.receiveShadow = true;
    mesh.raycast = () => {};
    for (const [i, { x, z, rotation }] of placements.entries()) {
      instance.position.set(x, groundAt(x, z) - 0.08, z);
      instance.rotation.y = rotation;
      instance.updateMatrix();
      mesh.setMatrixAt(i, instance.matrix);
      mesh.setColorAt(i, tint.setScalar(0.88 + (Math.sin(x + z) + 1) * 0.06));
    }
    group.add(mesh);
  }
}

export function renderFarmyards(group: THREE.Group, map: GameMap, groundAt: TerrainSampler, resources: SurfaceResources) {
  if (!map.countryside) return;
  const { patches, props } = makeYardPlan(map, map.countryside);
  renderAprons(group, patches, { x: -map.width / 2, z: -map.height / 2, stepX: map.cellSize, stepZ: map.cellSize }, groundAt, resources);
  renderProps(group, props, groundAt, resources);
}

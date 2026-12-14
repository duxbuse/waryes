import * as THREE from 'three';
import type { CountrysideLandUse } from '@shared/data/types';
import { appendWorldSpaceUvs } from '../surfaceUvs';
import { cutDitches } from './ditchSurfaceCut';
import { renderFarmGates } from './farmGates';
import type { FieldDitchPlan } from './fieldDitches';
import { fitPaddockTriangles, type TerrainGrid, type Triangle } from './paddockDrape';
import { paddockColors } from './paddockPalette';
import { createPaddockSurfaceMaterial } from './paddockSurfaceMaterial';
import type { Countryside, SurfaceResources, TerrainSampler, WorldPoint } from './types';
import { renderWindbreakTrees } from './windbreakTrees';

const legacyColors = [0x82934c, 0xc0aa67, 0x9aa65d, 0x9d8660, 0x758848];
const landCodes: Record<CountrysideLandUse, number> = { pasture: 0, hay: 1, cereal: 2, tilled: 3 };
const postSpacing = 5.5;
const postHeight = 1.32;
const wireHeights = [0.34, 0.73, 1.12];

function createEdgeTexture(segments: number[]) {
  // Each texel stores both ends of one fence line in surveyed world coordinates.
  const width = Math.min(segments.length / 4, 512);
  const height = Math.ceil(segments.length / (width * 4));
  const data = new Float32Array(width * height * 4);
  data.set(segments);
  const texture = new THREE.DataTexture(data, width, height, THREE.RGBAFormat, THREE.FloatType);
  texture.name = 'Paddock boundaries';
  texture.needsUpdate = true;
  return texture;
}

function renderFields(
  group: THREE.Group,
  fields: Countryside['paddocks'],
  grid: TerrainGrid,
  groundAt: TerrainSampler,
  resources: SurfaceResources,
  ditches?: FieldDitchPlan,
): void {
  const positions: number[] = [];
  const normals: number[] = [];
  const coordinates: number[] = [];
  const parcels: number[] = [];
  const segments: number[] = [];
  const colors: number[] = [];
  const color = new THREE.Color();
  const normal = new THREE.Vector3();
  const halfCellX = grid.stepX / 2;
  const halfCellZ = grid.stepZ / 2;
  let maximumEdges = 0;

  for (const [index, { points, rowAngle, landUse }] of fields.entries()) {
    const shape = points.map(({ x, z }) => new THREE.Vector2(x, -z));
    const triangles = THREE.ShapeUtils.triangulateShape(shape, []).map(face => face.map(i => points[i]!) as Triangle);
    if (triangles.length === 0) continue;

    const edgeStart = segments.length / 4;
    maximumEdges = Math.max(maximumEdges, points.length);
    for (const [i, start] of points.entries()) {
      const end = points[(i + 1) % points.length]!;
      segments.push(start.x, start.z, end.x, end.z);
    }
    color.setHex(landUse ? paddockColors[landUse] : legacyColors[index % legacyColors.length]!);
    const landCode = landCodes[landUse ?? 'cereal'];
    const dx = Math.cos(rowAngle);
    const dz = Math.sin(rowAngle);
    for (const triangle of fitPaddockTriangles(triangles, grid)) {
      for (const { x, z } of triangle) {
        positions.push(x, groundAt(x, z) + 0.045, z);
        normal.set((groundAt(x - halfCellX, z) - groundAt(x + halfCellX, z)) / grid.stepX, 1,
          (groundAt(x, z - halfCellZ) - groundAt(x, z + halfCellZ)) / grid.stepZ).normalize();
        normals.push(normal.x, normal.y, normal.z);
        coordinates.push(-x * dz + z * dx, x * dx + z * dz);
        parcels.push(edgeStart, points.length, landCode, rowAngle);
        colors.push(color.r, color.g, color.b);
      }
    }
  }
  if (!positions.length) return;

  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute('position', new THREE.Float32BufferAttribute(positions, 3));
  geometry.setAttribute('paddockCoordinate', new THREE.Float32BufferAttribute(coordinates, 2));
  geometry.setAttribute('paddockParcel', new THREE.Float32BufferAttribute(parcels, 4));
  geometry.setAttribute('color', new THREE.Float32BufferAttribute(colors, 3));
  geometry.setAttribute('normal', new THREE.Float32BufferAttribute(normals, 3));
  if (ditches) cutDitches(geometry, ditches);
  const edgeTexture = createEdgeTexture(segments);
  const material = createPaddockSurfaceMaterial(edgeTexture, maximumEdges);
  resources.textures.add(edgeTexture);
  resources.materials.add(material);
  const surfaces = new THREE.Mesh(geometry, material);
  surfaces.name = 'paddock-surfaces';
  surfaces.raycast = () => {};
  surfaces.receiveShadow = true;
  group.add(surfaces);
}

function renderWindbreakVerges(
  group: THREE.Group,
  windbreaks: Countryside['windbreaks'],
  grid: TerrainGrid,
  groundAt: TerrainSampler,
  grassTexture: THREE.Texture | null,
  materials: Set<THREE.Material>,
  ditches?: FieldDitchPlan,
): void {
  if (windbreaks.length === 0) return;
  const positions = [];
  for (const { start, end } of windbreaks) {
    const span = Math.hypot(end.x - start.x, end.z - start.z);
    const dx = (end.x - start.x) / span;
    const dz = (end.z - start.z) / span;
    const pointAt = (along: number, across: number) => ({
      x: start.x + along * dx - across * dz,
      z: start.z + along * dz + across * dx,
    });
    // A narrow verge follows the shared boundary and tapers at both ends.
    const outline = [
      pointAt(-2, 0), pointAt(0, 1.8), pointAt(span, 1.8),
      pointAt(span + 2, 0), pointAt(span, -1.8), pointAt(0, -1.8),
    ];
    const triangles = outline.slice(1, -1).map((point, i): Triangle => [outline[0]!, point, outline[i + 2]!]);
    for (const triangle of fitPaddockTriangles(triangles, grid)) {
      for (const { x, z } of triangle) positions.push(x, groundAt(x, z) + 0.085, z);
    }
  }
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute('position', new THREE.Float32BufferAttribute(positions, 3));
  geometry.computeVertexNormals();
  appendWorldSpaceUvs(geometry);
  if (ditches) cutDitches(geometry, ditches);
  const material = new THREE.MeshStandardMaterial({
    color: 0x879068, map: grassTexture, roughness: 1,
    polygonOffset: true, polygonOffsetFactor: -1, polygonOffsetUnits: -5,
  });
  materials.add(material);
  const verge = new THREE.Mesh(geometry, material);
  verge.name = 'windbreak-grass-verges';
  verge.receiveShadow = true;
  group.add(verge);
}

function renderFences(
  group: THREE.Group,
  segments: Countryside['fences'],
  gates: Countryside['farmAccess']['gates'],
  groundAt: TerrainSampler,
  materials: Set<THREE.Material>,
): void {
  if (segments.length === 0) return;
  const pointKey = ({ x, z }: WorldPoint) => `${x},${z}`;
  const gatePosts = new Set(gates.flatMap(({ start, end }) => [pointKey(start), pointKey(end)]));
  const elevations = new Map<string, { point: WorldPoint; y: number }>();
  const runs = segments.map(({ start, end }) => {
    const dx = end.x - start.x;
    const dz = end.z - start.z;
    const spans = Math.ceil(Math.hypot(dx, dz) / postSpacing);
    const points = [start];
    for (let i = 1; i < spans; i++) {
      points.push({ x: start.x + dx * i / spans, z: start.z + dz * i / spans });
    }
    points.push(end);
    for (const point of points) {
      const key = pointKey(point);
      if (!elevations.has(key)) elevations.set(key, { point, y: groundAt(point.x, point.z) });
    }
    return points;
  });

  const fencePosts = [...elevations].filter(([key]) => !gatePosts.has(key));
  const posts = new THREE.InstancedMesh(new THREE.BoxGeometry(), new THREE.MeshStandardMaterial({
    color: 0x66533e, roughness: 1,
  }), fencePosts.length);
  const spanCount = runs.reduce((sum, points) => sum + points.length - 1, 0);
  const wires = new THREE.InstancedMesh(new THREE.CylinderGeometry(0.5, 0.5, 1, 3, 1, true),
    new THREE.MeshStandardMaterial({ color: 0x625f52, roughness: 0.85 }), spanCount * wireHeights.length);
  materials.add(posts.material).add(wires.material);
  posts.name = 'paddock-fence-posts';
  wires.name = 'paddock-fence-wire';

  const instance = new THREE.Object3D();
  instance.scale.set(0.16, postHeight + 0.12, 0.16);
  let postIndex = 0;
  for (const [, { point: { x, z }, y }] of fencePosts) {
    instance.position.set(x, y + (postHeight - 0.12) / 2, z);
    instance.updateMatrix();
    posts.setMatrixAt(postIndex++, instance.matrix);
  }

  const direction = new THREE.Vector3();
  const up = new THREE.Vector3(0, 1, 0);
  let wireIndex = 0;
  for (const points of runs) {
    for (let i = 1; i < points.length; i++) {
      const a = points[i - 1]!;
      const b = points[i]!;
      const yA = elevations.get(pointKey(a))!.y;
      const yB = elevations.get(pointKey(b))!.y;
      direction.set(b.x - a.x, yB - yA, b.z - a.z);
      instance.scale.set(0.032, direction.length(), 0.032);
      instance.quaternion.setFromUnitVectors(up, direction.normalize());
      for (const height of wireHeights) {
        instance.position.set((a.x + b.x) / 2, (yA + yB) / 2 + height, (a.z + b.z) / 2);
        instance.updateMatrix();
        wires.setMatrixAt(wireIndex++, instance.matrix);
      }
    }
  }
  group.add(posts, wires);
}

export function renderPaddocks(
  mapGroup: THREE.Group,
  countryside: Countryside,
  grid: TerrainGrid,
  groundAt: TerrainSampler,
  grassTexture: THREE.Texture | null,
  resources: SurfaceResources,
  ditches?: FieldDitchPlan,
): void {
  const group = new THREE.Group();
  group.name = 'countryside-paddocks';
  const { paddocks, fences, farmAccess: { gates }, windbreaks } = countryside;
  if (paddocks.length > 0) renderFields(group, paddocks, grid, groundAt, resources, ditches);
  renderFences(group, fences, gates, groundAt, resources.materials);
  renderFarmGates(group, gates, groundAt, resources.materials);
  renderWindbreakVerges(group, windbreaks, grid, groundAt, grassTexture, resources.materials, ditches);
  renderWindbreakTrees(group, windbreaks, groundAt, resources.materials);
  mapGroup.add(group);
}

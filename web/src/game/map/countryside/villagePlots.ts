import * as THREE from 'three';
import type { Building, GameMap } from '../../../data/types';
import { landscapeRandom, riverSectionAt } from './landscape';
import { fitPaddockTriangles, type TerrainGrid, type Triangle } from './paddockDrape';
import type { Countryside, SurfaceResources, TerrainSampler, WorldPoint } from './types';

interface Lane {
  start: WorldPoint;
  dx: number;
  dz: number;
  width: number;
  road: number;
}

interface Patch {
  outline: WorldPoint[];
  color: number;
  rise?: number;
}

const gardenGreens = [0x8e965d, 0x929d62, 0x8a9767, 0x9b9b61];
const bedColors = [0x627949, 0x75834e, 0x929255];
const average = (a: WorldPoint, b: WorldPoint) => ({ x: (a.x + b.x) / 2, z: (a.z + b.z) / 2 });
const distance = (a: WorldPoint, b: WorldPoint) => Math.hypot(a.x - b.x, a.z - b.z);

function project({ x, z }: WorldPoint, { start, dx, dz }: Lane): WorldPoint {
  const t = THREE.MathUtils.clamp(((x - start.x) * dx + (z - start.z) * dz) / (dx * dx + dz * dz), 0, 1);
  return { x: start.x + t * dx, z: start.z + t * dz };
}

function insideBuilding(point: WorldPoint, building: Building, margin: number): boolean {
  const cos = Math.cos(building.rotation ?? 0);
  const sin = Math.sin(building.rotation ?? 0);
  const dx = point.x - building.x;
  const dz = point.z - building.z;
  return Math.abs(dx * cos - dz * sin) < building.width / 2 + margin
    && Math.abs(dx * sin + dz * cos) < building.depth / 2 + margin;
}

function surveyPlots(map: GameMap, { river }: Countryside) {
  const villages = new Set(map.settlements.filter(({ size }) => size === 'village' || size === 'town').map(({ id }) => id));
  const lanes = map.roads.flatMap(({ points, width }, road) => points.slice(1).flatMap((end, i): Lane[] => {
    const start = points[i]!;
    const dx = end.x - start.x;
    const dz = end.z - start.z;
    return dx || dz ? [{ start, dx, dz, width, road }] : [];
  }));
  const gardens: Patch[] = [];
  const paths: Patch[] = [];
  const beds: Patch[] = [];
  const trees: (WorldPoint & { height: number })[] = [];

  function dryLand({ x, z }: WorldPoint, margin: number) {
    if (Math.abs(x) + margin >= map.width / 2 || Math.abs(z) + margin >= map.height / 2) return false;
    const bank = riverSectionAt(river, z);
    return !bank || x < bank.west - margin || x > bank.east + margin;
  }

  for (const building of map.buildings) {
    if (!villages.has(building.settlementId ?? '') || building.category !== 'residential') continue;
    const cos = Math.cos(building.rotation ?? 0);
    const sin = Math.sin(building.rotation ?? 0);
    let frontage: { lane: Lane; point: WorldPoint; offset: number } | undefined;
    const nearbyLanes: Lane[] = [];
    for (const lane of lanes) {
      const point = project(building, lane);
      const offset = distance(point, building);
      if (offset > 54) continue;
      nearbyLanes.push(lane);
      // Prefer the street that shares the axis of the building's frontage.
      const aligned = Math.abs((lane.dx * cos - lane.dz * sin) / Math.hypot(lane.dx, lane.dz)) > 0.85;
      if (aligned && offset < (frontage?.offset ?? 40)) frontage = { lane, point, offset };
    }
    if (!frontage) continue;

    const random = (salt: number) => landscapeRandom(map.seed ^ salt, Math.round(building.x), Math.round(building.z));
    const facing = Math.sign((frontage.point.x - building.x) * sin + (frontage.point.z - building.z) * cos);
    if (facing === 0) continue;
    const pointAt = (across: number, toward: number) => ({
      x: building.x + across * cos + toward * facing * sin,
      z: building.z - across * sin + toward * facing * cos,
    });
    const halfDepth = building.depth / 2;
    const front = pointAt(0, halfDepth - 0.35);
    const roadPoint = project(front, frontage.lane);
    const remaining = distance(front, roadPoint);
    if (remaining < frontage.lane.width / 2 + 2) continue;
    const road = frontage.lane.road;
    const clearAt = (point: WorldPoint, margin = 1, connection = false) => dryLand(point, margin + 2)
      && !map.buildings.some(other => other !== building && insideBuilding(point, other, margin + 1))
      && !nearbyLanes.some(lane => !(connection && lane.road === road)
        && distance(point, project(point, lane)) < lane.width / 2 + margin);
    const clearOutline = (outline: WorldPoint[], connection = false) => outline.every((point, i) =>
      clearAt(point, 1, connection) && clearAt(average(point, outline[(i + 1) % outline.length]!), 1, connection));

    const dx = (roadPoint.x - front.x) / remaining;
    const dz = (roadPoint.z - front.z) / remaining;
    const driveLength = remaining - frontage.lane.width / 2 + 0.45;
    const pathAt = (along: number, across: number) => ({
      x: front.x + along * dx - across * dz,
      z: front.z + along * dz + across * dx,
    });
    const footpath = building.subtype === 'cottage';
    const halfWidth = footpath ? 0.86 : 1.43;
    const endWidth = halfWidth + (footpath ? 0.19 : 0.50);
    const drive = [pathAt(0, -halfWidth), pathAt(driveLength, -endWidth),
      pathAt(driveLength, endWidth), pathAt(0, halfWidth)];
    if (clearOutline(drive, true)) paths.push({ outline: drive, color: footpath ? 0xb9aa8a : 0xb1a08b });

    const side = building.width / 2 + 3.8 + random(31) * 1.6;
    const rear = -halfDepth - 10 - 6 * random(41);
    const apron = Math.min(halfDepth + 10, driveLength + halfDepth - 2);
    const garden = [pointAt(-side, apron - 2), pointAt(-side + 2, apron), pointAt(side - 2, apron),
      pointAt(side, apron - 2), pointAt(side, rear + 2), pointAt(side - 2, rear), pointAt(-side + 2, rear), pointAt(-side, rear + 2)];
    if (!clearOutline(garden)) continue;
    gardens.push({ outline: garden, color: gardenGreens[Math.floor(random(43) * gardenGreens.length)]! });

    const workingGarden = random(47);
    if (workingGarden < 0.38) {
      const start = rear + 2;
      const bed = (left: number, right: number, low: number, high: number) =>
        [pointAt(left, low), pointAt(right, low), pointAt(right, high), pointAt(left, high)];
      beds.push({ outline: bed(-5.2, 5.2, start, start + 6.8), color: 0x7c634b });
      for (const [i, color] of bedColors.entries()) {
        const low = start + 0.75 + i * 1.85;
        beds.push({ outline: bed(-4.3, 4.3, low, low + 1.05), color, rise: 0.065 });
      }
    } else if (workingGarden < 0.67) {
      for (const across of [-3.7, 3.7]) {
        const tree = pointAt(across, rear + 3.7);
        if (clearAt(tree, 3.1) && !insideBuilding(tree, building, 3.1)
          && trees.every(other => distance(tree, other) > 5.4)) {
          trees.push({ ...tree, height: 3.6 + 1.7 * random(51 + Math.sign(across)) });
        }
      }
    }
  }
  return { gardens, paths, beds, trees };
}

function renderPatches(
  group: THREE.Group, name: string, patches: Patch[], grid: TerrainGrid, groundAt: TerrainSampler,
  resources: SurfaceResources, offset: number, soften: boolean,
) {
  if (!patches.length) return;
  const positions = [];
  const colors = [];
  const tint = new THREE.Color();
  for (const { outline, color, rise = 0 } of patches) {
    const center = outline.reduce(({ x, z }, point) =>
      ({ x: x + point.x / outline.length, z: z + point.z / outline.length }), { x: 0, z: 0 });
    tint.setHex(color);
    for (const [i, a] of outline.entries()) {
      const b = outline[(i + 1) % outline.length]!;
      const cross = (point: WorldPoint) => (b.x - a.x) * (point.z - a.z) - (b.z - a.z) * (point.x - a.x);
      const span = cross(center);
      const triangle: Triangle = span > 0 ? [center, b, a] : [center, a, b];
      for (const part of fitPaddockTriangles([triangle], grid)) {
        for (const { x, z } of part) {
          const opacity = soften ? 0.78 * THREE.MathUtils.smoothstep(cross({ x, z }) / span, 0, 0.35) : 1;
          positions.push(x, groundAt(x, z) + offset + rise, z);
          colors.push(tint.r, tint.g, tint.b, opacity);
        }
      }
    }
  }
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute('position', new THREE.Float32BufferAttribute(positions, 3));
  geometry.setAttribute('color', new THREE.Float32BufferAttribute(colors, 4));
  geometry.computeVertexNormals();
  const material = new THREE.MeshStandardMaterial({
    vertexColors: true, roughness: 1, transparent: soften, depthWrite: !soften,
    polygonOffset: true, polygonOffsetFactor: -1, polygonOffsetUnits: -2,
  });
  resources.materials.add(material);
  const mesh = new THREE.Mesh(geometry, material);
  mesh.name = name;
  mesh.receiveShadow = true;
  mesh.raycast = () => {};
  group.add(mesh);
}

function renderFruitTrees(
  group: THREE.Group, trees: ReturnType<typeof surveyPlots>['trees'], groundAt: TerrainSampler, resources: SurfaceResources,
) {
  if (!trees.length) return;
  const bark = new THREE.MeshStandardMaterial({ color: 0x66543e, roughness: 1 });
  const foliage = new THREE.MeshStandardMaterial({ roughness: 1 });
  resources.materials.add(bark).add(foliage);
  const trunks = new THREE.InstancedMesh(new THREE.CylinderGeometry(0.14, 0.22, 1, 5), bark, trees.length);
  const crowns = new THREE.InstancedMesh(new THREE.IcosahedronGeometry(1, 1), foliage, trees.length);
  trunks.name = 'countryside-village-orchard-trunks';
  crowns.name = 'countryside-village-orchard-crowns';
  crowns.castShadow = true;
  crowns.receiveShadow = true;
  trunks.raycast = crowns.raycast = () => {};
  const colors = [0x657746, 0x78834c, 0x77844b];
  const instance = new THREE.Object3D();
  const color = new THREE.Color();
  for (const [i, { x, z, height }] of trees.entries()) {
    const ground = groundAt(x, z);
    instance.position.set(x, ground + height * 0.30, z);
    instance.scale.set(1, height * 0.65, 1);
    instance.updateMatrix();
    trunks.setMatrixAt(i, instance.matrix);

    instance.position.y = ground + height * 0.71;
    instance.scale.set(height * 0.41, height * 0.32, height * 0.37);
    instance.rotation.y = i * 2.4;
    instance.updateMatrix();
    crowns.setMatrixAt(i, instance.matrix);
    crowns.setColorAt(i, color.setHex(colors[i % colors.length]!));
  }
  group.add(trunks, crowns);
}

export function renderVillagePlots(
  group: THREE.Group, map: GameMap, countryside: Countryside, groundAt: TerrainSampler, resources: SurfaceResources,
): void {
  const { gardens, paths, beds, trees } = surveyPlots(map, countryside);
  const grid = { x: -map.width / 2, z: -map.height / 2, stepX: map.cellSize, stepZ: map.cellSize };
  renderPatches(group, 'countryside-village-gardens', gardens, grid, groundAt, resources, 0.055, true);
  renderPatches(group, 'countryside-village-paths', paths, grid, groundAt, resources, 0.115, false);
  renderPatches(group, 'countryside-village-kitchen-beds', beds, grid, groundAt, resources, 0.13, false);
  renderFruitTrees(group, trees, groundAt, resources);
}

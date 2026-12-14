import * as THREE from 'three';
import { mergeGeometries } from 'three/examples/jsm/utils/BufferGeometryUtils.js';
import type { GameMap } from '../../../data/types';
import { landscapeNoise, landscapeRandom } from './landscape';
import { surveyLandscapePlanting, type FallenTimber, type ForestFloor, type LandscapePlant } from './landscapePlanting';
import { COUNTRYSIDE_TEXTURE_SIZES } from './textureSizes';
import type { Countryside, SurfaceResources, TerrainSampler } from './types';

export function createCrownGeometry(distant = false) {
  // Bake the lobes into a single crown so each tree needs one foliage instance.
  const lobes = distant ? [{ x: 0, y: 0.67, z: 0, width: 0.95, height: 0.32, detail: 0, tint: 0.93 }] : [
    { x: 0, y: 0.64, z: 0, width: 0.83, height: 0.30, detail: 1, tint: 0.91 },
    { x: -0.37, y: 0.56, z: 0.16, width: 0.61, height: 0.23, detail: 0, tint: 0.76 },
    { x: 0.40, y: 0.67, z: -0.13, width: 0.59, height: 0.24, detail: 0, tint: 0.85 },
    { x: -0.11, y: 0.83, z: -0.26, width: 0.46, height: 0.17, detail: 0, tint: 1 },
  ];
  const pieces = lobes.map(({ x, y, z, width, height, detail, tint }, lobe) => {
    const geometry = new THREE.IcosahedronGeometry(1, detail);
    const positions = geometry.getAttribute('position');
    const normals = geometry.getAttribute('normal');
    const tones = new Float32Array(positions.count * 3);
    for (let i = 0; i < positions.count; i++) {
      const a = positions.getX(i);
      const b = positions.getY(i);
      const c = positions.getZ(i);
      const curl = Math.sin(a * 6.4 + c * 8.1 + lobe * 3.1) * Math.cos(b * 8.2 - a * 4.9);
      if (!distant) {
        const lift = 1 + curl * 0.12;
        positions.setXYZ(i, a * lift, b * lift, c * lift);
      }
      normals.setXYZ(i, a, b, c);
      tones.fill(tint * (0.86 + 0.12 * (b + 1) / 2 + curl * 0.08), i * 3, i * 3 + 3);
    }
    geometry.setAttribute('color', new THREE.BufferAttribute(tones, 3));
    return geometry.scale(width, height, width * 0.87).translate(x, y, z);
  });
  const crown = mergeGeometries(pieces)!;
  pieces.forEach(piece => piece.dispose());
  return crown;
}

export function createCanopyDetail(seed: number, size: number) {
  const referenceSize = COUNTRYSIDE_TEXTURE_SIZES.high.canopy;
  const step = referenceSize / size;
  const fineDetail = step === 1;
  const pixels = new Uint8Array(size * size * 4);
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const sampleX = (x + 0.5) * step - 0.5;
      const sampleY = (y + 0.5) * step - 0.5;
      const clump = landscapeNoise(seed ^ 0xf92db, sampleX, sampleY, 16, referenceSize / 16);
      const leaf = fineDetail ? landscapeNoise(seed ^ 0x3af921, sampleX, sampleY, 4, referenceSize / 4) : 0.5;
      const gap = 1 - THREE.MathUtils.smoothstep(clump * 0.37 + leaf * 0.63, 0.27, 0.55);
      const grain = fineDetail ? landscapeRandom(seed, x, y) : 0.5;
      const light = Math.round(214 + 26 * leaf + 12 * grain - 46 * gap);
      const offset = (y * size + x) * 4;
      pixels[offset] = light;
      pixels[offset + 1] = light;
      pixels[offset + 2] = light;
      pixels[offset + 3] = 255;
    }
  }
  const texture = new THREE.DataTexture(pixels, size, size);
  texture.name = 'countryside-canopy-leaf-grain';
  texture.colorSpace = THREE.SRGBColorSpace;
  texture.wrapS = texture.wrapT = THREE.RepeatWrapping;
  texture.generateMipmaps = true;
  texture.minFilter = THREE.LinearMipmapLinearFilter;
  texture.magFilter = THREE.LinearFilter;
  texture.needsUpdate = true;
  return texture;
}

export function createReedGeometry() {
  const positions: number[] = [];
  const colors: number[] = [];
  for (let blade = 0; blade < 12; blade++) {
    const angle = blade * 2.39996;
    const x = Math.cos(angle);
    const z = Math.sin(angle);
    const reach = 0.31 + (blade % 5) * 0.13;
    const height = 0.65 + (blade % 4) * 0.115;
    const halfWidth = 0.032 + (blade % 3) * 0.013;
    positions.push(x * reach * 0.38, -0.05, z * reach * 0.38,
      x * reach * 0.69 - z * halfWidth, height * 0.58, z * reach * 0.69 + x * halfWidth,
      x * reach * 0.69 + z * halfWidth, height * 0.58, z * reach * 0.69 - x * halfWidth,
      x * reach * 0.69 - z * halfWidth, height * 0.58, z * reach * 0.69 + x * halfWidth,
      x * reach, height, z * reach,
      x * reach * 0.69 + z * halfWidth, height * 0.58, z * reach * 0.69 - x * halfWidth);
    for (const light of [0.52, 0.74, 0.76, 0.74, 1, 0.76]) colors.push(light, light, light);
  }
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute('position', new THREE.Float32BufferAttribute(positions, 3));
  geometry.setAttribute('color', new THREE.Float32BufferAttribute(colors, 3));
  geometry.computeVertexNormals();
  return geometry;
}

export function createBrackenGeometry() {
  const positions: number[] = [];
  const colors: number[] = [];
  type Point = [number, number, number];
  function leaflet(base: Point, outer: Point, tip: Point, shade: number) {
    positions.push(...base, ...outer, ...tip);
    colors.push(shade * 0.77, shade * 0.83, shade * 0.68, shade, shade, shade * 0.91,
      shade * 0.92, shade, shade * 0.85);
  }
  for (let frond = 0; frond < 6; frond++) {
    const angle = frond * 2.39996;
    const dx = Math.cos(angle);
    const dz = Math.sin(angle);
    const length = 0.67 + (frond % 4) * 0.105;
    const lift = 0.59 + (frond % 3) * 0.20;
    const point = (along: number, across: number): Point => [
      dx * along * length - dz * across,
      Math.sin(along * 2.27) * lift - Math.abs(across) * 0.19,
      dz * along * length + dx * across,
    ];
    for (let pair = 0; pair < 5; pair++) {
      const along = 0.20 + pair * 0.137;
      const spread = (0.215 - pair * 0.031) * length;
      const base = point(along, 0);
      const tip = point(along + 0.18, 0);
      const tint = 0.75 + pair * 0.042 + frond % 2 * 0.07;
      leaflet(base, point(along + 0.095, spread), tip, tint);
      leaflet(tip, point(along + 0.087, -spread), base, tint * 0.92);
    }
    // The central rib links the first pair of leaflets to the ground.
    leaflet(point(0, 0), point(0.22, -0.022), point(0.24, 0.019), 0.65);
  }
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute('position', new THREE.Float32BufferAttribute(positions, 3));
  geometry.setAttribute('color', new THREE.Float32BufferAttribute(colors, 3));
  geometry.computeVertexNormals();
  return geometry;
}

function createFallenTimberGeometry() {
  const bark = new THREE.Color(0x574735);
  const moss = new THREE.Color(0x626344);
  const brokenWood = new THREE.Color(0xb39b68);
  const tint = new THREE.Color();
  const trunk = new THREE.CylinderGeometry(0.66, 1, 1, 9, 3);
  const positions = trunk.getAttribute('position');
  const normals = trunk.getAttribute('normal');
  const colors = new Float32Array(positions.count * 3);
  for (let i = 0; i < positions.count; i++) {
    if (Math.abs(normals.getY(i)) > 0.95) {
      const rim = Math.hypot(positions.getX(i), positions.getZ(i));
      tint.copy(brokenWood).multiplyScalar(1 - rim * 0.36);
    } else {
      const upperFace = (1 - normals.getZ(i)) / 2;
      tint.copy(bark).lerp(moss, upperFace * (0.52 + 0.41 * Math.sin(positions.getY(i) * 9) ** 2));
      tint.multiplyScalar(0.76 + 0.24 * Math.cos(positions.getX(i) * 13) ** 2);
    }
    tint.toArray(colors, i * 3);
  }
  trunk.setAttribute('color', new THREE.BufferAttribute(colors, 3));
  return trunk.rotateX(Math.PI / 2).translate(0, 0, 0.5);
}

function chunkPlants(plants: LandscapePlant[]) {
  const chunks = new Map<string, { x: number; z: number; plants: LandscapePlant[] }>();
  const size = 800;
  for (const plant of plants) {
    const column = Math.floor(plant.x / size);
    const row = Math.floor(plant.z / size);
    const key = `${column},${row}`;
    const chunk = chunks.get(key);
    if (chunk) chunk.plants.push(plant);
    else chunks.set(key, { x: (column + 0.5) * size, z: (row + 0.5) * size, plants: [plant] });
  }
  return chunks.values();
}

function plantInstances(
  plants: LandscapePlant[],
  geometry: THREE.BufferGeometry,
  material: THREE.MeshStandardMaterial,
  name: string,
  colors: readonly [number, number],
  offsetX: number,
  offsetZ: number,
  trunk = false,
) {
  const mesh = new THREE.InstancedMesh(geometry, material, plants.length);
  mesh.name = name;
  mesh.castShadow = name === 'countryside-woodland-crowns' || name === 'countryside-woodland-saplings';
  mesh.receiveShadow = true;
  mesh.raycast = () => {};
  const dark = new THREE.Color(colors[0]);
  const light = new THREE.Color(colors[1]);
  const tint = new THREE.Color();
  const transform = new THREE.Object3D();
  for (const [index, { x, z, elevation, height, radius, yaw, color }] of plants.entries()) {
    transform.rotation.y = yaw;
    if (trunk) {
      transform.position.set(x - offsetX, elevation + height * 0.28 - 0.14, z - offsetZ);
      transform.scale.set(radius * 0.089, height * 0.58, radius * 0.089);
    } else {
      transform.position.set(x - offsetX, elevation, z - offsetZ);
      transform.scale.set(radius, height, radius);
    }
    transform.updateMatrix();
    mesh.setMatrixAt(index, transform.matrix);
    mesh.setColorAt(index, tint.copy(dark).lerp(light, color));
  }
  mesh.computeBoundingSphere();
  return mesh;
}

function renderWoodland(group: THREE.Group, trees: LandscapePlant[], materials: Set<THREE.Material>, detail: THREE.Texture) {
  const geometry = createCrownGeometry();
  const distant = createCrownGeometry(true);
  const trunk = new THREE.CylinderGeometry(0.65, 1, 1, 5);
  const canopy = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 1, map: detail, bumpMap: detail, bumpScale: 0.17 });
  const bark = new THREE.MeshStandardMaterial({ roughness: 1 });
  const greens = [0x302e26, 0x746043] as const;
  materials.add(canopy).add(bark);

  for (const { x, z, plants } of chunkPlants(trees)) {
    const lod = new THREE.LOD();
    lod.position.set(x, 0, z);
    const near = new THREE.Group();
    near.add(plantInstances(plants, geometry, canopy, 'countryside-woodland-crowns', greens, x, z));
    near.add(plantInstances(plants, trunk, bark, 'countryside-woodland-trunks', [0x55483e, 0x75654f], x, z, true));
    lod.addLevel(near, 0);
    const silhouettes = plants.filter((_, index) => index % 4 === 0);
    lod.addLevel(plantInstances(silhouettes, distant, canopy, 'countryside-distant-woodland', greens, x, z), 1350, 0.1);
    group.add(lod);
  }
}

function timberInstances(logs: FallenTimber[], geometry: THREE.BufferGeometry, material: THREE.MeshStandardMaterial,
  x: number, z: number) {
  const mesh = new THREE.InstancedMesh(geometry, material, logs.length);
  mesh.name = 'countryside-woodland-deadwood';
  mesh.castShadow = true;
  mesh.receiveShadow = true;
  mesh.raycast = () => {};
  const instance = new THREE.Object3D();
  const tip = new THREE.Vector3();
  const tint = new THREE.Color();
  for (const [index, { start, end, startY, endY, radius, color }] of logs.entries()) {
    instance.position.set(start.x - x, startY, start.z - z);
    tip.set(end.x - x, endY, end.z - z);
    instance.scale.set(radius, radius, instance.position.distanceTo(tip));
    instance.lookAt(tip);
    instance.updateMatrix();
    mesh.setMatrixAt(index, instance.matrix);
    mesh.setColorAt(index, tint.setScalar(0.72 + color * 0.44));
  }
  mesh.computeBoundingSphere();
  return mesh;
}

function renderForestFloor(group: THREE.Group, floor: ForestFloor, groundAt: TerrainSampler,
  materials: Set<THREE.Material>, detailMap: THREE.Texture | null) {
  const size = 400;
  const patches = new Map<string, ForestFloor & { x: number; z: number }>();
  function patchAt(x: number, z: number) {
    const column = Math.floor(x / size);
    const row = Math.floor(z / size);
    const key = `${column},${row}`;
    let patch = patches.get(key);
    if (!patch) {
      patch = { x: (column + 0.5) * size, z: (row + 0.5) * size, ferns: [], saplings: [], deadwood: [] };
      patches.set(key, patch);
    }
    return patch;
  }
  for (const plant of floor.ferns) patchAt(plant.x, plant.z).ferns.push(plant);
  for (const plant of floor.saplings) patchAt(plant.x, plant.z).saplings.push(plant);
  for (const log of floor.deadwood) patchAt(log.start.x, log.start.z).deadwood.push(log);
  if (!patches.size) return;

  const leaves = new THREE.MeshStandardMaterial({ vertexColors: true, side: THREE.DoubleSide, roughness: 1 });
  const canopy = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 1, map: detailMap, bumpMap: detailMap, bumpScale: 0.09 });
  const timber = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 1 });
  const bark = new THREE.MeshStandardMaterial({ roughness: 1 });
  materials.add(leaves).add(canopy).add(timber).add(bark);
  const fernGeometry = createBrackenGeometry();
  const crownGeometry = createCrownGeometry(true);
  const stemGeometry = new THREE.CylinderGeometry(0.50, 1, 1, 5);
  const logGeometry = createFallenTimberGeometry();
  // These batches share geometry once across all visible tiles. Empty sets never reach the scene.
  if (!floor.ferns.length) fernGeometry.dispose();
  if (!floor.saplings.length) {
    crownGeometry.dispose();
    stemGeometry.dispose();
  }
  if (!floor.deadwood.length) logGeometry.dispose();

  for (const { x, z, ferns, saplings, deadwood } of patches.values()) {
    const lod = new THREE.LOD();
    lod.position.set(x, groundAt(x, z), z);
    const detail = new THREE.Group();
    detail.position.y = -lod.position.y;
    if (ferns.length) {
      detail.add(plantInstances(ferns, fernGeometry, leaves, 'countryside-woodland-ferns', [0x3c3d2b, 0x8a7944], x, z));
    }
    if (saplings.length) {
      detail.add(plantInstances(saplings, crownGeometry, canopy, 'countryside-woodland-saplings', [0x44402f, 0x7a6745], x, z));
      detail.add(plantInstances(saplings, stemGeometry, bark, 'countryside-woodland-sapling-stems', [0x655943, 0x8b8065], x, z, true));
    }
    if (deadwood.length) detail.add(timberInstances(deadwood, logGeometry, timber, x, z));
    lod.addLevel(detail, 0);
    lod.addLevel(new THREE.Group(), 520, 0.12);
    group.add(lod);
  }
}

function renderBankPlants(group: THREE.Group, plants: LandscapePlant[], geometry: THREE.BufferGeometry,
  material: THREE.MeshStandardMaterial, name: string, colors: readonly [number, number]) {
  for (const { plants: patch } of chunkPlants(plants)) {
    group.add(plantInstances(patch, geometry, material, name, colors, 0, 0));
  }
}

export function renderLandscapePlanting(
  mapGroup: THREE.Group,
  map: GameMap,
  countryside: Countryside,
  groundAt: TerrainSampler,
  { materials, textures }: SurfaceResources,
  textureSize: number,
) {
  const { trees, reeds, shrubs, floor } = surveyLandscapePlanting(map, countryside, groundAt);
  const group = new THREE.Group();
  group.name = 'countryside-vegetation';
  const detail = trees.length || floor.saplings.length ? createCanopyDetail(map.seed, textureSize) : null;
  if (detail) textures.add(detail);
  if (trees.length && detail) renderWoodland(group, trees, materials, detail);
  renderForestFloor(group, floor, groundAt, materials, detail);
  if (shrubs.length) {
    const canopy = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 1 });
    materials.add(canopy);
    renderBankPlants(group, shrubs, createCrownGeometry(), canopy, 'countryside-bank-shrubs', [0x333931, 0x665f43]);
  }
  if (reeds.length) {
    const grass = new THREE.MeshStandardMaterial({ vertexColors: true, side: THREE.DoubleSide, roughness: 1 });
    materials.add(grass);
    renderBankPlants(group, reeds, createReedGeometry(), grass, 'countryside-bank-reeds', [0x565339, 0x9b794f]);
  }
  if (group.children.length) mapGroup.add(group);
}

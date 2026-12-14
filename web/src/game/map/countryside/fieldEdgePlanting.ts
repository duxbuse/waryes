import * as THREE from 'three';
import { mergeGeometries } from 'three/examples/jsm/utils/BufferGeometryUtils.js';
import type { GameMap } from '../../../data/types';
import { landscapeNoise, landscapeRandom, riverSectionAt } from './landscape';
import type { LandscapePlant } from './landscapePlanting';
import { COUNTRYSIDE_TEXTURE_SIZES } from './textureSizes';
import type { Countryside, SurfaceResources, TerrainSampler, WorldPoint } from './types';

type FieldEdgeMap = Pick<GameMap, 'seed' | 'width' | 'height' | 'roads' | 'bridges' | 'buildings'>;
type DitchClearance = (x: number, z: number, margin?: number) => boolean;

interface Barrier {
  x: number;
  z: number;
  dx: number;
  dz: number;
  lengthSquared: number;
  clearance: number;
  plant: 'both' | 'hedge';
}

function plantingClearance(map: FieldEdgeMap, countryside: Countryside) {
  const tileSize = 96;
  const index = new Map<string, Barrier[]>();
  const tile = (value: number) => Math.floor(value / tileSize);
  function protect(start: WorldPoint, end: WorldPoint, clearance: number, plant: Barrier['plant'] = 'both') {
    const dx = end.x - start.x;
    const dz = end.z - start.z;
    const barrier = { ...start, dx, dz, lengthSquared: dx * dx + dz * dz, clearance, plant };
    const reach = clearance + 2.2;
    for (let i = tile(Math.min(start.x, end.x) - reach); i <= tile(Math.max(start.x, end.x) + reach); i++) {
      for (let j = tile(Math.min(start.z, end.z) - reach); j <= tile(Math.max(start.z, end.z) + reach); j++) {
        const key = `${i},${j}`;
        const nearby = index.get(key);
        if (nearby) nearby.push(barrier);
        else index.set(key, [barrier]);
      }
    }
  }

  for (const road of [...map.roads, ...countryside.farmAccess.tracks]) {
    for (let i = 1; i < road.points.length; i++) protect(road.points[i - 1]!, road.points[i]!, road.width / 2 + 0.8);
  }
  for (const { x, z, angle, length, width } of map.bridges) {
    const dx = Math.cos(angle) * length / 2;
    const dz = Math.sin(angle) * length / 2;
    protect({ x: x - dx, z: z - dz }, { x: x + dx, z: z + dz }, width / 2 + 2);
  }
  for (const gate of countryside.farmAccess.gates) protect(gate.start, gate.end, 3.4);
  for (const building of map.buildings) protect(building, building, Math.hypot(building.width, building.depth) / 2 + 2);
  for (const windbreak of countryside.windbreaks) {
    protect(windbreak.start, windbreak.end, 2.3, 'hedge');
    for (const tree of windbreak.trees) protect(tree, tree, 1.05);
  }

  return (x: number, z: number, radius: number, hedge: boolean) => {
    if (Math.abs(x) + radius >= map.width / 2 || Math.abs(z) + radius >= map.height / 2) return false;
    const river = riverSectionAt(countryside.river, z);
    if (river && x + radius > river.west - 1.5 && x - radius < river.east + 1.5) return false;
    const nearby = index.get(`${tile(x)},${tile(z)}`);
    return !nearby?.some(({ x: ax, z: az, dx, dz, lengthSquared, clearance, plant }) => {
      if (!hedge && plant === 'hedge') return false;
      const t = Math.max(0, Math.min(1, ((x - ax) * dx + (z - az) * dz) / (lengthSquared || 1)));
      return (x - ax - t * dx) ** 2 + (z - az - t * dz) ** 2 < (clearance + radius) ** 2;
    });
  };
}

export function surveyFieldEdgePlanting(
  map: FieldEdgeMap, countryside: Countryside, groundAt: TerrainSampler, inDitch?: DitchClearance,
) {
  const hedges: LandscapePlant[] = [];
  const roughGrass: LandscapePlant[] = [];
  const reserve = plantingClearance(map, countryside);

  for (const { start, end } of countryside.fences) {
    const span = Math.hypot(end.x - start.x, end.z - start.z);
    if (span < 4) continue;
    const dx = (end.x - start.x) / span;
    const dz = (end.z - start.z) / span;
    const heading = -Math.atan2(dz, dx);
    // Separate stretches of hedge from open post-and-wire boundaries.
    let along = 1.7;
    while (along < span - 1.5) {
      const cx = start.x + along * dx;
      const cz = start.z + along * dz;
      const random = (salt: number) => landscapeRandom(map.seed ^ salt, Math.round(cx * 2), Math.round(cz * 2));
      along += 1.38 + random(0xa91) * 0.78;
      const stand = landscapeNoise(map.seed ^ 0x72eaf1, cx, cz, 110);
      const fringe = landscapeNoise(map.seed ^ 0x515d39, cx, cz, 22);
      if (stand * 0.77 + fringe * 0.23 < 0.51) continue;
      if (random(0x17d) < 0.035) continue;
      const sway = (fringe - 0.5) * 1.3 + (random(0x9c3) - 0.5) * 0.35;
      const alongVariation = (random(0x20f) - 0.5) * 0.58;
      const x = cx - sway * dz + alongVariation * dx;
      const z = cz + sway * dx + alongVariation * dz;
      const radius = 0.95 + 0.38 * fringe + 0.32 * random(0x495);
      const height = 0.68 + 0.96 * fringe + 0.9 * random(0x50d);
      if (reserve(x, z, radius * 1.24, true)) {
        hedges.push({ x, z, elevation: groundAt(x, z), radius, height,
          yaw: heading + (random(0x611) - 0.5) * 0.3, color: stand * 0.56 + random(0x629) * 0.44 });
      }
    }

    // Tussocks collect where mowing stops, often patchier than the hedge itself.
    for (let along = 1.2; along < span - 0.8; along += 4.6) {
      const cx = start.x + along * dx;
      const cz = start.z + along * dz;
      for (const side of [-1, 1]) {
        const random = (salt: number) => landscapeRandom(map.seed ^ salt ^ side, Math.round(cx * 3), Math.round(cz * 3));
        const patch = landscapeNoise(map.seed ^ 0x158f7f, cx + side * 4.8, cz - side * 3.2, 18);
        if (random(0x733) > 0.15 + patch * 0.75) continue;
        const offset = side * (0.95 + 3.45 * random(0x8ad));
        const stagger = (random(0x8ef) - 0.5) * 2.65;
        const direction = random(0xbc9) * Math.PI * 2;
        const blades = 3 + Math.floor(random(0x2205) * 3);
        for (let i = 0; i < blades; i++) {
          const face = direction + i * 2.39996;
          const spread = 0.08 + 1.09 * random(0x835 + i * 13);
          const x = cx - offset * dz + stagger * dx + Math.cos(face) * spread;
          const z = cz + offset * dx + stagger * dz + Math.sin(face) * spread;
          const radius = 0.41 + 0.57 * random(0x953 + i * 13);
          if (!reserve(x, z, radius, false) || inDitch?.(x, z, radius)) continue;
          roughGrass.push({ x, z, elevation: groundAt(x, z), radius,
            height: 0.34 + 0.65 * random(0xaa9 + i * 13), yaw: face + (random(0xab7 + i * 13) - 0.5),
            color: 0.35 * patch + 0.65 * random(0xcdd + i * 13) });
        }
      }
    }
  }
  return { hedges, roughGrass };
}

function hedgeCrown(distant = false) {
  const lobes = distant ? [[0, 0.46, 0, 1.04, 0.54, 0.64]] : [
    [-0.37, 0.31, -0.04, 0.73, 0.43, 0.62],
    [0.42, 0.40, 0.11, 0.67, 0.52, 0.60],
    [-0.16, 0.61, 0.19, 0.61, 0.42, 0.49],
    [0.22, 0.33, -0.33, 0.64, 0.40, 0.48],
  ];
  const pieces = lobes.map(([x, y, z, dx, dy, dz], side) => {
    const geometry = new THREE.IcosahedronGeometry(1, distant ? 0 : side === 1 ? 1 : 0);
    const points = geometry.getAttribute('position');
    const normals = geometry.getAttribute('normal');
    const colors = new Float32Array(points.count * 3);
    for (let index = 0; index < points.count; index++) {
      const px = points.getX(index);
      const py = points.getY(index);
      const pz = points.getZ(index);
      const shape = Math.sin(px * 9.3 + py * 10.4 + pz * 17.3 + side * 7.7);
      const irregularity = 1 + shape * 0.12;
      points.setXYZ(index, px * irregularity, py * irregularity, pz * irregularity);
      normals.setXYZ(index, px, py, pz);
      const light = 0.9 + 0.12 * py + 0.07 * shape;
      colors.fill(light, index * 3, index * 3 + 3);
    }
    geometry.setAttribute('color', new THREE.BufferAttribute(colors, 3));
    return geometry.scale(dx!, dy!, dz!).translate(x!, y!, z!);
  });
  const geometry = mergeGeometries(pieces)!;
  pieces.forEach(piece => piece.dispose());
  return geometry;
}

function hedgeLeafDetail(size: number) {
  const referenceSize = COUNTRYSIDE_TEXTURE_SIZES.high.hedge;
  const step = referenceSize / size;
  const fineDetail = step === 1;
  const pixels = new Uint8Array(size * size * 4);
  const random = (a: number, b: number) => landscapeRandom(0xc7e915, a, b);
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const sampleX = (x + 0.5) * step - 0.5;
      const sampleY = (y + 0.5) * step - 0.5;
      const mottles = landscapeNoise(0x5a9ca, sampleX, sampleY, 8, referenceSize / 8);
      const brightness = 187 + 25 * mottles + 9 * (fineDetail ? random(x, y) : 0.5);
      pixels.set([brightness, brightness, brightness, 255], (x + y * size) * 4);
    }
  }

  const leafCount = fineDetail ? 185 : 0;
  for (let leaf = 0; leaf < leafCount; leaf++) {
    const x = Math.floor(random(leaf, 11) * size);
    const y = Math.floor(random(leaf, 13) * size);
    const angle = random(leaf, 23) * Math.PI * 2;
    const cos = Math.cos(angle);
    const sin = Math.sin(angle);
    const length = 1.3 + 2.4 * random(leaf, 31);
    const width = 0.7 + 1.0 * random(leaf, 47);
    const leafTone = 159 + random(leaf, 59) * 89;
    const bounds = Math.ceil(length);
    for (let dz = -bounds; dz <= bounds; dz++) {
      for (let dx = -bounds; dx <= bounds; dx++) {
        const u = (dx * cos + dz * sin) / length;
        const v = (dz * cos - dx * sin) / width;
        const opacity = 1 - THREE.MathUtils.smoothstep(u * u + v * v, 0.22, 1);
        const p = (THREE.MathUtils.euclideanModulo(x + dx, size)
          + THREE.MathUtils.euclideanModulo(y + dz, size) * size) * 4;
        const value = THREE.MathUtils.lerp(pixels[p]!, leafTone + 5 * v, opacity);
        pixels.set([value, value, value, 255], p);
      }
    }
  }
  const texture = new THREE.DataTexture(pixels, size, size);
  texture.name = 'hedgerow leaf texture';
  texture.colorSpace = THREE.SRGBColorSpace;
  texture.wrapS = texture.wrapT = THREE.RepeatWrapping;
  texture.magFilter = THREE.LinearFilter;
  texture.minFilter = THREE.LinearMipmapLinearFilter;
  texture.anisotropy = 4;
  texture.generateMipmaps = true;
  texture.needsUpdate = true;
  return texture;
}

function grassTuft() {
  const geometry = new THREE.BufferGeometry();
  const positions: number[] = [];
  const colors: number[] = [];
  for (let index = 0; index < 12; index++) {
    const angle = index * 2.39996323;
    const dx = Math.cos(angle);
    const dz = Math.sin(angle);
    const reach = 0.36 + (index % 5) * 0.14;
    const height = 0.53 + (index % 7) * 0.081;
    const bladeWidth = 0.031 + (index % 4) * 0.014;
    const middle = reach * 0.52;
    const base = [dx * reach * 0.19, -0.055, dz * reach * 0.19];
    const a = [dx * middle - dz * bladeWidth, height * 0.61, dz * middle + dx * bladeWidth];
    const b = [dx * middle + dz * bladeWidth, height * 0.61, dz * middle - dx * bladeWidth];
    const tip = [dx * reach, height, dz * reach];
    positions.push(...base, ...a, ...b, ...a, ...tip, ...b);
    for (const light of [0.54, 0.88, 0.88, 0.89, 1.1, 0.89]) {
      colors.push(light, light * 0.96, light * (index < 8 ? 0.77 : 0.61));
    }
  }
  geometry.setAttribute('position', new THREE.Float32BufferAttribute(positions, 3));
  geometry.setAttribute('color', new THREE.Float32BufferAttribute(colors, 3));
  geometry.computeVertexNormals();
  return geometry;
}

function plantMesh(plants: LandscapePlant[], geometry: THREE.BufferGeometry, material: THREE.MeshStandardMaterial,
  name: string, origin: THREE.Vector3, colors: readonly [number, number], castsShadow = false) {
  const mesh = new THREE.InstancedMesh(geometry, material, plants.length);
  mesh.name = name;
  mesh.raycast = () => {};
  mesh.castShadow = castsShadow;
  mesh.receiveShadow = true;
  const transform = new THREE.Object3D();
  const dark = new THREE.Color(colors[0]);
  const light = new THREE.Color(colors[1]);
  const tint = new THREE.Color();
  for (const [index, plant] of plants.entries()) {
    transform.rotation.y = plant.yaw;
    transform.position.set(plant.x - origin.x, plant.elevation - origin.y, plant.z - origin.z);
    transform.scale.set(plant.radius, plant.height, plant.radius);
    transform.updateMatrix();
    mesh.setMatrixAt(index, transform.matrix);
    mesh.setColorAt(index, tint.copy(dark).lerp(light, plant.color));
  }
  mesh.computeBoundingSphere();
  return mesh;
}

export function renderFieldEdgePlanting(
  mapGroup: THREE.Group, map: FieldEdgeMap, countryside: Countryside, groundAt: TerrainSampler,
  resources: SurfaceResources, textureSize: number, inDitch?: DitchClearance,
) {
  const { hedges, roughGrass } = surveyFieldEdgePlanting(map, countryside, groundAt, inDitch);
  if (!hedges.length && !roughGrass.length) return;

  const group = new THREE.Group();
  group.name = 'countryside-field-margins';
  const chunkSize = 340;
  const chunks = new Map<string, { point: WorldPoint; hedges: LandscapePlant[]; grass: LandscapePlant[] }>();
  function add(plant: LandscapePlant, type: 'hedges' | 'grass') {
    const i = Math.floor(plant.x / chunkSize);
    const j = Math.floor(plant.z / chunkSize);
    const key = `${i},${j}`;
    const chunk = chunks.get(key) ?? {
      point: { x: (i + 0.5) * chunkSize, z: (j + 0.5) * chunkSize }, hedges: [], grass: [],
    };
    chunk[type].push(plant);
    chunks.set(key, chunk);
  }
  hedges.forEach(plant => add(plant, 'hedges'));
  roughGrass.forEach(plant => add(plant, 'grass'));

  const leafTexture = hedges.length ? hedgeLeafDetail(textureSize) : null;
  const foliage = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.94,
    map: leafTexture, bumpMap: leafTexture, bumpScale: 0.093 });
  const distantFoliage = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 1 });
  const blades = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 1, side: THREE.DoubleSide });
  resources.materials.add(foliage).add(distantFoliage).add(blades);
  if (leafTexture) resources.textures.add(leafTexture);
  const crown = hedges.length ? hedgeCrown() : undefined;
  const farCrown = hedges.length ? hedgeCrown(true) : undefined;
  const tuft = roughGrass.length ? grassTuft() : undefined;

  for (const { point, hedges: edge, grass } of chunks.values()) {
    const lod = new THREE.LOD();
    lod.position.set(point.x, groundAt(point.x, point.z), point.z);
    const near = new THREE.Group();
    const middle = new THREE.Group();
    if (edge.length && crown && farCrown) {
      const colors = [0x46653d, 0x93a65d] as const;
      near.add(plantMesh(edge, crown, foliage, 'countryside-paddock-hedges', lod.position, colors, true));
      middle.add(plantMesh(edge, farCrown, distantFoliage, 'countryside-paddock-hedge-silhouettes', lod.position, colors, true));
    }
    if (grass.length && tuft) near.add(plantMesh(grass, tuft, blades, 'countryside-paddock-rough-grass', lod.position, [0x688846, 0xc4af76]));
    lod.addLevel(near, 0);
    lod.addLevel(middle, 430, 0.1);
    lod.addLevel(new THREE.Group(), 1250, 0.1);
    group.add(lod);
  }
  mapGroup.add(group);
}

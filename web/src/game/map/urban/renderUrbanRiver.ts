import { sceneryScale } from '../sceneryScale';
import * as THREE from 'three';
import type { Bridge, GameMap, UrbanRiver } from '../../../data/types';
import type { TextureTier } from '../../textures/textureManifest';
import type { SurfaceResources, TerrainSampler } from '../countryside/types';
import { cutSurfaceOpenings } from '../cutSurfaceOpenings';
import { createUrbanTexture, type Point3, UrbanGeometry } from './urbanGeometry';

const WATER_COLUMNS = 5;
const WALKWAY_STEP = 4;
// The quay road begins 3.6 meters inland. Leave a margin for its bends.
const QUAY_FRONTAGE = 3.35;

function addWater(group: THREE.Group, river: UrbanRiver, material: THREE.ShaderMaterial): void {
  const positions = new Float32Array(river.sections.length * WATER_COLUMNS * 3);
  const shoreDistances = new Float32Array(river.sections.length * WATER_COLUMNS);
  const indices: number[] = [];

  for (const [row, {x, north, south}] of river.sections.entries()) {
    for (let column = 0; column < WATER_COLUMNS; column++) {
      const index = row * WATER_COLUMNS + column;
      const fraction = column / (WATER_COLUMNS - 1);
      positions.set([x, river.stage, THREE.MathUtils.lerp(north, south, fraction)], index * 3);
      shoreDistances[index] = (south - north) * (river.kind === 'coast' ? 1 - fraction : Math.min(fraction, 1 - fraction));
      if (row === 0 || column === 0) continue;
      const previous = index - WATER_COLUMNS;
      indices.push(previous - 1, previous, index - 1, index - 1, previous, index);
    }
  }

  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute('position', new THREE.BufferAttribute(positions, 3));
  geometry.setAttribute('shoreDistance', new THREE.BufferAttribute(shoreDistances, 1));
  geometry.setIndex(indices);
  geometry.computeVertexNormals();
  const water = new THREE.Mesh(geometry, material);
  water.name = 'urban-river-surface';
  water.renderOrder = 2;
  water.receiveShadow = true;
  group.add(water);
}

function createBridgeDeckCut(bridges: readonly Bridge[]) {
  const decks = bridges.map(({ x, z, angle, length, width }) => {
    const dx = Math.cos(angle);
    const dz = Math.sin(angle);
    const halfLength = length / 2;
    const halfWidth = width / 2;
    const radiusX = Math.abs(dx) * halfLength + Math.abs(dz) * halfWidth;
    const radiusZ = Math.abs(dz) * halfLength + Math.abs(dx) * halfWidth;
    return { x, z, dx, dz, halfLength, halfWidth, radiusX, radiusZ };
  });
  return (geometry: THREE.BufferGeometry) => {
    if (!decks.length) return;
    cutSurfaceOpenings(geometry, (minX, minZ, maxX, maxZ) => decks.filter(({ x, z, radiusX, radiusZ }) =>
      x - radiusX < maxX && x + radiusX > minX && z - radiusZ < maxZ && z + radiusZ > minZ),
    ({ x, z }, deck, edge) => {
      const along = (x - deck.x) * deck.dx + (z - deck.z) * deck.dz;
      const across = (z - deck.z) * deck.dx - (x - deck.x) * deck.dz;
      switch (edge) {
        case 0: return deck.halfLength + along;
        case 1: return deck.halfLength - along;
        case 2: return deck.halfWidth + across;
        default: return deck.halfWidth - across;
      }
    });
  };
}

export function renderUrbanRiver(parent: THREE.Group, map: GameMap, groundAt: TerrainSampler,
  tier: TextureTier, resources: SurfaceResources, water: THREE.ShaderMaterial): void {
  const river = map.urban?.river;
  if (!river || river.sections.length < 2) return;
  const group = new THREE.Group();
  group.name = 'urban-waterfront';
  addWater(group, river, water);

  const wall = new UrbanGeometry();
  const walkway = new UrbanGeometry();
  const verge = new UrbanGeometry();
  const walkwayStep = WALKWAY_STEP * sceneryScale(map);
  for (const side of river.kind === 'coast' ? [1] : [-1, 1]) {
    const bank = side < 0 ? 'north' : 'south';
    const paved = side < 0 ? 3.05 : 2.55;
    const pavingColor = side < 0 ? 0x93816e : 0x847970;
    const vergeColor = side < 0 ? 0x514a3f : 0x61573e;
    const sample = (x: number, shore: number) => {
      const land = shore + side * paved;
      const crest = Math.max(groundAt(x, land), river.stage + 0.7) + 0.09;
      const outer = shore + side * QUAY_FRONTAGE;
      return {
        toe: [x, river.stage - 0.35, shore] as Point3,
        lip: [x, crest, shore] as Point3,
        cap: [x, crest, shore + side * 0.52] as Point3,
        edge: [x, crest - 0.035, land] as Point3,
        grass: [x, groundAt(x, outer) + 0.045, outer] as Point3,
      };
    };
    const strip = (batch: UrbanGeometry, inner: Point3, endInner: Point3, endOuter: Point3, outer: Point3, tint: number) => {
      const corners = [inner, endInner, endOuter, outer];
      batch.face(side > 0 ? corners.reverse() : corners, tint);
    };
    for (let i = 1; i < river.sections.length; i++) {
      const start = river.sections[i - 1]!;
      const end = river.sections[i]!;
      const steps = Math.ceil((end.x - start.x) / walkwayStep);
      let a = sample(start.x, start[bank]);
      for (let step = 1; step <= steps; step++) {
        const fraction = step / steps;
        const x = THREE.MathUtils.lerp(start.x, end.x, fraction);
        const b = sample(x, THREE.MathUtils.lerp(start[bank], end[bank], fraction));
        strip(wall, a.toe, b.toe, b.lip, a.lip, 0x858577);
        strip(walkway, a.lip, b.lip, b.cap, a.cap, 0xb59666);
        strip(walkway, a.cap, b.cap, b.edge, a.edge, pavingColor);
        strip(verge, a.edge, b.edge, b.grass, a.grass, vergeColor);
        a = b;
      }
    }
  }

  const concrete = createUrbanTexture(map.seed, tier, 'concrete');
  const masonry = createUrbanTexture(map.seed, tier, 'masonry');
  resources.textures.add(concrete);
  resources.textures.add(masonry);
  const cutBridgeDecks = createBridgeDeckCut(map.bridges);
  const parts = [
    { name: 'urban-quay-wall', geometry: wall, map: masonry },
    { name: 'urban-quay-walkway', geometry: walkway, map: concrete },
    { name: 'urban-quay-verge', geometry: verge, map: null },
  ];
  for (const { name, geometry, map } of parts) {
    if (geometry.empty) continue;
    const material = new THREE.MeshStandardMaterial({ map, vertexColors: true, roughness: 0.93 });
    resources.materials.add(material);
    const surface = geometry.build();
    cutBridgeDecks(surface);
    const mesh = new THREE.Mesh(surface, material);
    mesh.name = name;
    mesh.receiveShadow = true;
    group.add(mesh);
  }
  parent.add(group);
}

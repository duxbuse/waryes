import { isWideMap } from '@shared/data/mapSizes';
import { sceneryScale } from '../sceneryScale';
import * as THREE from 'three';
import { mergeGeometries } from 'three/examples/jsm/utils/BufferGeometryUtils.js';
import type { GameMap } from '../../../data/types';
import { createBrackenGeometry, createCanopyDetail, createCrownGeometry, createReedGeometry } from '../countryside/renderLandscapePlanting';
import type { SurfaceResources, TerrainSampler } from '../countryside/types';
import type { DecorationRule } from './detailProfile';
import { LOCAL_PLANT_CAPACITY, isTree, localPlanting, surveyBiomePlanting, type BiomePlant } from './surveyBiomePlanting';

const CANOPY_DISTANCE = 850;
const GROUND_DETAIL_DISTANCE = 500;
const SILHOUETTE_SPACING = 52;
const DISTANCE_HYSTERESIS = 0.1;

type Form = DecorationRule['form'];

function shadeGeometry(geometry: THREE.BufferGeometry, shade: number): THREE.BufferGeometry {
  const positions = geometry.getAttribute('position');
  const colors = new Float32Array(positions.count * 3);
  for (let i = 0; i < positions.count; i++) {
    const light = shade * (0.75 + 0.25 * Math.max(0, positions.getY(i)));
    colors.fill(light, i * 3, i * 3 + 3);
  }
  geometry.setAttribute('color', new THREE.BufferAttribute(colors, 3));
  return geometry;
}

function mergeParts(parts: THREE.BufferGeometry[]): THREE.BufferGeometry {
  const geometry = mergeGeometries(parts)!;
  parts.forEach(part => part.dispose());
  return geometry;
}

function charredTree(): THREE.BufferGeometry {
  const trunk = new THREE.CylinderGeometry(0.024, 0.14, 0.82, 5).translate(0, 0.41, 0);
  const parts: THREE.BufferGeometry[] = [trunk];
  for (let i = 0; i < 7; i++) {
    const angle = i * 2.4;
    const base = 0.27 + i * 0.077;
    const reach = (i % 2 ? 0.46 : 0.72) - i * 0.034;
    parts.push(
      new THREE.CylinderGeometry(0.021, 0.054, reach, 4).translate(0, reach / 2, 0)
        .rotateZ(-1.31).translate(0, base, 0).rotateY(angle),
      new THREE.CylinderGeometry(0.004, 0.027, 0.19, 4).translate(0, 0.095, 0)
        .rotateZ(i % 3 ? -0.64 : 0.29).translate(reach * 0.8, base + reach * 0.21, 0).rotateY(angle),
    );
  }
  return mergeParts(parts);
}

function palmFronds(): THREE.BufferGeometry {
  const positions: number[] = [];
  for (let frond = 0; frond < 9; frond++) {
    const angle = frond * 2.39996;
    const dx = Math.cos(angle);
    const dz = Math.sin(angle);
    const reach = 0.70 + (frond % 4) * 0.10;
    const base = [0, 0.84, 0];
    const ridge = [dx * reach * 0.47, 0.99 - (frond % 3) * 0.022, dz * reach * 0.47];
    const tip = [dx * reach, 0.74 + (frond % 3) * 0.035, dz * reach];
    const left = [ridge[0]! - dz * 0.19, ridge[1]! - 0.045, ridge[2]! + dx * 0.19];
    const right = [ridge[0]! + dz * 0.19, ridge[1]! - 0.045, ridge[2]! - dx * 0.19];
    positions.push(...base, ...left, ...ridge, ...ridge, ...left, ...tip,
      ...base, ...ridge, ...right, ...ridge, ...tip, ...right);
  }
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute('position', new THREE.Float32BufferAttribute(positions, 3));
  geometry.computeVertexNormals();
  return shadeGeometry(geometry, 0.97);
}

function plantGeometry(form: Form): THREE.BufferGeometry {
  switch (form) {
    case 'broadleaf': return createCrownGeometry();
    case 'conifer': return mergeParts([
      shadeGeometry(new THREE.ConeGeometry(1, 0.53, 7).translate(0, 0.48, 0), 0.75),
      shadeGeometry(new THREE.ConeGeometry(0.75, 0.47, 7).rotateY(0.34).translate(0, 0.64, 0), 0.91),
      shadeGeometry(new THREE.ConeGeometry(0.46, 0.42, 7).rotateY(0.57).translate(0, 0.79, 0), 1),
    ]);
    case 'palm': return palmFronds();
    case 'fern': return createBrackenGeometry();
    case 'tussock': return createReedGeometry();
    case 'shrub': return mergeParts([
      shadeGeometry(new THREE.IcosahedronGeometry(1).scale(0.69, 0.54, 0.65).translate(0, 0.43, 0), 0.95),
      shadeGeometry(new THREE.IcosahedronGeometry(1).scale(0.58, 0.35, 0.55).translate(-0.43, 0.28, 0.12), 0.88),
      shadeGeometry(new THREE.IcosahedronGeometry(1).scale(0.49, 0.36, 0.48).translate(0.45, 0.32, -0.10), 1),
    ]);
    case 'rock': {
      const rock = new THREE.DodecahedronGeometry(1).rotateZ(0.32).scale(0.98, 0.63, 0.76).translate(0, 0.36, 0);
      return shadeGeometry(rock, 0.92);
    }
  }
}

function silhouetteGeometry(form: Form): THREE.BufferGeometry {
  if (form === 'conifer') {
    return shadeGeometry(new THREE.ConeGeometry(1, 0.85, 8).translate(0, 0.54, 0), 0.92);
  }
  if (form === 'palm') {
    return shadeGeometry(new THREE.IcosahedronGeometry(1).scale(0.98, 0.24, 0.98).translate(0, 0.73, 0), 0.92);
  }
  return createCrownGeometry(true);
}

function sampleSilhouettes(plants: readonly BiomePlant[], spacing: number): BiomePlant[] {
  const cells = new Map<string, { crown: BiomePlant; count: number }>();
  for (const plant of plants) {
    const column = Math.floor(plant.x / spacing);
    const row = Math.floor(plant.z / spacing);
    const key = `${column},${row}`;
    const cell = cells.get(key);
    if (cell) {
      cell.count++;
      if (plant.radius > cell.crown.radius) cell.crown = plant;
    } else {
      cells.set(key, { crown: plant, count: 1 });
    }
  }
  return Array.from(cells.values(), ({ crown, count }) => ({
    ...crown, radius: crown.radius * Math.min(1.5, 1 + (count - 1) * 0.14),
  }));
}

function chunkLod(near: THREE.Object3D, far: THREE.Object3D, center: THREE.Vector3, distance: number): THREE.LOD {
  const lod = new THREE.LOD();
  lod.position.copy(center);
  // The instance transforms use map coordinates. Rebase the levels without moving their plants.
  near.position.copy(center).negate();
  far.position.copy(center).negate();
  far.visible = false;
  lod.raycast = () => false;
  lod.addLevel(near, 0);
  lod.addLevel(far, distance, DISTANCE_HYSTERESIS);
  return lod;
}

function usesCanopyTexture(form: Form): boolean {
  return form === 'broadleaf' || form === 'conifer' || form === 'shrub';
}

function instancePlants(
  name: string, geometry: THREE.BufferGeometry, material: THREE.Material, plants: readonly BiomePlant[],
  castShadow: boolean, low: THREE.Color, high: THREE.Color, capacity = plants.length,
): THREE.InstancedMesh {
  const mesh = new THREE.InstancedMesh(geometry, material, capacity);
  mesh.name = `biome-detail-${name}`;
  mesh.castShadow = castShadow;
  mesh.receiveShadow = true;
  mesh.raycast = () => {};
  if (capacity > plants.length) mesh.instanceMatrix.setUsage(THREE.DynamicDrawUsage);
  updatePlants(mesh, plants, low, high);
  return mesh;
}

function updatePlants(mesh: THREE.InstancedMesh, plants: readonly BiomePlant[], low: THREE.Color, high: THREE.Color): void {
  mesh.count = plants.length;
  mesh.visible = plants.length > 0;
  if (!mesh.visible) return;
  const transform = new THREE.Object3D();
  const tint = new THREE.Color();
  plants.forEach((plant, i) => {
    transform.position.set(plant.x, plant.elevation - Math.min(0.16, plant.height * 0.10), plant.z);
    transform.rotation.y = plant.yaw;
    transform.scale.set(plant.radius, plant.height, plant.radius);
    transform.updateMatrix();
    mesh.setMatrixAt(i, transform.matrix);
    mesh.setColorAt(i, tint.copy(low).lerp(high, plant.color));
  });
  mesh.instanceMatrix.needsUpdate = true;
  mesh.instanceColor!.needsUpdate = true;
  mesh.computeBoundingSphere();
}

type UpdatePlanting = (focus: { x: number; z: number }, height: number) => void;

export function renderBiomePlanting(
  parent: THREE.Group, map: GameMap, rules: readonly DecorationRule[], groundAt: TerrainSampler, resources: SurfaceResources,
  canopySize: number,
): UpdatePlanting | undefined {
  const scale = sceneryScale(map);
  if (!rules.length || !map.terrain.length) return;
  if (scale > 1) rules = [...rules, {
    form: 'rock', zone: 'open', spacing: 15, density: 0.42, height: [0.36, 1.9], radius: [0.6, 2.3],
    colors: rules.find(rule => rule.form === 'rock')?.colors ?? [0x554b3f, 0x90837a],
  }];
  // The compact plains profile only covers woodland and road margins. Give large open
  // fields their own tawny grass and thorn scrub, away from streets and footprints.
  if (scale > 1 && map.biome === 'plains') rules = [...rules,
    { form: 'tussock', zone: 'open', spacing: 9, density: 0.53,
      height: [0.28, 0.83], radius: [0.38, 1.25], colors: [0x758848, 0xa39c5e] },
    { form: 'shrub', zone: 'open', spacing: 21, density: 0.26,
      height: [0.65, 2.2], radius: [0.85, 2.1], colors: [0x556e40, 0x818a50] },
  ];
  const local = scale > 1 ? localPlanting(map, rules, groundAt) : undefined;
  const chunks = local ? rules.map(rule => ({ rule, plants: [] as BiomePlant[] })) : surveyBiomePlanting(map, rules, groundAt);
  if (chunks.length === 0) return;
  const detail = new THREE.Group();
  detail.name = 'biome-planting';
  detail.raycast = () => false;
  const solids = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.93 });
  const leaves = new THREE.MeshStandardMaterial({ vertexColors: true, roughness: 0.90, side: THREE.DoubleSide });
  const bark = new THREE.MeshStandardMaterial({ roughness: 0.97 });
  resources.materials.add(solids).add(leaves).add(bark);
  const forms = new Map<Form, THREE.BufferGeometry>();
  const trunks = new Map<Form, THREE.BufferGeometry>();
  const silhouettes = new Map<Form, THREE.BufferGeometry>();
  const useLod = isWideMap(map.size);
  const batches: Array<{ rule: DecorationRule; update: (plants: BiomePlant[], distant: BiomePlant[]) => void }> = [];
  let canopy: THREE.MeshStandardMaterial | undefined;
  const barkDark = new THREE.Color(0x282321);
  const barkLight = new THREE.Color(0x695446);
  const burned: BiomePlant[] = [];
  for (const { rule, plants: all } of chunks) {
    const { form, colors } = rule;
    const tree = isTree(form);
    const plants = tree && !useLod ? all.filter(plant => {
      if (plant.color > 0.38) return true;
      burned.push(plant);
      return false;
    }) : all;
    if (!local && !plants.length) continue;
    let geometry = forms.get(form);
    if (!geometry) {
      geometry = plantGeometry(form);
      forms.set(form, geometry);
    }
    let material = form === 'fern' || form === 'tussock' || form === 'palm' ? leaves : solids;
    if (usesCanopyTexture(form)) {
      if (!canopy) {
        const texture = createCanopyDetail(map.seed, canopySize);
        canopy = new THREE.MeshStandardMaterial({
          vertexColors: true, roughness: 0.93, map: texture, bumpMap: texture, bumpScale: 0.17,
        });
        resources.textures.add(texture);
        resources.materials.add(canopy);
      }
      material = canopy;
    }
    const low = new THREE.Color(colors[0]);
    const high = new THREE.Color(colors[1]);
    if (form !== 'rock') {
      low.lerp(new THREE.Color(0x201e1a), 0.84);
      high.lerp(new THREE.Color(0x765739), 0.85);
    }
    const capacity = local ? LOCAL_PLANT_CAPACITY : plants.length;
    const crown = instancePlants(form, geometry, material, plants, tree, low, high, capacity);
    if (!tree) {
      if (local) {
        detail.add(crown);
        batches.push({ rule, update: batch => updatePlants(crown, batch, low, high) });
        continue;
      }
      detail.add(useLod ? chunkLod(crown, new THREE.Object3D(), crown.boundingSphere!.center, GROUND_DETAIL_DISTANCE * scale) : crown);
      continue;
    }
    let trunk = trunks.get(form);
    if (!trunk) {
      const height = form === 'palm' ? 0.89 : 0.58;
      trunk = new THREE.CylinderGeometry(0.045, 0.13, height, 5).translate(0, height / 2, 0);
      trunks.set(form, trunk);
    }
    const stems = instancePlants(`${form}-trunks`, trunk, bark, plants, true, barkDark, barkLight, capacity);
    if (!useLod) {
      detail.add(crown, stems);
      continue;
    }
    let distantGeometry = silhouettes.get(form);
    if (!distantGeometry) {
      distantGeometry = silhouetteGeometry(form);
      silhouettes.set(form, distantGeometry);
    }
    if (local) {
      const far = instancePlants(`${form}-distant`, distantGeometry, solids, [], false, low, high, capacity);
      detail.add(crown, stems, far);
      batches.push({ rule, update: (batch, distant) => {
        updatePlants(crown, batch, low, high);
        updatePlants(stems, batch, barkDark, barkLight);
        updatePlants(far, distant, low, high);
      } });
      continue;
    }
    const near = new THREE.Group().add(crown, stems);
    const far = instancePlants(`${form}-distant`, distantGeometry, solids, sampleSilhouettes(plants, SILHOUETTE_SPACING * scale), false, low, high);
    detail.add(chunkLod(near, far, crown.boundingSphere!.center, CANOPY_DISTANCE * scale));
  }
  if (burned.length) {
    const trunks = instancePlants('snags', charredTree(), bark, burned, true, new THREE.Color(0x191615), barkDark);
    trunks.name = 'charred-trees';
    detail.add(trunks);
  }
  parent.add(detail);
  if (local) return (focus, height) => {
    const frame = local(focus, height);
    if (!frame) return;
    for (const { rule, update } of batches) update(frame.detail.get(rule) ?? [], frame.silhouettes.get(rule) ?? []);
  };
}

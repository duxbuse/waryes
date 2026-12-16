import * as THREE from 'three';
import type { Building } from '../../data/types';
import type { SurfaceResources } from './countryside/types';
import { masonry } from './masonry';

const HYSTERESIS = 0.12;
const CHUNK_WIDTH = 256;

/** A single mesh per tower, scaled from a ten-unit reference cube to its map footprint. */
export function ruralTower({ subtype, width, height, depth }: Building): THREE.BufferGeometry | undefined {
  if (subtype !== 'windmill' && subtype !== 'water_tower' && subtype !== 'silo' && subtype !== 'silo_cluster') return;
  const { block, place, merge } = masonry();
  const iron = 0x383334, brass = 0xb48b54, stone = 0x796a5e;
  if (subtype === 'windmill') {
    place(new THREE.CylinderGeometry(1.9, 3.7, 7.5, 8), 0, 3.75, 0, stone);
    place(new THREE.ConeGeometry(2.4, 2.5, 8), 0, 8.75, 0, iron);
    place(new THREE.CylinderGeometry(2.38, 2.38, 0.3, 8), 0, 7.45, 0, brass);
    place(new THREE.CylinderGeometry(0.44, 0.44, 1.9, 8).rotateX(Math.PI / 2), 0, 5.7, 2.95, brass);
    for (let i = 0; i < 4; i++) {
      const angle = i * Math.PI / 2 + 0.6;
      place(new THREE.BoxGeometry(0.2, 4, 0.22).translate(0, 2, 0).rotateZ(angle), 0, 5.7, 3.6, iron);
      place(new THREE.BoxGeometry(0.86, 2.7, 0.12).translate(0.5, 2.55, 0).rotateZ(angle), 0, 5.7, 3.6, 0x985843);
    }
  } else {
    const tank = subtype === 'water_tower';
    const offsets = subtype === 'silo_cluster' ? [-2.45, 2.45] : [0];
    const radius = offsets.length > 1 ? 2.18 : 4.2;
    if (tank) for (const x of [-2.5, 2.5]) for (const z of [-2.5, 2.5]) block(x, 2.5, z, 0.85, 5, 0.85, iron);
    for (const x of offsets) for (const z of offsets) {
      const base = tank ? 5 : 0;
      place(new THREE.CylinderGeometry(radius, radius, 9 - base, 10), x, (base + 9) / 2, z, tank ? 0x884633 : stone);
      for (const y of [base + 0.25, 8.68]) {
        place(new THREE.CylinderGeometry(radius * 1.05, radius * 1.05, 0.36, 10), x, y, z, brass);
      }
      place(new THREE.ConeGeometry(radius * 1.08, 1, 10), x, 9.5, z, iron);
    }
  }
  return merge().scale(width / 10, height / 10, depth / 10);
}

function sceneryLod(name: string, detail: THREE.Group, silhouette: THREE.Mesh, distance: number): THREE.LOD {
  const lod = new THREE.LOD();
  lod.name = name;
  silhouette.visible = false;
  // The recursive map raycaster visits the detail geometry even at overview zoom.
  // Do not test the selected level twice or let a simplified proxy intercept input.
  lod.raycast = () => {};
  silhouette.raycast = () => {};
  lod.addLevel(detail, 0);
  lod.addLevel(silhouette, distance, HYSTERESIS);
  return lod;
}

/** Batch repeated solid props without changing their parent-relative transforms or material. */
function instanceProps(group: THREE.Group): void {
  const batches = new Map<string, THREE.Mesh[]>();
  for (const child of group.children) {
    if (child instanceof THREE.Group) instanceProps(child);
    if (!(child instanceof THREE.Mesh) || Array.isArray(child.material) || child.material.transparent) continue;
    const key = [child.geometry.id, child.material.id, child.castShadow, child.receiveShadow].join('/');
    const batch = batches.get(key) ?? [];
    batch.push(child);
    batches.set(key, batch);
  }
  for (const batch of batches.values()) {
    if (batch.length < 2) continue;
    const first = batch[0]!;
    const mesh = new THREE.InstancedMesh(first.geometry, first.material, batch.length);
    mesh.castShadow = first.castShadow;
    mesh.receiveShadow = first.receiveShadow;
    batch.forEach((child, index) => {
      child.updateMatrix();
      mesh.setMatrixAt(index, child.matrix);
      group.remove(child);
    });
    mesh.computeBoundingSphere();
    group.add(mesh);
  }
}

/** The dominant solid part gives each objective a distinct silhouette, even at strategic zoom. */
export function prepareObjective(model: THREE.Group, resources: SurfaceResources): THREE.Group | THREE.LOD {
  model.updateMatrixWorld(true);
  let largest = 0;
  let silhouette: THREE.Mesh | undefined;
  const dimensions = new THREE.Vector3();
  model.traverse(child => {
    if (!(child instanceof THREE.Mesh)) return;
    resources.materials.add(child.material);
    if (child.material.transparent) return;
    const bounds = new THREE.Box3().setFromObject(child);
    const size = bounds.getSize(dimensions).lengthSq();
    if (size <= largest) return;
    largest = size;
    silhouette = new THREE.Mesh(child.geometry, child.material);
    child.matrixWorld.decompose(silhouette.position, silhouette.quaternion, silhouette.scale);
  });
  instanceProps(model);
  if (!silhouette) return model;
  const name = model.name;
  model.name = 'objective-detail';
  return sceneryLod(name, model, silhouette, 225);
}

interface BuildingVisual {
  building: Building;
  model: THREE.Group;
}

/** Rural buildings keep their individual meshes for occupancy tinting and picking.
 * The distant level uses one culled batch per occupied chunk, sharing a unit box.
 */
export function addBuildingChunks(
  parent: THREE.Group, visuals: BuildingVisual[], resources: SurfaceResources,
): ((building: Building) => void) | undefined {
  if (!visuals.length) return;
  const chunks = new Map<string, BuildingVisual[]>();
  const levels = new Map<Building, { model: THREE.Group; distant: THREE.InstancedMesh; index: number }>();
  for (const visual of visuals) {
    const { x, z } = visual.building;
    const key = Math.floor(x / CHUNK_WIDTH) + ',' + Math.floor(z / CHUNK_WIDTH);
    const entries = chunks.get(key) ?? [];
    entries.push(visual);
    chunks.set(key, entries);
  }

  const box = new THREE.BoxGeometry();
  const material = new THREE.MeshStandardMaterial({ roughness: 0.95 });
  resources.materials.add(material);
  const transform = new THREE.Object3D();
  const color = new THREE.Color();
  for (const entries of chunks.values()) {
    const detail = new THREE.Group();
    const distant = new THREE.InstancedMesh(box, material, entries.length);
    distant.name = 'rural-building-silhouettes';
    entries.forEach(({ building, model }, i) => {
      detail.add(model);
      levels.set(building, { model, distant, index: i });
      transform.position.copy(model.position);
      transform.position.y += building.height * 0.5;
      transform.scale.set(building.width, building.height, building.depth);
      transform.quaternion.copy(model.quaternion);
      transform.updateMatrix();
      distant.setMatrixAt(i, transform.matrix);
      const industrial = building.category === 'industrial';
      distant.setColorAt(i, color.set(industrial ? 0x605951 : 0x756052));
    });
    distant.computeBoundingSphere();
    const lod = sceneryLod('rural-building-chunk', detail, distant, 500);
    lod.position.copy(distant.boundingSphere!.center);
    // Both levels use world coordinates. Keep them registered around their shared center.
    detail.position.copy(lod.position).negate();
    distant.position.copy(detail.position);
    parent.add(lod);
  }
  return building => {
    const level = levels.get(building);
    if (!level) return;
    level.model.visible = false;
    level.distant.setMatrixAt(level.index, new THREE.Matrix4().makeScale(0, 0, 0));
    level.distant.instanceMatrix.needsUpdate = true;
  };
}

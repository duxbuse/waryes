import * as THREE from 'three';
import { mergeUrbanGeometryViews, type UrbanGeometry, UrbanOverviewLOD } from './urbanGeometry';

export interface UrbanSurfaceChunk {
  column: number;
  row: number;
  geometry: UrbanGeometry;
}

const OVERVIEW_CHUNK_SPAN = 4;
const OVERVIEW_HEIGHT = 2600;

export function mountUrbanSurfaceBatches(parent: THREE.Group, chunks: Iterable<UrbanSurfaceChunk>,
  material: THREE.MeshStandardMaterial, name: string, pickable: boolean, large: boolean): void {
  const districts = new Map<string, THREE.BufferGeometry[]>();
  for (const chunk of chunks) {
    if (chunk.geometry.empty) continue;
    const geometry = chunk.geometry.build();
    if (!large) {
      parent.add(surfaceMesh(geometry, material, name, pickable));
      continue;
    }
    const column = Math.floor(chunk.column / OVERVIEW_CHUNK_SPAN);
    const row = Math.floor(chunk.row / OVERVIEW_CHUNK_SPAN);
    const key = `${column},${row}`;
    const district = districts.get(key);
    if (district) district.push(geometry);
    else districts.set(key, [geometry]);
  }

  for (const tiles of districts.values()) {
    if (tiles.length === 1) {
      parent.add(surfaceMesh(tiles[0]!, material, name, pickable));
      continue;
    }

    const { merged, views } = mergeUrbanGeometryViews(tiles);
    const center = merged.boundingBox!.getCenter(new THREE.Vector3());
    const nearby = new THREE.Group();
    nearby.position.copy(center).negate();
    views.forEach(geometry => nearby.add(surfaceMesh(geometry, material, name, pickable)));
    tiles.forEach(geometry => geometry.dispose());

    const overview = surfaceMesh(merged, material, name, false);
    overview.position.copy(nearby.position);
    overview.visible = false;
    const lod = new UrbanOverviewLOD();
    lod.position.copy(center);
    lod.raycast = () => {};
    lod.addLevel(nearby, 0);
    lod.addLevel(overview, OVERVIEW_HEIGHT, 0.10);
    parent.add(lod);
  }
}

function surfaceMesh(geometry: THREE.BufferGeometry, material: THREE.MeshStandardMaterial,
  name: string, pickable: boolean): THREE.Mesh {
  const mesh = new THREE.Mesh(geometry, material);
  mesh.name = name;
  mesh.receiveShadow = true;
  if (!pickable) mesh.raycast = () => {};
  return mesh;
}

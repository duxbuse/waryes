import * as THREE from 'three';
import { describe, expect, it } from 'vitest';
import type { GameMap } from '../../src/data/types';
import { renderUrbanSurfaces } from '../../src/game/map/urban/renderUrbanSurfaces';

describe('Large urban street batches', () => {
  it('keeps street and park geometry bounded as the board grows to 125 km', () => {
    const root = new THREE.Group();
    const map = {
      size: 'xxl', seed: 46, width: 125_000, height: 125_000, intersections: [],
      roads: [{ id: 'main', type: 'town', width: 6, points: [{ x: -62_500, z: 0 }, { x: 62_500, z: 0 }] }],
      urban: { blocks: [{ kind: 'park', minX: 0, maxX: 4000, minZ: 4, maxZ: 4004 }] },
    } as GameMap;
    let samples = 0;
    renderUrbanSurfaces(root, map, () => { samples++; return 0; }, 'low',
      { materials: new Set(), textures: new Set() }, () => {});
    expect(samples).toBeLessThan(10_000);
  });

  it('draws neighbouring street chunks together at overview distance and shares the same geometry up close', () => {
    const root = new THREE.Group();
    const resources = { materials: new Set<THREE.Material>(), textures: new Set<THREE.Texture>() };
    const map = {
      roads: [{ id: 'main', type: 'town', width: 6, points: [{ x: -4700, z: 100 }, { x: -3400, z: 100 }] }],
      urban: { blocks: [] }, intersections: [], size: 'large', seed: 46, width: 10000, height: 10000,
    } as GameMap;
    renderUrbanSurfaces(root, map, () => 0, 'high', resources, () => {});
    const meshesAtHeight = (y: number, x = -4200) => {
      const camera = new THREE.PerspectiveCamera();
      camera.position.set(x, y, 100);
      camera.updateMatrixWorld(true);
      root.updateMatrixWorld(true);
      root.traverse(object => { if (object instanceof THREE.LOD) object.update(camera); });
      const meshes: THREE.Mesh[] = [];
      root.traverseVisible(object => { if (object instanceof THREE.Mesh && object.name === 'urban-asphalt') meshes.push(object); });
      return meshes;
    };

    try {
      const nearby = meshesAtHeight(40);
      const overview = meshesAtHeight(6000);
      expect(nearby).toHaveLength(4);
      expect(overview).toHaveLength(1);
      expect(meshesAtHeight(40, 3800)).toHaveLength(4);
      const merged = overview[0]!;
      expect(nearby.reduce((count, mesh) => count + mesh.geometry.drawRange.count, 0)).toBe(merged.geometry.index?.count);
      for (const mesh of nearby) {
        expect(mesh.geometry.getAttribute('position')).toBe(merged.geometry.getAttribute('position'));
        expect(mesh.geometry.index).toBe(merged.geometry.index);
        expect(mesh.material).toBe(merged.material);
        expect(mesh.geometry.boundingBox!.max.x - mesh.geometry.boundingBox!.min.x).toBeLessThan(510);
      }
      const ray = new THREE.Raycaster(new THREE.Vector3(-4101, 5, 101), new THREE.Vector3(0, -1, 0));
      const ground = ray.intersectObject(root, true);
      expect(ground).toHaveLength(1);
      expect(ground[0]!.point.y).toBeCloseTo(0.034);
    } finally {
      root.traverse(object => { if (object instanceof THREE.Mesh) object.geometry.dispose(); });
      resources.materials.forEach(material => material.dispose());
      resources.textures.forEach(texture => texture.dispose());
    }
  });
});

function surfaces(map: Pick<GameMap, 'roads' | 'urban' | 'intersections'>) {
  const root = new THREE.Group();
  const resources = { materials: new Set<THREE.Material>(), textures: new Set<THREE.Texture>() };
  renderUrbanSurfaces(root, { ...map, size: 'small', seed: 46, width: 120, height: 120 } as GameMap,
    () => 0, 'low', resources, () => {});
  root.updateMatrixWorld(true);
  function intersectionsAt(x: number, z: number, name: RegExp) {
    const meshes: THREE.Mesh[] = [];
    root.traverse(object => {
      if (object instanceof THREE.Mesh && name.test(object.name)) meshes.push(object);
    });
    const ray = new THREE.Raycaster(new THREE.Vector3(x, 8, z), new THREE.Vector3(0, -1, 0));
    return ray.intersectObjects(meshes);
  }
  function dispose() {
    root.traverse(object => { if (object instanceof THREE.Mesh) object.geometry.dispose(); });
    resources.materials.forEach(material => material.dispose());
    resources.textures.forEach(texture => texture.dispose());
  }
  return { intersectionsAt, groundAt: (x: number, z: number, name: RegExp) => intersectionsAt(x, z, name)[0], dispose };
}

describe('Urban streets with irregular outlines', () => {
  it('follows a skewed block perimeter where the bounding rectangle would cover the street', () => {
    const map = surfaces({ roads: [], intersections: [], urban: { blocks: [{
      id: 'market', kind: 'mixed', neighborhood: 'old-town', minX: 4, minZ: 4, maxX: 44, maxZ: 50,
      outline: [{ x: 12, z: 4 }, { x: 44, z: 14 }, { x: 40, z: 50 }, { x: 4, z: 45 }],
    }] } });
    try {
      expect(map.groundAt(6, 10, /^urban-(sidewalk|interior|setts)$/)?.point.y).toBeUndefined();
      expect(map.groundAt(9.3, 24, /^urban-(sidewalk|setts)$/)?.point.y).toBeCloseTo(0.15);
    } finally {
      map.dispose();
    }
  });

  it('keeps pavement continuous along the outside of a bend', () => {
    const map = surfaces({ intersections: [], urban: { blocks: [] }, roads: [{
      id: 'market-street', type: 'town', width: 10,
      points: [{ x: -30, z: 0 }, { x: 0, z: 16 }, { x: 30, z: 14 }],
    }] });
    try {
      expect(map.groundAt(-1, 20.8, /^urban-asphalt$/)?.point.y).toBeCloseTo(0.034);
    } finally {
      map.dispose();
    }
  });

  it('uses a single paving plane inside a shaped square', () => {
    const map = surfaces({ roads: [], intersections: [], urban: { blocks: [{
      id: 'market-square', kind: 'plaza', neighborhood: 'old-town', minX: 4, minZ: 4, maxX: 44, maxZ: 50,
      outline: [{ x: 12, z: 4 }, { x: 44, z: 14 }, { x: 40, z: 50 }, { x: 4, z: 45 }],
    }] } });
    try {
      expect(map.intersectionsAt(22.71, 22.38, /^urban-(sidewalk|interior|setts)$/)).toHaveLength(1);
    } finally {
      map.dispose();
    }
  });
});

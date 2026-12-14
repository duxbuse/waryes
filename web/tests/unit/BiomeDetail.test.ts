import * as THREE from 'three';
import { describe, expect, it, vi } from 'vitest';
import type { BiomeType, GameMap } from '../../src/data/types';
import { MapRenderer } from '../../src/game/map/MapRenderer';

function makeMap(biome: BiomeType): GameMap {
  return {
    seed: 42, size: 'small', biome, width: 160, height: 160, cellSize: 4,
    baseElevation: 0, maxElevation: 30,
    terrain: Array.from({ length: 40 }, (_, row) => Array.from({ length: 40 }, (_, column) => ({
      type: column > 7 && column < 30 && row > 4 && row < 27 ? 'forest' : 'field',
      cover: 'light', elevation: 0,
    }))),
    roads: [{ type: 'town', width: 8, points: [{ x: -80, z: 0 }, { x: 80, z: 0 }] }],
    terrainFeatures: [], intersections: [], buildings: [], settlements: [], captureZones: [],
    deploymentZones: [], entryPoints: [], resupplyPoints: [], waterBodies: [], bridges: [],
  };
}

function inspect(biome: BiomeType, tier: 'high' | 'low') {
  const canvas = vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(null);
  const renderer = new MapRenderer(new THREE.Scene(), biome, undefined, tier);
  try {
    renderer.render(makeMap(biome));
    const group = renderer.getMapGroup();
    const ground = group.getObjectByName('terrain-chunk-0-0') as THREE.Mesh<THREE.BufferGeometry, THREE.MeshStandardMaterial>;
    const canopy = group.getObjectByName('biome-detail-broadleaf') as THREE.Mesh<THREE.BufferGeometry, THREE.MeshStandardMaterial> | undefined;
    const plants: { name: string; matrices: number[] }[] = [];
    const matrix = new THREE.Matrix4();
    group.traverse(object => {
      if (!(object instanceof THREE.InstancedMesh) || !object.name.startsWith('biome-detail-')) return;
      for (let i = 0; i < object.count; i++) {
        object.getMatrixAt(i, matrix);
        expect(Math.abs(matrix.elements[14]!)).toBeGreaterThan(4);
      }
      const ray = new THREE.Raycaster(new THREE.Vector3(0, 120, 0), new THREE.Vector3(0, -1, 0));
      expect(ray.intersectObject(object)).toEqual([]);
      plants.push({ name: object.name, matrices: Array.from(object.instanceMatrix.array) });
    });
    return {
      detailSize: ground.material.normalMap?.image.width,
      canopySize: canopy?.material.map?.image.width,
      terrain: Array.from(ground.geometry.attributes['color']!.array),
      plants,
    };
  } finally {
    renderer.dispose();
    canvas.mockRestore();
  }
}

describe('Biome terrain detail', () => {
  it('uses the active tier for ground detail with identical terrain and placement', () => {
    const high = inspect('rainforest', 'high');
    const low = inspect('rainforest', 'low');
    expect(high.detailSize).toBe(256);
    expect(low.detailSize).toBe(64);
    expect(high.canopySize).toBe(256);
    expect(low.canopySize).toBe(64);
    expect(high.plants.some(plant => plant.name.includes('broadleaf'))).toBe(true);
    expect(low.plants).toEqual(high.plants);
    expect(low.terrain).toEqual(high.terrain);
  });

  it('gives tundra sparse ground cover instead of rainforest trees', () => {
    const tundra = inspect('tundra', 'low');
    expect(tundra.plants.some(plant => plant.name.includes('tussock'))).toBe(true);
    expect(tundra.plants.every(plant => !/broadleaf|palm|conifer/.test(plant.name))).toBe(true);
    expect(tundra.terrain).not.toEqual(inspect('rainforest', 'low').terrain);
  });

  it('roots decorations on the rendered triangles over uneven relief', () => {
    const map = makeMap('rainforest');
    map.terrain.forEach((cells, row) => cells.forEach((cell, column) => {
      cell.elevation = (row + column) % 2 === 0 ? 3 : 0;
    }));
    const renderer = new MapRenderer(new THREE.Scene(), 'rainforest');
    try {
      renderer.render(map);
      const group = renderer.getMapGroup();
      const ground = group.getObjectByName('terrain-chunk-0-0')!;
      const crowns = group.getObjectByName('biome-detail-broadleaf') as THREE.InstancedMesh;
      group.updateMatrixWorld(true);
      const matrix = new THREE.Matrix4();
      const root = new THREE.Vector3();
      const ray = new THREE.Raycaster(new THREE.Vector3(), new THREE.Vector3(0, -1, 0));
      for (let i = 0; i < Math.min(8, crowns.count); i++) {
        crowns.getMatrixAt(i, matrix);
        root.setFromMatrixPosition(matrix);
        ray.ray.origin.set(root.x, 40, root.z);
        expect(root.y + 0.16).toBeCloseTo(ray.intersectObject(ground)[0]!.point.y, 4);
      }
    } finally {
      renderer.dispose();
    }
  });
});

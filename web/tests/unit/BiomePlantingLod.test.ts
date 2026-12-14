import * as THREE from 'three';
import { describe, expect, it } from 'vitest';
import type { GameMap } from '../../src/data/types';
import type { DecorationRule } from '../../src/game/map/biomes/detailProfile';
import { renderBiomePlanting } from '../../src/game/map/biomes/renderBiomePlanting';

describe('Biome planting distance levels', () => {
  it('uses fewer crowns without trunks or ground cover in a distant large-map chunk', () => {
    const map: GameMap = {
      seed: 46, size: 'large', biome: 'rainforest', width: 400, height: 400, cellSize: 40,
      baseElevation: 0, maxElevation: 0,
      terrain: Array.from({ length: 10 }, () => Array.from({ length: 10 }, () => ({
        type: 'forest', elevation: 0, cover: 'heavy',
      }))),
      roads: [], intersections: [], buildings: [], settlements: [], captureZones: [],
      deploymentZones: [], entryPoints: [], resupplyPoints: [], waterBodies: [], bridges: [], terrainFeatures: [],
    };
    const forest: DecorationRule = {
      form: 'broadleaf', zone: 'forest', spacing: 12, density: 0.85,
      height: [14, 22], radius: [4, 7], colors: [0x304938, 0x567054],
    };
    const floor: DecorationRule = {
      form: 'fern', zone: 'forest', spacing: 10, density: 0.7,
      height: [0.6, 1.4], radius: [0.8, 1.5], colors: [0x427536, 0x819f4b],
    };
    const root = new THREE.Group();
    renderBiomePlanting(root, map, [forest, floor], () => 0, { materials: new Set(), textures: new Set() }, 64);
    root.updateMatrixWorld(true);
    const levels: THREE.LOD[] = [];
    root.traverse(object => {
      if (object instanceof THREE.LOD) levels.push(object);
    });
    expect(levels.length).toBeGreaterThanOrEqual(2);

    const camera = new THREE.PerspectiveCamera();
    const visibleMeshes = (height: number) => {
      camera.position.y = height;
      camera.updateMatrixWorld(true);
      levels.forEach(lod => lod.update(camera));
      const result: THREE.InstancedMesh[] = [];
      root.traverseVisible(object => {
        if (object instanceof THREE.InstancedMesh) result.push(object);
      });
      return result;
    };

    const near = visibleMeshes(35);
    const far = visibleMeshes(1800);
    expect(near.map(mesh => mesh.name)).toEqual(expect.arrayContaining([
      'biome-detail-broadleaf', 'biome-detail-broadleaf-trunks', 'biome-detail-fern',
    ]));
    expect(far.map(mesh => mesh.name)).toEqual(['biome-detail-broadleaf-distant']);
    const nearCrown = near.find(mesh => mesh.name === 'biome-detail-broadleaf')!;
    expect(far[0]!.count).toBeLessThan(nearCrown.count / 2);
    expect((nearCrown.material as THREE.MeshStandardMaterial).map?.image.width).toBe(64);
    expect((far[0]!.material as THREE.MeshStandardMaterial).map).toBeNull();
    expect((far[0]!.geometry.index?.count ?? far[0]!.geometry.getAttribute('position').count) / 3)
      .toBeLessThanOrEqual(20);

    const ray = new THREE.Raycaster(new THREE.Vector3(0, 100, 0), new THREE.Vector3(0, -1, 0));
    expect(ray.intersectObject(root)).toEqual([]);
  });
});

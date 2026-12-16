import * as THREE from 'three';
import { PLAYABLE_MAP_SIZES } from '@shared/data/mapSizes';
import { describe, expect, it } from 'vitest';
import type { GameMap } from '../../src/data/types';
import type { DecorationRule } from '../../src/game/map/biomes/detailProfile';
import { renderBiomePlanting } from '../../src/game/map/biomes/renderBiomePlanting';
import { isTree, localPlanting } from '../../src/game/map/biomes/surveyBiomePlanting';
import { BIOME_DETAIL } from '../../src/game/map/biomes/profiles';

function ruralMap() {
  const map: GameMap = {
    seed: 46, size: 'xl', biome: 'plains', width: 100_000, height: 100_000, cellSize: 500,
    baseElevation: 0, maxElevation: 0,
    terrain: Array.from({ length: 200 }, () => Array.from({ length: 200 }, (_, column) => ({
      type: column < 105 ? 'forest' : 'field', elevation: 0, cover: 'light',
    }))),
    roads: [{ id: 'road', type: 'town', width: 12, points: [{ x: -500, z: 0 }, { x: 500, z: 0 }] }],
    intersections: [], buildings: [], settlements: [], captureZones: [],
    deploymentZones: [], entryPoints: [], resupplyPoints: [], waterBodies: [], bridges: [], terrainFeatures: [],
  };
  return map;
}

it('plants town streets inside coarse road cells without covering the road, buildings or flag', () => {
  const map = ruralMap();
  map.biome = 'rainforest';
  for (const row of map.terrain) for (const cell of row) cell.type = 'road';
  map.roads = [-60, 0, 60].map(z => ({
    type: 'town', width: 10, points: Array.from({ length: 13 }, (_, i) => ({ x: i*20-120, z })),
  }));
  map.settlements = [{ position: { x: 0, z: 0 }, radius: 140, streets: map.roads } as GameMap['settlements'][number]];
  map.buildings = [{ x: 35, z: 20, width: 30, depth: 26, rotation: 0 } as GameMap['buildings'][number]];
  map.captureZones = [{ x: -36, z: -12, objectiveType: 'supply_depot' } as GameMap['captureZones'][number]];
  const focus = { x: 0, z: 0 };
  const view = localPlanting(map, BIOME_DETAIL.rainforest.planting, () => 7);
  const first = view(focus, 120)!.detail;
  const trees = [...first].flatMap(([rule, plants]) => isTree(rule.form) ? plants : []);
  const shrubs = [...first].flatMap(([rule, plants]) => rule.form === 'shrub' ? plants : []);
  expect(trees.length).toBeGreaterThan(12);
  expect(shrubs.filter(a => shrubs.some(b => a !== b && Math.hypot(a.x-b.x, a.z-b.z) < 3)).length).toBeGreaterThan(20);
  for (const p of [...trees, ...shrubs]) {
    expect(p.elevation).toBe(7);
    for (const z of [-60, 0, 60]) {
      expect(Math.hypot(Math.max(0, Math.abs(p.x)-120), p.z-z)).toBeGreaterThanOrEqual(6.5 + p.radius);
    }
    expect(Math.hypot(p.x+36, p.z+12)).toBeGreaterThanOrEqual(8 + p.radius);
    expect(Math.abs(p.x-35) > 15+p.radius || Math.abs(p.z-20) > 13+p.radius).toBe(true);
  }
  expect([...view({ x: 30000, z: 0 }, 120)!.detail.keys()].some(rule => isTree(rule.form))).toBe(false);
  expect(view(focus, 120)!.detail).toEqual(first);
});

it('streams dense, repeatable rural detail near the camera with bounded buffers and clear verges', () => {
  const group = new THREE.Group();
  let samples = 0;
  const update = renderBiomePlanting(group, ruralMap(), BIOME_DETAIL.plains.planting,
    () => { samples++; return 2; }, { materials: new Set(), textures: new Set() }, 64);
  expect(samples).toBe(0);
  update!({ x: 0, z: 0 }, 120);
  const crowns = group.getObjectByName('biome-detail-broadleaf') as THREE.InstancedMesh;
  const first = crowns.instanceMatrix.array.slice(0, crowns.count * 16);
  const sampled = samples;
  expect(crowns.count).toBeLessThanOrEqual(2500);
  let close = 0;
  let clear = true;
  const matrix = new THREE.Matrix4();
  for (let i = 0; i < crowns.count; i++) {
    crowns.getMatrixAt(i, matrix);
    const { x, y, z } = new THREE.Vector3().setFromMatrixPosition(matrix);
    if (Math.abs(x) < 80 && Math.abs(z) < 80) close++;
    clear &&= Math.abs(z) > 7.5 + new THREE.Vector3().setFromMatrixScale(matrix).x && Math.abs(y - 1.84) < 0.001;
  }
  expect(clear).toBe(true);
  expect(close).toBeGreaterThan(60);
  update!({ x: 5, z: 5 }, 125);
  expect(samples).toBe(sampled);
  update!({ x: 140, z: 5 }, 125);
  expect(samples - sampled).toBeLessThan(sampled / 2);
  update!({ x: 45_000, z: 0 }, 120);
  expect(crowns.count).toBe(0);
  const grass = group.getObjectsByProperty('name', 'biome-detail-tussock') as THREE.InstancedMesh[];
  expect(grass.some(mesh => mesh.count > 50)).toBe(true);
  expect((group.getObjectByName('biome-detail-rock') as THREE.InstancedMesh).count).toBeGreaterThan(0);
  update!({ x: 0, z: 0 }, 120);
  expect(group.getObjectByName('biome-detail-broadleaf')).toBe(crowns);
  expect(crowns.instanceMatrix.array.slice(0, crowns.count * 16)).toEqual(first);
  update!({ x: 0, z: 0 }, 1200);
  expect(crowns.visible).toBe(false);
  expect(group.getObjectByName('biome-detail-broadleaf-distant')?.visible).toBe(true);
});

it('keeps the canopy dense but spends detailed geometry on nearby trees', () => {
  const group = new THREE.Group();
  const map = { ...ruralMap(), biome: 'rainforest' as const };
  const update = renderBiomePlanting(group, map, BIOME_DETAIL.rainforest.planting,
    () => 0, { materials: new Set(), textures: new Set() }, 64);
  update!({ x: -5000, z: 0 }, 145);
  let trees = 0;
  let triangles = 0;
  group.traverseVisible(mesh => {
    if (!(mesh instanceof THREE.InstancedMesh)) return;
    if (/broadleaf(-distant)?$/.test(mesh.name)) trees += mesh.count;
    triangles += mesh.count * (mesh.geometry.index?.count ?? mesh.geometry.getAttribute('position').count) / 3;
  });
  expect(trees).toBeGreaterThan(1800);
  expect(triangles).toBeLessThan(240_000);
});

describe('Biome planting distance levels', () => {
  it.each(PLAYABLE_MAP_SIZES)('uses fewer crowns without trunks or ground cover in a distant %s chunk', size => {
    const map: GameMap = {
      seed: 46, size, biome: 'rainforest', width: 400, height: 400, cellSize: 40,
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

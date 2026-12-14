import * as THREE from 'three';
import { describe, expect, it } from 'vitest';
import { buildCountrysideMap } from '@shared/maps/countryside/buildCountrysideMap.mjs';
import { getTerrainElevation } from '@shared/simulation/TerrainElevation';
import type { Building, GameMap } from '../../src/data/types';
import { renderFarmyards } from '../../src/game/map/countryside/farmyards';

function farmMap(): GameMap {
  const barn: Building = { x: 7, z: 29, subtype: 'barn', type: 'factory', width: 15, depth: 19, height: 7, garrisonCapacity: 8 };
  const farmhouse: Building = { x: 33, z: 28, subtype: 'farmhouse', type: 'house', width: 10, depth: 15, height: 5, garrisonCapacity: 8 };
  return {
    seed: 17, size: 'large', biome: 'plains', width: 240, height: 240, cellSize: 40, baseElevation: 0, maxElevation: 24,
    terrain: Array.from({ length: 6 }, (_, row) => Array.from({ length: 6 }, (_, column) => ({
      type: 'field', cover: 'none', elevation: row * row * 0.4 + column * column * 0.5 + (row + column) % 2,
    }))),
    roads: [{ type: 'dirt', width: 6, points: [{ x: -100, z: 0 }, { x: 100, z: 0 }] }],
    buildings: [barn, farmhouse], settlements: [], bridges: [], waterBodies: [], intersections: [], terrainFeatures: [],
    captureZones: [], deploymentZones: [], entryPoints: [], resupplyPoints: [],
    countryside: { paddocks: [], river: [], fences: [], windbreaks: [], farmAccess: { gates: [], tracks: [], farmsteads: [], roadConnections: [] } },
  };
}

function render(map: GameMap) {
  const group = new THREE.Group();
  const resources = { materials: new Set<THREE.Material>(), textures: new Set<THREE.Texture>() };
  renderFarmyards(group, map, (x, z) => getTerrainElevation(map, x, z), resources);
  group.updateMatrixWorld(true);
  return { group, resources };
}

describe('countryside farmyards', () => {
  it('drapes a feathered barn apron over the ground and joins the lane at its edge', () => {
    const map = farmMap();
    const { group, resources } = render(map);
    const apron = group.getObjectByName('countryside-farm-aprons') as THREE.Mesh;
    expect(apron).toBeInstanceOf(THREE.Mesh);
    expect(resources.materials.has(apron.material as THREE.Material)).toBe(true);
    const positions = apron.geometry.getAttribute('position');
    const colors = apron.geometry.getAttribute('color');
    expect(colors.itemSize).toBe(4);
    const zs = [];
    const alphas = [];
    for (let i = 0; i < positions.count; i++) {
      const { x, y, z } = new THREE.Vector3().fromBufferAttribute(positions, i);
      expect(y - getTerrainElevation(map, x, z)).toBeCloseTo(0.105, 4);
      zs.push(z);
      alphas.push(colors.getW(i));
    }
    expect(Math.min(...zs)).toBeCloseTo(map.roads[0]!.width / 2, 4);
    expect(Math.max(...zs)).toBeGreaterThan(map.buildings[0]!.z - map.buildings[0]!.depth / 2);
    expect(Math.min(...alphas)).toBe(0);
    expect(Math.max(...alphas)).toBeGreaterThan(0.7);
  });

  it('groups hay bales and a water tank close to the barn while keeping the approach clear', () => {
    const map = farmMap();
    const { group } = render(map);
    const hay = group.getObjectByName('countryside-hay-bales') as THREE.InstancedMesh;
    const tanks = group.getObjectByName('countryside-farm-water-tanks') as THREE.InstancedMesh;
    expect(hay).toBeInstanceOf(THREE.InstancedMesh);
    expect(tanks).toBeInstanceOf(THREE.InstancedMesh);
    expect(hay.count).toBeGreaterThanOrEqual(2);
    const barn = map.buildings[0]!;
    const matrix = new THREE.Matrix4();
    for (const batch of [hay, tanks]) {
      for (let i = 0; i < batch.count; i++) {
        batch.getMatrixAt(i, matrix);
        const { x, y, z } = new THREE.Vector3().setFromMatrixPosition(matrix);
        expect(z).toBeGreaterThan(barn.z - barn.depth / 2);
        expect(Math.abs(x - barn.x)).toBeGreaterThan(barn.width / 2 + 1);
        expect(Math.hypot(x - barn.x, z - barn.z)).toBeLessThan(20);
        expect(y).toBeCloseTo(getTerrainElevation(map, x, z) - 0.08, 4);
        const ray = new THREE.Raycaster(new THREE.Vector3(x, y + 10, z), new THREE.Vector3(0, -1, 0));
        expect(ray.intersectObject(group, true)).toHaveLength(0);
      }
    }
  });

  it('places farm activity on real generated maps across different valley layouts', () => {
    for (const seed of [9, 44, 46, 103]) {
      const map = buildCountrysideMap(seed);
      const { group } = render(map);
      const apron = group.getObjectByName('countryside-farm-aprons') as THREE.Mesh;
      const hay = group.getObjectByName('countryside-hay-bales') as THREE.InstancedMesh;
      const tanks = group.getObjectByName('countryside-farm-water-tanks') as THREE.InstancedMesh;
      expect(apron.geometry.getAttribute('position').count, `seed ${seed}`).toBeGreaterThan(20);
      expect(hay.count, `seed ${seed}`).toBeGreaterThanOrEqual(6);
      expect(tanks.count, `seed ${seed}`).toBeGreaterThanOrEqual(3);
    }
  });

  it('leaves maps without agricultural buildings alone', () => {
    const map = farmMap();
    map.buildings.shift();
    const { group, resources } = render(map);
    expect(group.children).toHaveLength(0);
    expect(resources.materials.size).toBe(0);
    expect(resources.textures.size).toBe(0);
  });
});

import * as THREE from 'three';
import { describe, expect, it } from 'vitest';
import type { Building, GameMap, UrbanNeighborhood } from '../../src/data/types';
import type { SurfaceResources } from '../../src/game/map/countryside/types';
import { renderUrbanBuildings } from '../../src/game/map/urban/renderUrbanBuildings';
import { renderUrbanFurniture } from '../../src/game/map/urban/renderUrbanFurniture';

const shop: Building = {
  x: 0, z: 0, width: 12, depth: 14, height: 9, floors: 3,
  type: 'shop', subtype: 'shop', category: 'commercial', garrisonCapacity: 8, urbanBlockId: 'test-block',
};

function facade(neighborhood: UrbanNeighborhood, tier: 'high' | 'low', building: Building = shop) {
  const group = new THREE.Group();
  const resources: SurfaceResources = { materials: new Set(), textures: new Set() };
  const map = {
    seed: 46, size: 'small', width: 300, height: 300, buildings: [building],
    urban: { blocks: [{ id: 'test-block', neighborhood, kind: 'mixed', minX: -30, minZ: -20, maxX: 25, maxZ: 30 }] },
  } satisfies Pick<GameMap, 'seed' | 'size' | 'width' | 'height' | 'buildings' | 'urban'>;
  renderUrbanBuildings(group, map as GameMap, () => 0, tier, resources);
  const mesh = group.getObjectByName('urban-building') as THREE.Mesh;
  const colors = Array.from(mesh.geometry.getAttribute('color').array);
  const positions = Array.from(mesh.geometry.getAttribute('position').array);
  mesh.geometry.dispose();
  resources.materials.forEach(material => material.dispose());
  resources.textures.forEach(texture => texture.dispose());
  return { colors, positions, roofHeight: Math.max(...positions.filter((_, index) => index % 3 === 1)) };
}

describe('Urban neighborhood architecture', () => {
  it('gives an old town shop a pitched roof and a different facade from a downtown shop', () => {
    const historic = facade('old-town', 'high');
    const downtown = facade('commercial', 'high');
    expect(historic.roofHeight - downtown.roofHeight).toBeGreaterThan(1.5);
    expect(historic.colors).not.toEqual(downtown.colors);
    expect(facade('old-town', 'low')).toEqual(historic);
  });

  it('builds a raised roof profile for warehouses in the industrial neighborhood', () => {
    const warehouse: Building = { ...shop, type: 'factory', subtype: 'warehouse', category: 'industrial' };
    expect(facade('industrial', 'high', warehouse).roofHeight).toBeGreaterThan(warehouse.height + 1);
  });

  it.each(['small', 'xl'] as const)('keeps market stalls clear of the objective on %s maps', size => {
    const parent = new THREE.Group();
    const resources: SurfaceResources = { materials: new Set(), textures: new Set() };
    const map = {
      width: 100, height: 100, size, buildings: [],
      captureZones: size === 'small' ? [{ x: 0, z: -8, width: 42, height: 7 }] :
        [{ x: 0, z: 90, width: 500, height: 650, objectiveX: 0, objectiveZ: -8, objectiveType: 'supply_cache' }],
      urban: { blocks: [{ id: 'market', kind: 'plaza', neighborhood: 'old-town', minX: -25, minZ: -12, maxX: 25, maxZ: 12,
        outline: [{ x: -25, z: -12 }, { x: 25, z: -12 }, { x: 22, z: 12 }, { x: -22, z: 12 }] }] },
    } as GameMap;
    renderUrbanFurniture(parent, map, () => 0, resources);
    const stalls = parent.getObjectByName('urban-public-furniture') as THREE.InstancedMesh;
    expect(stalls.count).toBeGreaterThan(10);
    const matrix = new THREE.Matrix4();
    const center = new THREE.Vector3();
    for (let i = 0; i < stalls.count; i++) {
      stalls.getMatrixAt(i, matrix);
      center.setFromMatrixPosition(matrix);
      expect(center.z).toBeGreaterThan(0);
    }
    stalls.dispose();
    stalls.geometry.dispose();
    resources.materials.forEach(material => material.dispose());
  });
});

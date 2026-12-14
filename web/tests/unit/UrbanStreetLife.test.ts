import * as THREE from 'three';
import { describe, expect, it } from 'vitest';
import { urbanStreetDetails } from '@shared/maps/urban/urbanStreetscapes';
import type { GameMap } from '../../src/data/types';
import type { SurfaceResources } from '../../src/game/map/countryside/types';
import { planUrbanParking } from '../../src/game/map/urban/planUrbanParking';
import { renderUrbanFurniture } from '../../src/game/map/urban/renderUrbanFurniture';
import { renderUrbanSurfaces } from '../../src/game/map/urban/renderUrbanSurfaces';

const parking = {
  carStyle: 'compact',
  driveSide: 'left',
  carColors: [0xb86a55, 0x313f41, 0x93a3ac],
  parking: 1,
} as const;

function streetMap(): GameMap {
  return {
    seed: 46, size: 'small', width: 200, height: 200,
    urban: { blocks: [] },
    roads: [
      { id: 'market-street', type: 'town', width: 12, points: [{ x: -95, z: 0 }, { x: 95, z: 0 }] },
      { id: 'side-lane', type: 'town', width: 5.4, points: [{ x: 0, z: -95 }, { x: 0, z: 95 }] },
    ],
    intersections: [
      { id: 'market-crossing', type: 'cross', x: 0, z: 0, roadIds: ['market-street', 'side-lane'] },
    ],
    bridges: [{ id: 'bridge', roadId: 'market-street', x: 35, z: 0, width: 12, length: 26, angle: 0 }],
    captureZones: [],
    buildings: Array.from({ length: 11 }, (_, i) => [-10, 10].map(z => ({
      x: (i - 5) * 17, z, width: 9, depth: 5, height: 4, type: 'shop', garrisonCapacity: 4,
    }))).flat(),
  } as GameMap;
}

describe('Urban street life', () => {
  it('parks curb-parallel in built streets while leaving narrow lanes, crossings, and bridge approaches clear', () => {
    const result = planUrbanParking(streetMap(), parking, () => 0);
    expect(result.length).toBeGreaterThan(5);
    for (const car of result) {
      expect(car.roadId).toBe('market-street');
      expect(Math.abs(car.x) - car.length / 2).toBeGreaterThan(7);
      expect(Math.abs(car.x - 35) - car.length / 2).toBeGreaterThan(25);
      expect(Math.abs(car.z) + car.width / 2).toBeLessThanOrEqual(6);
      expect(Math.abs(car.z) - car.width / 2).toBeGreaterThan(3.5);
      expect(Math.cos(car.yaw)).toBeCloseTo(0);
    }
    const curb = result.filter(car => car.z < 0).sort((a, b) => a.x - b.x);
    const gaps = curb.slice(1).map((car, i) => car.x - curb[i]!.x);
    expect(gaps.every(gap => gap > 4.2)).toBe(true);
    expect(gaps.some(gap => gap < 10 && Math.abs(gap - 9.2) > 0.1)).toBe(true);
  });

  it('keeps identical parking slots but faces vehicles in the local direction of travel', () => {
    const map = streetMap();
    const left = planUrbanParking(map, parking, () => 0);
    const right = planUrbanParking(map, { ...parking, driveSide: 'right' }, () => 0);
    expect(left.length).toBeGreaterThan(5);
    expect(left.map(({ x, z }) => [x, z])).toEqual(right.map(({ x, z }) => [x, z]));
    left.forEach(({ yaw }, i) => expect(Math.cos(yaw - right[i]!.yaw)).toBeCloseTo(-1));
  });

  it('rejects competing curb slots where road ribbons approach one another', () => {
    const map = streetMap();
    map.intersections = [];
    map.bridges = [];
    map.roads.push({
      id: 'diagonal-alignment', type: 'town', width: 12, points: [{ x: -95, z: 0.8 }, { x: 95, z: 6 }],
    });
    const cars = planUrbanParking(map, parking, () => 0);
    expect(cars.some(car => car.roadId === 'diagonal-alignment')).toBe(true);
    for (const [i, car] of cars.entries()) {
      for (const other of cars.slice(i + 1)) {
        const safeDistance = (Math.hypot(car.length, car.width) + Math.hypot(other.length, other.width)) / 2;
        expect(Math.hypot(car.x - other.x, car.z - other.z)).toBeGreaterThanOrEqual(safeDistance);
      }
    }
  });

  it('adds batched parked cars to both quality tiers', () => {
    const inspect = (tier: 'high' | 'low') => {
      const parent = new THREE.Group();
      const resources: SurfaceResources = { materials: new Set(), textures: new Set() };
      renderUrbanFurniture(parent, streetMap(), () => 0, resources, tier);
      const mesh = parent.getObjectByName('urban-parked-cars') as THREE.InstancedMesh;
      expect(mesh).toBeInstanceOf(THREE.InstancedMesh);
      expect(mesh.count).toBeGreaterThan(0);
      mesh.geometry.dispose();
      mesh.dispose();
      resources.materials.forEach(material => material.dispose());
      return mesh.geometry.getIndex()!.count;
    };
    expect(inspect('high')).toBeGreaterThan(inspect('low'));
  });

  it('puts local market colors in accessible canopy rows and simplifies Low geometry', () => {
    const map = streetMap();
    map.urban = { cityId: 'bangkok', blocks: [{
      id: 'plaza', kind: 'plaza', neighborhood: 'old-town', minX: -35, minZ: -28, maxX: 35, maxZ: 28,
      outline: [{ x: -35, z: -28 }, { x: 35, z: -28 }, { x: 35, z: 28 }, { x: -35, z: 28 }],
    }] };
    const inspect = (tier: 'high' | 'low') => {
      const parent = new THREE.Group();
      const resources: SurfaceResources = { materials: new Set(), textures: new Set() };
      renderUrbanFurniture(parent, map, () => 0, resources, tier);
      const canopies: THREE.InstancedMesh[] = [];
      parent.traverse(object => {
        if (object instanceof THREE.InstancedMesh && object.name === 'urban-market-canopies') canopies.push(object);
      });
      const matrix = new THREE.Matrix4();
      const color = new THREE.Color();
      const positions = [];
      const colors = [];
      let triangles = 0;
      for (const mesh of canopies) {
        expect(mesh.geometry.getAttribute('color').getX(0)).toBeCloseTo(1);
        triangles += mesh.geometry.getIndex()!.count / 3 * mesh.count;
        for (let i = 0; i < mesh.count; i++) {
          mesh.getMatrixAt(i, matrix);
          mesh.getColorAt(i, color);
          positions.push(new THREE.Vector3().setFromMatrixPosition(matrix));
          colors.push(color.getHex());
        }
      }
      parent.traverse(object => {
        if (object instanceof THREE.InstancedMesh) {
          object.geometry.dispose();
          object.dispose();
        }
      });
      resources.materials.forEach(material => material.dispose());
      return { positions, colors, triangles };
    };

    const high = inspect('high');
    const low = inspect('low');
    expect(high.positions.length).toBeGreaterThanOrEqual(3);
    expect(high.positions.every(({ x, z }) => Math.abs(x) <= 31 && Math.abs(z) <= 24)).toBe(true);
    expect(new Set(high.colors)).toEqual(new Set(urbanStreetDetails.bangkok.streetscape.marketColors));
    expect(low.positions).toEqual(high.positions);
    expect(low.triangles).toBeLessThan(high.triangles);
  });

  it('lengthens individual market poles to meet the sloped plaza beneath a level canopy', () => {
    const map = streetMap();
    map.urban = { cityId: 'cairo', blocks: [{
      id: 'plaza', kind: 'plaza', neighborhood: 'old-town', minX: -36, minZ: -30, maxX: 36, maxZ: 30,
      outline: [{ x: -36, z: -30 }, { x: 36, z: -30 }, { x: 36, z: 30 }, { x: -36, z: 30 }],
    }] };
    const ground = (x: number, z: number) => x * 0.16 + z * 0.13;
    const parent = new THREE.Group();
    const resources: SurfaceResources = { materials: new Set(), textures: new Set() };
    renderUrbanFurniture(parent, map, ground, resources, 'high');
    const matrix = new THREE.Matrix4();
    const position = new THREE.Vector3();
    const scale = new THREE.Vector3();
    const orientation = new THREE.Quaternion();
    let poles = 0;
    parent.traverse(object => {
      if (!(object instanceof THREE.InstancedMesh)) return;
      if (object.name === 'urban-public-furniture') for (let i = 0; i < object.count; i++) {
        object.getMatrixAt(i, matrix);
        matrix.decompose(position, orientation, scale);
        if (Math.abs(scale.x - 0.09) > 0.001 || Math.abs(scale.z - 0.09) > 0.001) continue;
        poles++;
        expect(position.y - scale.y / 2).toBeCloseTo(ground(position.x, position.z) + 0.18, 4);
      }
      object.geometry.dispose();
      object.dispose();
    });
    resources.materials.forEach(material => material.dispose());
    expect(poles).toBeGreaterThan(6);
  });

  it('plants old-town frontages with local crowns and keeps the same tree locations in Low', () => {
    const map = streetMap();
    map.urban = { blocks: [{
      id: 'market-frontage', kind: 'mixed', neighborhood: 'old-town', minX: -55, minZ: 8, maxX: 55, maxZ: 45,
      outline: [{ x: -55, z: 8 }, { x: 55, z: 8 }, { x: 55, z: 45 }, { x: -55, z: 45 }],
    }] };
    const inspect = (cityId: string, tier: 'high' | 'low') => {
      map.urban!.cityId = cityId;
      const parent = new THREE.Group();
      const resources: SurfaceResources = { materials: new Set(), textures: new Set() };
      renderUrbanSurfaces(parent, map, () => 0, tier, resources, () => {});
      const crowns: THREE.InstancedMesh[] = [];
      parent.traverse(object => {
        if (object instanceof THREE.InstancedMesh && object.name === 'urban-tree-crowns') crowns.push(object);
      });
      const matrix = new THREE.Matrix4();
      const positions = [];
      for (const mesh of crowns) {
        if (tier === 'high') {
          const lod = mesh.parent as THREE.LOD;
          expect(lod).toBeInstanceOf(THREE.LOD);
          const distant = lod.levels[1]!.object as THREE.InstancedMesh;
          expect(distant.geometry.getAttribute('position').count).toBeLessThan(mesh.geometry.getAttribute('position').count);
          expect(distant.instanceMatrix).toBe(mesh.instanceMatrix);
          expect(distant.instanceColor).toBe(mesh.instanceColor);
          expect(lod.getObjectForDistance(25)).toBe(mesh);
          expect(lod.getObjectForDistance(1200)).toBe(distant);
        }
        for (let i = 0; i < mesh.count; i++) {
          mesh.getMatrixAt(i, matrix);
          positions.push(new THREE.Vector3().setFromMatrixPosition(matrix));
        }
      }
      const vertices = crowns[0]?.geometry.getAttribute('position').count ?? 0;
      parent.traverse(object => {
        if (object instanceof THREE.Mesh) object.geometry.dispose();
        if (object instanceof THREE.InstancedMesh) object.dispose();
      });
      resources.materials.forEach(material => material.dispose());
      resources.textures.forEach(texture => texture.dispose());
      return { positions, vertices };
    };

    const cairo = inspect('cairo', 'high');
    const cairoLow = inspect('cairo', 'low');
    const tokyo = inspect('tokyo', 'high');
    expect(cairo.positions.length).toBeGreaterThanOrEqual(3);
    expect(tokyo.positions.length).toBeGreaterThanOrEqual(3);
    expect(cairo.positions.every(({ z }) => z > 8)).toBe(true);
    expect(tokyo.vertices).not.toBe(cairo.vertices);
    expect(cairoLow.positions).toEqual(cairo.positions);
    expect(cairoLow.vertices).toBeLessThan(cairo.vertices);
  });

  it.each([
    ['cairo', 'high', 200, 24, 18],
    ['cairo', 'low', 84, 20, 18],
    ['tokyo', 'high', 140, 24, 24],
    ['tokyo', 'low', 20, 20, 24],
  ] as const)('batches distant %s trees on %s while keeping textured crowns and trunks close up',
    (cityId, tier, closeCrownTriangles, closeTrunkTriangles, overviewTriangles) => {
      const map = streetMap();
      map.size = 'large';
      map.width = map.height = 10000;
      map.roads = [];
      map.intersections = [];
      map.bridges = [];
      map.urban = {
        cityId,
        blocks: [100, 520].map((x, i) => ({
          id: `park-${i}`, kind: 'park', minX: x, maxX: x + 120, minZ: 100, maxZ: 220,
        })),
      };
      const root = new THREE.Group();
      const resources: SurfaceResources = { materials: new Set(), textures: new Set() };
      renderUrbanSurfaces(root, map, (x, z) => x * 0.03 + z * 0.02, tier, resources, () => {});
      root.updateMatrixWorld(true);
      const trees = (name: string) => root.getObjectsByProperty('name', name) as THREE.InstancedMesh[];
      const crowns = trees('urban-tree-crowns');
      const trunks = trees('urban-tree-trunks');
      const distant = trees('urban-overview-trees');
      const triangles = (mesh: THREE.InstancedMesh) =>
        (mesh.geometry.getIndex()?.count ?? mesh.geometry.getAttribute('position').count) / 3;
      expect(crowns.map(triangles)).toEqual([closeCrownTriangles, closeCrownTriangles]);
      expect(trunks.map(triangles)).toEqual([closeTrunkTriangles, closeTrunkTriangles]);
      expect(crowns.every(crown => (crown.material as THREE.MeshStandardMaterial).map instanceof THREE.DataTexture)).toBe(true);
      expect(distant.map(triangles)).toEqual([overviewTriangles]);
      expect(distant[0]!.count).toBe(crowns.reduce((count, crown) => count + crown.count, 0));

      const matrix = new THREE.Matrix4();
      const position = new THREE.Vector3();
      const color = new THREE.Color();
      const sites = (meshes: THREE.InstancedMesh[]) => meshes.flatMap(mesh =>
        Array.from({ length: mesh.count }, (_, i) => {
          mesh.getMatrixAt(i, matrix);
          position.setFromMatrixPosition(matrix).applyMatrix4(mesh.matrixWorld);
          mesh.getColorAt(i, color);
          return [...position.toArray().map(value => value.toFixed(5)), color.getHex()];
        })).sort();
      expect(sites(distant)).toEqual(sites(crowns));

      const camera = new THREE.PerspectiveCamera();
      const visible = (height: number, x = 300) => {
        camera.position.set(x, height, 160);
        camera.updateMatrixWorld(true);
        const meshes = [];
        root.traverseVisible(object => {
          if (object instanceof THREE.LOD) object.update(camera);
          if (object instanceof THREE.InstancedMesh) meshes.push(object.name);
        });
        return meshes;
      };
      expect(visible(35)).toEqual(expect.arrayContaining(['urban-tree-crowns', 'urban-tree-trunks']));
      const horizon = visible(35, 3200);
      expect(horizon).toContain('urban-tree-trunks');
      expect(horizon).not.toContain('urban-overview-trees');
      expect(visible(6020)).toEqual(['urban-overview-trees']);
    });
});

import * as THREE from 'three';
import { describe, expect, it } from 'vitest';
import type { Building, GameMap, UrbanBlock } from '../../src/data/types';
import { MapRenderer } from '../../src/game/map/MapRenderer';

const shop: Building = {
  x: 24, z: 22, width: 12, depth: 13, height: 12, floors: 3, rotation: Math.PI,
  type: 'shop', category: 'commercial', subtype: 'shop', garrisonCapacity: 8,
};

function city(): GameMap {
  const blocks: UrbanBlock[] = [
    { id: 'high-street', minX: 4, minZ: 4, maxX: 58, maxZ: 58, kind: 'mixed' },
    { id: 'park', minX: -58, minZ: 4, maxX: -4, maxZ: 58, kind: 'park' },
  ];
  return {
    seed: 46, size: 'small', biome: 'cities', width: 120, height: 120, cellSize: 4,
    baseElevation: 0, maxElevation: 0,
    terrain: Array.from({ length: 30 }, () => Array.from({ length: 30 }, () => ({
      type: 'field' as const, cover: 'none' as const, elevation: 0,
    }))),
    roads: [
      { id: 'avenue', type: 'highway', width: 8, points: [{ x: -60, z: 0 }, { x: 60, z: 0 }] },
      { id: 'street', type: 'town', width: 8, points: [{ x: 0, z: -60 }, { x: 0, z: 60 }] },
    ],
    intersections: [{ id: 'cross', x: 0, z: 0, roadIds: ['avenue', 'street'], type: 'cross' }],
    buildings: [shop], settlements: [], captureZones: [], deploymentZones: [], entryPoints: [],
    resupplyPoints: [], waterBodies: [], bridges: [], terrainFeatures: [], urban: { blocks },
  };
}

describe('Urban map appearance', () => {
  it('renders a connected street, raised sidewalks, crosswalks and a planted park from the planned layout', () => {
    const renderer = new MapRenderer(new THREE.Scene(), 'cities');
    try {
      renderer.render(city());
      const root = renderer.getMapGroup();
      root.updateMatrixWorld(true);
      const pavement = root.getObjectByName('urban-asphalt') as THREE.Mesh;
      const sidewalk = root.getObjectByName('urban-sidewalk') as THREE.Mesh;
      expect(root.getObjectByName('urban-crosswalk')).toBeInstanceOf(THREE.Mesh);
      expect(root.getObjectByName('urban-lawn')).toBeInstanceOf(THREE.Mesh);
      expect(root.getObjectByName('urban-tree-crowns')).toBeInstanceOf(THREE.InstancedMesh);
      const ray = new THREE.Raycaster(new THREE.Vector3(20, 8, 0), new THREE.Vector3(0, -1, 0));
      const streetLevel = ray.intersectObject(pavement)[0]!.point.y;
      ray.ray.origin.z = 5;
      expect(ray.intersectObject(sidewalk)[0]!.point.y).toBeGreaterThan(streetLevel + 0.07);
    } finally {
      renderer.dispose();
    }
  });

  it('preserves building identity for garrisons and uses the same facade geometry at both texture tiers', () => {
    function inspect(tier: 'high' | 'low') {
      const renderer = new MapRenderer(new THREE.Scene(), 'cities', undefined, tier);
      try {
        renderer.render(city());
        const root = renderer.getMapGroup();
        const entity = root.getObjectByName('buildings')!.children[0]!;
        expect(entity.userData['building']).toBe(shop);
        expect(entity.rotation.y).toBe(Math.PI);
        const facade = entity.children[0] as THREE.Mesh<THREE.BufferGeometry, THREE.MeshStandardMaterial>;
        expect(facade.name).toBe('urban-building');
        expect(facade.geometry.getAttribute('position').count).toBeGreaterThan(100);
        expect(facade.geometry.getAttribute('color')).toBeTruthy();
        return {
          textureSize: facade.material.map!.image.width,
          geometry: Array.from(facade.geometry.getAttribute('position').array),
        };
      } finally {
        renderer.dispose();
      }
    }
    const high = inspect('high');
    const low = inspect('low');
    expect(high.textureSize).toBe(256);
    expect(low.textureSize).toBe(64);
    expect(low.geometry).toEqual(high.geometry);
  });

  it.each(['high', 'low'] as const)('replaces just the destroyed shop with rubble at both camera distances on %s', tier => {
    const map = city();
    map.size = 'large';
    const target = { ...shop, rotation: Math.PI / 5 };
    const neighbor = { ...shop, x: 44, z: 45 };
    map.buildings = [target, neighbor];
    const renderer = new MapRenderer(new THREE.Scene(), 'cities', undefined, tier);
    try {
      renderer.render(map);
      const root = renderer.getMapGroup();
      const lod = root.getObjectByName('buildings')!.children[0] as THREE.LOD;
      const near = lod.levels[0]!.object;
      const overview = lod.levels[1]!.object as THREE.Mesh;
      const signs = near.getObjectByName('urban-shop-signs') as THREE.Mesh;
      const silhouetteIndices = overview.geometry.index!;
      const originalSilhouette = Array.from(silhouetteIndices.array);
      const signIndices = signs.geometry.index!;
      const originalSigns = Array.from(signIndices.array);
      const camera = new THREE.PerspectiveCamera();

      renderer.showDestroyedBuilding(target);
      renderer.showDestroyedBuilding(target);
      root.updateMatrixWorld(true);

      const rubble = root.getObjectsByProperty('name', 'urban-building-rubble') as THREE.Mesh[];
      expect(rubble).toHaveLength(1);
      expect(root.getObjectByName('buildings')!.getObjectByName('urban-building-rubble')).toBeUndefined();
      expect(near.children.filter(child => child.getObjectByName('urban-building')).map(child => child.userData['building']))
        .toEqual([neighbor]);
      expect(silhouetteIndices.array.slice(0, originalSilhouette.length / 2).every(index => index === originalSilhouette[0])).toBe(true);
      expect(signIndices.array.slice(0, originalSigns.length / 2).every(index => index === originalSigns[0])).toBe(true);
      expect(Array.from(silhouetteIndices.array.slice(originalSilhouette.length / 2)))
        .toEqual(originalSilhouette.slice(originalSilhouette.length / 2));
      expect(Array.from(signIndices.array.slice(originalSigns.length / 2)))
        .toEqual(originalSigns.slice(originalSigns.length / 2));

      const geometry = rubble[0]!.geometry;
      const positions = geometry.getAttribute('position');
      const indices = geometry.getIndex()!;
      const vertex = new THREE.Vector3();
      let highest = 0;
      for (let i = 0; i < geometry.drawRange.count; i++) {
        vertex.fromBufferAttribute(positions, indices.getX(i)).applyMatrix4(rubble[0]!.matrixWorld);
        vertex.sub(new THREE.Vector3(target.x, 0, target.z)).applyAxisAngle(new THREE.Vector3(0, 1, 0), -target.rotation);
        expect(Math.abs(vertex.x)).toBeLessThanOrEqual(target.width / 2 + 0.001);
        expect(Math.abs(vertex.z)).toBeLessThanOrEqual(target.depth / 2 + 0.001);
        highest = Math.max(highest, vertex.y);
      }
      expect(highest).toBeGreaterThan(0.5);
      expect(highest).toBeLessThan(target.height / 2);

      for (const height of [25, 3000]) {
        camera.position.set(target.x, height, target.z);
        camera.updateMatrixWorld(true);
        lod.update(camera);
        expect(near.visible).toBe(height === 25);
        const ray = new THREE.Raycaster(new THREE.Vector3(target.x, 10, target.z), new THREE.Vector3(0, -1, 0));
        expect(ray.intersectObjects(rubble)).toHaveLength(0);
        expect(root.getObjectByName('urban-building-rubble')!.parent!.visible).toBe(true);
      }
    } finally {
      renderer.dispose();
    }
  });

  it('restores existing rubble when a map is rendered again', () => {
    const map = city();
    map.buildings = [{ ...shop, destroyed: true }];
    const renderer = new MapRenderer(new THREE.Scene(), 'cities');
    try {
      renderer.render(map);
      renderer.render(map);
      const root = renderer.getMapGroup();
      expect(root.getObjectByName('urban-building')).toBeUndefined();
      expect(root.getObjectsByProperty('name', 'urban-building-rubble')).toHaveLength(1);
    } finally {
      renderer.dispose();
    }
  });

  it.each(['high', 'low'] as const)('coalesces building silhouettes only at the 10 km overview on %s', tier => {
    const map = city();
    map.size = 'large';
    map.width = map.height = 10000;
    const target = { ...shop, rotation: Math.PI / 5 };
    const neighbor = { ...shop, x: 425, z: 22 };
    map.buildings = [target, neighbor];
    const renderer = new MapRenderer(new THREE.Scene(), 'cities', undefined, tier);
    try {
      renderer.render(map);
      const root = renderer.getMapGroup();
      root.updateMatrixWorld(true);
      const district = root.getObjectByName('urban-building-district') as THREE.LOD;
      expect(district).toBeInstanceOf(THREE.LOD);
      const detailed = district.levels[0]!.object;
      const districtMesh = district.levels[1]!.object as THREE.Mesh;
      const chunks = detailed.getObjectsByProperty('name', 'urban-building-overview') as THREE.Mesh[];
      expect(chunks).toHaveLength(2);
      for (const chunk of chunks) {
        expect(chunk.geometry.index).toBe(districtMesh.geometry.index);
        expect(chunk.geometry.getAttribute('position')).toBe(districtMesh.geometry.getAttribute('position'));
      }

      const camera = new THREE.PerspectiveCamera();
      const visibleNames = (height: number) => {
        camera.position.set(target.x, height, target.z);
        camera.updateMatrixWorld(true);
        const names: string[] = [];
        root.traverseVisible(object => {
          if (object instanceof THREE.LOD) object.update(camera);
          if (object instanceof THREE.Mesh) names.push(object.name);
        });
        return names;
      };
      expect(visibleNames(25).filter(name => name === 'urban-building')).toHaveLength(2);
      expect(visibleNames(850).filter(name => name === 'urban-building-overview')).toHaveLength(2);
      const overview = visibleNames(6020);
      expect(overview.filter(name => name === 'urban-building-overview')).toHaveLength(0);
      expect(overview.filter(name => name === 'urban-building-district-silhouette')).toHaveLength(1);

      const index = districtMesh.geometry.index!;
      const { start, count } = chunks[0]!.geometry.drawRange;
      const intact = index.array.slice(start + count);
      renderer.showDestroyedBuilding(target);
      expect(index.array.slice(start, start + count).every(value => value === index.getX(start))).toBe(true);
      expect(index.array.slice(start + count)).toEqual(intact);
      expect(root.getObjectsByProperty('name', 'urban-building-rubble')).toHaveLength(1);

      target.destroyed = true;
      renderer.render(map);
      const restored = root.getObjectByName('urban-building-district-silhouette') as THREE.Mesh;
      expect(restored.geometry.index!.array).toEqual(index.array);
      expect(root.getObjectsByProperty('name', 'urban-building')).toHaveLength(1);
    } finally {
      renderer.dispose();
    }
  });

  it.each(['high', 'low'] as const)('appends rubble in the same chunk without rewriting earlier rubble on %s', tier => {
    const map = city();
    const first = { ...shop };
    const second = { ...shop, x: 44, z: 45 };
    const third = { ...shop, x: 14, z: 44 };
    map.buildings = [first, second, third];
    const renderer = new MapRenderer(new THREE.Scene(), 'cities', undefined, tier);
    try {
      renderer.render(map);
      const root = renderer.getMapGroup();
      renderer.showDestroyedBuilding(first);
      const rubble = root.getObjectByName('urban-building-rubble') as THREE.Mesh;
      const geometry = rubble.geometry;
      const positions = geometry.getAttribute('position') as THREE.BufferAttribute;
      const indices = geometry.getIndex()!;
      const firstIndexCount = geometry.drawRange.count;
      const firstIndices = indices.array.slice(0, firstIndexCount);
      const positionComponents = (Math.max(...firstIndices) + 1) * positions.itemSize;
      const firstPositions = positions.array.slice(0, positionComponents);
      const initialBounds = geometry.boundingBox?.clone();
      let disposed = 0;
      geometry.addEventListener('dispose', () => disposed++);
      positions.clearUpdateRanges();
      indices.clearUpdateRanges();

      renderer.showDestroyedBuilding(second);

      expect(rubble.geometry.id).toBe(geometry.id);
      expect(disposed).toBe(0);
      expect(geometry.drawRange.count).toBe(firstIndexCount * 2);
      expect(indices.array.slice(0, firstIndexCount)).toEqual(firstIndices);
      expect(positions.array.slice(0, positionComponents)).toEqual(firstPositions);
      expect(positions.updateRanges).toEqual([{ start: positionComponents, count: positionComponents }]);
      expect(indices.updateRanges).toEqual([{ start: firstIndexCount, count: firstIndexCount }]);
      expect(geometry.boundingBox!.max.x).toBeGreaterThan(initialBounds!.max.x);

      renderer.showDestroyedBuilding(third);

      expect(root.getObjectsByProperty('name', 'urban-building-rubble')).toEqual([rubble]);
      expect(disposed).toBe(1);
      expect(rubble.geometry.drawRange.count).toBe(firstIndexCount * 3);
      expect(rubble.geometry.getIndex()!.array.slice(0, firstIndexCount)).toEqual(firstIndices);
      expect(rubble.geometry.getAttribute('position').array.slice(0, positionComponents)).toEqual(firstPositions);
    } finally {
      renderer.dispose();
    }
  });

  it('shows dry courtyard and masonry colors in Cairo and wetter color in Jakarta', () => {
    const renderer = new MapRenderer(new THREE.Scene(), 'cities');
    try {
      const paint = (cityId: string) => {
        const map = city();
        map.urban!.cityId = cityId;
        renderer.render(map);
        const root = renderer.getMapGroup();
        const channels = (name: string) => {
          const mesh = root.getObjectByName(name) as THREE.Mesh;
          return Array.from(mesh.geometry.getAttribute('color').array.slice(0, 3));
        };
        return { lawn: channels('urban-lawn'), masonry: channels('urban-building') };
      };
      const cairo = paint('cairo');
      const jakarta = paint('jakarta');
      expect(cairo.lawn[0]).toBeGreaterThan(jakarta.lawn[0]!);
      expect(cairo.masonry).not.toEqual(jakarta.masonry);
    } finally {
      renderer.dispose();
    }
  });

  it('keeps pavement texture coordinates on the ground plane when a street is graded', () => {
    const map = city();
    map.terrain.forEach((row, z) => row.forEach((cell, x) => { cell.elevation = x * 0.11 + z * 0.21; }));
    const renderer = new MapRenderer(new THREE.Scene(), 'cities');
    try {
      renderer.render(map);
      const street = renderer.getMapGroup().getObjectByName('urban-asphalt') as THREE.Mesh;
      const points = street.geometry.getAttribute('position');
      const uv = street.geometry.getAttribute('uv');
      for (let i = 0; i < 4; i++) {
        expect(uv.getX(i)).toBeCloseTo(points.getX(i) / 2);
        expect(uv.getY(i)).toBeCloseTo(points.getZ(i) / 2);
      }
    } finally {
      renderer.dispose();
    }
  });

  it.each(['high', 'low'] as const)('builds a coastal quay only on the landward shore on %s', tier => {
    const map = city();
    map.urban = { blocks: [], cityId: 'tokyo', river: { kind: 'coast', stage: -0.8, sections: [
      { x: -60, north: -60, south: -37 }, { x: 0, north: -60, south: -30 }, { x: 60, north: -60, south: -25 },
    ] } };
    const renderer = new MapRenderer(new THREE.Scene(), 'cities', undefined, tier);
    try {
      renderer.render(map);
      const root = renderer.getMapGroup();
      root.updateMatrixWorld(true);
      const hit = (name: string, z: number) => {
        const ray = new THREE.Raycaster(new THREE.Vector3(0, 10, z), new THREE.Vector3(0, -1, 0));
        return ray.intersectObjects(root.getObjectsByProperty('name', name));
      };
      expect(hit('urban-river-surface', -55)[0]!.point.y).toBeCloseTo(-0.8);
      expect(hit('terrain-chunk-0-0', -55)).toHaveLength(0);
      expect(hit('urban-river-surface', -25)).toHaveLength(0);
      expect(hit('urban-quay-walkway', -29).length).toBeGreaterThan(0);
      expect(hit('urban-quay-walkway', -61.3)).toHaveLength(0);
    } finally {
      renderer.dispose();
    }
  });

  it.each(['high', 'low'] as const)('renders the surveyed river and its bridge on %s', (tier) => {
    const map = city();
    map.urban = {
      blocks: [],
      river: { stage: -0.8, sections: [
        { x: -60, north: 2, south: 23 }, { x: 0, north: -5, south: 15 }, { x: 60, north: 5, south: 29 },
      ] },
    };
    map.waterBodies = [
      { id: 'city-river', type: 'river', width: 21, points: [{ x: -60, z: 12 }, { x: 60, z: 18 }] },
    ];
    map.roads = [map.roads[1]!, {
      id: 'north-quay', type: 'town', width: 6.8,
      points: map.urban.river!.sections.map(({ x, north }) => ({ x, z: north - 7 })),
    }];
    map.intersections = [];
    map.bridges = [{
      id: 'crossing', roadId: 'street', x: 0, z: 5, angle: Math.PI / 2, length: 38, width: 8, deckElevations: [0.12, 0.32],
    }];
    const renderer = new MapRenderer(new THREE.Scene(), 'cities', undefined, tier);
    try {
      renderer.render(map);
      const root = renderer.getMapGroup();
      root.updateMatrixWorld(true);
      const hit = (name: string, x: number, z: number) => {
        const ray = new THREE.Raycaster(new THREE.Vector3(x, 10, z), new THREE.Vector3(0, -1, 0));
        return ray.intersectObjects(root.getObjectsByProperty('name', name));
      };
      expect(hit('urban-river-surface', 0, 5)[0]!.point.y).toBeCloseTo(-0.8);
      expect(hit('urban-river-surface', 0, -7)).toHaveLength(0);
      expect(hit('terrain-chunk-0-0', 0, -4.5)).toHaveLength(0);
      expect(hit('terrain-chunk-0-0', 0, -5.5)[0]!.point.y).toBeCloseTo(0);
      expect(root.getObjectByName('river-city-river')).toBeUndefined();
      expect(hit('urban-quay-walkway', -20, -5)[0]!.point.y).toBeGreaterThan(0);
      expect(hit('urban-quay-verge', -20, -6.3)).toHaveLength(0);
      expect(hit('urban-quay-walkway', 0, -6.8)).toHaveLength(0);
      expect(hit('urban-quay-verge', 0, -8.12)).toHaveLength(0);
      expect(hit('urban-quay-walkway', -4.1, -6.8)).not.toHaveLength(0);
      expect(hit('urban-asphalt', 0, -12)).not.toHaveLength(0);
      expect(hit('urban-asphalt', 0, -30)).not.toHaveLength(0);
      expect(hit('urban-asphalt', 0, 5)).toHaveLength(0);
      expect(hit('merged-bridge-decks', 0, 5)[0]!.point.y).toBeCloseTo(0.22);
      expect(hit('merged-bridge-railings', 3.55, 5)[0]!.point.y).toBeGreaterThan(1.2);
      expect(hit('merged-bridge-railings', 2.75, 5)[0]!.point.y).toBeCloseTo(0.39);
      expect(hit('merged-bridge-railings', 0, 5)).toHaveLength(0);
      expect(hit('urban-asphalt', 1, -14.01)[0]!.point.y).toBeCloseTo(0.12);
    } finally {
      renderer.dispose();
    }
  });
});

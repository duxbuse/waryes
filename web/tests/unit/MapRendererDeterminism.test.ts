import * as THREE from 'three';
import { describe, expect, it, vi } from 'vitest';
import { MapRenderer } from '../../src/game/map/MapRenderer';
import { tacticalInks } from '../../src/game/rendering/tacticalPalette';
import type { GameMap } from '../../src/data/types';
import { flatRenderMap } from './flatRenderMap';

function createMap(seed: number): GameMap {
  const map = flatRenderMap('cities', seed);
  map.captureZones.push({
    id: 'zone-1', name: 'Alpha', x: 0, z: 0, width: 8, height: 8, pointsPerTick: 1,
    owner: 'neutral', captureProgress: 0, objectiveType: 'city_district', visualVariant: 1,
    objectiveX: 0, objectiveZ: 0,
  });
  return map;
}

function summarize(object: THREE.Object3D): unknown {
  return {
    name: object.name,
    position: object.position.toArray().map((value) => Number(value.toFixed(4))),
    rotation: object.rotation.toArray().slice(0, 3).map((value) => Number(value.toFixed(4))),
    visible: object.visible,
    children: object.children.map((child) => summarize(child)),
  };
}

it('replaces subpixel scenery with one road layer while keeping objectives visible at strategic zoom', () => {
  const renderer = new MapRenderer(new THREE.Scene(), 'cities');
  const map = createMap(42);
  map.size = 'xxl';
  map.urban = { blocks: [] };
  map.roads.push({ id: 'main', type: 'town', width: 6, points: [{ x: -12, z: 1 }, { x: 12, z: 1 }] });
  const camera = new THREE.PerspectiveCamera();
  try {
    renderer.render(map);
    const visibleAt = (height: number) => {
      camera.position.y = height;
      renderer.prepareFrame(camera);
      const names: string[] = [];
      renderer.getMapGroup().traverseVisible(object => names.push(object.userData.isZoneLabel ? 'label' : object.name));
      return names;
    };
    expect(visibleAt(120)).toContain('urban-streets');
    const far = visibleAt(100_000);
    expect(far).toEqual(expect.arrayContaining(['label', 'terrain-chunk-0-0', 'overview-roads']));
    expect(far).not.toContain('urban-streets');
    expect(visibleAt(150)).not.toContain('overview-roads');
    expect(visibleAt(150)).toContain('urban-streets');
  } finally {
    renderer.dispose();
  }
});

it('renders the same city district objective tree for the same map seed', () => {
  const renderer = new MapRenderer(new THREE.Scene(), 'cities');
  const renderObjective = () => {
    renderer.render(createMap(12345));
    const objective = renderer.getMapGroup().getObjectByName('objective-city_district');
    expect(objective).toBeDefined();
    return summarize(objective!);
  };
  try {
    expect(renderObjective()).toEqual(renderObjective());
  } finally {
    renderer.dispose();
  }
});

function visibleMeshes(root: THREE.Object3D, cameraY: number) {
  root.updateMatrixWorld(true);
  const camera = new THREE.PerspectiveCamera();
  camera.position.set(0, cameraY, 0);
  camera.updateMatrixWorld();
  root.traverse(object => { if (object instanceof THREE.LOD) object.update(camera); });
  const meshes: THREE.Mesh[] = [];
  root.traverseVisible(object => { if (object instanceof THREE.Mesh) meshes.push(object); });
  return meshes;
}

describe('MapRenderer static scenery', () => {
  it('matches the standard to its owner at creation and after capture', () => {
    const map = createMap(42);
    const zone = map.captureZones[0]!;
    zone.owner = 'enemy';
    const renderer = new MapRenderer(new THREE.Scene(), 'cities');
    try {
      renderer.render(map);
      const flag = visibleMeshes(renderer.getMapGroup(), 30).find(mesh => mesh.userData.isFlag)!;
      const { color } = flag.material as THREE.MeshBasicMaterial;
      expect('#' + color.getHexString()).toBe(tacticalInks.enemy);
      for (const owner of ['neutral', 'player'] as const) {
        renderer.updateAuthoritativeCaptureZone(zone.id, owner, 0, false);
        expect('#' + color.getHexString()).toBe(tacticalInks[owner]);
      }
    } finally { renderer.dispose(); }
  });

  it.each(['supply_cache', 'supply_depot'])('keeps %s models inside narrow urban plazas', objectiveType => {
    const map = createMap(42);
    map.urban = { blocks: [] };
    Object.assign(map.captureZones[0]!, { objectiveType, width: 14, height: 8 });
    const renderer = new MapRenderer(new THREE.Scene(), 'cities');
    try {
      renderer.render(map);
      const root = renderer.getMapGroup();
      root.updateMatrixWorld(true);
      const bounds = new THREE.Box3().setFromObject(root.getObjectByName('objective-' + objectiveType)!);
      expect(Math.max(Math.abs(bounds.min.x), Math.abs(bounds.max.x))).toBeLessThanOrEqual(7);
      expect(Math.max(Math.abs(bounds.min.z), Math.abs(bounds.max.z))).toBeLessThanOrEqual(4);
    } finally {
      renderer.dispose();
    }
  });

  it('batches repeated props per objective and keeps just its silhouette in the distance', () => {
    const map = createMap(42);
    Object.assign(map.captureZones[0]!, { objectiveType: 'supply_cache', objectiveX: 4, objectiveZ: -3 });
    const renderer = new MapRenderer(new THREE.Scene(), 'plains');
    try {
      renderer.render(map);
      const root = renderer.getMapGroup();
      const objective = root.getObjectByName('objective-supply_cache')!;
      const close = visibleMeshes(root, 40);
      const props = close.filter(mesh => mesh.parent?.parent === objective);
      expect(props.some(mesh => mesh instanceof THREE.InstancedMesh && mesh.count >= 36)).toBe(true);
      expect(props.length).toBeLessThanOrEqual(8);
      const post = props.find(mesh => mesh instanceof THREE.InstancedMesh && mesh.count >= 36) as THREE.InstancedMesh;
      const transform = new THREE.Matrix4();
      post.getMatrixAt(0, transform);
      expect(new THREE.Vector3().setFromMatrixPosition(transform.premultiply(post.matrixWorld)).toArray())
        .toEqual([-6, expect.closeTo(0.6), -13]);
      const far = visibleMeshes(root, 900);
      expect(far.filter(mesh => mesh.parent === objective)).toHaveLength(1);
      expect(far.some(mesh => mesh.userData.isFlag)).toBe(true);
      const dispose = vi.spyOn(post, 'dispose');
      const disposeMaterial = vi.spyOn(post.material as THREE.Material, 'dispose');
      renderer.clear();
      expect(dispose).toHaveBeenCalledOnce();
      expect(disposeMaterial).toHaveBeenCalledOnce();
    } finally {
      renderer.dispose();
    }
  });

  it('keeps nearby buildings individually selectable while batching distant chunks', () => {
    const map = createMap(42);
    map.captureZones = [];
    map.buildings = [0, 15, 1000, 1015].map(x => ({
      id: String(x), x, z: 5, width: 6, height: 4, depth: 8, category: 'residential', type: 'house', rotation: Math.PI / 2,
    })) as GameMap['buildings'];
    const renderer = new MapRenderer(new THREE.Scene(), 'plains');
    try {
      renderer.render(map);
      const root = renderer.getMapGroup().getObjectByName('buildings')!;
      const mixed = visibleMeshes(root, 30);
      const far = mixed.filter(mesh => mesh instanceof THREE.InstancedMesh);
      expect(far).toHaveLength(1);
      expect((far[0] as THREE.InstancedMesh).count).toBe(2);
      expect(mixed.find(mesh => mesh.parent?.userData.building === map.buildings[1])!
        .getWorldPosition(new THREE.Vector3()).toArray()).toEqual([15, 2, 5]);
      const house = mixed.filter(mesh => mesh.parent?.userData.building === map.buildings[1]);
      expect(house).toHaveLength(2);
      const roof = house.find(mesh => mesh.name === 'settlement-gable')!;
      expect(roof.geometry.hasAttribute('color')).toBe(true);
      expect(new THREE.Box3().setFromObject(roof).getSize(new THREE.Vector3()).x).toBeCloseTo(8, 0);
      expect(visibleMeshes(root, 1800)).toHaveLength(2);
      expect(visibleMeshes(root, 30)).toEqual(mixed);
      renderer.showDestroyedBuilding(map.buildings[1]!);
      expect(visibleMeshes(root, 30).some(mesh => mesh.parent?.userData.building === map.buildings[1])).toBe(false);
      const distant = visibleMeshes(root, 1800)[0] as THREE.InstancedMesh;
      const transform = new THREE.Matrix4();
      distant.getMatrixAt(1, transform);
      expect(transform.determinant()).toBe(0);
    } finally {
      renderer.dispose();
    }
  });

  it('fits each rural tower into one mesh inside its surveyed footprint', () => {
    const map = createMap(42);
    map.buildings = ['windmill', 'water_tower', 'silo', 'silo_cluster'].map((subtype, i) => ({
      id: subtype, subtype, type: 'house', category: 'agricultural', x: i * 16, z: 0,
      width: 8, depth: 8, height: 9,
    })) as GameMap['buildings'];
    const renderer = new MapRenderer(new THREE.Scene(), 'plains');
    try {
      renderer.render(map);
      const group = renderer.getMapGroup().getObjectByName('buildings')!;
      const near = visibleMeshes(group, 30);
      for (const building of map.buildings) {
        const parts = near.filter(mesh => mesh.parent?.userData.building === building);
        expect(parts, building.id).toHaveLength(1);
        const mesh = parts[0]!;
        expect(mesh.geometry.hasAttribute('color'), building.id).toBe(true);
        const bounds = new THREE.Box3().setFromObject(mesh);
        expect(bounds.min.y).toBeCloseTo(0);
        expect(bounds.max.y).toBeCloseTo(building.height);
        expect(Math.max(bounds.max.x - building.x, building.x - bounds.min.x)).toBeLessThanOrEqual(4);
        expect(Math.max(bounds.max.z, -bounds.min.z)).toBeLessThanOrEqual(4);
      }
    } finally { renderer.dispose(); }
  });
});

it.each([3, 6, 9, 12])('allocates visible fill slots for all %i objectives', count => {
  const map = createMap(42);
  const { objectiveType: _, ...zone } = map.captureZones[0]!;
  map.captureZones = Array.from({ length: count }, (_, i) => ({ ...zone, id: 'zone-' + i }));
  const renderer = new MapRenderer(new THREE.Scene(), 'plains');
  try {
    renderer.render(map);
    const shader = renderer.getTerrainZoneShader()!;
    const atlas = shader['captureAtlas'];
    expect(atlas.image.width).toEqual(count * 128);
    const areas = renderer.getMapGroup().getObjectByName('capture-areas') as THREE.Mesh;
    const attribute = areas.geometry.getAttribute('area');
    expect(new Set(Array.from({ length: attribute.count }, (_, i) => attribute.getZ(i))).size).toBe(count);
    shader.updateFillAtlasSlot(count - 1, new Uint8Array(128 * 128 * 4).fill(192));
    expect(atlas.image.data.at(-1)).toEqual(192);
    expect(atlas.image.data[0]).not.toEqual(192);
  } finally {
    renderer.dispose();
  }
});

it('batches reinforcement markers, excludes enemy entry points and keeps overlays out of raycasts', () => {
  const map = createMap(42);
  map.captureZones = [];
  map.entryPoints = Array.from({ length: 6 }, (_, i) => ({
    id: 'entry-' + i, x: i * 4, z: -10, type: 'dirt', spawnRate: 1, queue: [], rallyPoint: null,
    team: i === 5 ? 'enemy' : 'player',
  }));
  map.resupplyPoints = map.entryPoints.map(({ id, x, z, team }) => ({
    id, x, z, team, radius: 5, direction: 0, capacity: 1, isActive: true,
  }));
  const renderer = new MapRenderer(new THREE.Scene(), 'plains');
  try {
    renderer.render(map);
    const group = renderer.getMapGroup();
    const entries = group.getObjectByName('entry-points')!;
    const arrows = group.getObjectByName('resupply-points')!;
    const markers = visibleMeshes(entries, 100);
    expect(markers.length).toBeGreaterThan(0);
    expect(markers.length).toBeLessThanOrEqual(3);
    expect(markers.every(mesh => mesh instanceof THREE.InstancedMesh && mesh.count === 5)).toBe(true);
    expect(visibleMeshes(arrows, 100)).toHaveLength(1);
    const supply = visibleMeshes(arrows, 100)[0] as THREE.InstancedMesh;
    const matrix = new THREE.Matrix4();
    supply.getMatrixAt(0, matrix);
    supply.geometry.computeBoundingBox();
    const area = supply.geometry.boundingBox!.clone().applyMatrix4(matrix);
    expect(area.max.x - area.min.x).toBeCloseTo(2 * map.resupplyPoints[0]!.radius);
    expect(area.max.z - area.min.z).toBeCloseTo(2 * map.resupplyPoints[0]!.radius);
    const ray = new THREE.Raycaster(new THREE.Vector3(0, 20, -10), new THREE.Vector3(0, -1, 0));
    expect(ray.intersectObjects([entries, arrows])).toHaveLength(0);
    const dispose = vi.spyOn(markers[0]!.material as THREE.Material, 'dispose');
    renderer.clear();
    expect(dispose).toHaveBeenCalledOnce();
  } finally {
    renderer.dispose();
  }
});

import * as THREE from 'three';
import { describe, expect, it, vi } from 'vitest';
import { generateCountrysideMap } from '@shared/maps/countryside/generateCountrysideMap';
import { getTravelElevation } from '@shared/simulation/BridgeTravelElevation';
import { getTerrainElevation } from '@shared/simulation/TerrainElevation';
import type { Bridge, GameMap } from '../../src/data/types';
import { planFieldDitches } from '../../src/game/map/countryside/fieldDitches';
import { MapRenderer } from '../../src/game/map/MapRenderer';

function makeMap(): GameMap {
  const bridge: Bridge = { id: 'main', x: 0, z: 0, angle: 0, width: 10, length: 60, deckElevations: [3, 5] };
  const gate = { id: 'farm-gate', point: { x: -100, z: 80 }, start: { x: -104, z: 80 }, end: { x: -96, z: 80 }, fields: [0] };
  const track = { id: 'farm-track', width: 4, points: [{ x: -100, z: 0 }, gate.point, { x: -100, z: 105 }] };
  return {
    seed: 46, size: 'large', biome: 'plains', width: 400, height: 400, cellSize: 40, baseElevation: 0, maxElevation: 0,
    terrain: Array.from({ length: 10 }, () => Array.from({ length: 10 }, () => ({ type: 'field', cover: 'none', elevation: 0 }))),
    roads: [
      { id: 'west', type: 'highway', width: 10, points: [{ x: -150, z: 0 }, track.points[0]!] },
      { id: 'west-approach', type: 'highway', width: 10, points: [track.points[0]!, { x: -30, z: 0 }] },
      { id: 'east-approach', type: 'highway', width: 10, points: [{ x: 30, z: 0 }, { x: 150, z: 0 }] },
      { ...track, type: 'dirt' },
    ],
    intersections: [], buildings: [], settlements: [], captureZones: [], deploymentZones: [], resupplyPoints: [], entryPoints: [], terrainFeatures: [],
    bridges: [bridge],
    waterBodies: [{ id: 'river-valley', type: 'river', width: 50, points: [{ x: 0, z: -200 }, { x: 0, z: 200 }] }],
    countryside: {
      river: [{ z: -200, west: -25, east: 25, stage: -2 }, { z: 0, west: -22, east: 32, stage: -2 }, { z: 200, west: -24, east: 26, stage: -2 }],
      paddocks: [{ points: [{ x: -125, z: 80 }, { x: -75, z: 80 }, { x: -75, z: 120 }, { x: -125, z: 120 }], rowAngle: 0 }],
      farmAccess: { gates: [gate], tracks: [track], farmsteads: [], roadConnections: [] },
      fences: [{ start: { x: -125, z: 80 }, end: gate.start }, { start: gate.end, end: { x: -75, z: 80 } }],
      windbreaks: [{ id: 'windbreak', fields: [0], start: { x: -122, z: 118 }, end: { x: -78, z: 118 }, trees: [{ x: -112, z: 118, height: 4, radius: 1.5 }] }],
    },
  };
}

function vertexNear(mesh: THREE.Mesh, x: number, y: number, z: number): boolean {
  const positions = mesh.geometry.getAttribute('position');
  for (let vertex = 0; vertex < positions.count; vertex++) {
    if (Math.abs(positions.getX(vertex) - x) < 0.001
      && Math.abs(positions.getY(vertex) - y) < 0.001
      && Math.abs(positions.getZ(vertex) - z) < 0.001) return true;
  }
  return false;
}

describe('MapRenderer countryside surfaces', () => {
  it('builds native terrain, joined roads, draped paddocks and dry bridge connections from the generated data', () => {
    const canvas = vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue(null);
    const renderer = new MapRenderer(new THREE.Scene(), 'plains');
    try {
      renderer.render(makeMap());
      const group = renderer.getMapGroup();
      const pavement = group.getObjectByName('countryside-road-highway') as THREE.Mesh;
      const deck = group.getObjectByName('merged-bridge-decks') as THREE.Mesh;
      expect(pavement).toBeInstanceOf(THREE.Mesh);
      expect(vertexNear(pavement, -30, 3, -5)).toBe(true);
      expect(vertexNear(deck, -30, 3, -5)).toBe(true);
      expect(vertexNear(pavement, 30, 5, 5)).toBe(true);
      expect(vertexNear(deck, 30, 5, 5)).toBe(true);
      const river = group.getObjectByName('river-river-valley') as THREE.Mesh;
      expect(river).toBeInstanceOf(THREE.Mesh);
      expect((river.material as THREE.ShaderMaterial).polygonOffset).toBe(false);
      const shore = river.geometry.getAttribute('shoreDistance');
      expect(shore.getX(0)).toBe(0);
      expect(shore.getX(8)).toBeCloseTo(25);
      expect(shore.getX(16)).toBe(0);
      expect(group.getObjectByName('countryside-road-junctions')).toBeInstanceOf(THREE.Group);
      expect(group.getObjectByName('countryside-farm-tracks')).toBeInstanceOf(THREE.Mesh);
      expect(group.getObjectByName('paddock-surfaces')).toBeInstanceOf(THREE.Mesh);
      expect(group.getObjectByName('farm-gate-posts')).toBeInstanceOf(THREE.InstancedMesh);
      expect(group.getObjectByName('paddock-fence-wire')).toBeInstanceOf(THREE.InstancedMesh);
      expect(group.getObjectByName('windbreak-crowns')).toBeInstanceOf(THREE.InstancedMesh);
      expect(group.getObjectByName('countryside-bank-reeds')).toBeInstanceOf(THREE.InstancedMesh);

      const ground = group.getObjectByName('terrain-chunk-0-0') as THREE.Mesh;
      const soil = (ground.material as THREE.MeshStandardMaterial).map;
      expect(soil).toBeInstanceOf(THREE.DataTexture);
      const disposeSoil = vi.spyOn(soil!, 'dispose');

      const { countryside: _features, ...legacyMap } = makeMap();
      const farmMaterial = (group.getObjectByName('countryside-farm-tracks') as THREE.Mesh).material as THREE.MeshStandardMaterial;
      const disposeMaterial = vi.spyOn(farmMaterial, 'dispose');
      const disposeTexture = vi.spyOn(farmMaterial.map!, 'dispose');
      renderer.render(legacyMap);
      expect((river.material as THREE.ShaderMaterial).polygonOffset).toBe(true);
      expect(group.getObjectByName('paddock-surfaces')).toBeUndefined();
      expect(group.getObjectByName('countryside-bank-reeds')).toBeUndefined();
      expect(group.getObjectByName('highway-road-mesh')).toBeInstanceOf(THREE.Mesh);
      expect(disposeMaterial).toHaveBeenCalledOnce();
      expect(disposeTexture).toHaveBeenCalledOnce();
      expect(disposeSoil).toHaveBeenCalledOnce();
    } finally {
      renderer.dispose();
      canvas.mockRestore();
    }
  });

  it('renders a temperate landscape with green summits and broadleaf woodland', () => {
    const renderer = new MapRenderer(new THREE.Scene(), 'plains');
    try {
      const map = makeMap();
      map.terrain[1]![1] = { type: 'forest', cover: 'heavy', elevation: 30 };
      map.maxElevation = 30;
      renderer.render(map);
      const group = renderer.getMapGroup();
      const ground = group.getObjectByName('terrain-chunk-0-0') as THREE.Mesh;
      const colors = ground.geometry.getAttribute('color');
      const summit = new THREE.Color().fromBufferAttribute(colors, 12);
      const meadow = new THREE.Color().fromBufferAttribute(colors, 20);
      expect(summit.g).toBeGreaterThan(summit.b * 1.25);
      expect(meadow.equals(summit)).toBe(false);
      const crowns = group.getObjectByName('countryside-woodland-crowns') as THREE.InstancedMesh;
      expect(crowns).toBeInstanceOf(THREE.InstancedMesh);
      expect(crowns.count).toBeGreaterThan(2);
      group.updateMatrixWorld(true);
      const transform = new THREE.Matrix4();
      crowns.getMatrixAt(0, transform);
      const center = new THREE.Vector3().setFromMatrixPosition(transform);
      crowns.localToWorld(center);
      const ray = new THREE.Raycaster(center.add(new THREE.Vector3(0, 60, 0)), new THREE.Vector3(0, -1, 0));
      expect(ray.intersectObject(crowns)).toEqual([]);
    } finally {
      renderer.dispose();
    }
  });

  it('uses the active texture tier for countryside materials at the same world scale', () => {
    const map = makeMap();
    map.terrain[1]![1] = { type: 'forest', cover: 'heavy', elevation: 0 };
    map.countryside!.fences.push({ start: { x: 110, z: -185 }, end: { x: 110, z: 185 } });
    const surfaces = ['terrain-chunk-0-0', 'countryside-woodland-crowns', 'countryside-paddock-hedges'];

    function inspect(tier: 'high' | 'low') {
      const renderer = new MapRenderer(new THREE.Scene(), 'plains', undefined, tier);
      try {
        renderer.render(map);
        return surfaces.map(name => {
          const mesh = renderer.getMapGroup().getObjectByName(name) as THREE.Mesh;
          const texture = (mesh.material as THREE.MeshStandardMaterial).map!;
          return {
            size: [texture.image.width, texture.image.height],
            repeat: texture.repeat.toArray(),
            geometry: mesh.geometry.getAttribute('position').count,
            instances: mesh instanceof THREE.InstancedMesh ? mesh.count : undefined,
          };
        });
      } finally {
        renderer.dispose();
      }
    }

    const high = inspect('high');
    const low = inspect('low');
    expect(high.map(surface => surface.size)).toEqual([[512, 512], [256, 256], [96, 96]]);
    expect(low.map(surface => surface.size)).toEqual([[128, 128], [64, 64], [32, 32]]);
    expect(low.map(({ size: _size, ...placement }) => placement))
      .toEqual(high.map(({ size: _size, ...placement }) => placement));
  });

  it('renders the ground and bridge elevations used by Seed 46 movement', () => {
    const renderer = new MapRenderer(new THREE.Scene(), 'plains');
    try {
      const map = generateCountrysideMap(46);
      renderer.render(map);
      const group = renderer.getMapGroup();
      group.updateMatrixWorld(true);
      const ground = group.children.filter(child => child.name.startsWith('terrain-chunk-'));
      const deck = group.getObjectByName('merged-bridge-decks')!;
      const ray = new THREE.Raycaster(new THREE.Vector3(0, 500, 0), new THREE.Vector3(0, -1, 0));
      expect(group.getObjectByName('countryside-paddock-hedges')).toBeInstanceOf(THREE.InstancedMesh);
      expect(group.getObjectByName('countryside-paddock-rough-grass')).toBeInstanceOf(THREE.InstancedMesh);

      const terrainAt = (x: number, z: number) => getTerrainElevation(map, x, z);
      const ditch = planFieldDitches(map, map.countryside!, terrainAt).runs[0]!;
      const ditchX = (ditch.start.x + ditch.end.x) / 2;
      const ditchZ = (ditch.start.z + ditch.end.z) / 2;
      ray.ray.origin.set(ditchX, 500, ditchZ);
      expect(ray.intersectObjects(ground, false)).toHaveLength(0);
      const ditchSurfaces = group.children.filter(child => child.name === 'countryside-field-ditches');
      expect(ray.intersectObjects(ditchSurfaces, false)[0]?.point.y).toBeCloseTo(terrainAt(ditchX, ditchZ) - ditch.depth, 2);

      for (const name of ['ferns', 'saplings', 'deadwood']) {
        const layer = group.getObjectByName(`countryside-woodland-${name}`) as THREE.InstancedMesh;
        expect(layer, name).toBeInstanceOf(THREE.InstancedMesh);
        expect(layer.count).toBeGreaterThan(0);
        const detailGroup = layer.parent!;
        const lod = detailGroup.parent as THREE.LOD;
        const camera = new THREE.PerspectiveCamera();
        camera.position.copy(lod.position).add(new THREE.Vector3(0, 35, 0));
        camera.updateMatrixWorld();
        lod.update(camera);
        expect(detailGroup.visible).toBe(true);
        camera.position.y += 900;
        camera.updateMatrixWorld();
        lod.update(camera);
        expect(detailGroup.visible).toBe(false);
      }

      for (const [x, z] of [[-3893, 2911], [1129, -3903], [4981, 4985]] as const) {
        ray.ray.origin.set(x, 500, z);
        expect(ray.intersectObjects(ground, false)[0]?.point.y).toBeCloseTo(getTerrainElevation(map, x, z), 4);
      }
      for (const { x, z } of map.bridges) {
        ray.ray.origin.set(x, 500, z);
        expect(ray.intersectObject(deck, false)[0]?.point.y).toBeCloseTo(getTravelElevation(map, x, z), 4);
      }

      group.traverse(object => {
        if (!(object instanceof THREE.Mesh) || !object.name.startsWith('countryside-')) return;
        const positions = object.geometry.getAttribute('position');
        expect(positions.array.every(Number.isFinite), object.name).toBe(true);
      });
    } finally {
      renderer.dispose();
    }
  });
});

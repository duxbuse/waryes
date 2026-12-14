import * as THREE from 'three';
import { describe, expect, it } from 'vitest';
import { renderFieldEdgePlanting, surveyFieldEdgePlanting } from '../../src/game/map/countryside/fieldEdgePlanting';
import type { Countryside } from '../../src/game/map/countryside/types';

const countryside: Countryside = {
  paddocks: [],
  fences: [
    { start: { x: -110, z: 0 }, end: { x: -3.5, z: 0 } },
    { start: { x: 3.5, z: 0 }, end: { x: 138, z: 0 } },
  ],
  windbreaks: [{
    id: 'windbreak', fields: [], start: { x: -72, z: 0 }, end: { x: -50, z: 0 },
    trees: [{ x: -61, z: 0, height: 5, radius: 2 }],
  }],
  river: [],
  farmAccess: {
    gates: [{
      id: 'gate', point: { x: 0, z: 0 }, start: { x: -3.5, z: 0 }, end: { x: 3.5, z: 0 }, fields: [],
    }],
    tracks: [{ id: 'track', width: 4, points: [{ x: 54, z: -30 }, { x: 54, z: 30 }] }],
    farmsteads: [],
    roadConnections: [],
  },
};
const map = {
  seed: 46, width: 400, height: 400, roads: [], buildings: [], bridges: [],
};
const groundAt = (x: number, z: number) => 2 + x * 0.055 - z * 0.025;
const ditch = (x: number, z: number, margin = 0) =>
  x > 16 - margin && x < 39 + margin && z > 1.2 - margin && z < 3.8 + margin;

describe('physical paddock margins', () => {
  it('surveys distinct hedge groups and grass patches without filling farm entrances, lanes or ditch cuts', () => {
    const detail = surveyFieldEdgePlanting(map, countryside, groundAt, ditch);
    expect(detail).toEqual(surveyFieldEdgePlanting(map, countryside, groundAt, ditch));
    expect(detail.hedges.length).toBeGreaterThan(7);
    expect(detail.roughGrass.length).toBeGreaterThan(12);
    expect(Math.max(...detail.hedges.map(plant => plant.height))).toBeGreaterThan(1.2);
    expect(Math.min(...detail.hedges.map(plant => plant.height))).toBeLessThan(1.8);
    expect(detail.roughGrass.some(plant => plant.z > 1)).toBe(true);
    expect(detail.roughGrass.some(plant => plant.z < -1)).toBe(true);

    for (const plant of [...detail.hedges, ...detail.roughGrass]) {
      expect(Math.hypot(plant.x, plant.z) - plant.radius).toBeGreaterThan(5.5);
      expect(Math.abs(plant.x - 54) - plant.radius).toBeGreaterThan(1.98);
      expect(plant.elevation).toBe(groundAt(plant.x, plant.z));
    }
    expect(detail.hedges.some(plant => plant.x > -72 && plant.x < -50)).toBe(false);
    expect(detail.roughGrass.some(plant => ditch(plant.x, plant.z, plant.radius))).toBe(false);
  });

  it('renders sculpted crowns and individual grass blades above the ground without intercepting orders', () => {
    const group = new THREE.Group();
    const resources = { materials: new Set<THREE.Material>(), textures: new Set<THREE.Texture>() };
    renderFieldEdgePlanting(group, map, countryside, groundAt, resources, 96, ditch);
    group.updateMatrixWorld(true);

    const instances = ['countryside-paddock-hedges', 'countryside-paddock-rough-grass'].map(name => {
      const mesh = group.getObjectByName(name);
      expect(mesh).toBeInstanceOf(THREE.InstancedMesh);
      return mesh as THREE.InstancedMesh;
    });
    for (const mesh of instances) {
      const cell = new THREE.Matrix4();
      mesh.getMatrixAt(0, cell);
      const root = new THREE.Vector3().setFromMatrixPosition(cell).applyMatrix4(mesh.matrixWorld);
      expect(root.y).toBeCloseTo(groundAt(root.x, root.z), 4);
      const dimensions = new THREE.Vector3();
      mesh.geometry.computeBoundingBox();
      mesh.geometry.boundingBox!.getSize(dimensions);
      expect(dimensions.y).toBeGreaterThan(0.7);
      const ray = new THREE.Raycaster(root.add(new THREE.Vector3(0, 50, 0)), new THREE.Vector3(0, -1, 0));
      expect(ray.intersectObject(mesh)).toEqual([]);
      expect(resources.materials.has(mesh.material as THREE.Material)).toBe(true);
    }
  });
});

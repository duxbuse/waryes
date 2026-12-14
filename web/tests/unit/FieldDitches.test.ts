import * as THREE from 'three';
import { describe, expect, it } from 'vitest';
import { cutDitches } from '../../src/game/map/countryside/ditchSurfaceCut';
import { planFieldDitches, renderFieldDitches } from '../../src/game/map/countryside/fieldDitches';
import type { Countryside } from '../../src/game/map/countryside/types';

const groundAt = (x: number, z: number) => 20 + 0.013 * x + 0.018 * z;
const grid = { x: -400, z: -400, stepX: 40, stepZ: 40 };

function fixture() {
  const xPositions = [-200, -100, 0, 100, 200, 300];
  const countryside: Countryside = {
    river: [{ z: -400, west: -360, east: -330, stage: 10 }, { z: 400, west: -360, east: -330, stage: 24 }],
    paddocks: [],
    windbreaks: [],
    fences: xPositions.map(x => ({ start: { x, z: -330 }, end: { x, z: 330 } })),
    farmAccess: {
      gates: xPositions.map((x, index) => ({ id: `gate-${index}`, point: { x, z: -150 },
        start: { x, z: -154 }, end: { x, z: -146 }, fields: [] })),
      tracks: [], farmsteads: [], roadConnections: [],
    },
  };
  const map = { width: 800, height: 800, cellSize: 40, seed: 46, buildings: [],
    roads: [{ id: 'lane', type: 'dirt' as const, width: 6, points: [{ x: -300, z: 0 }, { x: 360, z: 0 }] }],
  };
  return planFieldDitches(map, countryside, groundAt);
}

describe('field drainage ditches', () => {
  it('plans repeatable drains with clear openings at lanes and farm gates', () => {
    const plan = fixture();
    expect(plan.runs.length).toBeGreaterThan(0);
    expect(plan.runs).toEqual(fixture().runs);
    for (const run of plan.runs) {
      const x = (run.start.x + run.end.x) / 2;
      const z = (run.start.z + run.end.z) / 2;
      expect(Math.abs(x / 100 - Math.round(x / 100))).toBeGreaterThan(0.01);
      expect(plan.contains(x, z)).toBe(true);
      expect(plan.contains(x, 0, 3)).toBe(false);
      expect(plan.contains(x, -150, 3)).toBe(false);
    }
  });

  it('cuts a recess in indexed terrain and unindexed field surfaces without losing their attributes', () => {
    const plan = fixture();
    const ditch = plan.runs[0]!;
    const centerX = (ditch.start.x + ditch.end.x) / 2;
    const centerZ = (ditch.start.z + ditch.end.z) / 2;
    const offsetX = 25;
    const offsetZ = -13;
    const makeGround = () => {
      const geometry = new THREE.PlaneGeometry(800, 800, 20, 20);
      geometry.rotateX(-Math.PI / 2);
      const position = geometry.getAttribute('position');
      const value = [];
      for (let i = 0; i < position.count; i++) {
        position.setY(i, groundAt(position.getX(i) + offsetX, position.getZ(i) + offsetZ));
        value.push(45, 5, 2, -0.28);
      }
      geometry.setAttribute('paddockParcel', new THREE.Float32BufferAttribute(value, 4));
      return geometry;
    };

    for (const geometry of [makeGround(), makeGround().toNonIndexed()]) {
      const surface = new THREE.Mesh(geometry);
      surface.position.set(offsetX, 0, offsetZ);
      surface.updateMatrixWorld();
      const ray = new THREE.Raycaster(new THREE.Vector3(centerX, 60, centerZ), new THREE.Vector3(0, -1, 0));
      expect(ray.intersectObject(surface)).toHaveLength(1);
      cutDitches(geometry, plan, offsetX, offsetZ);
      expect(ray.intersectObject(surface)).toHaveLength(0);
      ray.ray.origin.x += 5;
      expect(ray.intersectObject(surface).length).toBeGreaterThan(0);
      const uv = geometry.getAttribute('uv');
      const parcel = geometry.getAttribute('paddockParcel');
      expect(uv.array.every(Number.isFinite)).toBe(true);
      const position = geometry.getAttribute('position');
      expect(uv.count).toBe(position.count);
      expect(parcel.count).toBe(position.count);
      expect(parcel.getX(parcel.count - 1)).toBeCloseTo(45);
      expect(parcel.getY(parcel.count - 1)).toBeCloseTo(5);
      expect(parcel.getZ(parcel.count - 1)).toBeCloseTo(2);
      expect(parcel.getW(parcel.count - 1)).toBeCloseTo(-0.28);
    }

    const group = new THREE.Group();
    renderFieldDitches(group, plan, grid, groundAt, { materials: new Set(), textures: new Set() });
    group.updateMatrixWorld(true);
    const ray = new THREE.Raycaster(new THREE.Vector3(centerX, 60, centerZ), new THREE.Vector3(0, -1, 0));
    const bottom = ray.intersectObject(group, true)[0]?.point.y;
    expect(bottom).toBeCloseTo(groundAt(centerX, centerZ) - ditch.depth, 3);

    const endX = ditch.start.x + ditch.dx;
    const endZ = ditch.start.z + ditch.dz;
    ray.ray.origin.set(endX, 60, endZ);
    const shallowEnd = ray.intersectObject(group, true)[0]?.point.y;
    expect(shallowEnd).toBeGreaterThan(groundAt(endX, endZ) - 0.10);
    const profiles = group.children.map(child => (child as THREE.Mesh).geometry.getAttribute('ditchProfile'));
    expect(profiles.every(profile => profile?.itemSize === 3)).toBe(true);
  });
});

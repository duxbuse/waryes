import * as THREE from 'three';
import { expect, it } from 'vitest';
import { renderPaddocks } from '../../src/game/map/countryside/paddocks';
import type { Countryside, SurfaceResources } from '../../src/game/map/countryside/types';

it('drapes a single batch carrying exact parcel boundaries and meter-scale crop directions', () => {
  const paddocks: Countryside['paddocks'] = [
    { landUse: 'pasture', rowAngle: 0, points: [
      { x: 0, z: 0 }, { x: 28, z: 0 }, { x: 28, z: 28 }, { x: 13, z: 13 }, { x: 0, z: 28 },
    ] },
    { landUse: 'cereal', rowAngle: Math.PI / 4, points: [
      { x: 52, z: 0 }, { x: 90, z: 0 }, { x: 90, z: 40 }, { x: 52, z: 40 },
    ] },
  ];
  const group = new THREE.Group();
  const resources: SurfaceResources = { materials: new Set(), textures: new Set() };
  const groundAt = (x: number, z: number) => x * 0.2 - z * 0.1;
  renderPaddocks(group, {
    paddocks,
    fences: [],
    windbreaks: [],
    river: [],
    farmAccess: { gates: [], tracks: [], farmsteads: [], roadConnections: [] },
  }, { x: 0, z: 0, stepX: 40, stepZ: 40 }, groundAt, null, resources);

  const surfaces = group.getObjectByName('paddock-surfaces') as THREE.Mesh<THREE.BufferGeometry, THREE.MeshStandardMaterial>;
  expect(surfaces.material).toBeInstanceOf(THREE.MeshStandardMaterial);
  expect(resources.textures.size).toBe(1);
  const boundary = [...resources.textures][0] as THREE.DataTexture;
  expect(Array.from(boundary.image.data)).toEqual([
    0, 0, 28, 0, 28, 0, 28, 28, 28, 28, 13, 13, 13, 13, 0, 28, 0, 28, 0, 0,
    52, 0, 90, 0, 90, 0, 90, 40, 90, 40, 52, 40, 52, 40, 52, 0,
  ]);
  expect(boundary.magFilter).toBe(THREE.NearestFilter);
  const position = surfaces.geometry.getAttribute('position');
  const coordinate = surfaces.geometry.getAttribute('paddockCoordinate');
  const parcel = surfaces.geometry.getAttribute('paddockParcel');
  for (let i = 0; i < position.count; i++) {
    const x = position.getX(i);
    const z = position.getZ(i);
    expect(position.getY(i)).toBeCloseTo(groundAt(x, z) + 0.045, 4);
    if (x < 50) {
      expect([parcel.getX(i), parcel.getY(i), parcel.getZ(i)]).toEqual([0, 5, 0]);
      expect(coordinate.getX(i)).toBeCloseTo(z, 5);
      expect(coordinate.getY(i)).toBeCloseTo(x, 5);
    } else {
      expect([parcel.getX(i), parcel.getY(i), parcel.getZ(i)]).toEqual([5, 4, 2]);
      expect(coordinate.getX(i)).toBeCloseTo((z - x) * Math.SQRT1_2, 4);
      expect(coordinate.getY(i)).toBeCloseTo((x + z) * Math.SQRT1_2, 4);
    }
  }
  const terrainRay = new THREE.Raycaster(new THREE.Vector3(5, 50, 5), new THREE.Vector3(0, -1, 0));
  expect(terrainRay.intersectObject(surfaces)).toEqual([]);
});

it('smooths lighting across terrain triangles without moving the field surface', () => {
  const group = new THREE.Group();
  renderPaddocks(group, {
    paddocks: [{ landUse: 'cereal', rowAngle: 0, points: [
      { x: 10, z: 10 }, { x: 70, z: 10 }, { x: 70, z: 25 }, { x: 10, z: 25 },
    ] }],
    fences: [],
    windbreaks: [],
    river: [],
    farmAccess: { gates: [], tracks: [], farmsteads: [], roadConnections: [] },
  }, { x: 0, z: 0, stepX: 40, stepZ: 40 }, x => Math.abs(x - 40) * 0.25, null,
  { materials: new Set(), textures: new Set() });

  const mesh = group.getObjectByName('paddock-surfaces') as THREE.Mesh;
  const positions = mesh.geometry.getAttribute('position');
  const normals = mesh.geometry.getAttribute('normal');
  const seam = Array.from({ length: positions.count }, (_, i) => i).filter(i => positions.getX(i) === 40);
  expect(seam.length).toBeGreaterThan(1);
  for (const i of seam) {
    expect(positions.getY(i)).toBeCloseTo(0.045, 5);
    expect(normals.getX(i)).toBeCloseTo(0, 5);
    expect(normals.getY(i)).toBeCloseTo(1, 5);
  }
});

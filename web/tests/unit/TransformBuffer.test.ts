import { expect, it } from 'vitest';
import { Object3D } from 'three';
import { TransformBuffer } from '../../src/game/rendering/TransformBuffer';

it('smooths visible poses across snapshots, including the shortest turn across north', () => {
  const buffer = new TransformBuffer();
  const mesh = new Object3D();
  mesh.rotation.y = Math.PI - 0.1;
  buffer.begin(1, 0.1);
  buffer.add(mesh, { x: 2, y: 4, z: 6, rotationY: -Math.PI + 0.1 });
  buffer.update(0.05);
  expect(mesh.position.toArray()).toEqual([1, 2, 3]);
  expect(Math.abs(mesh.rotation.y)).toBeCloseTo(Math.PI);
  buffer.update(0.1);
  expect(mesh.position.toArray()).toEqual([2, 4, 6]);
  buffer.clear();
  mesh.position.x = 100;
  buffer.update(0.1);
  expect(mesh.position.x).toBe(100);
});

import { Group, InstancedMesh, Matrix4, PerspectiveCamera, Scene, Vector3 } from 'three';
import { expect, it } from 'vitest';
import type { Game } from '../../src/core/Game';
import { BatchedUnitUIRenderer } from '../../src/game/rendering/BatchedUnitUIRenderer';
import type { Unit } from '../../src/game/units/Unit';

it('packs surviving bars, aligns them with the camera and clears hidden bars', () => {
  const scene = new Scene();
  const camera = new PerspectiveCamera();
  camera.rotation.y = Math.PI / 2;
  const unit = (id: string) => ({ id, mesh: new Group(), health: 50, maxHealth: 100, morale: 75 } as Unit);
  const [first, last] = [unit('first'), unit('last')] as const;
  last.mesh.position.x = 8;
  last.mesh.rotation.y = Math.PI;
  const units = new Map([[first.id, first], [last.id, last]]);
  let visible = true;
  const game = { camera, scene, cameraController: { isTacticalView: false },
    fogOfWarManager: { isUnitVisible: () => visible },
  } as unknown as Game;
  const renderer = new BatchedUnitUIRenderer(game);
  renderer.update(units);
  units.delete(first.id);
  renderer.update(units);
  const bars = scene.children as InstancedMesh[];
  expect(bars).toHaveLength(4);
  expect(bars.every(bar => bar.count === 1)).toBe(true);
  const matrix = new Matrix4();
  bars[0]!.getMatrixAt(0, matrix);
  expect(new Vector3().setFromMatrixPosition(matrix)).toEqual(new Vector3(8, 2.5, 0));
  bars[1]!.getMatrixAt(0, matrix);
  expect(new Vector3().setFromMatrixPosition(matrix).z).toBeCloseTo(0.5);
  expect(new Vector3(1, 0, 0).transformDirection(matrix).z).toBeCloseTo(-1);
  visible = false;
  renderer.update(units);
  expect(bars.every(bar => bar.count === 0)).toBe(true);
  visible = true;
  Object.assign(game.cameraController, { isTacticalView: true });
  renderer.update(units);
  expect(bars.every(bar => !bar.visible || !bar.count)).toBe(true);
  renderer.clear();
  expect(scene.children).toHaveLength(0);
});

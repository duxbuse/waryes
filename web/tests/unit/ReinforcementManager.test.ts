import { expect, it } from 'vitest';
import { Line, Scene, Vector3 } from 'three';
import type { ResupplyPoint } from '@shared/data/types';
import type { Game } from '../../src/core/Game';
import { ReinforcementManager } from '../../src/game/managers/ReinforcementManager';

it('previews the closest friendly entry and reuses its line until the order is cancelled', () => {
  const scene = new Scene();
  const movementModifiers = { attackMove: false, fast: false };
  const manager = new ReinforcementManager({
    scene, inputManager: { movementModifiers }, getElevationAt: (x: number) => x,
  } as unknown as Game);
  const target = new Vector3(1, 0, 0);
  expect(manager.findClosestResupplyPoint(target)).toBeNull();
  const points = [
    { team: 'player', x: 1, z: 0 }, { team: 'enemy', x: 2, z: 0 }, { team: 'enemy', x: 1, z: 4 },
  ] as ResupplyPoint[];
  manager.initialize(points, 'enemy');
  const closest = manager.findClosestResupplyPoint(target)!;
  expect(closest).toBe(points[1]);
  manager.updatePreviewPathFromPoint(closest, target);
  const line = scene.children[0] as Line;
  movementModifiers.fast = true;
  manager.updatePreviewPathFromPoint(closest, target.set(4, 0, 2));
  expect(scene.children).toEqual([line]);
  expect(Array.from(line.geometry.getAttribute('position').array)).toEqual([2, 2.5, 0, 4, 4.5, 2]);
  manager.clearPreviewPath();
  expect(scene.children).toHaveLength(0);
});

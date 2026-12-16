import { it, expect, vi } from 'vitest';
import { type Mesh, Scene, Vector3 } from 'three';
import type { Game } from '../../src/core/Game';
import { MultiplayerBattleSync } from '../../src/game/managers/MultiplayerBattleSync';
import { PathRenderer } from '../../src/game/rendering/PathRenderer';

it('bounds terrain samples for a 125 km order while preserving the exact destination', () => {
  const scene = new Scene();
  let samples = 0;
  const renderer = new PathRenderer(scene, { getElevationAt: () => { samples++; return 0; } } as Game);
  const unit = { id: 'one', ownerId: 'player', position: new Vector3(-62_500, 0, 0) } as any;
  renderer.updatePathQueue(unit, [{ type: 'move', target: new Vector3(62_500, 0, 0) }]);
  const position = (scene.children[0] as Mesh).geometry.getAttribute('position');
  expect(position.getX(position.count - 1)).toBe(62_500);
  expect(samples).toBeLessThanOrEqual(4097);
});

it('preserves queued order previews and skips paused clicks', () => {
  const scene = new Scene();
  const unit = { id: 'one', ownerId: 'player', position: new Vector3() };
  const game = {
    isPaused: false,
    getElevationAt: () => 0,
    unitManager: { getUnitById: () => unit },
  } as unknown as Game;
  Object.assign(game, { pathRenderer: new PathRenderer(scene, game) });
  const sync = new MultiplayerBattleSync(game);
  const submit = vi.fn();
  sync.enableLocalAuthority(submit);
  sync.sendMoveCommand(['one'], 10, 0);
  const first = scene.children[0]!;
  sync.sendMoveCommand(['one'], 10, 12, true);
  expect(scene.children).toContain(first);
  const routes = scene.children.slice();
  Object.assign(game, { isPaused: true });
  sync.sendMoveCommand(['one'], -10, -12);
  expect(scene.children).toEqual(routes);
  expect(submit).toHaveBeenCalledTimes(2);
});

it('batches every dash in a terrain-following route, including pre-orders, into one ribbon', () => {
  const scene = new Scene();
  const unit = { id: 'one', ownerId: 'player', position: new Vector3() } as any;
  const renderer = new PathRenderer(scene, { getElevationAt: (x: number) => x / 10 } as Game);
  const goal = new Vector3(200, 0, 0);
  renderer.showPreOrderPath(unit, unit.position, goal);
  const count = () => {
    let n = 0;
    scene.traverse((o) => {
      if (o.type === 'Mesh') n++;
    });
    return n;
  };
  expect(count()).toBe(2);
  renderer.clearAllPreOrderPaths();
  expect(count()).toBe(0);
  renderer.updatePathQueue(unit, [{ type: 'attackMove', target: goal }]);
  expect(count()).toBe(2);
  const ribbon = scene.children[0] as import('three').Mesh;
  const geometry = ribbon.geometry;
  expect(geometry.index!.count).toBeGreaterThan(500);
  expect(geometry.getAttribute('position').getY(40)).toBeGreaterThan(2);
  unit.position.x = 110;
  renderer.update(0.5);
  expect(geometry.drawRange.start).toBeGreaterThan(240);
  renderer.update(10);
  expect(count()).toBe(0);
});

import { expect, it, vi } from 'vitest';
import { Game, GamePhase } from '../../src/core/Game';

it('updates input during deployment and shows battle effects only during active play', () => {
  const game = Object.create(Game.prototype);
  const input = vi.fn(), effects = vi.fn();
  const visual = { update: vi.fn() };
  Object.assign(game, {
    _phase: GamePhase.Setup, cameraController: visual, buildingManager: visual,
    inputManager: { update: input }, selectionManager: visual, unitManager: visual,
    fogOfWarManager: visual, clientVisualLifecycle: visual, screenManager: visual,
    damageNumberManager: visual, visualEffectsManager: { update: effects }, spatialAudioManager: visual,
  });
  game.update(0.01);
  expect(input).toHaveBeenCalledOnce();
  expect(effects).not.toHaveBeenCalled();
  game._phase = GamePhase.Battle;
  game.update(0.01);
  game._isPaused = true;
  game.update(0.01);
  expect(input).toHaveBeenCalledTimes(2);
  expect(effects).toHaveBeenCalledOnce();
});

import { gameRNG } from '@shared/utils/DeterministicRNG';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { Game, GamePhase } from '../../src/core/Game';

describe('Game performance diagnostics', () => {
  afterEach(() => {
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
  });

  it.each([GamePhase.MainMenu, GamePhase.Victory])('skips WebGL when the %s covers the battlefield', phase => {
    const game = Object.create(Game.prototype);
    game._phase = phase;
    game.renderer = { render: vi.fn() };
    game.clientVisualLifecycle = { render: vi.fn() };
    game.render();
    expect(game.renderer.render).not.toHaveBeenCalled();
  });

  it('isolates slow-frame diagnostics from simulation randomness', () => {
    const diagnosticsRng = vi.spyOn(gameRNG, 'next');
    const game = Object.create(Game.prototype) as Game;
    const randomSpy = vi.spyOn(Math, 'random').mockReturnValue(0.99);
    const warnSpy = vi.spyOn(console, 'warn').mockImplementation(() => {});
    const logSpy = vi.spyOn(console, 'log').mockImplementation(() => {});
    const nowSpy = vi.spyOn(performance, 'now');

    vi.stubGlobal('requestAnimationFrame', vi.fn());

    (game as any)._isRunning = true;
    (game as any)._lastTime = 970;
    (game as any)._phase = GamePhase.Battle;
    (game as any).update = Game.prototype.update;
    (game as any).render = vi.fn();
    (game as any).updateFps = vi.fn();
    (game as any).cameraController = { update: vi.fn() };
    (game as any).buildingManager = { update: vi.fn() };
    (game as any).pathRenderer = { update: vi.fn() };
    (game as any).instancedUnitRenderer = { update: vi.fn() };
    (game as any).batchedUIRenderer = { update: vi.fn() };
    (game as any).tacticalIconRenderer = { update: vi.fn() };
    (game as any).inputManager = { update: vi.fn(), isLOSPreviewActive: false, mousePosition: { x: 0, y: 0 } };
    (game as any).clientVisualLifecycle = { update: vi.fn(), render: vi.fn() };
    for (const name of ['selectionManager', 'unitManager', 'fogOfWarManager', 'visualEffectsManager',
      'spatialAudioManager', 'damageNumberManager']) Object.assign(game, { [name]: { update: vi.fn() } });
    (game as any).screenManager = { update: vi.fn() };
    (game as any).benchmarkManager = { update: vi.fn() };

    (game as any).gameLoop(1000);

    expect(diagnosticsRng).not.toHaveBeenCalled();
    expect(randomSpy).not.toHaveBeenCalled();
    expect(warnSpy).not.toHaveBeenCalled();
    expect(logSpy).not.toHaveBeenCalled();
    expect(nowSpy).not.toHaveBeenCalled();
  });
});

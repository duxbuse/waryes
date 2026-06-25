import { afterEach, describe, expect, it, vi } from 'vitest';
import { Game, GamePhase } from '../../src/core/Game';

describe('Game performance diagnostics', () => {
  afterEach(() => {
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
  });

  it('uses the shared simulation RNG for slow-frame diagnostics', () => {
    const diagnosticsRng = {
      next: vi.fn()
        .mockReturnValueOnce(0.04)
        .mockReturnValueOnce(0.04),
    };
    const game = Object.create(Game.prototype) as Game;
    const randomSpy = vi.spyOn(Math, 'random').mockReturnValue(0.99);
    const warnSpy = vi.spyOn(console, 'warn').mockImplementation(() => {});
    const logSpy = vi.spyOn(console, 'log').mockImplementation(() => {});
    const nowSpy = vi.spyOn(performance, 'now')
      .mockReturnValueOnce(100)
      .mockReturnValueOnce(101)
      .mockReturnValueOnce(102)
      .mockReturnValueOnce(103)
      .mockReturnValueOnce(128)
      .mockReturnValueOnce(129)
      .mockReturnValueOnce(130)
      .mockReturnValueOnce(131);

    vi.stubGlobal('requestAnimationFrame', vi.fn());

    (game as any)._isRunning = true;
    (game as any)._lastTime = 970;
    (game as any)._lastFrameTime = 970;
    (game as any)._accumulator = 0;
    (game as any)._phase = GamePhase.Battle;
    (game as any).getSimContext = () => ({ rng: diagnosticsRng });
    (game as any).fixedUpdate = vi.fn();
    (game as any).update = Game.prototype.update;
    (game as any).render = vi.fn();
    (game as any).updateFps = vi.fn();
    (game as any).cameraController = { update: vi.fn() };
    (game as any).buildingManager = { update: vi.fn() };
    (game as any).pathRenderer = { update: vi.fn() };
    (game as any).instancedUnitRenderer = { update: vi.fn() };
    (game as any).batchedUIRenderer = { update: vi.fn() };
    (game as any).tacticalIconRenderer = { update: vi.fn() };
    (game as any).inputManager = { isLOSPreviewActive: false, mousePosition: { x: 0, y: 0 } };
    (game as any).clientVisualLifecycle = { update: vi.fn(), render: vi.fn() };
    (game as any).battleRuntime = {
      fixedUpdateManagers: vi.fn(),
      updateManagers: vi.fn(),
    };
    (game as any).battleRuntimeGraph = {};
    (game as any).screenManager = { update: vi.fn() };
    (game as any).benchmarkManager = { update: vi.fn() };

    (game as any).gameLoop(1000);

    expect(diagnosticsRng.next).toHaveBeenCalledTimes(2);
    expect(randomSpy).not.toHaveBeenCalled();
    expect(warnSpy).toHaveBeenCalledTimes(2);
    expect(logSpy).toHaveBeenCalled();
    expect(nowSpy).toHaveBeenCalled();
  });
});

import * as THREE from 'three';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { Game } from '../../src/core/Game';
import { VisualEffectsManager } from '../../src/game/effects/VisualEffects';

const createGame = (): Game =>
  ({
    scene: new THREE.Scene(),
    getSimContext: () => ({ rng: { next: () => 0.5 } }),
  }) as unknown as Game;

describe('VisualEffectsManager', () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('uses the injected RNG when spawning collision effects', () => {
    const game = createGame();
    const rng = vi.fn()
      .mockReturnValueOnce(0.25)
      .mockReturnValueOnce(0.25)
      .mockReturnValueOnce(0.5)
      .mockReturnValueOnce(0.75);

    const manager = new VisualEffectsManager(game, () => rng());
    const randomSpy = vi.spyOn(Math, 'random').mockImplementation(() => 0.123);

    manager.spawnCollisionEffect(new THREE.Vector3(1, 2, 3), true, 0.03);
    manager.update(0.005);

    const visibleSprites = game.scene.children.filter(
      (child): child is THREE.Sprite => child instanceof THREE.Sprite && child.visible
    );

    expect(visibleSprites).toHaveLength(1);
    expect(visibleSprites[0]!.position.x).toBeLessThan(1);
    expect(visibleSprites[0]!.position.y).toBeGreaterThan(2);
    expect(visibleSprites[0]!.position.z).toBeGreaterThan(3);
    expect(rng).toHaveBeenCalledTimes(4);
    expect(randomSpy).not.toHaveBeenCalled();
  });
});

import * as THREE from 'three';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { Game } from '../../src/core/Game';
import { VisualEffectsManager } from '../../src/game/effects/VisualEffects';

const createGame = (): Game =>
  ({
    scene: new THREE.Scene(),
  }) as unknown as Game;

describe('VisualEffectsManager', () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it('shares one material across impact sprites and disposes it once', () => {
    const game = createGame();
    const manager = new VisualEffectsManager(game);
    const sprites = game.scene.children.filter((child): child is THREE.Sprite => child instanceof THREE.Sprite);
    expect(sprites).toHaveLength(100);
    const materials = new Set(sprites.map(sprite => sprite.material));
    expect(materials.size).toBe(1);
    const dispose = vi.spyOn(sprites[0]!.material, 'dispose');

    manager.spawnCollisionEffect(new THREE.Vector3(1, 2, 3), true, 10);
    expect(sprites.every(sprite => sprite.visible)).toBe(true);
    manager.dispose();
    manager.dispose();
    expect(game.scene.children).toHaveLength(0);
    expect(dispose).toHaveBeenCalledTimes(1);
  });

  it('prepares the impact shader against the battle scene without displaying a sprite', async () => {
    const compileAsync = vi.fn(async (_preview: THREE.Scene, _camera: THREE.Camera, _battle: THREE.Scene) => {});
    const scene = new THREE.Scene();
    scene.fog = new THREE.Fog(0x1a1a2e, 5000, 25000);
    const camera = new THREE.PerspectiveCamera();
    const game = { scene, camera, renderer: { compileAsync } } as unknown as Game;
    const manager = new VisualEffectsManager(game, () => 0.5);
    try {
      await manager.prepareImpactRendering();
      const [preview, compiledCamera, battle] = compileAsync.mock.calls[0]!;
      const previewSprite = preview.children[0] as THREE.Sprite;
      expect(preview.children).toHaveLength(1);
      expect(previewSprite.material).toBe((scene.children[0] as THREE.Sprite).material);
      expect(compiledCamera).toBe(camera);
      expect(battle).toBe(scene);
      expect(scene.children.every(sprite => !sprite.visible)).toBe(true);
    } finally {
      manager.dispose();
    }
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

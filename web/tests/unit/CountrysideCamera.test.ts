import { PerspectiveCamera } from 'three';
import { describe, expect, it } from 'vitest';
import { getTerrainElevation } from '@shared/simulation/TerrainElevation';
import { CameraController } from '../../src/core/CameraController';
import { Game } from '../../src/core/Game';
import { MapGenerator } from '@shared/maps/generation/MapGenerator';

describe('camera over countryside terrain', () => {
  it('focuses level with the selected ground and uses height above it for tactical view', () => {
    const camera = new PerspectiveCamera();
    const controller = new CameraController(camera, document.createElement('canvas'));
    controller.setBounds(10_000, 10_000, () => 240);
    controller.setPosition(-1000, 500);
    controller.setHeight(30);
    controller.update(10);

    expect(camera.position.y).toBeCloseTo(270);
    expect(camera.position.z).toBeCloseTo(500 + 30 / Math.tan(55 * Math.PI / 180));
    expect(controller.height).toBeCloseTo(30);
    expect(controller.isTacticalView).toBe(false);

    controller.setBounds(300, 300);
    controller.update(10);
    expect(camera.position.y).toBeCloseTo(30);
  });

  it('can frame a distant deployment before the first rendered frame', () => {
    const camera = new PerspectiveCamera();
    const controller = new CameraController(camera, document.createElement('canvas'));
    controller.setBounds(10_000, 10_000, () => 160);
    controller.setHeight(240);
    controller.setPosition(-3600, 2300, true);

    expect(camera.position.x).toBe(-3600);
    expect(camera.position.y).toBe(400);
    expect(camera.position.z).toBeCloseTo(2300 + 240 / Math.tan(55 * Math.PI / 180));
  });
});

describe('camera over a named Urban map', () => {
  it('keeps close zoom above raised terrain with the standard Urban zoom speed', () => {
    const camera = new PerspectiveCamera();
    camera.position.y = 150;
    const canvas = document.createElement('canvas');
    document.body.appendChild(canvas);
    const controller = new CameraController(camera, canvas);
    const game: Game = Object.assign(Object.create(Game.prototype), { cameraController: controller });
    const city = new MapGenerator(46, 'medium', undefined, 'mexico-city').generate();
    const x = -400;
    const z = -400;
    const ground = getTerrainElevation(city, x, z);

    try {
      game['configureCameraForMap'](city);
      controller.setPosition(x, z, true);
      expect(ground).toBeGreaterThan(8);
      expect(camera.position.y).toBeCloseTo(ground + 150);

      controller.setHeight(28);
      canvas.dispatchEvent(new WheelEvent('wheel', { bubbles: true, deltaY: -1 }));
      controller.update(10);
      expect(controller.height).toBeCloseTo(8);
      expect(camera.position.y).toBeCloseTo(ground + 8);

      game['configureCameraForMap']({ ...city, urban: { blocks: city.urban!.blocks } });
      controller.setPosition(x, z, true);
      expect(camera.position.y).toBeCloseTo(8);
    } finally {
      canvas.remove();
    }
  });
});

import { PerspectiveCamera, Scene, Vector3 } from 'three';
import { describe, expect, it } from 'vitest';
import { getTerrainElevation } from '@shared/simulation/TerrainElevation';
import { CameraController } from '../../src/core/CameraController';
import { Game } from '../../src/core/Game';
import { MapGenerator } from '@shared/maps/generation/MapGenerator';
import { MapRenderer } from '../../src/game/map/MapRenderer';
import { flatRenderMap } from './flatRenderMap';

describe('camera over countryside terrain', () => {
  it('picks distant ground consistently from the overview and the tactical camera', () => {
    const camera = new PerspectiveCamera(60, 16 / 9, 0.35, 375_000);
    const controller = new CameraController(camera, document.createElement('canvas'));
    const renderer = new MapRenderer(new Scene(), 'cities');
    const game: Game = Object.assign(Object.create(Game.prototype), {
      camera, cameraController: controller, clientVisualLifecycle: { map: renderer },
    });
    const map = flatRenderMap('cities', 42, 125_000, 6250);
    map.size = 'xxl';
    map.urban = { blocks: [] };
    const target = new Vector3(-55_000, 0, 53_000);
    try {
      renderer.render(map);
      game['configureCameraForMap'](map);
      for (const height of [125_000, 30]) {
        controller.setHeight(height);
        controller.setPosition(height === 30 ? target.x : 0, height === 30 ? target.z : 0, true);
        renderer.prepareFrame(camera);
        const pixel = target.clone().project(camera);
        const hit = game.screenToWorld((1 + pixel.x) * window.innerWidth / 2, (1 - pixel.y) * window.innerHeight / 2);
        expect(hit?.distanceTo(target)).toBeLessThan(0.01);
      }
    } finally {
      renderer.dispose();
    }
  });

  it('stays above the intervening ridge during a smooth pan', () => {
    const camera = new PerspectiveCamera();
    const controller = new CameraController(camera, document.createElement('canvas'));
    const terrain = (x: number) => 200 * Math.max(0, 1 - Math.abs(x / 500));
    controller.setBounds(125_000, 125_000, terrain);
    controller.setHeight(35);
    controller.setPosition(-500, 0, true);
    controller.setPosition(500, 0);
    controller.update(0.3);
    expect(camera.position.y - terrain(camera.position.x)).toBeCloseTo(35);
  });

  it.each([10_000, 12_500, 15_000, 100_000, 125_000])('zooms from ground detail to a full %i m map', width => {
    const camera = new PerspectiveCamera(60, 16 / 9, 0.1, width * 3);
    const canvas = document.body.appendChild(document.createElement('canvas'));
    const controller = new CameraController(camera, canvas);
    controller.setBounds(width, width, () => 100, width === 10_000);
    const scroll = (deltaY: number) => canvas.dispatchEvent(new WheelEvent('wheel', { bubbles: true, deltaY }));
    try {
      controller.setHeight(35);
      scroll(-1);
      controller.setPosition(0, 0, true);
      expect(controller.height).toBeGreaterThan(20);
      expect(controller.height).toBeLessThan(35);
      scroll(1);
      controller.setPosition(0, 0, true);
      expect(controller.height).toBeCloseTo(35);

      controller.setHeight(240);
      for (let i = 0; i < 24; i++) scroll(1);
      controller.setPosition(0, 0, true);
      for (const z of [-width / 2, width / 2]) {
        const corner = new Vector3(width / 2, 100, z).project(camera);
        expect(Math.max(Math.abs(corner.x), Math.abs(corner.y), Math.abs(corner.z))).toBeLessThan(1);
      }
    } finally {
      canvas.remove();
    }
  });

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

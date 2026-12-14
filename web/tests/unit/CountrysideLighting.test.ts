import { DirectionalLight, Vector3 } from 'three';
import { describe, expect, it } from 'vitest';
import { countrysideNearPlane, countrysidePixelRatio, updateCountrysideSun } from '../../src/game/map/countryside/lighting';

describe('countryside rendering detail', () => {
  it('tracks a distant tactical camera with local shadows and keeps the sun direction stable', () => {
    const sun = new DirectionalLight();
    const heightAt = () => 210;
    expect(updateCountrysideSun(sun, { x: -3500, z: 2400 }, 125, 1.6, heightAt)).toBe(true);
    expect(sun.castShadow).toBe(true);
    expect(sun.target.position.x).toBeCloseTo(-3500, -2);
    expect(sun.target.position.y).toBe(210);
    const direction = new Vector3().subVectors(sun.position, sun.target.position).normalize();
    expect(direction.y).toBeGreaterThan(0.35);
    expect(direction.y).toBeLessThan(0.65);
    expect(updateCountrysideSun(sun, { x: -3500, z: 2400 }, 125, 1.6, heightAt)).toBe(false);
    expect(updateCountrysideSun(sun, { x: 3200, z: -1200 }, 310, 1.6, heightAt)).toBe(true);
    expect(new Vector3().subVectors(sun.position, sun.target.position).normalize().distanceTo(direction)).toBeLessThan(1e-6);
    expect(sun.shadow.camera.right).toBeGreaterThan(400);

    updateCountrysideSun(sun, { x: 3200, z: -1200 }, 2900, 1.6, heightAt);
    expect(sun.castShadow).toBe(false);
  });

  it('uses more detail on high-density displays within the battle canvas budget', () => {
    expect(countrysidePixelRatio(1280, 800, 2)).toBe(1.5);
    expect(countrysidePixelRatio(1920, 1080, 1)).toBe(1);
    expect(countrysidePixelRatio(3840, 2160, 2)).toBe(1);
  });

  it('keeps the near plane close to the camera while improving depth precision at both zooms', () => {
    expect(countrysideNearPlane(5)).toBeLessThan(0.5);
    expect(countrysideNearPlane(225)).toBeGreaterThan(2);
    expect(countrysideNearPlane(4950)).toBeGreaterThan(20);
  });
});

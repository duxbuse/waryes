import { describe, it, expect } from 'vitest';
import * as THREE from 'three';
import { ProjectileCollisionEffect } from '../../src/game/effects/ProjectileCollisionEffect';

describe('ProjectileCollisionEffect', () => {
  const geometry = new THREE.BufferGeometry();
  const material = new THREE.MeshBasicMaterial({ color: 0xffffff });

  it('should be created with correct properties', () => {
    const effect = new ProjectileCollisionEffect(geometry, material);
    expect(effect.active).toBe(false);
    expect(effect.timeAlive).

toBe(0);
    expect(effect.mesh.visible).toBe(false);
  });

  it('should reset correctly', () => {
    const effect = new ProjectileCollisionEffect(geometry, material);
    effect.active = true;
    effect.timeAlive = 5;
    effect.duration = 10;
    effect.mesh.visible = true;

    effect.reset();

    expect(effect.active).toBe(false);
    expect(effect.timeAlive).toBe(0);
    expect(effect.duration).toBe(0);
    expect(effect.mesh.visible).toBe(false);
  });
});
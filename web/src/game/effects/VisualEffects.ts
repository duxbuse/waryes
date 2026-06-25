/**
 * VisualEffects - Manages particle effects for combat
 * Muzzle flashes, explosions, smoke puffs, etc.
 */

import * as THREE from 'three';
import type { Game } from '../../core/Game';
import { ObjectPool } from '../utils/ObjectPool';
import { PooledSprite } from './PooledSprite';
import { VectorPool } from '../utils/VectorPool';

interface Effect {
  id: string;
  timeAlive: number;
  duration: number;
}

/**
 * Particle for high-speed projectile collisions
 */
interface ImpactParticle {
  sprite: THREE.Sprite;
  active: boolean;
  timeAlive: number;
  duration: number;
  velocity: THREE.Vector3;
  scaleGrowth: number;
}

class ParticlePool {
  private particles: ImpactParticle[] = [];

  constructor(private scene: THREE.Scene) {
    for (let i = 0; i < 100; i++) {
      this.particles.push(this.create());
    }
  }

  private create(): ImpactParticle {
    const sprite = new THREE.Sprite();
    sprite.visible = false;
    sprite.renderOrder = 1500;
    this.scene.add(sprite);
    return {
      sprite,
      active: false,
      timeAlive: 0,
      duration: 0,
      velocity: new THREE.Vector3(),
      scaleGrowth: 0
    };
  }

  acquire(): ImpactParticle | null {
    const p = this.particles.find(p => !p.active);
    if (p) p.active = true;
    return p ?? null;
  }

  update(dt: number): void {
    for (const p of this.particles) {
      if (!p.active) continue;
      p.timeAlive += dt;
      if (p.timeAlive >= p.duration) {
        p.active = false;
        p.sprite.visible = false;
      } else {
        p.sprite.position.addScaledVector(p.velocity, dt);
        const s = 1 + (p.scaleGrowth * p.timeAlive);
        p.sprite.scale.set(s, s, 1);
      }
    }
  }

  dispose(): void {
    for (const particle of this.particles) {
      this.scene.remove(particle.sprite);
      const material = particle.sprite.material;
      if (material instanceof THREE.Material) {
        material.dispose();
      }
    }
    this.particles = [];
  }
}

export class VisualEffectsManager {
  private readonly game: Game;
  private readonly rng: () => number;
  private effects: Map<string, Effect> = new Map();
  private nextId = 0;
  private particlePool: ParticlePool;
  
  // Sprite Pools for different visual types
  private muzzlePool!: ObjectPool<PooledSprite>;

  constructor(game: Game, rng: () => number = () => game.getSimContext().rng.next()) {
    this.game = game;
    this.rng = rng;
    this.particlePool = new ParticlePool(game.scene);
  }

  initialize(): void {
    this.muzzlePool = new ObjectPool(() => {
      const s = new PooledSprite(new THREE.Texture(), 'muzzle'); // Placeholder texture
      this.game.scene.add(s.sprite);
      return s;
    }, 50, 100);
  }

  /**
   * Triggered by CombatManager when a projectile hits a unit or terrain
   */
  spawnCollisionEffect(position: THREE.Vector3, isUnitHit: boolean, intensity = 1): void {
    const id = `collision_${this.nextId++}`;
    const duration = (isUnitHit ? 0.6 : 0.4) * intensity;
    
    // 1. Spawn visual particles via high-perf particle pool
    const pCount = Math.max(1, Math.round((isUnitHit ? 15 : 8) * intensity));
    for (let i = 0; i < pCount; i++) {
      const p = this.particlePool.acquire();
      if (!p) break;

      p.active = true;
      p.timeAlive = 0;
      p.duration = duration * (0.8 + this.rng() * 0.4);
      p.sprite.position.copy(position);
      p.sprite.visible = true;
      
      // Random outward burst
      const dir = VectorPool.acquire().set(
        this.rng() - 0.5,
        this.rng() * 0.2, // bias upwards slightly
        this.rng() - 0.5
      ).normalize();

      p.velocity.copy(dir).multiplyScalar(isUnitHit ? 4 : 2);
      p.scaleGrowth = (isUnitHit ? 1.5 : 2.0) * intensity;
    }

    // 2. Register the master effect so it can be tracked/cleaned up
    this.effects.set(id, { id, timeAlive: 0, duration });
  }

  createMuzzleFlash(pos: THREE.Vector3, dir: THREE.Vector3): void {
     const p = this.muzzlePool.acquire();
     if (p) {
       p.activate(pos, .1);
       p.sprite.lookAt(pos.clone().add(dir));
     }
  }

  createDestructionEffect(position: THREE.Vector3): void {
    this.spawnCollisionEffect(position, true, 1.1);
  }

  update(dt: number): void {
    this.particlePool.update(dt);
    const toRemove: string[] = [];
    for (const [id, eff] of this.effects) {
      eff.timeAlive += dt;
      if (eff.timeAlive >= eff.duration) toRemove.push(id);
    }
    toRemove.forEach(id => this.effects.delete(id));
  }

  /**
   * Legacy support for CombatManager: Creates a visible burst at position
   */
  createExplosion(position: THREE.Vector3, size: number): void {
    // Use the incoming size as a simple intensity multiplier.
    this.spawnCollisionEffect(position, true, Math.max(0.75, size));
  }

  dispose(): void {
    this.particlePool.dispose();
    this.muzzlePool?.forEach(sprite => {
      this.game.scene.remove(sprite.sprite);
      const material = sprite.sprite.material;
      if (material instanceof THREE.Material) {
        material.dispose();
      }
    });
    this.effects.clear();
  }
}

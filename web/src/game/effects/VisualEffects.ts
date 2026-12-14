import { gameRNG } from '@shared/utils/DeterministicRNG';
import * as THREE from 'three';
import type { Game } from '../../core/Game';
import { VectorPool } from '../utils/VectorPool';
import { CasualtyEffects } from './CasualtyEffects';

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
  private readonly material = new THREE.SpriteMaterial({ color: 0xffcc7a });

  constructor(private scene: THREE.Scene) {
    for (let i = 0; i < 100; i++) {
      this.particles.push(this.create());
    }
  }

  async prepareRendering(renderer: THREE.WebGLRenderer, camera: THREE.Camera): Promise<void> {
    const shaders = new THREE.Scene();
    shaders.add(new THREE.Sprite(this.material));
    await renderer.compileAsync(shaders, camera, this.scene);
  }

  private create(): ImpactParticle {
    const sprite = new THREE.Sprite(this.material);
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

  getStats() {
    return { active: this.particles.filter(p => p.active).length, total: this.particles.length };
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
        const s = 0.14 * (1 + p.scaleGrowth * p.timeAlive);
        p.sprite.scale.set(s, s, 1);
      }
    }
  }

  clear(): void {
    for (const particle of this.particles) {
      particle.active = false;
      particle.sprite.visible = false;
    }
  }

  dispose(): void {
    if (!this.particles.length) return;
    for (const particle of this.particles) {
      this.scene.remove(particle.sprite);
    }
    this.particles = [];
    this.material.dispose();
  }
}

export class VisualEffectsManager {
  readonly casualties: CasualtyEffects;
  private readonly game: Game;
  private readonly rng: () => number;
  private particlePool: ParticlePool;

  constructor(game: Game, rng: () => number = () => gameRNG.next()) {
    this.game = game;
    this.rng = rng;
    this.particlePool = new ParticlePool(game.scene);
    this.casualties = new CasualtyEffects(game);
  }

  getParticleStats() {
    return this.particlePool.getStats();
  }

  async prepareImpactRendering(): Promise<void> {
    await this.particlePool.prepareRendering(this.game.renderer, this.game.camera);
  }

  spawnCollisionEffect(position: THREE.Vector3, isUnitHit: boolean, intensity = 1): void {
    const duration = (isUnitHit ? 0.6 : 0.4) * intensity;
    
    const pCount = Math.max(1, Math.round((isUnitHit ? 15 : 8) * intensity));
    for (let i = 0; i < pCount; i++) {
      const p = this.particlePool.acquire();
      if (!p) break;

      p.active = true;
      p.timeAlive = 0;
      p.duration = duration * (0.8 + this.rng() * 0.4);
      p.sprite.position.copy(position);
      p.sprite.scale.setScalar(0.14);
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

  }

  update(dt: number): void {
    this.particlePool.update(dt);
    this.casualties.update(dt);
  }

  clear(): void {
    this.particlePool.clear();
    this.casualties.clear();
  }

  dispose(): void {
    this.particlePool.dispose();
    this.casualties.clear();
  }
}

import * as THREE from 'three';
import type { IPoolable } from '../utils/ObjectPool';

export class ProjectileCollisionEffect implements IPoolable {
  mesh: THREE.Mesh;
  active: boolean = false;
  timeAlive: number = 0;
  duration: number = 0;
  initialScale: number = 1;
  targetScale: number = 1;

  constructor(geometry: THREE.BufferGeometry, material: THREE.Material) {
    this.mesh = new THREE.Mesh(geometry, material);
    this.mesh.visible = false;
  }

  reset(): void {
    this.mesh.visible = false;
    this.active = false;
    this.timeAlive = 0;
    this.duration = 0;
    this.initialScale = 1;
    this.targetScale = 1;
    if (this.mesh.material instanceof THREE.Material) {
      this.mesh.material.opacity = 1;
    }
  }

  activate(position: THREE.Vector3, duration: number, scale: number | THREE.Vector3): void {
    this.mesh.position.copy(position);
    this.mesh.visible = true;
    this.active = true;
    this.timeAlive = 0;
    this.duration = duration;
    
    if (typeof scale === 'number') {
      this.mesh.scale.set(scale, scale, scale);
      this.initialScale = scale;
      this.targetScale = scale * 2; // Expand on collision
    } else {
      this.mesh.scale.copy(scale);
      this.initialScale = Math.max(scale.x, Math.max(scale.y, scale.z));
      this.targetScale = this.initialScale * 2;
    }
  }

  update(dt: number): void {
    if (!this.active) return;

    this.timeAlive += dt;
    const progress = Math.min(this.timeAlive / this.duration, 1);

    // Animate scale
    const currentScale = this.initialScale + (this.targetScale - this.initialScale) * progress;
    this.mesh.scale.set(currentScale, currentScale, currentScale);

    // Fade out
    if (this.mesh.material instanceof THREE.Material) {
      this.mesh.material.opacity = 1 - progress;
    }
  }
}
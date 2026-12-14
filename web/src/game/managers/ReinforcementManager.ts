import * as THREE from 'three';
import type { Game } from '../../core/Game';
import type { ResupplyPoint } from '../../data/types';

/** Only the destination preview belongs to the browser. The simulation owns the queue. */
export class ReinforcementManager {
  private points: ResupplyPoint[] = [];
  private preview?: THREE.Line<THREE.BufferGeometry, THREE.LineBasicMaterial>;

  constructor(private readonly game: Game) {}

  initialize(points: ResupplyPoint[], team: ResupplyPoint['team'] = 'player'): void {
    this.clearPreviewPath();
    this.points = points.filter(point => point.team === team);
  }

  findClosestResupplyPoint(worldPos: THREE.Vector3): ResupplyPoint | null {
    let closest = null;
    let distance = Infinity;
    for (const point of this.points) {
      const squared = (point.x - worldPos.x) ** 2 + (point.z - worldPos.z) ** 2;
      if (squared < distance) {
        distance = squared;
        closest = point;
      }
    }
    return closest;
  }

  updatePreviewPathFromPoint(point: ResupplyPoint, target: THREE.Vector3): void {
    if (!this.preview) {
      const geometry = new THREE.BufferGeometry();
      geometry.setAttribute('position', new THREE.BufferAttribute(new Float32Array(6), 3));
      const material = new THREE.LineBasicMaterial({ transparent: true, opacity: 0.6, depthWrite: false });
      this.preview = new THREE.Line(geometry, material);
      this.preview.renderOrder = 100;
      this.game.scene.add(this.preview);
    }
    const { attackMove, reverse, fast } = this.game.inputManager.movementModifiers;
    this.preview.material.color.setHex(attackMove ? 0xff8800 : reverse ? 0x00aaff : fast ? 0x00ff88 : 0x00ff00);
    const positions = this.preview.geometry.getAttribute('position');
    positions.setXYZ(0, point.x, this.game.getElevationAt(point.x, point.z) + 0.5, point.z);
    positions.setXYZ(1, target.x, this.game.getElevationAt(target.x, target.z) + 0.5, target.z);
    positions.needsUpdate = true;
    this.preview.geometry.computeBoundingSphere();
  }

  clearPreviewPath(): void {
    if (!this.preview) return;
    this.preview.removeFromParent();
    this.preview.geometry.dispose();
    this.preview.material.dispose();
    delete this.preview;
  }
}

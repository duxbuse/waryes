import * as THREE from 'three';
import type { Unit } from '../units/Unit';
import type { Game } from '../../core/Game';
import { LAYERS } from '../utils/LayerConstants';

function gradient(empty: number, half: number, full: number) {
  const middle = new THREE.Color(half);
  const high = new THREE.Color(full);
  return Array.from({ length: 201 }, (_, i) => i < 100
    ? new THREE.Color(empty).lerp(middle, i / 100)
    : middle.clone().lerp(high, (i - 100) / 100));
}

const health = gradient(0xff0000, 0xffff00, 0x00ff00);
const morale = gradient(0xff8800, 0x44ddff, 0x4a9eff);
const routing = new THREE.Color(0x666666);
const width = 2;

/** Each bar uses two draws for the entire army. All instances live in world space. */
export class BatchedUnitUIRenderer {
  private readonly plane = new THREE.PlaneGeometry(width, 0.15);
  private readonly background = new THREE.MeshBasicMaterial({
    color: 0x222222, transparent: true, opacity: 0.8, depthTest: false, depthWrite: false,
  });
  private readonly foreground = new THREE.MeshBasicMaterial({
    transparent: true, opacity: 0.9, depthTest: false, depthWrite: false,
  });
  private readonly matrix = new THREE.Matrix4();
  private readonly position = new THREE.Vector3();
  private readonly scale = new THREE.Vector3();
  private readonly meshes: THREE.InstancedMesh[] = [];
  private capacity = 0;

  constructor(private readonly game: Game) {}

  private reserve(size: number): void {
    if (this.capacity >= size) return;
    this.clear();
    this.capacity = Math.max(64, this.capacity * 2, size);
    for (let i = 0; i < 4; i++) {
      const fill = i % 2 === 1;
      const mesh = new THREE.InstancedMesh(this.plane, fill ? this.foreground : this.background, this.capacity);
      mesh.layers.set(LAYERS.RENDER_ONLY);
      mesh.renderOrder = fill ? 1001 : 1000;
      mesh.frustumCulled = false;
      mesh.instanceMatrix.setUsage(THREE.DynamicDrawUsage);
      this.meshes.push(mesh);
      this.game.scene.add(mesh);
    }
  }

  update(units: ReadonlyMap<string, Unit>): void {
    const { camera, cameraController, fogOfWarManager } = this.game;
    let count = 0;
    if (!cameraController.isTacticalView) {
      this.reserve(units.size);
      // Pack visible units every frame so removals and fog leave no holes or stale bars.
      for (const unit of units.values()) {
        if (!unit.mesh.visible || unit.isGarrisoned || unit.health <= 0 || !fogOfWarManager.isUnitVisible(unit)) continue;
        const origin = unit.mesh.position;
        const distance = camera.position.distanceTo(origin);
        const size = 1 + 3 * THREE.MathUtils.clamp((distance - 20) / 130, 0, 1);
        this.bar(count, origin, size, 0, unit.health / unit.maxHealth, health);
        this.bar(count, origin, size, 2, unit.morale / 100, morale, unit.isRouting);
        count++;
      }
    }
    for (const mesh of this.meshes) {
      mesh.count = count;
      if (!count) continue;
      mesh.instanceMatrix.needsUpdate = true;
      if (mesh.instanceColor) mesh.instanceColor.needsUpdate = true;
    }
  }

  private bar(index: number, origin: THREE.Vector3, size: number, layer: 0 | 2,
              value: number, colors: THREE.Color[], retreating = false): void {
    const rotation = this.game.camera.quaternion;
    const fill = THREE.MathUtils.clamp(value, 0, 1);
    const y = layer === 0 ? 0 : -0.4;
    for (let i = 0; i < 2; i++) {
      const fraction = i === 0 ? 1 : fill;
      const mesh = this.meshes[layer + i]!;
      // Anchor the left edge to the background even as the camera turns or zooms.
      this.position.set((fraction - 1) * width / 2, y, 0).multiplyScalar(size).applyQuaternion(rotation).add(origin);
      this.position.y += 2.5;
      this.scale.set(fraction * size, size, size);
      mesh.setMatrixAt(index, this.matrix.compose(this.position, rotation, this.scale));
      if (i === 1) mesh.setColorAt(index, retreating ? routing : colors[Math.round(fill * 200)]!);
    }
  }

  clear(): void {
    for (const mesh of this.meshes) {
      mesh.removeFromParent();
      mesh.dispose();
    }
    this.meshes.length = 0;
    this.capacity = 0;
  }
}

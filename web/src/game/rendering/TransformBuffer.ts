import type { Object3D } from 'three';

interface Pose {
  x: number;
  y: number;
  z: number;
  rotationY: number;
}

/** Dense start + delta columns for interpolating replicated transforms without allocating vectors per frame. */
export class TransformBuffer {
  private readonly meshes: Object3D[] = [];
  private values = new Float32Array(0);
  private elapsed = 0;
  private duration = 0;

  begin(capacity: number, duration: number): void {
    this.clear();
    this.duration = duration;
    if (this.values.length < capacity * 8) this.values = new Float32Array(capacity * 16);
  }

  add(mesh: Object3D, target: Pose): void {
    const p = mesh.position;
    const turn = target.rotationY - mesh.rotation.y;
    if (p.x === target.x && p.y === target.y && p.z === target.z && !turn) return;
    const index = this.meshes.length * 8;
    this.meshes.push(mesh);
    const a = this.values;
    a[index] = p.x;
    a[index + 1] = p.y;
    a[index + 2] = p.z;
    a[index + 3] = mesh.rotation.y;
    a[index + 4] = target.x - p.x;
    a[index + 5] = target.y - p.y;
    a[index + 6] = target.z - p.z;
    a[index + 7] = Math.atan2(Math.sin(turn), Math.cos(turn));
  }

  update(dt: number): void {
    if (!this.meshes.length) return;
    this.elapsed += dt;
    const t = Math.min(1, this.elapsed / this.duration);
    const a = this.values;
    for (let i = 0; i < this.meshes.length; i++) {
      const mesh = this.meshes[i]!;
      const j = i * 8;
      mesh.position.set(a[j]! + t * a[j + 4]!, a[j + 1]! + t * a[j + 5]!, a[j + 2]! + t * a[j + 6]!);
      mesh.rotation.y = a[j + 3]! + t * a[j + 7]!;
    }
    if (t === 1) this.clear();
  }

  clear(): void {
    this.meshes.length = 0;
    this.elapsed = 0;
  }
}

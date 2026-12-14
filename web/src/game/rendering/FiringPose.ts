import * as THREE from 'three';
import type { Mount } from '../units/UnitModelBuilder';
import type { Unit } from '../units/Unit';
import type { Gait } from './Gait';
import type { MuzzleFlashes } from '../effects/MuzzleFlashes';

/** One matrix per independently moving mount in the merged formation. */
export class FiringPose {
  private readonly width: number;
  private readonly data: Float32Array<ArrayBuffer>;
  readonly texture: THREE.DataTexture;
  private readonly active: Uint8Array;
  private readonly matrix = new THREE.Matrix4();
  private readonly angles = new THREE.Euler();
  private readonly offset = new THREE.Vector3();
  private readonly tip = new THREE.Vector3();
  private dirty = true;

  constructor(private readonly mounts: readonly Mount[], capacity: number) {
    this.width = (mounts.length + 1) * 4;
    this.data = new Float32Array(this.width * 4 * capacity);
    for (let i = 0; i < this.data.length; i += 16) this.matrix.toArray(this.data, i);
    this.texture = new THREE.DataTexture(this.data, this.width, capacity, THREE.RGBAFormat, THREE.FloatType);
    this.active = new Uint8Array(capacity);
  }

  bind(material: THREE.Material): void {
    const original = material.onBeforeCompile.bind(material);
    const key = material.customProgramCacheKey() + '-mounts';
    material.customProgramCacheKey = () => key;
    material.onBeforeCompile = (shader, renderer) => {
      original(shader, renderer);
      shader.uniforms.mounts = { value: this.texture };
      shader.vertexShader = shader.vertexShader
        .replace('#include <common>', `#include <common>
          attribute float mount;
          uniform highp sampler2D mounts;`)
        .replace('void main() {', `void main() {
          ivec2 p = ivec2(int(mount) * 4, gl_InstanceID);
          mat4 mounted = mat4(texelFetch(mounts, p, 0), texelFetch(mounts, p + ivec2(1,0), 0),
            texelFetch(mounts, p + ivec2(2,0), 0), texelFetch(mounts, p + ivec2(3,0), 0));`)
        .replace('#include <beginnormal_vertex>', '#include <beginnormal_vertex>\nobjectNormal = mat3(mounted) * objectNormal;')
        .replace('#include <begin_vertex>', '#include <begin_vertex>\ntransformed = (mounted * vec4(transformed, 1.0)).xyz;');
    };
  }

  pose(index: number, unit: Unit, gait: Gait | null, flashes: MuzzleFlashes | undefined, camera: THREE.Camera): void {
    const fire = unit.firing;
    if (!fire?.active && !this.active[index]) return;
    this.active[index] = fire?.active ? 1 : 0;
    this.dirty = true;
    const { matrix, offset, tip } = this;
    const base = index * this.width * 4;
    const slots = fire?.slots;
    for (let i = 0; i < this.mounts.length; i++) {
      const mount = this.mounts[i]!;
      const row = base + (i + 1) * 16;
      const hand = mount.kind === 'hand';
      let slot = slots?.[mount.slot];
      // A squad's last surviving specialist shares a figure with the rifle line.
      if (hand && !mount.slot && slots?.[1] && mount.member === unit.survivors - 1 &&
          (slots[1].kick || slots[0]!.count < unit.survivors)) slot = slots[1];
      if (!slot?.weapon || !fire?.active) {
        matrix.identity().toArray(this.data, row);
        continue;
      }
      const { aim, kick, flash, weapon } = slot;
      const { pivot } = mount;
      const yaw = slot.yaw - unit.mesh.rotation.y;
      const pitch = THREE.MathUtils.clamp(slot.pitch, -0.42, 0.89) + kick * (hand ? 0.09 : 0.045);
      const scale = hand ? 0.51 : THREE.MathUtils.clamp(0.53 + Math.sqrt(weapon.damage) * 0.095, 0.57, 1.65);
      const recoil = kick * scale * 0.18;
      matrix.makeRotationFromEuler(this.angles.set(-pitch, yaw, 0, 'YXZ'));
      offset.set(-pivot[0], -pivot[1], -pivot[2] - recoil).applyMatrix4(matrix);
      offset.x += pivot[0];
      offset.y += pivot[1] + (hand ? pivot[1] * 0.23 * aim : 0);
      offset.z += pivot[2];
      matrix.setPosition(offset).toArray(this.data, row);
      if (!flash || !flashes) continue;
      tip.fromArray(mount.tip).applyMatrix4(matrix);
      // Apply the very same torso transform as the walking shader, then the world pose.
      if (gait && mount.kind !== 'crew') {
        const at = (index * gait.width + 7 * (mount.member + 1)) * 4;
        const c = gait.data[at]!, s = gait.data[at + 1]!;
        tip.set(tip.x, tip.y * c - tip.z * s + gait.data[at + 2]!, tip.y * s + tip.z * c + gait.data[at + 3]!);
      }
      tip.multiply(unit.mesh.scale).applyQuaternion(unit.mesh.quaternion).add(unit.mesh.position);
      flashes.add(tip, slot.yaw, pitch, scale * Math.sqrt(flash), camera.quaternion);
    }
  }

  commit(): void {
    if (this.dirty) this.texture.needsUpdate = true;
    this.dirty = false;
  }
}

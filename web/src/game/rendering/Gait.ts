import * as THREE from 'three';
import type { Leg } from '../units/UnitModelBuilder';

const tau = Math.PI * 2;

function rig(leg: Leg) {
  const { ankle, knee, hip } = leg;
  const lower = Math.hypot(knee[0] - ankle[0], knee[1] - ankle[1]);
  const upper = Math.hypot(hip[0] - knee[0], hip[1] - knee[1]);
  return { ...leg, lower, upper, y: 0, z: 0 };
}

/** One row per formation. Each texel stores a rotation and translation in the YZ plane. */
export class Gait {
  readonly width: number;
  readonly data: Float32Array<ArrayBuffer>;
  readonly texture: THREE.DataTexture;
  private readonly legs: ReturnType<typeof rig>[];
  private readonly idle: Float32Array;
  private readonly settled: Uint8Array;
  private dirty = false;

  constructor(legs: readonly Leg[], capacity: number, private readonly walker: boolean) {
    this.legs = legs.map(rig);
    this.width = 1 + 7 * legs.length / 2;
    this.idle = new Float32Array(this.width * 4);
    for (let i = 0; i < this.idle.length; i += 4) this.idle[i] = 1;
    this.data = new Float32Array(this.idle.length * capacity);
    this.settled = new Uint8Array(capacity);
    this.texture = new THREE.DataTexture(this.data, this.width, capacity, THREE.RGBAFormat, THREE.FloatType);
  }

  stride(run: number): number {
    return this.legs[0]!.hip[0] * (1.52 + 1.23 * run);
  }

  /** The colour and shadow passes read the same poses, indexed by the live instance order. */
  bind(material: THREE.Material): void {
    const original = material.onBeforeCompile.bind(material);
    material.onBeforeCompile = (shader, renderer) => {
      original(shader, renderer);
      shader.uniforms.gaitPoses = { value: this.texture };
      shader.vertexShader = shader.vertexShader
        .replace('#include <common>', `#include <common>
          attribute float joint;
          uniform highp sampler2D gaitPoses;`)
        .replace('void main() {', `void main() {
          vec4 pose = texelFetch(gaitPoses, ivec2(int(joint), gl_InstanceID), 0);
          mat2 turn = mat2(pose.x, pose.y, -pose.y, pose.x);`)
        .replace('#include <beginnormal_vertex>', '#include <beginnormal_vertex>\nobjectNormal.yz = turn * objectNormal.yz;')
        .replace('#include <begin_vertex>', '#include <begin_vertex>\ntransformed.yz = turn * transformed.yz + pose.zw;');
    };
  }

  pose(index: number, phase: number, weight: number, run: number): void {
    if (weight === 0 && this.settled[index]) return;
    this.dirty = true;
    this.settled[index] = weight === 0 ? 1 : 0;
    const start = index * this.idle.length;
    if (weight === 0) {
      this.data.set(this.idle, start);
      return;
    }
    this.data[start] = 1; // joint zero holds stationary equipment
    const stance = 0.59 - 0.23 * run;
    const span = this.stride(run) * stance;
    for (let i = 0; i < this.legs.length; i += 2) {
      const hip = this.legs[i]!.hip;
      const height = hip[0];
      const cycle = (phase + i * 0.191) % 1;
      const body = start + (i / 2 + 1) * 28;
      // Lower the centre of mass at foot strike. Keep both soles within reach of the hips.
      let hipY = height * (0.926 - (0.035 + 0.042 * run) * Math.cos(tau * 2 * cycle));
      for (let side = 0; side < 2; side++) {
        const leg = this.legs[i + side]!;
        const step = (cycle + side * 0.5) % 1;
        const swing = Math.max(0, (step - stance) / (1 - stance));
        const lift = Math.sin(Math.PI * swing);
        const reach = step < stance ? 0.5 - step / stance :
          swing * swing * (3 - 2 * swing) - 0.5 - 0.14 * Math.sin(swing * tau);
        leg.z = hip[1] + span * reach;
        leg.y = leg.ankle[0] + height * lift ** 2 * (0.19 + (this.walker ? 0.09 : 0.32) * run);
        hipY = Math.min(hipY, leg.y + Math.sqrt((leg.upper + leg.lower) ** 2 - (leg.z - hip[1]) ** 2));
        const pitch = this.walker ? 0 : lift ** 2 * (0.15 + 0.48 * run) * (1.4 - 2 * swing);
        this.write(body - 24 + 12 * side, leg.ankle, leg.y, leg.z, Math.cos(pitch), Math.sin(pitch));
      }
      const lean = this.walker ? 0.04 : 0.06 + 0.19 * run + 0.025 * Math.cos(tau * cycle);
      this.write(body, hip, hipY, hip[1], Math.cos(lean), Math.sin(lean));
      for (let side = 0; side < 2; side++) {
        const leg = this.legs[i + side]!;
        const { y, z, lower, upper, knee, ankle } = leg;
        // Two-link inverse kinematics. Mechanical knees fold behind the body.
        const dy = hipY - y, dz = hip[1] - z;
        const d2 = dy * dy + dz * dz;
        const along = (lower * lower - upper * upper + d2) / (2 * d2);
        const bend = Math.sqrt(Math.max(0, lower * lower / d2 - along * along)) * (this.walker ? -1 : 1);
        const ky = y + along * dy - bend * dz, kz = z + along * dz + bend * dy;
        const offset = body - 20 + 12 * side;
        this.segment(offset, ankle, knee, y, z, ky, kz, lower);
        this.segment(offset + 4, knee, hip, ky, kz, hipY, hip[1], upper);
      }
    }
    if (weight < 1) {
      for (let i = 4; i < this.idle.length; i++) {
        this.data[start + i] = THREE.MathUtils.lerp(this.idle[i]!, this.data[start + i]!, weight);
      }
    }
  }

  commit(): void {
    if (this.dirty) this.texture.needsUpdate = true;
    this.dirty = false;
  }

  private segment(offset: number, from: Leg['ankle'], to: Leg['ankle'], y: number, z: number,
    endY: number, endZ: number, length: number): void {
    const a = (to[0] - from[0]) / (length * length), b = (to[1] - from[1]) / (length * length);
    const dy = endY - y, dz = endZ - z;
    this.write(offset, from, y, z, a * dy + b * dz, a * dz - b * dy);
  }

  private write(offset: number, pivot: Leg['ankle'], y: number, z: number, c: number, s: number): void {
    this.data[offset] = c;
    this.data[offset + 1] = s;
    this.data[offset + 2] = y - c * pivot[0] + s * pivot[1];
    this.data[offset + 3] = z - s * pivot[0] - c * pivot[1];
  }

  dispose(): void {
    this.texture.dispose();
  }
}

import * as THREE from 'three';
import { mergeGeometries } from 'three/addons/utils/BufferGeometryUtils.js';
import { LAYERS } from '../utils/LayerConstants';
import { cloudTexture } from './VehicleBlasts';

const limit = 384;

function flare() {
  const rays = [new THREE.OctahedronGeometry().scale(0.22, 0.22, 0.6).translate(0, 0, 0.54)];
  for (let i = 0; i < 6; i++) {
    rays.push(new THREE.OctahedronGeometry().scale(0.065, 0.07, i % 2 ? 0.41 : 0.28)
      .translate(0, 0, 0.27).rotateY(1.17).rotateZ(i * Math.PI / 3).translate(0, 0, 0.29));
  }
  const geometry = mergeGeometries(rays);
  for (const ray of rays) ray.dispose();
  return geometry;
}

/** Short-lived flashes follow the animated barrel, including recoil and walking poses. */
export class MuzzleFlashes {
  private readonly core = new THREE.InstancedMesh(flare(),
    new THREE.MeshBasicMaterial({ color: 0xfff6b3, toneMapped: false }), limit);
  private readonly glow = new THREE.InstancedMesh(new THREE.PlaneGeometry(),
    new THREE.MeshBasicMaterial({ map: cloudTexture(), transparent: true, blending: THREE.AdditiveBlending,
      color: 0xff8129, depthWrite: false, toneMapped: false }), limit);
  private readonly pose = new THREE.Object3D();

  constructor(scene: THREE.Scene) {
    this.core.name = 'Muzzle flashes';
    this.glow.name = 'Muzzle glow';
    for (const mesh of [this.core, this.glow]) {
      mesh.layers.set(LAYERS.RENDER_ONLY);
      mesh.instanceMatrix.setUsage(THREE.DynamicDrawUsage);
      mesh.count = 0;
      scene.add(mesh);
    }
  }

  begin(): void {
    this.core.count = this.glow.count = 0;
  }

  add(tip: THREE.Vector3, yaw: number, pitch: number, size: number, view: THREE.Quaternion): void {
    if (this.core.count === limit) return;
    this.pose.position.copy(tip);
    this.pose.rotation.set(-pitch, yaw, 0, 'YXZ');
    this.pose.scale.setScalar(size);
    this.pose.updateMatrix();
    this.core.setMatrixAt(this.core.count++, this.pose.matrix);
    this.pose.translateZ(size * 0.37);
    this.pose.quaternion.copy(view);
    this.pose.scale.setScalar(size * 2.5);
    this.pose.updateMatrix();
    this.glow.setMatrixAt(this.glow.count++, this.pose.matrix);
  }

  commit(): void {
    if (!this.core.count) return;
    for (const mesh of [this.core, this.glow]) {
      mesh.instanceMatrix.needsUpdate = true;
      mesh.computeBoundingSphere();
    }
  }

  dispose(): void {
    this.glow.material.map!.dispose();
    for (const mesh of [this.core, this.glow]) {
      mesh.removeFromParent();
      mesh.geometry.dispose();
      mesh.material.dispose();
      mesh.dispose();
    }
  }
}

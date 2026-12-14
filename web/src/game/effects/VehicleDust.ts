import * as THREE from 'three';
import type { BiomeType, TerrainType } from '@shared/data/types';
import type { getUnitModelGeometry } from '../units/unitModelGeometry';
import { LAYERS } from '../utils/LayerConstants';
import { cloudTexture } from './VehicleBlasts';

const LIMIT = 384;

/** Two trailing contact points per hull, drawn together for the entire battlefield. */
export class VehicleDust {
  private readonly particles = Array.from({ length: LIMIT }, () => ({
    position: new THREE.Vector3(), color: new THREE.Color(), age: 1, strength: 0, angle: 0,
  }));
  private next = 0;
  private active = false;
  private readonly pose = new THREE.Object3D();
  private readonly opacity = new THREE.InstancedBufferAttribute(new Float32Array(LIMIT), 1);
  private readonly batch = new THREE.InstancedMesh(new THREE.PlaneGeometry(), new THREE.MeshBasicMaterial({
    map: cloudTexture(), transparent: true, depthWrite: false,
  }), LIMIT);

  constructor(scene: THREE.Scene, private readonly camera: THREE.Camera) {
    const { batch } = this;
    batch.name = 'Vehicle dust';
    batch.count = 0;
    batch.layers.set(LAYERS.RENDER_ONLY);
    batch.geometry.setAttribute('density', this.opacity);
    batch.instanceMatrix.setUsage(THREE.DynamicDrawUsage);
    batch.material.onBeforeCompile = shader => {
      shader.vertexShader = 'attribute float density; varying float vDust;\n' + shader.vertexShader
        .replace('#include <begin_vertex>', '#include <begin_vertex>\nvDust = density;');
      shader.fragmentShader = 'varying float vDust;\n' + shader.fragmentShader
        .replace('#include <color_fragment>', '#include <color_fragment>\ndiffuseColor.a *= vDust;');
    };
    scene.add(batch);
  }

  emit({ body, members }: ReturnType<typeof getUnitModelGeometry>, mesh: THREE.Object3D,
    direction: number, speed: number, terrain?: TerrainType, biome?: BiomeType): void {
    const { min, max } = body.boundingBox!;
    let back = Infinity, width = Infinity;
    for (const { x, z } of members) {
      back = Math.min(back, direction > 0 ? z - min.z : max.z - z);
      width = Math.min(width, max.x - x);
    }
    this.active = true;
    const road = terrain === 'road';
    const color = road ? 0x988d7f : biome === 'tundra' ? 0xcbd0cf : biome === 'mesa' ? 0xd89355 : 0xb69b78;
    for (const member of members) for (const side of [-1, 1]) {
      const puff = this.particles[this.next]!;
      this.next = (this.next + 1) % LIMIT;
      puff.age = 0;
      puff.angle = this.next * 2.4;
      puff.color.setHex(color);
      puff.strength = (road ? 0.58 : 1) * Math.min(1, 0.32 + speed / 21);
      puff.position.set(member.x + side * width * 0.61, 0.18, member.z - direction * back * 0.87)
        .applyQuaternion(mesh.quaternion).add(mesh.position);
    }
  }

  update(dt: number, visible: boolean): void {
    const { batch, pose } = this;
    batch.visible = visible;
    if (!this.active) return;
    this.active = false;
    batch.count = 0;
    for (const puff of this.particles) {
      if (puff.age >= 1) continue;
      const t = puff.age += dt / (0.62 + puff.strength * 0.55);
      if (t >= 1) continue;
      this.active = true;
      if (!visible) continue;
      pose.position.copy(puff.position);
      pose.position.x += (0.45 + 0.5 * Math.sin(puff.angle)) * t;
      pose.position.y += (0.55 + 0.68 * puff.strength) * t;
      pose.position.z += 0.36 * Math.cos(puff.angle) * t;
      pose.quaternion.copy(this.camera.quaternion);
      pose.rotateZ(puff.angle + t);
      pose.scale.setScalar((0.95 + 2.8 * t) * (0.55 + 0.6 * puff.strength));
      pose.updateMatrix();
      this.opacity.setX(batch.count, 0.51 * puff.strength * (1 - t) ** 2);
      batch.setColorAt(batch.count, puff.color);
      batch.setMatrixAt(batch.count++, pose.matrix);
    }
    if (!batch.count) return;
    batch.instanceMatrix.needsUpdate = batch.instanceColor!.needsUpdate = this.opacity.needsUpdate = true;
    batch.computeBoundingSphere();
  }

  dispose(): void {
    this.batch.removeFromParent();
    this.batch.geometry.dispose();
    this.batch.material.map?.dispose();
    this.batch.material.dispose();
    this.batch.dispose();
  }
}

import * as THREE from 'three';
import { LAYERS } from '../utils/LayerConstants';

const LIMIT = 24;
const smoke = new THREE.Color(0x272225);
const ash = new THREE.Color(0x6d625a);
const fire = new THREE.Color(0xff670c);
const hot = new THREE.Color(0xfff1ac);
const coal = new THREE.Color(0x941d08);

// A soft, turbulent density map shared by the smoke and dust effects.
export function cloudTexture() {
  const size = 64;
  const pixels = new Uint8Array(size * size * 4);
  for (let i = 0; i < size * size; i++) {
    const x = (i % size) / 32 - 1, y = Math.floor(i / size) / 32 - 1;
    const swirl = Math.sin(13 * x + Math.sin(6 * y)) * Math.cos(11 * y - 4 * x)
      + 0.5 * Math.sin(25 * y + 19 * x) * Math.cos(32 * x - 7 * y);
    const edge = Math.hypot(x, y) + 0.1 * swirl;
    const shade = 205 + 27 * y + 22 * swirl;
    pixels.fill(shade, i * 4, i * 4 + 3);
    pixels[i * 4 + 3] = 245 * (1 - THREE.MathUtils.smoothstep(edge, 0.18, 0.94));
  }
  const texture = new THREE.DataTexture(pixels, size, size);
  texture.magFilter = texture.minFilter = THREE.LinearFilter;
  texture.needsUpdate = true;
  return texture;
}

export class VehicleBlasts {
  readonly marks: THREE.InstancedMesh<THREE.PlaneGeometry, THREE.MeshBasicMaterial>;
  private readonly active: { position: THREE.Vector3; size: number; age: number }[] = [];
  private readonly clouds = new THREE.InstancedMesh(new THREE.PlaneGeometry(),
    new THREE.MeshBasicMaterial({ map: cloudTexture(), transparent: true, depthWrite: false }), LIMIT * 20);
  private readonly sparks = new THREE.InstancedMesh(new THREE.OctahedronGeometry(),
    new THREE.MeshBasicMaterial(), LIMIT * 18);
  private readonly pose = new THREE.Object3D();
  private readonly tint = new THREE.Color();

  constructor(root: THREE.Group, maxWrecks: number) {
    this.marks = new THREE.InstancedMesh(new THREE.PlaneGeometry(),
      new THREE.MeshBasicMaterial({ color: 0x1e1511, map: this.clouds.material.map, transparent: true, depthWrite: false }), maxWrecks);
    this.marks.name = 'Scorch marks';
    this.marks.renderOrder = -1;
    this.clouds.name = 'Fire and smoke';
    this.sparks.name = 'Debris';
    for (const batch of [this.clouds, this.sparks, this.marks]) {
      batch.count = 0;
      batch.layers.set(LAYERS.RENDER_ONLY);
      batch.instanceMatrix.setUsage(THREE.DynamicDrawUsage);
      root.add(batch);
    }
  }

  emit(position: THREE.Vector3, size: number): void {
    if (this.active.length >= LIMIT) this.active.shift();
    this.active.push({ position: position.clone(), size, age: 0 });
  }

  update(dt: number, view: THREE.Quaternion | undefined): void {
    if (!this.active.length) return;
    const { clouds, sparks, pose, tint } = this;
    clouds.count = sparks.count = 0;
    for (let k = this.active.length - 1; k >= 0; k--) {
      const burst = this.active[k]!;
      const { position, size } = burst;
      const age = burst.age += dt;
      if (age >= 4.5) {
        this.active.splice(k, 1);
        continue;
      }
      // Dark billows drift up behind a fast flash and smaller pockets of lingering flame.
      for (let i = 0; i < 20; i++) {
        const plume = i < 9;
        const flash = i >= 16;
        const t = plume ? (age - i * 0.24) / 2.55 : flash ? age / 0.38 : (age - (i - 9) * 0.05) / 1.9;
        if (t < 0 || t >= 1) continue;
        const a = i * 2.4 + position.x;
        const r = flash ? 1.8 * t : plume ? 0.6 + t : 0.8 * (1 - t);
        const width = flash ? 3.8 * (1 - t * t) : plume ? 3.8 * Math.sin(t * Math.PI) ** 0.53 :
          (2 + 0.38 * Math.sin(21 * age + i)) * (1 - t);
        const rise = plume ? 5.2 * t : flash ? t : (0.57 + 0.37 * Math.sin(i + age * 11)) * (1 - t);
        pose.position.set(Math.cos(a) * r + (plume ? 1.6 * t * t : 0), 0.85 + rise, Math.sin(a) * r)
          .multiplyScalar(size).add(position);
        pose.scale.set(width * size, width * size * (plume || flash ? 1 : 1.5), 1);
        if (view) pose.quaternion.copy(view);
        else pose.quaternion.identity();
        pose.rotateZ(a + t);
        if (plume) tint.copy(smoke).lerp(ash, t * t);
        else if (flash) tint.copy(hot).lerp(fire, Math.min(1, 1.7 * t));
        else tint.copy(fire).lerp(coal, t).lerp(hot, (1 - t) * (0.32 + Math.sin(18 * age + i) * 0.29));
        pose.updateMatrix();
        clouds.setColorAt(clouds.count, tint);
        clouds.setMatrixAt(clouds.count++, pose.matrix);
      }
      if (age > 1.3) continue;
      for (let i = 0; i < 18; i++) {
        const angle = 2.4 * i + position.z;
        const speed = 3 + i % 7, lift = 3 + i % 9;
        const y = 0.88 + age * (lift - 10 * age);
        if (y < 0) continue;
        pose.position.set(Math.sin(angle) * speed * age, y, Math.cos(angle) * speed * age)
          .multiplyScalar(size).add(position);
        pose.rotation.set(-Math.atan2(lift - 20 * age, speed), angle, i + age * 7, 'YXZ');
        const debris = i % 4 === 0;
        pose.scale.set(debris ? 0.16 : 0.041, 0.048, debris ? 0.22 : 0.44 * (1 - age * 0.7)).multiplyScalar(size);
        pose.updateMatrix();
        sparks.setColorAt(sparks.count, debris ? smoke : tint.copy(hot).lerp(fire, Math.min(1, age * 1.7)));
        sparks.setMatrixAt(sparks.count++, pose.matrix);
      }
    }
    for (const batch of [clouds, sparks]) {
      if (!batch.count) continue;
      batch.instanceMatrix.needsUpdate = true;
      batch.instanceColor!.needsUpdate = true;
      batch.computeBoundingSphere();
    }
  }

  dispose(): void {
    this.clouds.material.map!.dispose();
    for (const batch of [this.sparks, this.clouds, this.marks]) {
      batch.geometry.dispose();
      batch.material.dispose();
      batch.dispose();
    }
  }
}

import * as THREE from 'three';
import type { Game } from '../../core/Game';
import type { Unit } from '../units/Unit';
import type { FormationMember } from '../units/UnitModelBuilder';
import { getUnitModelGeometry } from '../units/unitModelGeometry';
import { resolveUnitModelProfile } from '../units/unitModelProfiles';
import { LAYERS } from '../utils/LayerConstants';
import { VehicleBlasts } from './VehicleBlasts';

const MAX_WRECKS = 128;
const MAX_BODIES = 64;

interface Loss {
  id: string;
  slot: number;
  position: THREE.Vector3;
  yaw: number;
  age: number;
}

interface Soldier extends Loss {
  body: THREE.Group;
  hip: number;
  side: number;
}

interface Wreck extends Loss {
  batch: THREE.InstancedMesh;
  ground: number;
  flight: number;
  size: number;
}

// Copy only the triangles of one member. Leave the live, shared geometry untouched.
function part(source: THREE.BufferGeometry, member: FormationMember, start: number, end: number, hip = 0) {
  const geometry = new THREE.BufferGeometry();
  for (const key of ['position', 'normal', 'color']) {
    const attr = source.getAttribute(key);
    geometry.setAttribute(key, new THREE.BufferAttribute(attr.array.slice(start * 3, end * 3), 3));
  }
  geometry.translate(-member.x, -hip, -member.z);
  const paint = source.getAttribute('unitPaint');
  const color = geometry.getAttribute('color');
  for (let i = 0; i < color.count; i++) {
    if (paint.getX(i + start) || paint.getY(i + start) < 0) color.setXYZ(i, 0.17, 0.11, 0.065);
  }
  return geometry;
}

function burnedHull(source: THREE.BufferGeometry, member: FormationMember) {
  const hull = part(source, member, member.start, member.end);
  const points = hull.getAttribute('position');
  const colors = hull.getAttribute('color');
  const tint = new THREE.Color();
  const soot = new THREE.Color(0x211d1c);
  const rust = new THREE.Color(0x905332);
  const height = source.boundingBox!.max.y;
  for (let i = 0; i < points.count; i++) {
    const x = points.getX(i), y = points.getY(i), z = points.getZ(i);
    // Crumple the roof and twist it off the chassis, leaving the lower silhouette intact.
    const roof = THREE.MathUtils.smoothstep(y / height, 0.38, 0.83);
    const angle = roof * 0.73;
    const scorch = Math.sin(4 * x + y) * Math.cos(3 * z - 2 * y);
    points.setXYZ(i, x * Math.cos(angle) - z * Math.sin(angle) + roof * 0.32,
      y * (0.74 - 0.23 * roof) + roof * (0.17 * scorch + 0.18 * x),
      z * Math.cos(angle) + x * Math.sin(angle) - roof * 0.16);
    tint.fromBufferAttribute(colors, i).multiplyScalar(0.27).lerp(soot, 0.48)
      .lerp(rust, Math.max(0, scorch * 0.6) * roof);
    colors.setXYZ(i, tint.r, tint.g, tint.b);
  }
  hull.computeVertexNormals();
  hull.computeBoundingSphere();
  return hull;
}

export class CasualtyEffects {
  private readonly root = new THREE.Group();
  private readonly material = new THREE.MeshLambertMaterial({ vertexColors: true });
  private readonly soldierParts = new Map<FormationMember, THREE.BufferGeometry[]>();
  private readonly hulls = new Map<FormationMember, THREE.InstancedMesh>();
  private readonly soldiers: Soldier[] = [];
  private readonly wrecks: Wreck[] = [];
  private readonly pose = new THREE.Object3D();
  private blasts?: VehicleBlasts;
  private dirty = false;

  constructor(private readonly game: Game) {}

  changeStrength(unit: Unit, before: number, after: number, at: THREE.Vector3Like = unit.mesh.position): void {
    if (unit.isGarrisoned || !unit.mesh.visible) return;
    if (unit.team === 'enemy' && !this.game.fogOfWarManager.isUnitVisible(unit)) return;
    const profile = resolveUnitModelProfile(unit);
    const { members, body } = getUnitModelGeometry(profile);
    const yaw = unit.mesh.rotation.y;
    if (!this.root.parent) this.game.scene.add(this.root);
    for (let slot = Math.min(before, after); slot < Math.max(before, after); slot++) {
      const member = members[slot]!;
      const position = new THREE.Vector3(member.x, 0, member.z)
        .applyQuaternion(unit.mesh.quaternion).add(at);
      if (after > before) {
        // A repair in place replaces its own debris. Wrecks left along the route stay put.
        const restored = (loss: Loss) => loss.id === unit.id && loss.slot === slot &&
          Math.hypot(position.x - loss.position.x, position.z - loss.position.z) < 2;
        const soldier = this.soldiers.findIndex(restored);
        if (soldier >= 0) this.soldiers.splice(soldier, 1)[0]!.body.removeFromParent();
        const wreck = this.wrecks.findIndex(restored);
        if (wreck >= 0) {
          this.wrecks.splice(wreck, 1);
          this.dirty = true;
        }
        continue;
      }
      const loss = { id: unit.id, slot, position, yaw, age: 0 };
      if (member.waist) {
        this.fall(loss, body, member, member.waist);
      } else {
        this.explode(loss, body, members[0]!, profile.textureCategory === 'AIR' || profile.textureCategory === 'HEL');
      }
    }
  }

  private fall(loss: Loss, source: THREE.BufferGeometry, member: FormationMember, waist: NonNullable<FormationMember['waist']>) {
    let parts = this.soldierParts.get(member);
    if (!parts) {
      parts = [part(source, member, member.start, waist.split, waist.height),
        part(source, member, waist.split, member.end, waist.height)];
      this.soldierParts.set(member, parts);
    }
    const body = new THREE.Group();
    body.name = 'Fallen soldier';
    body.position.copy(loss.position);
    body.rotation.y = loss.yaw;
    for (const geometry of parts) {
      const mesh = new THREE.Mesh(geometry, this.material);
      mesh.layers.set(LAYERS.RENDER_ONLY);
      mesh.position.y = waist.height;
      mesh.castShadow = true;
      body.add(mesh);
    }
    this.root.add(body);
    if (this.soldiers.length >= MAX_BODIES) this.soldiers.shift()!.body.removeFromParent();
    this.soldiers.push({ ...loss, hip: waist.height, body, side: Math.sign(member.x) || (loss.slot ? -1 : 1) });
  }

  private explode(loss: Loss, source: THREE.BufferGeometry, first: FormationMember, airborne: boolean) {
    let batch = this.hulls.get(first);
    if (!batch) {
      batch = new THREE.InstancedMesh(burnedHull(source, first), this.material, MAX_WRECKS);
      batch.name = 'Wreck';
      batch.layers.set(LAYERS.RENDER_ONLY);
      batch.count = 0;
      batch.receiveShadow = batch.castShadow = true;
      this.root.add(batch);
      this.hulls.set(first, batch);
    }
    const ground = this.game.getElevationAt(loss.position.x, loss.position.z);
    const flight = airborne ? Math.sqrt(Math.max(0, loss.position.y - ground) / 12) : 0;
    const size = THREE.MathUtils.clamp(batch.geometry.boundingSphere!.radius * 0.49, 0.78, 1.8);
    this.blasts ??= new VehicleBlasts(this.root, MAX_WRECKS);
    this.blasts.emit(loss.position, size);
    this.game.audioManager?.playImpactSound('vehicle_explosion', loss.position);
    if (this.wrecks.length >= MAX_WRECKS) this.wrecks.shift();
    this.wrecks.push({ ...loss, batch, ground, flight, size });
    this.dirty = true;
  }

  update(dt: number): void {
    if (!this.root.parent) return;
    this.root.visible = !this.game.cameraController?.isTacticalView;
    for (let i = this.soldiers.length - 1; i >= 0; i--) {
      const soldier = this.soldiers[i]!;
      const { body, hip, side, slot } = soldier;
      const age = soldier.age += dt;
      if (age >= 5) {
        body.removeFromParent();
        this.soldiers.splice(i, 1);
        continue;
      }
      if (age > 1 && age - dt > 1 && age < 4) continue;
      // Let the torso lag the hips, then rebound briefly on shoulder contact.
      const variation = Math.sin(soldier.position.x * 1.7 + slot * 2.4);
      const t = age / (0.58 + variation * 0.09 + hip * 0.06);
      const fall = Math.min(1, t);
      const rebound = Math.sin(Math.min(1, Math.max(0, (t - 1) * 4)) * Math.PI);
      const bend = Math.sin(fall * Math.PI);
      const angle = 1.54 * fall ** 2 - 0.1 * rebound;
      body.rotation.y = soldier.yaw + variation * 0.69 * fall;
      const legs = body.children[0]!, torso = body.children[1]!;
      const drop = 0.19 * bend + Math.max(0, age - 4) ** 2 * 1.6;
      legs.position.y = torso.position.y = hip * (0.32 + 0.68 * Math.cos(angle) - drop);
      legs.position.x = torso.position.x = side * hip * Math.sin(angle) * 0.68;
      legs.rotation.set(-0.38 * bend, 0, -side * (angle + 0.23 * bend));
      torso.rotation.set(0.42 * bend - 0.3 * fall, side * 0.23 * fall, -side * (angle - 0.14 * bend));
    }
    if (this.dirty) this.updateWrecks(dt);
    this.blasts?.update(dt, this.game.camera?.quaternion);
  }

  private updateWrecks(dt: number) {
    this.dirty = false;
    const marks = this.blasts!.marks;
    marks.count = 0;
    for (const batch of this.hulls.values()) batch.count = 0;
    for (const wreck of this.wrecks) {
      const { batch, position, yaw, ground, flight, size } = wreck;
      const oldAge = wreck.age;
      const age = wreck.age += dt;
      const landing = Math.min(1, Math.max(0, (age - flight) / 0.42));
      this.pose.position.copy(position);
      this.pose.position.y = age < flight ? position.y - 12 * age * age : ground - 0.06 + 0.24 * Math.sin(landing * Math.PI);
      this.pose.rotation.set(0.08 + 0.6 * Math.min(age, flight) * (1 - landing),
        yaw + 0.15 * landing + 1.6 * Math.min(age, flight), -0.12 - 0.23 * Math.sin(landing * Math.PI), 'YXZ');
      this.pose.scale.setScalar(1);
      if (oldAge < flight && age >= flight) this.blasts!.emit(this.pose.position, size);
      this.pose.updateMatrix();
      batch.setMatrixAt(batch.count++, this.pose.matrix);
      if (age >= flight) {
        this.pose.position.y = ground + 0.035;
        this.pose.rotation.set(-Math.PI / 2, yaw, 0, 'YXZ');
        this.pose.scale.set(6 * size, 7.5 * size, 1);
        this.pose.updateMatrix();
        marks.setMatrixAt(marks.count++, this.pose.matrix);
      }
      if (landing < 1) this.dirty = true;
    }
    for (const batch of [...this.hulls.values(), marks]) {
      batch.instanceMatrix.needsUpdate = true;
      batch.computeBoundingSphere();
    }
  }

  clear(): void {
    this.root.removeFromParent();
    this.root.clear();
    this.soldiers.length = this.wrecks.length = 0;
    for (const parts of this.soldierParts.values()) for (const part of parts) part.dispose();
    this.soldierParts.clear();
    for (const batch of this.hulls.values()) {
      batch.geometry.dispose();
      batch.dispose();
    }
    this.hulls.clear();
    this.material.dispose();
    this.blasts?.dispose();
    delete this.blasts;
    this.dirty = false;
  }
}

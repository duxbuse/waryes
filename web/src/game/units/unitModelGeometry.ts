import * as THREE from 'three';
import { UnitModelBuilder, type FormationMember, type Leg, type Mount } from './UnitModelBuilder';
import { AIR_UNIT_MODELS } from './airUnitModels';
import { GROUND_UNIT_MODELS } from './groundUnitModels';
import { PERSONNEL_UNIT_MODELS } from './personnelUnitModels';
import type { UnitModelProfile } from './unitModelProfiles';

const builders = new Map<string, (model: UnitModelBuilder) => void>(Object.entries({
  ...PERSONNEL_UNIT_MODELS,
  ...GROUND_UNIT_MODELS,
  ...AIR_UNIT_MODELS,
}));

interface UnitModelGeometry {
  readonly body: THREE.BufferGeometry;
  readonly selection: THREE.BufferGeometry;
  readonly members: readonly FormationMember[];
  readonly legs: readonly Leg[];
  readonly mounts: readonly Mount[];
}

const models = new Map<string, UnitModelGeometry>();

export function getUnitModelGeometry(profile: UnitModelProfile, survivors?: number): UnitModelGeometry {
  const key = `${profile.faction}:${profile.shape}:${survivors ?? 'full'}`;
  const cached = models.get(key);
  if (cached) return cached;

  const build = builders.get(profile.shape);
  if (!build) throw new Error(`Unknown unit model shape: ${profile.shape}`);

  const model = new UnitModelBuilder(profile.faction, survivors);
  build(model);
  if (!model.members.length) model.finishMember(0, 0);
  const body = model.build();
  if (model.mounts.length) {
    const mount = new Uint8Array(body.getAttribute('position').count);
    model.mounts.forEach(({ start, end }, i) => mount.fill(i + 1, start, end));
    body.setAttribute('mount', new THREE.BufferAttribute(mount, 1));
  }
  if (model.legs.length) {
    const joints = new Uint8Array(body.getAttribute('position').count);
    // One transform for each boot, shin and thigh, plus the torso. Zero is static equipment.
    let id = 1;
    model.members.forEach((member, slot) => {
      let start = member.start;
      for (const index of [2 * slot, 2 * slot + 1]) {
        const leg = model.legs[index]!;
        joints.fill(id++, start, leg.footEnd);
        joints.fill(id++, leg.footEnd, leg.shinEnd);
        joints.fill(id++, leg.shinEnd, leg.end);
        start = leg.end;
      }
      joints.fill(id++, start, member.end);
    });
    body.setAttribute('joint', new THREE.BufferAttribute(joints, 1));
  }
  body.computeBoundingBox();
  const bounds = body.boundingBox!;
  // Aircraft can spawn at terrain level before the simulation takes them aloft.
  if (bounds.min.y < -0.001) {
    const lift = -bounds.min.y;
    body.translate(0, lift, 0);
    for (const mount of model.mounts) {
      const { pivot, tip } = mount;
      mount.pivot = [pivot[0], pivot[1] + lift, pivot[2]];
      mount.tip = [tip[0], tip[1] + lift, tip[2]];
    }
  }
  body.computeBoundingSphere();

  const size = bounds.getSize(new THREE.Vector3());
  const center = bounds.getCenter(new THREE.Vector3());
  const selection = new THREE.BoxGeometry(size.x, size.y, size.z).translate(center.x, center.y, center.z);
  selection.computeBoundingSphere();

  const geometry = { body, selection, members: model.members, legs: model.legs, mounts: model.mounts };
  models.set(key, geometry);
  return geometry;
}

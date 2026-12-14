import type { AimPose, AuthoritativeUnitState, ShotPose } from '@shared/multiplayer/AuthoritativeState';
import type { WeaponSlot } from '@shared/data/types';
import { aimHeading, aimProgress, shotInterval } from '@shared/simulation/CombatMath';
import { getWeaponById } from '../../data/factions';
import type { Game } from '../../core/Game';
import type { Unit } from './Unit';

function slotState(slot: WeaponSlot) {
  const weapon = getWeaponById(slot.weaponId);
  return { weapon, age: Infinity, shot: null as ShotPose | null, aim: 0, yaw: 0, pitch: 0,
    flash: 0, kick: 0, count: slot.count };
}

/** Match the interpolation window used by the movement buffer. Only a confirmed release kicks. */
export class FireAnimation {
  readonly slots: ReturnType<typeof slotState>[];
  private readonly pending: { delay: number; shot: ShotPose }[] = [];
  private seen = -1;
  private target: AimPose | undefined;
  private remaining = 0;
  active = false;

  constructor(slots: WeaponSlot[]) {
    this.slots = slots.map(slotState);
  }

  sample(state: AuthoritativeUnitState, interval: number, first: boolean): void {
    this.target = state.aim;
    this.remaining = interval;
    if (!state.shots || state.fireTick === undefined || this.seen >= state.fireTick) return;
    if (!first) {
      for (const shot of state.shots) {
        if (shot.tick <= this.seen) continue;
        const delay = Math.max(0, interval - (state.fireTick - shot.tick) / 60);
        this.pending.push({ delay, shot });
      }
    }
    this.seen = state.fireTick;
  }

  update(dt: number, unit: Unit, game: Game): void {
    if (!this.target && !this.active && !this.pending.length) return;
    this.remaining = Math.max(0, this.remaining - dt);
    for (const slot of this.slots) slot.age += dt;
    for (let i = 0; i < this.pending.length;) {
      const event = this.pending[i]!;
      event.delay -= dt;
      if (event.delay > 1e-9) { i++; continue; }
      this.pending.splice(i, 1);
      const slot = this.slots[event.shot.slot];
      if (!slot?.weapon || /_(hammer|fist|blade)$/.test(slot.weapon.id)) continue;
      slot.shot = event.shot;
      slot.age = 0;
      if (unit.mesh.visible && !unit.isGarrisoned) game.audioManager?.playWeaponSound?.(slot.weapon, unit.mesh.position);
    }

    this.active = false;
    for (const slot of this.slots) {
      if (!slot.weapon) continue;
      const { weapon, age, shot } = slot;
      const interval = shotInterval(weapon);
      const aim = this.target;
      slot.flash = Math.max(0, 1 - age / Math.min(0.105, interval * 0.62));
      slot.kick = Math.max(0, 1 - age / Math.min(0.32, interval * 0.92)) ** 2;
      if (shot && slot.flash) {
        slot.aim = 1;
        slot.yaw = shot.yaw;
        slot.pitch = shot.pitch;
      } else if (aim) {
        slot.aim = aimProgress(aim.elapsed - this.remaining, weapon.aimTime);
        slot.yaw = aimHeading(aim.from, aim.yaw, slot.aim);
        slot.pitch = aim.pitch * slot.aim;
      } else {
        slot.aim = Math.max(0, slot.aim - dt * 3);
        slot.yaw = aimHeading(slot.yaw, unit.mesh.rotation.y, Math.min(1, 9 * dt));
        slot.pitch *= Math.max(0, 1 - 9 * dt);
      }
      this.active ||= !!aim || slot.aim > 0 || slot.kick > 0;
    }
  }
}

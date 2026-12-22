//! Mounts keep independent locks. The unit's primary contact still controls
//! movement, facing and order completion.
use super::*;

// A float countdown can land a few microseconds above zero after a long reload.
const READY: f32 = 0.0001;

impl Unit {
    /// Read only the local commander's filtered clocks. A cooldown between
    /// rounds of a volley is part of firing, not another reload.
    pub fn weapon_phase(&self, slot: usize) -> WeaponPhase {
        let Some(lock) = self.weapons.get(slot) else {
            return WeaponPhase::Idle;
        };
        let Some(w) = self.data().weapons.get(slot) else {
            return WeaponPhase::Idle;
        };
        if self.ammo.get(slot).is_none_or(|&n| n == 0) {
            return WeaponPhase::Idle;
        }
        if lock.left > 0 && lock.aim > 0 {
            return WeaponPhase::Firing {
                left: lock.left,
                total: lock.total,
            };
        }
        let timer = self.timers.get(slot).copied().unwrap_or_default();
        if timer > READY && timer < f32::MAX && lock.left == 0 {
            return WeaponPhase::Reloading((1. - timer / w.reload_interval()).clamp(0., 1.));
        }
        if lock.held {
            WeaponPhase::Held
        } else if lock.aim == 0 {
            WeaponPhase::Idle
        } else if lock.aim < lock.required {
            WeaponPhase::Aiming(lock.aim as f32 / lock.required as f32)
        } else {
            WeaponPhase::Ready
        }
    }

    fn drop_lock(&mut self, slot: usize) {
        let lock = &mut self.weapons[slot];
        if lock.left > 0
            && let Some(timer) = self.timers.get_mut(slot)
        {
            // An interrupted burst reloads from the last shot. Changing
            // orders cannot grant an immediately replenished burst.
            let w = &catalog().units[self.kind].weapons[slot];
            *timer += w.reload_interval() - w.shot_interval();
        }
        *lock = WeaponState::default();
    }

    pub(in crate::battle) fn clear_aim(&mut self) {
        self.aim = 0;
        self.target = None;
        for slot in 0..self.weapons.len() {
            self.drop_lock(slot);
        }
    }

    pub(super) fn track(&mut self, slot: usize, target: Option<u32>, class: TargetClass) -> bool {
        if self.weapons[slot].target != target {
            self.drop_lock(slot);
        }
        let w = &self.data().weapons[slot];
        let lock = &mut self.weapons[slot];
        lock.target = target;
        lock.held = false;
        lock.required = w.aim_ticks(class).ceil() as u32;
        lock.aim = (lock.aim + 1).min(lock.required.max(1));
        lock.aim >= lock.required
            && !self.suppressed()
            && self.timers.get(slot).is_some_and(|&t| t <= READY)
    }

    pub(super) fn discharge(&mut self, slot: usize) {
        let data = self.data();
        let w = &data.weapons[slot];
        let lock = &mut self.weapons[slot];
        if lock.left == 0 {
            lock.total = if data.limited_ammo() {
                w.burst_size().min(self.ammo[slot])
            } else {
                w.burst_size()
            };
            lock.left = lock.total;
        }
        lock.left -= 1;
        let delay = if lock.left == 0 {
            w.reload_interval()
        } else {
            w.shot_interval()
        };
        // Carry sub-tick overshoot so non-integral rates stay on cadence.
        self.timers[slot] = self.timers[slot].min(0.) + delay;
        self.ammo[slot] -= 1;
        if self.ammo[slot] == 0 && !data.limited_ammo() && delay < f32::MAX {
            self.ammo[slot] = w.ammo;
        }
    }
}

impl State {
    /// A weapon that cannot engage the primary may keep or acquire a
    /// different, directly visible contact. Never spill a return-fire
    /// order, a ground strike or a building attack onto another unit.
    pub(super) fn mount_target(
        &mut self,
        i: usize,
        slot: usize,
        primary: Mark,
        clear: bool,
    ) -> Option<Mark> {
        let u = &self.units[i];
        let w = &u.data().weapons[slot];
        if u.ammo.get(slot).is_none_or(|&n| n == 0) || w.damage <= 0. {
            self.units[i].drop_lock(slot);
            return None;
        }
        let matches = (clear || slot == 0)
            && w.matches(primary.class(self), distance(u.pos, primary.pos(self)));
        let Mark::Unit(j) = primary else {
            if !matches {
                self.units[i].drop_lock(slot);
            }
            return matches.then_some(primary);
        };
        let enemy = &self.units[j];
        if matches && enemy.present() && w.can_penetrate(u, enemy) {
            return Some(primary);
        }
        let lock = u.weapons[slot];
        let held = matches && enemy.present();
        let mut scan = lock.scan;
        if !u.return_fire && u.data().weapons.len() > 1 {
            if let Some(k) = lock.target.and_then(|id| self.index(id))
                && k != j
                && self.contact(i, k, f32::INFINITY, Some(slot)).is_some()
            {
                return Some(Mark::Unit(k));
            }
            if self.tick >= scan {
                let mut nearest = f32::INFINITY;
                let mut found = None;
                for k in 0..self.units.len() {
                    if k != j
                        && let Some(d) = self.contact(i, k, nearest, Some(slot))
                    {
                        nearest = d;
                        found = Some(Mark::Unit(k));
                    }
                }
                if found.is_some() {
                    return found;
                }
                scan = self.tick + HZ / 4;
            }
        }
        let u = &mut self.units[i];
        u.drop_lock(slot);
        u.weapons[slot].held = held;
        u.weapons[slot].scan = scan;
        None
    }
}

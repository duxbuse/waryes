//! Mounts keep independent locks. The unit's primary contact still controls
//! movement, facing and order completion.
use super::*;

// A float countdown can land a few microseconds above zero after a long reload.
const READY: f32 = 0.0001;
// Hundreds of small f32 steps can leave a nominal half-turn just short.
// Allow less than 0.003° of rounding error at the end of the traverse.
const ANGLE_EPSILON: f32 = 0.00005;

/// Rotate along the shorter arc. A shot is legal on the tick that the
/// remaining angle fits within the mount's travel budget.
fn turn_towards(heading: &mut f32, gap: f32, limit: f32) -> bool {
    *heading += gap.clamp(-limit, limit);
    gap.abs() <= limit + ANGLE_EPSILON
}

// Fine traverse is relative to the deployed chassis, never the last shot.
const BATTERY_ARC: f32 = Battery::ARC_DEGREES.to_radians() + 1e-6; // Include the boundary after atan2.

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
        if lock.turning && lock.aim >= lock.required && !lock.held {
            return WeaponPhase::Turning;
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
        // Losing a contact or changing orders cannot teleport the turret.
        *lock = WeaponState {
            bearing: lock.bearing,
            ..WeaponState::default()
        };
    }

    pub(in crate::battle) fn clear_aim(&mut self) {
        self.aim = 0;
        self.target = None;
        for slot in 0..self.weapons.len() {
            self.drop_lock(slot);
        }
    }

    fn turn_needed(&self, pos: Point, heading: f32) -> f32 {
        if self.pos == pos {
            return 0.;
        }
        let angle = (pos[1] - self.pos[1]).atan2(pos[0] - self.pos[0]);
        (angle - heading + PI).rem_euclid(2. * PI) - PI
    }

    pub(in crate::battle) fn battery_turn_delay(&self, pos: Point) -> f32 {
        let gap = self.turn_needed(pos, self.heading).abs();
        if !self.is_battery() || gap <= BATTERY_ARC {
            return 0.;
        }
        (self.pack_ticks() + self.setup_ticks()) as f32 * STEP
            + gap / self.data().turn_rate(self.veterancy)
    }

    // An already packed gun can turn before setting up at its destination.
    // Keep the order live through the turn, including automatic replies.
    pub(super) fn prepare_battery(&mut self, aim: Option<Point>) -> bool {
        let Some(pos) = aim else {
            return self.battery.ready();
        };
        if matches!(self.battery.position, Emplacement::Packing(_)) {
            return false;
        }
        let gap = self.turn_needed(pos, self.heading);
        let turning = !self.battery.ready() && self.weapons[0].turning;
        if gap.abs() > BATTERY_ARC || turning {
            self.rotate_emplacement(gap);
            return false;
        }
        self.battery.ready()
    }

    /// Bearings are world angles. Carry the mounts with the chassis before
    /// spending each gun's own traverse on tracking its target.
    pub(in crate::battle) fn turn_hull(&mut self, start_heading: f32, gap: f32) -> bool {
        let limit = self.data().turn_rate(self.veterancy) * STEP;
        let previous = self.heading;
        self.heading = start_heading;
        let aligned = turn_towards(&mut self.heading, gap, limit);
        let delta = self.heading - previous;
        for mount in &mut self.weapons {
            if let Some(angle) = &mut mount.bearing {
                *angle += delta;
            }
        }
        aligned
    }

    fn rotate_emplacement(&mut self, gap: f32) -> bool {
        if self.battery.ready() {
            self.clear_aim();
            self.battery.position = Emplacement::Packing(self.pack_ticks());
            return false;
        }
        let limit = self.data().turn_rate(self.veterancy) * STEP;
        let aligned = turn_towards(&mut self.heading, gap, limit);
        self.after_move();
        if let Some(tube) = self.weapons.first_mut() {
            tube.turning = !aligned;
        }
        aligned
    }

    pub(in crate::battle) fn turn_to_face(&mut self, facing: Facing) -> bool {
        let gap = match facing {
            Facing::Heading(angle) => (angle - self.heading + PI).rem_euclid(2. * PI) - PI,
            Facing::Towards(pos) => self.turn_needed(pos, self.heading),
        };
        if self.is_battery() {
            if matches!(self.battery.position, Emplacement::Packing(_)) {
                return false;
            }
            if gap.abs() > BATTERY_ARC || !self.battery.ready() {
                return self.rotate_emplacement(gap);
            }
        }
        self.turn_hull(self.heading, gap)
    }

    pub(super) fn face_primary(&mut self, pos: Point, start_heading: f32) {
        let gap = self.turn_needed(pos, start_heading);
        let limit = self.data().turn_rate(self.veterancy) * STEP;
        self.heading = start_heading;
        turn_towards(&mut self.heading, gap, limit);
    }

    pub(super) fn fixed_gun_aligned(&self, pos: Point) -> bool {
        if self.plane() {
            return self.in_firing_arc(pos);
        }
        self.turn_needed(pos, self.heading).abs() < 1e-5
            || self.data().tags.iter().any(|tag| tag == "off_map")
    }

    /// A stationary vehicle can bring its front armour around while the
    /// main gun traverses. Keep turning through the side-on position.
    fn pivot_hull(&mut self, pos: Point) {
        let data = self.data();
        let mut gap = self.turn_needed(pos, self.heading);
        let behind = gap.abs() > PI / 2. + ANGLE_EPSILON;
        if !behind && !self.weapons[0].pivoting {
            return;
        }
        // Aircraft and guns pushed at walking speed have no vehicle hull.
        if data.can_fly() || data.road <= 10. || self.building.is_some() {
            return;
        }
        // A turret already partway around can approach from the other
        // side. Help its turn instead of cancelling it with the hull.
        let bearing = self.weapons[0].bearing.unwrap_or(self.heading);
        let gun_gap = self.turn_needed(pos, bearing);
        if behind && gun_gap.abs() > ANGLE_EPSILON {
            gap = gap.copysign(gun_gap);
        }
        // Leave enough traverse to keep a lined-up gun on target as the
        // hull finishes its turn. Use a slower pivot than route steering.
        let rate = data
            .turn_rate(self.veterancy)
            .min(30_f32.to_radians())
            .min(data.turret_rate());
        let limit = rate * STEP;
        let delta = gap.clamp(-limit, limit);
        self.heading += delta;
        self.weapons[0].pivoting = gap.abs() > limit + ANGLE_EPSILON;
        // Bearings are world angles. Carry each mount with the hull once,
        // before its own independent traverse and alignment check.
        for mount in &mut self.weapons {
            if let Some(angle) = &mut mount.bearing {
                *angle += delta;
            }
        }
    }

    pub(super) fn track(
        &mut self,
        slot: usize,
        target: Option<u32>,
        class: TargetClass,
        pos: Point,
        can_pivot: bool,
    ) -> bool {
        if self.weapons[slot].target != target {
            self.drop_lock(slot);
        }
        let w = &self.data().weapons[slot];
        let tube = slot == 0 && self.is_battery();
        if slot == 0 && w.turret && !tube {
            if can_pivot && target == self.target {
                self.pivot_hull(pos);
            } else {
                self.weapons[0].pivoting = false;
            }
        }
        let aligned = if w.turret {
            let mut angle = self.weapons[slot].bearing.unwrap_or(self.heading);
            let gap = self.turn_needed(pos, angle);
            let ready = turn_towards(&mut angle, gap, self.data().turret_rate() * STEP);
            self.weapons[slot].bearing = Some(angle);
            ready
        } else if tube {
            // Fixed mortars have no separate turret bearing in a snapshot.
            self.turn_needed(pos, self.heading).abs() <= BATTERY_ARC
        } else {
            self.fixed_gun_aligned(pos)
        };
        let lock = &mut self.weapons[slot];
        lock.target = target;
        lock.turning = !aligned;
        lock.held = false;
        if tube && !aligned {
            self.aim = 0;
            lock.aim = 0;
            lock.required = 0;
            return false;
        }
        lock.required = w.aim_ticks(class, self.veterancy).ceil() as u32;
        lock.aim = (lock.aim + 1).min(lock.required.max(1));
        aligned
            && lock.aim >= lock.required
            && !self.suppressed()
            && self.timers.get(slot).is_some_and(|&t| t <= READY)
    }

    pub(super) fn discharge(&mut self, slot: usize) {
        let data = self.data();
        let w = &data.weapons[slot];
        let lock = &mut self.weapons[slot];
        if lock.left == 0 {
            lock.total = if w.needs_supply(data) {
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
        if self.ammo[slot] == 0 && !w.needs_supply(data) && delay < f32::MAX {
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
        moving: bool,
    ) -> Option<Mark> {
        let u = &self.units[i];
        let w = &u.data().weapons[slot];
        if u.ammo.get(slot).is_none_or(|&n| n == 0)
            || w.damage <= 0.
            || moving && w.moving_accuracy.is_none()
        {
            self.units[i].drop_lock(slot);
            return None;
        }
        let matches = (clear || slot == 0)
            && w.can_track(u, primary.class(self), distance(u.pos, primary.pos(self)));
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
        if u.retaliate.is_none() && u.data().weapons.len() > 1 {
            if let Some(k) = lock.target.and_then(|id| self.index(id))
                && k != j
                && self
                    .contact(i, k, f32::INFINITY, Some(slot), moving)
                    .is_some()
            {
                return Some(Mark::Unit(k));
            }
            if self.tick >= scan {
                let mut nearest = f32::INFINITY;
                let mut found = None;
                for k in 0..self.units.len() {
                    if k != j
                        && let Some(d) = self.contact(i, k, nearest, Some(slot), moving)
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

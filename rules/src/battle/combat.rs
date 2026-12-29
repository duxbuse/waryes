//! Combat uses the shared Stellar Siege profiles and one deterministic match
//! stream. Only currently observed contacts may be selected or tracked.
use super::*;
use catalog::{AirDefence, Weapon};
mod artillery;
pub use artillery::PendingShell;
mod crashes;
pub use crashes::{AircraftFall, PendingCrash};
mod direct;
pub use direct::PendingShot;
mod mounts;

// A projectile retains its launch conditions even after its gun moves,
// takes losses, or disappears from the simulation.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Gun {
    id: u32,
    team: usize,
    origin: Point,
    power: f32,
    rank: u32,
    morale: f32,
    aa: Option<AirDefence>,
    moving: bool,
}

impl Gun {
    fn at_launch(u: &Unit, moving: bool) -> Self {
        Self {
            id: u.id,
            team: u.team,
            origin: u.pos,
            power: u.power(),
            rank: u.veterancy,
            morale: u.morale,
            aa: u.data().air_defence,
            moving,
        }
    }
}

// A single detonation rolls once. Identical targets in the same cover
// experience the same blast, scaled by their distance to its centre.
#[derive(Clone, Copy)]
struct BlastRoll {
    centre: Point,
    accuracy: f32,
    penetration: f32,
    critical: f32,
}

#[derive(Clone, Copy)]
enum Mark {
    Unit(usize),
    Structure(usize),
    // Only resolved at impact. No order can track a wreck by index.
    Wreck(usize),
    Ground(Point),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum TargetClass {
    Ground,
    Helicopter,
    Plane,
}

impl Mark {
    fn pos(self, s: &State) -> Point {
        match self {
            Self::Ground(p) => p,
            Self::Unit(j) => s.units[j].pos,
            Self::Structure(b) => s.building(b).expect("validated site").pos,
            Self::Wreck(i) => s.wrecks[i].pos,
        }
    }
    fn class(self, s: &State) -> TargetClass {
        match self {
            Self::Unit(j) => s.units[j].target_class(),
            Self::Structure(_) | Self::Wreck(_) | Self::Ground(_) => TargetClass::Ground,
        }
    }
}

impl Unit {
    pub(super) fn hull_face(&self, origin: Point, d: f32) -> usize {
        let dot = ((self.pos[0] - origin[0]) * self.heading.cos()
            + (self.pos[1] - origin[1]) * self.heading.sin())
            / d.max(0.0001);
        if dot < -0.7 {
            0
        } else if dot > 0.7 {
            2
        } else {
            1
        }
    }

    fn facing_armour(&self, origin: Point, d: f32, anti_air: bool) -> f32 {
        let armour = self.data().armor[self.hull_face(origin, d)];
        if anti_air && self.airborne() {
            armour * 0.25
        } else {
            armour
        }
    }

    pub const EXPOSURE_TICKS: u32 = 3 * HZ;
    pub const MAX_MORALE: f32 = 100.;
    pub const ROUT_MORALE: f32 = 0.;
    pub(super) const RALLY_MORALE: f32 = 30.;
    pub const SUPPRESSED_MORALE: f32 = 20.;
    pub const GARRISON_DAMAGE_FRACTION: f32 = 0.2;
    pub const COVER_MORALE_LOSS_FRACTION: f32 = 0.4;

    /// Suppression blocks firing without clearing the weapon's aim.
    pub fn suppressed(&self) -> bool {
        self.morale <= Self::SUPPRESSED_MORALE
    }

    /// A quiet foot unit benefits from extra stealth in woods and occupied sites.
    /// Return the remaining exposure in ticks, or None outside that cover.
    pub fn concealment_delay(&self, state: &State) -> Option<u32> {
        (self.present() && self.infantry_target() && self.cover(state) > maps::WOODLAND_THRESHOLD)
            .then(|| self.exposure_ticks(state.tick))
    }

    pub(super) fn spawn_protected(&self, tick: u32) -> bool {
        self.born != 0 && tick.saturating_sub(self.born) < 2 * HZ
    }

    pub(super) fn exposure_ticks(&self, tick: u32) -> u32 {
        self.shot.map_or(0, |(when, _)| {
            Self::EXPOSURE_TICKS.saturating_sub(tick.saturating_sub(when))
        })
    }

    pub(super) fn cover(&self, state: &State) -> f32 {
        if self.close.flight_ticks > 0 {
            0.
        } else if let Some(site) = self.building.and_then(|b| state.building(b)) {
            if site.heavy { 0.8 } else { 0.5 }
        } else {
            let ground = state.map().cover(self.pos);
            if !self.shelter.is_empty() {
                let count = self.shelter.iter().filter(|m| m.cover.is_some()).count();
                ground.max(0.4 * count as f32 / self.shelter.len() as f32)
            } else if self.on_foot()
                && self.mounted.is_none()
                && (state.map().infantry_cover(self.pos) || state.wreck_cover(self.pos))
            {
                ground.max(0.4)
            } else {
                ground
            }
        }
    }

    /// Foot troops can look up past their own canopy or roof. Skimmers
    /// remain ground targets for range, ammunition and damage calculations.
    pub(super) fn looks_up_at(&self, target: &Unit) -> bool {
        target.airborne() || (self.on_foot() && target.lookout() == maps::Lookout::Skimmer)
    }

    pub(super) fn indirect(&self) -> bool {
        self.data().category == "ART" || self.data().tags.iter().any(|t| t == "indirect_fire")
    }

    pub(super) fn power(&self) -> f32 {
        let count = self.data().model_count.max(1) as f32;
        (self.hp / self.data().hp * count).ceil().clamp(1., count) / count
    }

    pub fn promotion_cost(&self) -> Option<u32> {
        let d = self.data();
        let limit = d.max_veterancy.unwrap_or(catalog::MAX_VETERANCY);
        (self.veterancy < limit && d.cost > 0).then_some(d.cost)
    }

    fn credit_kill(&mut self, value: u32) {
        self.kills += 1;
        self.points_destroyed += value;
        let Some(cost) = self.promotion_cost() else {
            return;
        };
        // Preserve earlier progress but never bank extra ranks from one kill.
        self.promotion_points += value.min(cost);
        if self.promotion_points >= cost {
            self.promotion_points -= cost;
            self.veterancy += 1;
            self.hp = (self.hp + self.data().hp * 0.2).min(self.data().hp);
            self.morale = (self.morale + 30.).min(Self::MAX_MORALE);
        }
    }

    pub(super) fn target_class(&self) -> TargetClass {
        if self.plane() {
            TargetClass::Plane
        } else if self.airborne() {
            TargetClass::Helicopter
        } else {
            TargetClass::Ground
        }
    }

    fn loaded_weapons(&self) -> impl Iterator<Item = &Weapon> {
        self.data()
            .weapons
            .iter()
            .zip(&self.ammo)
            .filter_map(|(w, &ammo)| (ammo > 0).then_some(w))
    }

    pub(super) fn has_weapon_for(&self, class: TargetClass) -> bool {
        self.loaded_weapons().any(|w| w.supports(class))
    }

    // Closing the distance cannot help a gun inside its minimum range.
    // Other mounts on a battery may still engage targets already in reach.
    pub(super) fn can_approach(&self, class: TargetClass, d: f32) -> bool {
        if class == TargetClass::Ground
            && self.is_battery()
            && d < self.data().weapons[0].minimum_range()
        {
            return self.can_reach(class, d);
        }
        self.loaded_weapons()
            .any(|w| w.supports(class) && (class != TargetClass::Ground || d >= w.minimum_range()))
    }

    pub(super) fn can_reach(&self, class: TargetClass, d: f32) -> bool {
        self.loaded_weapons().any(|w| w.matches(class, d))
    }

    pub(super) fn can_engage(
        &self,
        target: &Unit,
        d: f32,
        slot: Option<usize>,
        moving: bool,
    ) -> bool {
        let class = target.target_class();
        // A short-range bomber can leave weapon range while turning back
        // to a visible contact. Allow room for the run-out and the bank
        // only for its existing primary target, never for a new lock.
        let circling = !moving
            && slot.is_none()
            && self.plane()
            && self.target == Some(target.id)
            && d <= 2. * self.data().road_mps();
        self.data().weapons.iter().enumerate().any(|(index, w)| {
            let reach = if circling { d.min(w.range) } else { d };
            slot.is_none_or(|s| s == index)
                && self.ammo.get(index).is_some_and(|&n| n > 0)
                && (!moving || w.moving_accuracy.is_some())
                && w.can_track(self, class, reach)
                && w.pierces_at(self, target, reach)
                // Only the primary contact can steer the unit. A plane
                // following a route must keep its nose on course.
                && (w.turret
                    || slot.is_none() && (!moving || self.can_strafe())
                    || self.fixed_gun_aligned(target.pos))
        })
    }
}

impl AirDefence {
    // A target class modifier for the hit roll. A fast pass
    // also shortens the time available to finish aiming.
    fn accuracy_factor(self, target: &Unit) -> f32 {
        match (self, target.target_class()) {
            (Self::Gun, TargetClass::Plane) => 0.25,
            (Self::Gun, TargetClass::Helicopter) => 1.35,
            (Self::Guided, TargetClass::Plane) => 0.75,
            (Self::Heat, TargetClass::Helicopter) => 0.45,
            _ => 1.,
        }
    }

    fn prefers(self, target: &Unit) -> bool {
        match self {
            Self::Gun | Self::Guided => target.target_class() == TargetClass::Helicopter,
            Self::Heat => target.plane(),
            Self::Manpads => target.airborne(),
        }
    }
}

impl Weapon {
    /// The projectile or gun determines whether a hit can break a wall.
    /// A critical hit or a whole burst never upgrades a rifle.
    pub fn can_breach(&self) -> bool {
        self.ground
            && (self.artillery.is_some()
                || matches!(
                    Projectile::direct(&self.id),
                    Projectile::Rocket | Projectile::Missile | Projectile::Bomb
                )
                || self.tags.iter().any(|tag| tag == "breaching"))
    }

    fn strength(&self, d: f32) -> f32 {
        self.penetration * (1. + 0.5 * (1. - d / self.range.max(1.)))
    }

    /// Only take a direct shot if at least one penetration roll can succeed.
    /// A weapon with a chance to penetrate may still glance on the actual roll.
    pub fn can_penetrate(&self, shooter: &Unit, target: &Unit) -> bool {
        self.pierces_at(shooter, target, distance(shooter.pos, target.pos))
    }

    fn pierces_at(&self, shooter: &Unit, target: &Unit, d: f32) -> bool {
        let aa = shooter.data().air_defence;
        aa == Some(AirDefence::Manpads)
            || self.strength(d) > self.impact_armour(target, shooter.pos, d, aa.is_some())
    }

    fn impact_armour(&self, target: &Unit, origin: Point, d: f32, anti_air: bool) -> f32 {
        if self.artillery.is_some() {
            target.data().armor[3]
        } else {
            target.facing_armour(origin, d, anti_air)
        }
    }

    /// Required aim time for a contact in this weapon's range and target class.
    pub fn lock_ticks(&self, shooter: &Unit, contact: &Unit) -> Option<u32> {
        let class = contact.target_class();
        self.matches(class, distance(shooter.pos, contact.pos))
            .then(|| self.aim_ticks(class, shooter.veterancy).ceil() as u32)
    }

    fn aim_ticks(&self, class: TargetClass, rank: u32) -> f32 {
        let seconds = match class {
            TargetClass::Plane => self.plane_aim_at(rank),
            _ => self.aim_at(rank),
        };
        seconds * HZ as f32
    }

    // Short-range payloads can take longer to aim than it takes to fly
    // through their range. Acquire on approach, check range again at release.
    fn can_track(&self, shooter: &Unit, class: TargetClass, d: f32) -> bool {
        self.matches(class, d)
            || shooter.plane()
                && self.supports(class)
                && d <= shooter.data().road_mps()
                    * STEP
                    * (self.aim_ticks(class, shooter.veterancy) + 1.)
    }

    fn supports(&self, class: TargetClass) -> bool {
        self.damage > 0.
            && !self
                .tags
                .iter()
                .any(|t| matches!(t.as_str(), "melee" | "sticky"))
            && match class {
                TargetClass::Ground => self.ground,
                TargetClass::Plane | TargetClass::Helicopter => self.air,
            }
    }

    fn matches(&self, class: TargetClass, d: f32) -> bool {
        self.supports(class)
            && match class {
                TargetClass::Ground => self.in_ground_range(d),
                TargetClass::Plane => d <= self.range,
                TargetClass::Helicopter => d <= self.helicopter_reach(),
            }
    }
}

impl State {
    /// Inspect only a target present in this player's filtered view. An
    /// out-of-range target still needs an approach, not a change of angle.
    pub fn attack_blocked(&self, shooter: &Unit, target_id: u32) -> bool {
        let Some(i) = self.index(target_id) else {
            return false;
        };
        let target = &self.units[i];
        target.team != shooter.team
            && target.present()
            && !shooter.looks_up_at(target)
            && !shooter.airborne()
            && !shooter.indirect()
            && shooter.can_reach(TargetClass::Ground, distance(shooter.pos, target.pos))
            && !self.clear_sight(shooter.pos, target.pos)
    }

    // An explicit direct attack may take one short lateral step, never a
    // blind drive towards the enemy. Both the swept path and final shot
    // must be clear. Limit displacement to two seconds of field movement.
    pub(super) fn firing_position(&self, u: &Unit, target: Point) -> Option<Point> {
        if u.building.is_some() {
            return None;
        }
        let start = glam::Vec2::from(u.pos);
        let side = (glam::Vec2::from(target) - start)
            .normalize_or_zero()
            .perp();
        for metres in [4., 8., 16., 32., 64., 128.] {
            if metres > 2. * u.data().field_mps() {
                break;
            }
            for offset in [metres, -metres] {
                let p = (start + side * offset).to_array();
                if u.can_reach(TargetClass::Ground, distance(p, target))
                    && self.map().walkable(p)
                    && self.map().segment_open(u.pos, p)
                    && self.clear_sight(p, target)
                {
                    return Some(p);
                }
            }
        }
        None
    }

    fn blocked_shot(&mut self, i: usize, target: Point, traffic: &movement::Traffic) -> bool {
        let u = &self.units[i];
        // Keep the obstruction visible briefly even when pinned in a
        // building. An impossible attack cannot indefinitely hold a queue.
        let pivot = if u.data().tracked() && !u.path.is_empty() {
            (std::f32::consts::PI / (u.data().turn_rate(u.veterancy) * STEP)).ceil() as u32
        } else {
            0
        };
        if u.elapsed >= 3 * HZ + pivot {
            return false;
        }
        let destination = if u.elapsed == 0 {
            self.firing_position(u, target)
        } else {
            u.path.last().copied().filter(|&p| {
                u.can_reach(TargetClass::Ground, distance(p, target)) && self.clear_sight(p, target)
            })
        };
        let map = &self.map().clone();
        let u = &mut self.units[i];
        u.clear_aim();
        u.elapsed += 1;
        u.path.clear();
        if let Some(p) = destination {
            u.path.push(p);
            u.drive(map, false, traffic);
        }
        true
    }

    pub fn clear_sight(&self, from: Point, to: Point) -> bool {
        !smoke_blocks(&self.smoke, from, to)
            && self
                .map()
                .clear_sight_with(from, to, |id| self.buildings[id] > 0.)
    }

    fn direct_sight(&self, shooter: &Unit, target: &Unit) -> bool {
        if target.airborne() {
            true
        } else if shooter.airborne() || shooter.looks_up_at(target) {
            !smoke_blocks(&self.smoke, shooter.pos, target.pos)
        } else {
            self.clear_sight(shooter.pos, target.pos)
        }
    }

    pub(super) fn visible(&self, u: &Unit) -> bool {
        if !u.present() {
            return false;
        }
        let fired = u.exposure_ticks(self.tick) > 0;
        let manpads = u.data().air_defence == Some(AirDefence::Manpads);
        let airborne = u.airborne();
        let cover = if u.infantry_target() {
            u.cover(self)
        } else {
            0.
        };
        // Foot units gain one tier in woodland or occupied sites, capped
        // at Exceptional. The terrain's own concealment still applies.
        let stealth = if !fired && cover > maps::WOODLAND_THRESHOLD {
            u.data().covered_stealth
        } else {
            u.data().stealth
        };
        self.units.iter().any(|observer| {
            if observer.team == u.team || !observer.present() || observer.train() {
                return false;
            }
            // A launch briefly reveals the team to helicopters within their
            // normal sight. Merely aiming never gives away the contact.
            let exposure = if !fired {
                1.
            } else if manpads && observer.target_class() == TargetClass::Helicopter {
                0.
            } else {
                0.35
            };
            if u.building.is_some() && u.building == observer.building {
                return true;
            }
            let reduction = if observer.on_foot() { 0.55 } else { 1. };
            let profile = observer.data();
            let sight = if airborne {
                profile.air_optical_range()
            } else {
                if observer.plane()
                    && u.plane_launch.is_some_and(|(tick, aircraft)| {
                        aircraft == observer.id && self.tick.saturating_sub(tick) < 3 * HZ
                    })
                {
                    // A launch reveals a battery in the open, but does not
                    // give the aircraft a fix through a canopy or roof.
                    return self.ground_lane(
                        observer,
                        u.pos,
                        profile.ground_sight().unwrap_or_default(),
                    );
                }
                profile.ground_sight().unwrap_or_default()
            };
            // Allow one float step for rounding at the inclusive edge.
            // For example, 1,500 m with 60% stealth rounds just below 600 m.
            let optics = (catalog::sight_after_stealth(sight, stealth, exposure)
                * (1. - exposure * cover * reduction))
                .next_up();
            let distance_limit = if u.plane() {
                optics.max(profile.plane_sight).max(profile.air_sight)
            } else if airborne {
                optics
                    .max(profile.air_sight)
                    .max(profile.helicopter_sight().unwrap_or(0.))
            } else {
                optics
            };
            let dx = u.pos[0] - observer.pos[0];
            let dz = u.pos[1] - observer.pos[1];
            dx * dx + dz * dz <= distance_limit * distance_limit
                && (if observer.looks_up_at(u) {
                    airborne || !smoke_blocks(&self.smoke, observer.pos, u.pos)
                } else {
                    self.ground_lane(observer, u.pos, distance_limit)
                })
        })
    }

    fn contact(
        &self,
        i: usize,
        j: usize,
        limit: f32,
        slot: Option<usize>,
        moved: bool,
    ) -> Option<f32> {
        let u = &self.units[i];
        let target = &self.units[j];
        if target.team == u.team || !target.present() {
            return None;
        }
        let d = distance(u.pos, target.pos);
        if d >= limit {
            return None;
        }
        if !u.can_engage(target, d, slot, moved) {
            return None;
        }
        // A blocked firing lane disqualifies a direct weapon even if a
        // teammate spotted the target. Check that one ray before asking
        // the whole team to search for a contact behind the obstruction.
        let indirect = u.indirect() && slot.is_none_or(|s| s == 0);
        ((indirect || self.direct_sight(u, target)) && self.visible(target)).then_some(d)
    }

    // A mount already tracking a second contact can finish its burst when
    // the primary disappears, even between scheduled acquisition scans.
    fn secondary_contact(&self, i: usize, moved: bool) -> Option<usize> {
        let u = &self.units[i];
        if u.retaliate.is_some() || u.target.is_none() {
            return None;
        }
        u.weapons.iter().enumerate().find_map(|(slot, lock)| {
            let j = self.index(lock.target.filter(|&id| Some(id) != u.target)?)?;
            self.contact(i, j, f32::INFINITY, Some(slot), moved)
                .map(|_| j)
        })
    }

    fn auto_target(&mut self, i: usize, moved: bool) -> Option<usize> {
        let u = &self.units[i];
        let role = u.data().air_defence;
        let tank = u.data().category == "TNK" && u.data().weapons.len() > 1;
        let preferred_target = |target: &Unit| {
            role.map_or_else(
                || tank && target.data().category == "TNK",
                |r| r.prefers(target),
            )
        };
        let current = u
            .target
            .and_then(|id| self.index(id))
            .filter(|&j| self.contact(i, j, f32::INFINITY, None, moved).is_some())
            .or_else(|| self.secondary_contact(i, moved));
        if let Some(j) = current
            && (u.scan > self.tick || !tank && role.is_none() || preferred_target(&self.units[j]))
        {
            return Some(j);
        }
        if u.scan > self.tick || u.ammo.iter().all(|&n| n == 0) {
            return None;
        }
        self.units[i].scan = self.tick
            + match role {
                // A 1,650 km/h pass spends 3.27 s in the 750 m ring.
                // Leave room for the full 3.1 s lock even just after a scan.
                Some(AirDefence::Manpads) => HZ / 10,
                None if u.orders.is_empty() => HZ,
                _ => HZ / 4,
            };
        let mut best = current;
        let mut nearest = f32::INFINITY;
        let mut preferred = false;
        for j in 0..self.units.len() {
            let priority = preferred_target(&self.units[j]);
            // Keep aiming at a valid contact unless a preferred class appears.
            if !priority && (preferred || current.is_some()) {
                continue;
            }
            let limit = if priority && !preferred {
                f32::INFINITY
            } else {
                nearest
            };
            if let Some(d) = self.contact(i, j, limit, None, moved) {
                nearest = d;
                preferred = priority;
                best = Some(j);
            }
        }
        best
    }

    #[cfg(test)]
    pub(super) fn engage(&mut self, i: usize, action: Option<Action>) -> bool {
        let traffic = movement::Traffic::new(&self.units, &self.wrecks);
        self.engage_in_traffic(
            i,
            action,
            &traffic,
            self.units[i].pos,
            self.units[i].heading,
        )
    }

    // Returns true when the unit is holding position to fight or pursuing
    // a contact. A finished explicit attack is advanced by perform().
    pub(super) fn engage_in_traffic(
        &mut self,
        i: usize,
        action: Option<Action>,
        traffic: &movement::Traffic,
        start: Point,
        start_heading: f32,
    ) -> bool {
        let u = &self.units[i];
        if u.close.engaged || u.data().weapons.is_empty() {
            return false;
        }
        let moved = u.pos != start;
        if let Some(Action::SmokeShell(p)) = action {
            return self.fire_smoke(i, p, start_heading);
        }
        // A visible attacker takes priority while holding fire. Keep the
        // original order so aiming can resume when that contact is lost.
        let attacker = u
            .retaliate
            .and_then(|id| self.index(id))
            .filter(|&j| self.contact(i, j, f32::INFINITY, None, moved).is_some());
        if u.retaliate.is_some() && attacker.is_none() {
            self.units[i].retaliate = None;
        }
        let mark = match action {
            _ if let Some(j) = attacker => Mark::Unit(j),
            Some(Action::Attack(id)) => {
                if let Some(j) = self.index(id).filter(|&j| self.visible(&self.units[j])) {
                    Mark::Unit(j)
                } else if self.units[i].orders.len() == 1
                    && let Some(j) = self.secondary_contact(i, moved)
                {
                    self.units[i].orders.clear();
                    Mark::Unit(j)
                } else {
                    return false;
                }
            }
            Some(Action::AttackGround(p)) => Mark::Ground(p),
            Some(Action::AttackBuilding(b)) if self.buildings[b] > 0. => Mark::Structure(b),
            None if self.units[i].battery.counter_battery => return false,
            None | Some(Action::Move(_)) => {
                if let Some(j) = self.auto_target(i, moved) {
                    Mark::Unit(j)
                } else {
                    if self.units[i].aim != 0 || self.units[i].target.is_some() {
                        self.units[i].clear_aim();
                    }
                    return false;
                }
            }
            _ => return false,
        };
        let u = &self.units[i];
        let pos = mark.pos(self);
        let d = distance(u.pos, pos);
        let class = mark.class(self);
        let map = &self.map().clone();
        // A teammate may be spotting a hidden target for the aircraft.
        let clear = match mark {
            Mark::Unit(j) => self.direct_sight(u, &self.units[j]),
            _ if u.airborne() => !smoke_blocks(&self.smoke, u.pos, pos),
            _ => self.clear_sight(u.pos, pos),
        };
        // A longer-range rifle must not stop a deliberate approach before
        // the squad's shorter-range anti-tank weapon can get a shot.
        let volley = matches!(mark, Mark::Ground(_)) && u.is_battery();
        let in_range = match mark {
            _ if volley => {
                let gun = &u.data().weapons[0];
                if u.ammo.first().is_none_or(|&n| n == 0) || d < gun.minimum_range() {
                    return false;
                }
                d <= gun.range
            }
            Mark::Unit(j) if matches!(action, Some(Action::Attack(_))) => {
                let enemy = &self.units[j];
                if u.can_engage(enemy, d, None, moved) {
                    true
                } else {
                    let armour = enemy.facing_armour(u.pos, d, u.data().air_defence.is_some());
                    let can_close = u.data().weapons.iter().zip(&u.ammo).any(|(w, &ammo)| {
                        ammo > 0
                            && w.supports(class)
                            && d >= w.minimum_range()
                            && (u.data().air_defence == Some(AirDefence::Manpads)
                                || w.strength(0.) > armour)
                    });
                    if !can_close {
                        return false;
                    }
                    false
                }
            }
            Mark::Unit(_) => true, // auto_target already checked the contact
            _ if u.plane() => u
                .data()
                .weapons
                .iter()
                .zip(&u.ammo)
                .any(|(w, &ammo)| ammo > 0 && w.can_track(u, class, d)),
            _ => u.can_reach(class, d),
        };
        if !in_range
            || (!clear && matches!(mark, Mark::Structure(_) | Mark::Ground(_)) && !u.indirect())
        {
            // A short change of angle must not turn into a long pursuit
            // when the spotted unit retreats out of range.
            if u.elapsed > 0 && matches!(action, Some(Action::Attack(_))) {
                return false;
            }
            if u.building.is_some() || !u.can_approach(class, d) {
                return false;
            }
            let u = &mut self.units[i];
            let goal = if u.can_fly() {
                pos
            } else {
                map.nearby_ground(pos).unwrap_or(pos)
            };
            if u.path.is_empty() || self.tick.is_multiple_of(HZ) && u.path.last() != Some(&goal) {
                u.path = if u.can_fly() {
                    vec![goal]
                } else {
                    map.route(u.pos, goal, false)
                };
            }
            if u.path.is_empty() {
                return false;
            }
            u.clear_aim();
            u.drive(map, false, traffic);
            return true;
        }
        if !clear && !u.indirect() {
            return self.blocked_shot(i, pos, traffic);
        }
        let target = match mark {
            Mark::Unit(j) => Some(self.units[j].id),
            Mark::Structure(_) | Mark::Wreck(_) | Mark::Ground(_) => None,
        };
        let u = &mut self.units[i];
        let battery = u.is_battery();
        // A parked bike cannot pivot its fixed gun onto a contact. An
        // explicit attack authorises a loop back to a firing position.
        if u.data().wheeled()
            && u.data().weapons.iter().all(|w| !w.turret)
            && !u.fixed_gun_aligned(pos)
        {
            if matches!(
                action,
                Some(Action::Attack(_) | Action::AttackGround(_) | Action::AttackBuilding(_))
            ) {
                let anchor = u
                    .wheel_route
                    .as_deref()
                    .and_then(|r| r.aim_origin())
                    .unwrap_or(u.pos);
                u.path.clear();
                u.path.push(anchor);
                u.drive_to_aim(map, traffic, anchor, pos);
                return true;
            }
            return false;
        }
        if matches!(
            action,
            Some(Action::Attack(_) | Action::AttackGround(_) | Action::AttackBuilding(_))
        ) {
            u.path.clear();
            u.elapsed = 0;
        }
        // An idle fighter can track a pass without initiating an attack run.
        let run =
            u.plane() && !moved && (!u.return_fire || u.retaliate.is_some() || action.is_some());
        let queued = !volley && matches!(mark, Mark::Ground(_)) && u.orders.len() > 1;
        if u.plane() && !moved && !u.in_firing_arc(pos) {
            // Flying past mid-burst ends a queued strike. A plane that
            // hasn't fired yet still needs to come around for its shot.
            let done = queued && u.weapons.iter().any(|lock| lock.total > 0);
            u.clear_aim();
            u.target = target;
            if run {
                u.attack_run(map.size, pos);
            }
            return !done;
        }
        if u.target != target {
            u.aim = 0;
            u.target = target;
        }
        u.aim += 1;
        // Planes also fly on ticks spent aiming or circling. A moving
        // chassis keeps steering along its route while the weapons track.
        let moving = u.plane() || moved;
        // A strafing unit can face its target while following a route.
        // Rolling chassis keep their steering, and all fixed guns share
        // one hull turn per tick regardless of the number of mounts.
        let data = u.data();
        let face_fixed_gun = (!battery || u.ammo[0] == 0 && u.battery.ready())
            && !u.plane()
            && (!moved || u.can_strafe())
            && data.weapons.iter().zip(&u.ammo).any(|(w, &ammo)| {
                !w.turret
                    && ammo > 0
                    && (!moved || w.moving_accuracy.is_some())
                    && w.matches(class, d)
            });
        if face_fixed_gun {
            u.face_primary(pos, start_heading);
        }
        u.weapons.resize(data.weapons.len(), WeaponState::default());
        // Fast move and reverse retain steering at a traffic stop. Idle
        // units, deliberate attacks and normal moves can pivot in place.
        let can_pivot = !moving && !face_fixed_gun && (action.is_some() || u.orders.is_empty());
        // A queued fire mission gives each eligible weapon one complete
        // volley. The quickest gun must not cancel a slower gun's first shot.
        let mut pending = false;
        for (slot, w) in data.weapons.iter().enumerate() {
            if volley && slot != 0 {
                break;
            }
            let contact = self.mount_target(i, slot, mark, clear, moving);
            // Only the main gun's actual target can turn the emplacement.
            // Keep automatic contacts through the packing and setup clocks.
            if battery && slot == 0 {
                let aim = contact.map(|m| m.pos(self));
                let u = &mut self.units[i];
                if !u.prepare_battery(aim) {
                    u.aim = 0;
                    u.target = target;
                    return true;
                }
            }
            let Some(mark) = contact else {
                continue;
            };
            let lock = &self.units[i].weapons[slot];
            if queued && lock.total > 0 && lock.left == 0 {
                continue;
            }
            let target = match mark {
                Mark::Unit(j) => Some(self.units[j].id),
                _ => None,
            };
            let class = mark.class(self);
            let pos = mark.pos(self);
            let u = &mut self.units[i];
            let d = distance(u.pos, pos);
            // Hold the shot, including an ordered ground strike, without
            // interrupting turret traversal or losing a completed lock.
            let ready = u.track(slot, target, class, pos, can_pivot);
            if !ready
                || !w.matches(class, d)
                || u.return_fire && (target.is_none() || target != u.retaliate)
            {
                pending = true;
                continue;
            }
            if volley && u.battery.automatic && self.barrage_risks_allies(&self.units[i], pos, true)
            {
                return false;
            }
            let u = &mut self.units[i];
            u.discharge(slot);
            u.shelter_recoil(slot, self.tick);
            pending |= u.weapons[slot].left > 0;
            u.supply = 0;
            u.shot = Some((self.tick, pos));
            if class == TargetClass::Plane && !u.airborne() && data.air_defence.is_some() {
                u.plane_launch = target.map(|id| (self.tick, id));
            }
            if volley {
                u.battery.rounds += 1;
            }
            if let Some(kind) = ShellKind::from_weapon(&w.id) {
                self.launch_shell(i, slot, kind, pos, moving, false);
                continue;
            }
            if slot == 0 && u.is_battery() {
                self.battery_fired(i);
            }
            let outcome = self.fire_direct(i, slot, mark, moving);
            if outcome == Outcome::Destroyed && matches!(mark, Mark::Structure(_)) {
                return true;
            }
        }
        if run {
            self.units[i].attack_run(map.size, pos);
        }
        if volley {
            let u = &self.units[i];
            return u.battery.rounds < u.volley_size() && u.ammo[0] > 0;
        }
        !queued || pending
    }

    pub(super) fn finish_damage(&mut self, j: usize, source: u32, team: usize) -> bool {
        let t = &mut self.units[j];
        t.supply = 0;
        if !t.alive() {
            if t.airborne() {
                self.pending_crashes
                    .push(PendingCrash::new(t, self.tick, source, team));
            } else if t.leaves_wreck() {
                self.wrecks.push(Wreck::from_unit(t, self.tick));
            }
            self.bot_memory.record_loss(t, self.tick);
            self.kills[1 - t.team] += 1;
            // A carrier and its passengers each have their own price.
            let value = t.data().cost;
            if t.team != team
                && let Some(i) = self.index(source)
                && self.units[i].alive()
            {
                self.units[i].credit_kill(value);
            }
            return true;
        }
        if t.morale <= Unit::ROUT_MORALE && !t.routing && !t.evacuating() && !t.train() {
            t.routing = true;
            t.stop();
        }
        false
    }

    #[cfg(test)]
    fn resolve(&mut self, i: usize, mark: Mark, d: f32, w: &Weapon, moving: bool) -> Outcome {
        let gun = Gun::at_launch(&self.units[i], moving);
        self.resolve_impact(gun, mark, d, w, None)
    }

    fn dig_clear_ground(&mut self, radius: f32, p: Point, seen: [bool; 2]) {
        if self.map().ground(p) && self.map().shore(p) >= 0. && self.building_at(p).is_none() {
            self.terrain.dig(p, radius, seen);
        }
    }

    // Sample before damage so even a lethal round hits the hull first.
    // Delay digging until after damage, preserving cover for this strike.
    fn obstructing_hull(&self, point: Point, radius: f32) -> Option<f32> {
        let (_, bowl) = self.terrain.excavation(point, radius);
        self.units
            .iter()
            .filter_map(|unit| {
                if !unit.present() || unit.airborne() || unit.close.flight_ticks > 0 {
                    return None;
                }
                // Include the corners of tracks beyond the traffic radius.
                // A Behemoth has a four-times-scale hull but shares lane rules.
                let clearance = if unit.data().id == "sdf_behemoth" {
                    30.
                } else if unit.can_fly() || unit.train() {
                    12.
                } else {
                    movement::hull_radius(unit) * 1.5
                };
                (distance(unit.pos, point) <= clearance + radius
                    || distance(unit.pos, bowl.pos) <= clearance + bowl.radius)
                    .then_some(clearance)
            })
            .reduce(f32::max)
    }

    fn damage_structure(
        &mut self,
        b: usize,
        weapon: &Weapon,
        damage: f32,
        source: Point,
    ) -> Outcome {
        self.apply_structure_damage(b, weapon.can_breach(), damage, source)
    }

    fn apply_structure_damage(
        &mut self,
        b: usize,
        breach: bool,
        damage: f32,
        source: Point,
    ) -> Outcome {
        let mut site = self.building(b).expect("targeted site");
        let floor = if breach { 0. } else { site.small_arms_floor() };
        let previous = site.hp;
        site.hp = (previous - damage).max(floor);
        self.buildings[b] = site.hp;
        if !site.defensive && site.hp < previous {
            let face = site.struck_face(source);
            self.building_damage.entry(b).or_default()[face] += previous - site.hp;
        }
        if site.hp > 0. {
            return Outcome::StructureHit;
        }
        for i in 0..self.units.len() {
            if self.units[i].building != Some(b) {
                continue;
            }
            self.leave_site(i, site);
            let occupant = &mut self.units[i];
            if matches!(occupant.orders.first(), Some(Action::Ungarrison)) {
                occupant.stop();
            }
        }
        Outcome::Destroyed
    }

    fn resolve_impact(
        &mut self,
        gun: Gun,
        mark: Mark,
        d: f32,
        w: &Weapon,
        blast: Option<BlastRoll>,
    ) -> Outcome {
        let power = gun.power;
        let cover = match mark {
            Mark::Unit(j) if self.units[j].airborne() => 0.,
            Mark::Unit(j) => self.units[j]
                .cover_from(self, blast.map_or(gun.origin, |r| r.centre))
                .min(0.8),
            Mark::Ground(_) => return Outcome::Miss,
            Mark::Structure(_) | Mark::Wreck(_) => 0.,
        };
        let ratio = d / w.range.max(1.);
        let aa = gun.aa;
        let matchup = match (aa, mark) {
            (Some(role), Mark::Unit(j)) => role.accuracy_factor(&self.units[j]),
            _ => 1.,
        };
        // MANPADS use the card's rank values throughout their range. A hit
        // takes a fixed number of HP, without a second armour or critical roll.
        let fixed = aa == Some(AirDefence::Manpads);
        let base = if gun.moving {
            w.moving_accuracy
                .expect("moving mount checked before discharge")
        } else {
            w.accuracy
        };
        let accuracy = w.range_accuracy(base, ratio, gun.rank);
        let chance = if fixed {
            accuracy
        } else {
            accuracy * matchup * (1. - cover) * (0.5 + gun.morale / (2. * Unit::MAX_MORALE))
        };
        let hit = blast.map_or_else(|| draw(&mut self.rng), |r| r.accuracy) < chance.clamp(0., 1.);
        let scale = if fixed { 1. } else { 1. + 0.5 * (1. - ratio) };
        let points = (w.damage_at(gun.rank) * scale).round();
        let structural = if hit { points } else { points * 0.1 } * power;
        match mark {
            Mark::Ground(_) => Outcome::Miss,
            Mark::Structure(_) | Mark::Wreck(_) if !hit && blast.is_none() => Outcome::Miss,
            Mark::Structure(b) => {
                let source = blast
                    .filter(|roll| roll.centre != mark.pos(self))
                    .map_or(gun.origin, |roll| roll.centre);
                self.damage_structure(b, w, structural, source)
            }
            Mark::Wreck(i) => {
                let wreck = &mut self.wrecks[i];
                wreck.hp -= structural;
                if wreck.hp <= 0. {
                    Outcome::Destroyed
                } else {
                    Outcome::StructureHit
                }
            }
            Mark::Unit(j) => {
                let site = self.units[j].building;
                let (building, defense) = match site.and_then(|b| self.building(b)) {
                    Some(s) if !s.defensive => (site, 1.),
                    Some(s) if s.heavy => (None, 0.25),
                    Some(_) => (None, 0.5),
                    None => (None, 1.),
                };
                let t = &mut self.units[j];
                if t.return_fire && t.team != gun.team {
                    t.retaliate = Some(gun.id);
                }
                if t.spawn_protected(self.tick) {
                    return Outcome::Unaffected;
                }
                let armor =
                    w.impact_armour(t, gun.origin, distance(gun.origin, t.pos), aa.is_some());
                let strength = w.strength(d);
                let penetrated = hit
                    && (fixed
                        || blast.map_or_else(|| draw(&mut self.rng), |r| r.penetration) * strength
                            > armor);
                let damage = if fixed && hit {
                    points
                } else if penetrated {
                    let base = if blast.map_or_else(|| draw(&mut self.rng), |r| r.critical) < 0.1 {
                        2. * points
                    } else {
                        points
                    };
                    ((base - (armor - strength * 0.5).max(0.)) * defense).max(1.) * power
                } else if hit || blast.is_some() {
                    // An inaccurate detonation still inflicts glancing splash,
                    // reduced by protection and distance from the centre.
                    (points * 0.1).min(1.) * defense * power
                } else {
                    0.
                };
                let morale_loss = w.morale_loss
                    * power
                    * if penetrated {
                        1.
                    } else if hit {
                        0.3
                    } else {
                        0.15
                    };
                // Scale both sources of morale loss before splitting the hit.
                // The wall's HP protection must not reduce morale a second time.
                let morale_scale = if !t.shelter.is_empty() {
                    1. - (1. - Unit::COVER_MORALE_LOSS_FRACTION) * (cover / 0.4).min(1.)
                } else if cover > maps::WOODLAND_THRESHOLD && t.infantry_target() {
                    Unit::COVER_MORALE_LOSS_FRACTION
                } else {
                    1.
                };
                t.morale =
                    (t.morale - morale_loss * morale_scale - damage * 0.5 * morale_scale).max(0.);
                let taken = if building.is_some() {
                    damage * Unit::GARRISON_DAMAGE_FRACTION
                } else {
                    damage
                };
                t.hp = (t.hp - taken).max(0.);
                // A blast already strikes each wall once after all occupants.
                if let Some(b) = building
                    && blast.is_none()
                    && damage > 0.
                {
                    self.damage_structure(b, w, damage - taken, gun.origin);
                }
                if self.finish_damage(j, gun.id, gun.team) {
                    return Outcome::Destroyed;
                }
                if penetrated {
                    Outcome::Penetration
                } else if hit || blast.is_some() {
                    Outcome::Glance
                } else {
                    Outcome::Miss
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn armoured_pair() -> (State, Weapon) {
        let mut s = State::default();
        let kind = catalog()
            .units
            .iter()
            .position(|u| u.id == "sdf_bastion_mbt")
            .unwrap();
        let data = &catalog().units[kind];
        for team in 0..2 {
            s.units.push(Unit {
                kind,
                team,
                id: team as u32 + 1,
                hp: data.hp,
                morale: 100.,
                ..Default::default()
            });
        }
        (s, data.weapons[1].clone())
    }

    fn ready_gunner(name: &str) -> State {
        let (mut s, _) = armoured_pair();
        assert!(s.add_guest(1, s.decks[1].clone()));
        s.enable_combat_feedback();
        s.phase = Phase::Playing;
        s.tick = 120;
        s.units[1].owner = 2;
        s.units[1].hp = 1000.;
        let gunner = &mut s.units[0];
        gunner.kind = catalog().units.iter().position(|u| u.id == name).unwrap();
        gunner.timers = vec![0.; gunner.data().weapons.len()];
        gunner.ammo = gunner.data().weapons.iter().map(|w| w.ammo).collect();
        gunner.aim = 1000;
        gunner.target = Some(2);
        gunner.weapons = vec![
            WeaponState {
                target: Some(2),
                aim: 1000,
                ..Default::default()
            };
            gunner.data().weapons.len()
        ];
        s
    }

    fn soft_target() -> usize {
        catalog()
            .units
            .iter()
            .position(|u| u.id == "vanguard_command_squad")
            .unwrap()
    }

    fn garrison_target() -> (State, Weapon) {
        let (mut s, mut shot) = armoured_pair();
        s.units[1].kind = soft_target();
        s.units[1].hp = s.units[1].data().hp;
        s.units[1].pos = s.building(0).unwrap().pos;
        s.units[1].building = Some(0);
        s.rng = 7; // Non-critical hit, even through cover.
        shot.damage = 10.;
        shot.morale_loss = 20.;
        (s, shot)
    }

    #[test]
    fn opposite_hits_leave_damage_on_both_building_faces() {
        let (mut s, mut shot) = garrison_target();
        let [x, z] = s.building(0).unwrap().pos;
        for offset in [-100., 100., -100.] {
            s.units[0].pos = [x + offset, z];
            s.rng = 7;
            assert_eq!(
                s.resolve(0, Mark::Structure(0), shot.range, &shot, false),
                Outcome::StructureHit
            );
        }
        shot.accuracy = 0.;
        assert_eq!(
            s.resolve(0, Mark::Structure(0), 0., &shot, false),
            Outcome::Miss
        );
        s.units.clear();
        for seat in 0..2 {
            assert_eq!(s.for_seat(seat).building_damage[&0], [0., 10., 0., 20.]);
        }
    }

    #[test]
    fn a_diagonal_shot_hits_the_first_wall_of_a_rectangular_building() {
        let mut site = State::default().building(0).unwrap();
        site.size = [40., 10.];
        let [x, z] = site.pos;
        assert_eq!(site.struck_face([x + 100., z - 50.]), 2);
        assert_eq!(site.struck_face([x + 100., z - 10.]), 1);
    }

    #[test]
    fn a_garrison_hit_splits_damage_between_the_building_and_the_squad() {
        let (mut s, shot) = garrison_target();
        let wall = s.buildings[0];
        let hp = s.units[1].hp;
        let [x, z] = s.building(0).unwrap().pos;
        s.units[0].pos = [x, z + 100.];
        let gun = Gun::at_launch(&s.units[0], false);
        s.units[0].pos = [x, z - 100.];
        assert_eq!(
            s.resolve_impact(gun, Mark::Unit(1), shot.range, &shot, None),
            Outcome::Penetration
        );
        assert_eq!(s.buildings[0], wall - 8.);
        assert_eq!(s.building_damage[&0], [8., 0., 0., 0.]);
        assert_eq!(s.units[1].hp, hp - 2.);
        assert_eq!(s.units[1].morale, 90.); // 40% of (20 + 10 / 2).
    }

    #[test]
    fn small_arms_cannot_finish_a_building() {
        let (mut s, rifle) = armoured_pair();
        s.buildings[0] = 1.;
        s.rng = 7;
        s.resolve(0, Mark::Structure(0), rifle.range, &rifle, false);
        assert_eq!(s.buildings[0], 1.);
        assert!(s.building_damage.is_empty());
    }

    #[test]
    fn a_rifle_still_hurts_the_garrison_but_only_the_cannon_can_finish_the_wall() {
        let (mut s, mut shot) = garrison_target();
        s.buildings[0] = 0.8;
        shot.damage = 1.;
        let hp = s.units[1].hp;
        s.units.push(Unit {
            id: 3,
            orders: vec![Action::Ungarrison],
            ..s.units[1].clone()
        });
        assert_eq!(
            s.resolve(0, Mark::Unit(1), shot.range, &shot, false),
            Outcome::Penetration
        );
        assert_eq!(s.buildings[0], 0.8);
        assert!(s.building_damage.is_empty());
        assert_eq!(s.units[1].hp, hp - 0.2);
        assert!(s.units[1..].iter().all(|u| u.building == Some(0)));

        let [x, z] = s.building(0).unwrap().pos;
        s.units[0].pos = [x, z - 100.];
        let cannon = &s.units[0].data().weapons[0];
        s.rng = 7;
        assert_eq!(
            s.resolve(0, Mark::Unit(1), cannon.range, cannon, false),
            Outcome::Penetration
        );
        assert_eq!(s.buildings[0], 0.);
        assert_eq!(s.building_damage[&0], [0., 0., 0.8, 0.]);
        assert!(s.units[1].alive());
        assert_eq!(s.units[2].hp, hp);
        assert!(s.units[2].orders.is_empty());
        assert!(s.units[1..].iter().all(|u| u.building.is_none()));
        assert_eq!(s.kills, [0, 0]);
    }

    #[test]
    fn rifles_stop_at_each_tier_until_a_heavy_hit_breaks_through() {
        let (mut s, rifle) = armoured_pair();
        let cannon = &s.units[0].data().weapons[0];
        let lodge = (0..s.map().site_count())
            .find(|&b| s.map().facility_name(b) == Some("Park lodge"))
            .unwrap();
        for (b, count) in [(0, 4), (lodge, 2)] {
            let site = s.building(b).unwrap();
            assert_eq!(site.tier_count(), count);
            for tier in (1..=count).rev() {
                let boundary = site.max_hp * f32::from(tier - 1) / f32::from(count);
                for _ in 0..3 {
                    s.damage_structure(b, &rifle, site.max_hp, s.units[0].pos);
                    assert_eq!(s.buildings[b], boundary + 1.);
                    assert_eq!(s.building(b).unwrap().tiers_left(), tier);
                }
                s.damage_structure(b, cannon, 1., s.units[0].pos);
                assert_eq!(s.buildings[b], boundary);
                assert_eq!(s.building(b).unwrap().tiers_left(), tier - 1);
            }
        }
    }

    #[test]
    fn only_explosives_and_heavy_guns_can_breach_building_tiers() {
        for (id, expected) in [
            ("sdf_laser_rifle", false),
            ("sdf_heavy_auto_cannon_hull", false),
            ("vanguard_sniper_rifle", false),
            ("sdf_cannon_120mm", true),
            ("vanguard_heavy_laser_cannon", true),
            ("sdf_infantry_mortar", true),
            ("vanguard_at_launcher", true),
            ("sdf_hellstrike_missile", true),
            ("sdf_tactical_bomb", true),
        ] {
            let weapon = catalog()
                .units
                .iter()
                .flat_map(|u| &u.weapons)
                .find(|w| w.id == id)
                .unwrap_or_else(|| panic!("missing weapon {id}"));
            assert_eq!(weapon.can_breach(), expected, "{id}");
        }
    }

    #[test]
    fn a_garrison_glance_splits_damage_but_a_miss_only_affects_morale() {
        let (mut s, mut shot) = garrison_target();
        let wall = s.buildings[0];
        let hp = s.units[1].hp;
        shot.penetration = 0.;
        assert_eq!(
            s.resolve(0, Mark::Unit(1), shot.range, &shot, false),
            Outcome::Glance
        );
        assert_eq!(s.buildings[0], wall - 0.8);
        assert_eq!(s.units[1].hp, hp - 0.2);
        assert_eq!(s.units[1].morale, 97.4);
        shot.accuracy = 0.;
        assert_eq!(s.resolve(0, Mark::Unit(1), 0., &shot, false), Outcome::Miss);
        assert_eq!(s.buildings[0], wall - 0.8);
        assert_eq!(s.units[1].hp, hp - 0.2);
        assert!((s.units[1].morale - 96.2).abs() < 1e-5);
    }

    #[test]
    fn a_mortar_blast_protects_both_squads_and_hits_the_wall_only_once() {
        let mut s = ready_gunner("sdf_mortar_team");
        let pos = s.building(0).unwrap().pos;
        s.units[0].pos = [pos[0] - 2500., pos[1]];
        s.units[1].pos = pos;
        s.units[1].kind = soft_target();
        s.units[1].building = Some(0);
        s.units.push(Unit {
            id: 3,
            ..s.units[1].clone()
        });
        s.launch_shell(0, 0, ShellKind::Mortar, pos, false, false);
        s.pending_shells[0].aim = pos;
        s.tick = s.pending_shells[0].landing;
        s.rng = 7;
        let mut empty = s.clone();
        empty.units.truncate(1);
        empty.land_shells();
        let damage = s.buildings[0] - empty.buildings[0];
        assert!(damage > 0.);
        let hp = s.units[1].hp;
        s.land_shells();
        assert_eq!(s.buildings[0], empty.buildings[0]);
        assert_eq!(s.building_damage[&0], [0., 0., 0., damage]);
        for squad in &s.units[1..] {
            assert_eq!(squad.hp, hp - damage * 0.2);
            assert_eq!(squad.morale, 5.);
        }
    }

    #[test]
    fn an_offset_blast_hits_the_wall_facing_the_explosion() {
        let mut s = ready_gunner("sdf_mortar_team");
        let site = s.building(0).unwrap();
        let [x, z] = site.pos;
        s.units[0].pos = [x - 2500., z];
        s.launch_shell(0, 0, ShellKind::Mortar, site.pos, false, false);
        s.pending_shells[0].aim = [x, z + site.size[1] / 2. + 1.];
        s.tick = s.pending_shells[0].landing;
        s.land_shells();
        let damage = site.hp - s.buildings[0];
        assert!(damage > 0.);
        assert_eq!(s.building_damage[&0], [damage, 0., 0., 0.]);
    }

    #[test]
    fn cover_reduces_morale_loss_from_misses_only_for_infantry() {
        let (mut s, mut shot) = armoured_pair();
        shot.accuracy = 0.;
        shot.morale_loss = 100.;
        let woods = s.map().parks[1].centre(s.map().size / 100.);
        assert!(s.map().cover(woods) > maps::WOODLAND_THRESHOLD);
        let tank = s.units[1].kind;
        let open = s.map().entries[0][1];
        for (kind, pos, morale) in [
            (tank, woods, 85.),
            (soft_target(), open, 85.),
            (soft_target(), woods, 94.),
        ] {
            s.units[1].kind = kind;
            s.units[1].pos = pos;
            s.units[1].morale = 100.;
            s.units[1].shot = Some((s.tick, open));
            assert_eq!(s.resolve(0, Mark::Unit(1), 0., &shot, false), Outcome::Miss);
            assert_eq!(s.units[1].morale, morale);
        }
    }

    #[test]
    fn field_defences_keep_their_own_armour_and_protect_infantry_morale() {
        for (heavy, loss) in [(false, 6.), (true, 3.)] {
            let (mut s, mut shot) = armoured_pair();
            s.units[1].kind = soft_target();
            s.dig_in(1);
            s.defenses[0].heavy = heavy;
            let b = s.units[1].building.unwrap();
            let wall = s.buildings[b];
            let hp = s.units[1].hp;
            s.rng = 7;
            shot.damage = 12.;
            shot.morale_loss = 20.;
            s.resolve(0, Mark::Unit(1), shot.range, &shot, false);
            assert_eq!(s.units[1].hp, hp - loss);
            assert_eq!(s.units[1].morale, 100. - 0.4 * (20. + loss * 0.5));
            assert_eq!(s.buildings[b], wall);
        }
    }

    #[test]
    fn morale_alone_blocks_a_ready_gun_at_twenty_until_it_recovers() {
        let mut s = ready_gunner("sdf_bastion_mbt");
        s.units[1].pos = [100., 0.];
        s.units[0].morale = 20.;
        assert!(s.engage(0, Some(Action::Attack(2))));
        assert!(s.units[0].shot.is_none());
        assert!(!s.units[0].routing);
        s.units[0].morale = 20.1;
        assert!(s.engage(0, Some(Action::Attack(2))));
        assert!(s.units[0].shot.is_some());
    }

    #[test]
    fn morale_loss_suppresses_before_it_forces_a_retreat_at_zero() {
        let (mut s, mut shot) = armoured_pair();
        shot.moving_accuracy = Some(0.);
        shot.morale_loss = 20.;
        s.units[0].morale = 23.;
        s.resolve(1, Mark::Unit(0), 0., &shot, true);
        assert_eq!(s.units[0].morale, 20.);
        assert!(s.units[0].suppressed() && !s.units[0].routing);
        s.units[0].morale = 3.;
        s.resolve(1, Mark::Unit(0), 0., &shot, true);
        assert_eq!(s.units[0].morale, 0.);
        assert!(s.units[0].routing);
    }

    #[test]
    fn a_ready_fixed_gun_turns_the_unit_before_firing_behind_it() {
        let mut s = ready_gunner("sdf_falcon_gunship_rotary");
        s.units[1].kind = soft_target();
        s.units[1].pos = [-100., 0.];
        let ammo = s.units[0].ammo.clone();
        let limit = s.units[0].data().turn_rate(0) * STEP;
        for tick in 1..=HZ {
            let before = s.units[0].heading;
            assert!(s.engage(0, Some(Action::Attack(2))));
            let u = &s.units[0];
            assert!((u.heading - before).abs() <= limit + 1e-5);
            if u.shot.is_some() {
                assert!(tick > 1 && u.heading.cos() < -0.99999);
                return;
            }
            assert_eq!(u.ammo, ammo);
        }
        panic!("fixed gun never lined up");
    }

    #[test]
    fn a_heavy_tank_traverses_much_slower_than_a_tracked_aa_gun() {
        for (name, degrees) in [("sdf_behemoth", 7.5), ("sdf_skysweeper", 60.)] {
            let mut s = ready_gunner(name);
            s.units[1].kind = soft_target();
            s.units[1].pos = [0., 100.];
            for _ in 0..HZ / 2 {
                assert!(s.engage(0, Some(Action::Attack(2))));
            }
            let u = &s.units[0];
            let angle = u.weapons[0].bearing.unwrap().to_degrees().abs();
            assert!((angle - degrees).abs() < 0.01, "{name} turned {angle}°");
            assert_eq!(u.heading, 0.);
            assert!(u.shot.is_none());
        }
    }

    #[test]
    fn a_rear_target_turns_the_hull_and_main_turret_together() {
        let mut s = ready_gunner("sdf_bastion_mbt");
        s.units[1].kind = soft_target();
        s.units[1].pos = [-100., 0.];
        let ammo = s.units[0].ammo.clone();
        for tick in 1..=6 * HZ {
            assert!(s.engage(0, Some(Action::Attack(2))));
            let u = &s.units[0];
            let gun = u.weapons[0].bearing.unwrap();
            if tick == HZ {
                assert!((u.heading.to_degrees().abs() - 30.).abs() < 0.01);
                assert!((gun - 2. * u.heading).abs() < 1e-5);
            }
            if tick < 3 * HZ {
                assert!(u.shot.is_none());
                assert_eq!(u.weapon_phase(0), WeaponPhase::Turning);
                assert_eq!(u.ammo, ammo);
            } else {
                assert!(u.shot.is_some());
                assert!(gun.cos() < -0.99999, "lost alignment at tick {tick}");
            }
        }
        assert!(s.units[0].heading.cos() < -0.99999);
    }

    #[test]
    fn a_rear_pivot_uses_the_crews_full_turn_rate_until_the_gun_lines_up() {
        for (name, rank) in [
            ("sdf_behemoth", 2),
            ("vanguard_hunter_tank", 0),
            ("sdf_scout_walker", 0),
        ] {
            let mut s = ready_gunner(name);
            s.units[0].veterancy = rank;
            s.units[1].kind = soft_target();
            s.units[1].pos = [-100., 0.];
            let data = s.units[0].data();
            let hull = data.turn_rate(rank);
            let turret = data.turret_rate();
            let on_target = (PI / ((hull + turret) * STEP)).ceil() as u32;
            for tick in 1..=12 * HZ {
                let before = s.units[0].heading;
                assert!(s.engage(0, Some(Action::Attack(2))));
                let tank = &s.units[0];
                let delta = (tank.heading - before).abs();
                assert!(delta <= hull * STEP + 1e-5, "{name} tick {tick}");
                if tick < on_target {
                    assert!((delta - hull * STEP).abs() < 1e-5, "{name} tick {tick}");
                    assert!(tank.shot.is_none());
                } else {
                    assert!(
                        tank.weapons[0].bearing.unwrap().cos() < -0.99999,
                        "{name} tick {tick}"
                    );
                }
            }
            assert!(s.units[0].heading.cos() < -0.99999);
        }
    }

    #[test]
    fn a_rear_pivot_helps_a_turret_already_partway_around_on_either_side() {
        for side in [-1., 1.] {
            let mut s = ready_gunner("sdf_bastion_mbt");
            s.units[0].weapons[0].bearing = Some(side * PI / 3.);
            s.units[1].kind = soft_target();
            s.units[1].pos = [-100., -side * 10.];
            for _ in 0..HZ {
                assert!(s.engage(0, Some(Action::Attack(2))));
            }
            let tank = &s.units[0];
            assert!(tank.heading * side > 0.);
            assert!((tank.weapons[0].bearing.unwrap().to_degrees() * side - 120.).abs() < 0.01);
        }
    }

    #[test]
    fn a_rear_secondary_target_cannot_steer_the_hull() {
        let mut s = split_engagement();
        s.units[0].pos = [-2200., 0.];
        s.units[1].pos = [-2150., 0.];
        s.units[2].pos = [-2250., 0.];
        for _ in 0..HZ {
            s.step();
        }
        let tank = &s.units[0];
        assert_eq!(tank.heading, 0.);
        assert_eq!(tank.weapons[0].bearing, Some(0.));
        assert_eq!(tank.weapons[1].target, Some(3));
        assert!((tank.weapons[1].bearing.unwrap().to_degrees().abs() - 30.).abs() < 0.01);
    }

    #[test]
    fn an_independent_contact_cannot_turn_fixed_guns_away_from_the_order() {
        let mut s = ready_gunner("sdf_rocket_team");
        s.units[0].pos = [-2200., 0.];
        s.units[1].kind = soft_target();
        s.units[1].pos = [-2000., 0.];
        s.units.push(Unit {
            id: 3,
            pos: [-2220., 0.],
            ..s.units[1].clone()
        });
        assert!(s.engage(0, Some(Action::Attack(2))));
        let squad = &s.units[0];
        assert_eq!(squad.heading, 0.);
        assert_eq!(squad.shot, Some((s.tick, s.units[1].pos)));
    }

    #[test]
    fn a_turret_in_a_burst_must_realign_and_keeps_its_bearing_on_stop() {
        let mut s = ready_gunner("sdf_bastion_mbt");
        s.units[1].kind = soft_target();
        s.units[1].pos = [100., 0.];
        assert!(s.engage(0, Some(Action::Attack(2))));
        let ammo = s.units[0].ammo.clone();
        s.units[0].timers[1] = 0.;
        s.units[1].pos = [0., 100.];
        assert!(s.engage(0, Some(Action::Attack(2))));
        let u = &mut s.units[0];
        assert_eq!(u.ammo, ammo);
        assert_eq!(u.weapon_phase(1), WeaponPhase::Turning);
        let bearing = u.weapons[1].bearing.unwrap();
        assert!((bearing.to_degrees() - 0.5).abs() < 1e-5);
        u.stop();
        assert_eq!(u.weapons[1].bearing, Some(bearing));
        assert_eq!(
            u.weapon_phase(1),
            WeaponPhase::Reloading(1. - u.timers[1] / u.data().weapons[1].reload_interval())
        );
    }

    #[test]
    fn approach_until_the_ion_gun_can_penetrate_even_within_rifle_range() {
        let mut s = ready_gunner("vanguard_infantry_ion");
        s.units[0].clear_aim();
        s.units[0].pos = [-2200., 0.];
        s.units[1].pos = [-1650., 0.];
        s.units[1].heading = PI;
        s.units.push(Unit {
            id: 3,
            pos: [-1655., 0.],
            ..s.units[0].clone()
        });
        assert!(s.visible(&s.units[1]));
        assert!(s.units[0].can_reach(TargetClass::Ground, 550.));
        assert!(!s.units[0].can_engage(&s.units[1], 550., None, false));
        assert!(s.engage(0, Some(Action::Attack(2))));
        assert!(!s.units[0].path.is_empty());
        assert!(s.units[0].shot.is_none());
    }

    #[test]
    fn queued_ground_fire_completes_one_salvo_per_eligible_weapon() {
        let mut s = ready_gunner("sdf_bastion_mbt");
        s.units.truncate(1);
        let u = &mut s.units[0];
        u.clear_aim();
        u.pos = [-2200., 0.];
        let next = Action::Move([-2200., 80.]);
        u.orders = vec![Action::AttackGround([-2200., 40.]), next];
        // Three seconds to turn 90°, then nine more rounds at 400 rpm.
        for _ in 0..3 * HZ + 9 * 9 {
            s.step();
        }
        assert_eq!(s.units[0].orders, [next]);
        assert_eq!(s.units[0].ammo, [9, 10]);
        assert!(s.units[0].timers[1] > 3.8);
    }

    #[test]
    fn rear_armour_and_range_determine_whether_a_hull_gun_can_fire() {
        let mut s = ready_gunner("sdf_bastion_mbt");
        s.units[1].kind = catalog()
            .units
            .iter()
            .position(|u| u.id == "vanguard_apc")
            .unwrap();
        let gun = &s.units[0].data().weapons[1];
        s.units[1].pos = [200., 0.];
        assert!(!gun.can_penetrate(&s.units[0], &s.units[1]));
        s.units[1].pos = [199., 0.];
        assert!(gun.can_penetrate(&s.units[0], &s.units[1]));
        s.units[1].heading = PI;
        assert!(!gun.can_penetrate(&s.units[0], &s.units[1]));
    }

    #[test]
    fn limited_ammo_caps_the_last_burst_and_stop_preserves_reload() {
        let mut s = ready_gunner("sdf_skyfortress_destroyer");
        let u = &mut s.units[0];
        u.ammo[0] = 3;
        u.discharge(0);
        assert_eq!(u.weapon_phase(0), WeaponPhase::Firing { left: 2, total: 3 });
        u.timers[0] -= 0.1;
        u.stop();
        assert_eq!(u.ammo[0], 2);
        assert!((u.timers[0] - 3.9).abs() < 0.001);
        assert_eq!(u.weapons[0].left, 0);
    }

    #[test]
    fn return_fire_never_finds_a_second_target_that_has_not_fired() {
        let mut s = split_engagement();
        s.units[0].orders.clear();
        s.units[0].return_fire = true;
        s.units[0].retaliate = Some(2);
        s.step();
        assert_eq!(s.units[0].weapons[0].target, Some(2));
        assert_eq!(s.units[0].weapon_phase(1), WeaponPhase::Held);
    }

    #[test]
    fn a_hull_gun_cannot_spend_its_burst_on_a_tank() {
        let mut s = ready_gunner("sdf_bastion_mbt");
        let rounds = s.units[0].ammo[1];
        assert!(s.engage(0, Some(Action::Attack(2))));
        assert_eq!(s.units[0].ammo[1], rounds);
        assert_eq!(s.units[0].timers[1], 0.);
        assert_eq!(s.units[0].weapon_phase(1), WeaponPhase::Held);
        assert_eq!(s.for_seat(0).combat.len(), 1);
    }

    #[test]
    fn losing_the_tank_does_not_cut_short_an_independent_burst() {
        for ordered in [false, true] {
            let mut s = split_engagement();
            if !ordered {
                s.units[0].orders.clear();
            }
            for _ in 0..30 {
                s.step();
            }
            assert_eq!(s.units[0].target, Some(2));
            assert_eq!(s.units[0].weapons[1].left, 9);
            s.units.remove(1);
            for _ in 0..9 {
                s.step();
            }
            assert_eq!(s.units[0].weapons[1].target, Some(3));
            assert_eq!(s.units[0].weapons[1].left, 8);
        }
    }

    fn split_engagement() -> State {
        let mut s = ready_gunner("sdf_bastion_mbt");
        s.units[0].clear_aim();
        s.units[0].orders = vec![Action::Attack(2)];
        s.units[1].ammo.clear();
        s.units.push(Unit {
            id: 3,
            kind: soft_target(),
            hp: 1000.,
            morale: 10000.,
            ..s.units[1].clone()
        });
        s
    }

    #[test]
    fn turrets_track_different_bearings_on_the_same_hull() {
        let mut s = split_engagement();
        s.units[0].pos = [-2200., 0.];
        s.units[1].pos = [-2150., 0.];
        s.units[2].pos = [-2200., 50.];
        for _ in 0..3 * HZ {
            s.step();
        }
        let tank = &s.units[0];
        assert_eq!(tank.heading, 0.);
        assert_eq!(tank.weapons[0].bearing, Some(0.));
        assert!((tank.weapons[1].bearing.unwrap() - PI / 2.).abs() < 1e-5);
        assert_eq!(tank.shot, Some((s.tick, s.units[2].pos)));
    }

    #[test]
    fn hiding_a_secondary_contact_only_drops_its_own_aim_in_the_snapshot() {
        let mut s = split_engagement();
        s.step();
        s.units[2].pos = [9000., 9000.];
        let view = s.for_seat(0);
        assert_eq!(view.units.len(), 2);
        assert_eq!(view.units[0].weapons[0].target, Some(2));
        assert_eq!(view.units[0].weapons[1], WeaponState::default());
        assert_eq!(s.units[0].weapons[1].target, Some(3));
        s.step();
        assert_eq!(s.units[0].weapon_phase(1), WeaponPhase::Held);
    }

    #[test]
    fn hull_burst_tracks_infantry_independently_of_the_ordered_tank() {
        let mut s = split_engagement();
        for elapsed in 1..=351 {
            s.tick += 1;
            s.advance_units();
            let gunner = &s.units[0];
            assert_eq!(gunner.target, Some(2));
            assert_eq!(gunner.weapons[0].target, Some(2));
            assert_eq!(gunner.weapons[1].target, Some(3));
            match elapsed {
                15 => {
                    assert_eq!(gunner.weapon_phase(0), WeaponPhase::Aiming(0.125));
                    assert_eq!(gunner.weapon_phase(1), WeaponPhase::Aiming(0.5));
                }
                30 | 351 => assert_eq!(
                    gunner.weapon_phase(1),
                    WeaponPhase::Firing { left: 9, total: 10 }
                ),
                110 => assert_eq!(
                    gunner.weapon_phase(1),
                    WeaponPhase::Firing { left: 1, total: 10 }
                ),
                111 => assert_eq!(gunner.weapon_phase(1), WeaponPhase::Reloading(0.)),
                120 => assert_eq!(gunner.weapon_phase(0), WeaponPhase::Reloading(0.)),
                231 => assert!(
                    matches!(gunner.weapon_phase(1), WeaponPhase::Reloading(f) if (f - 0.5).abs() < 0.001)
                ),
                _ => {}
            }
        }
    }

    #[test]
    fn terrain_destruction_requires_an_opted_in_ground_impact() {
        let p = [-8600., -200.];
        for (name, destructive) in [
            ("vanguard_command_squad", false),
            ("sdf_bastion_mbt", false),
            ("vanguard_titan_bomber", true),
        ] {
            let mut s = ready_gunner(name);
            s.units[0].pos = [-8700., -200.];
            s.fire_direct(0, 0, Mark::Ground(p), false);
            assert!(s.terrain.craters().is_empty());
            s.tick = s.pending_shots[0].landing;
            s.land_shots();
            assert_eq!(s.map().cleared(p), destructive, "{name}");
            assert_eq!(s.for_seat(0).map().cleared(p), destructive);
            assert!(!s.for_seat(1).map().cleared(p));
        }
    }

    #[test]
    fn terrain_destruction_survives_the_loss_of_a_bomb_target() {
        let mut s = ready_gunner("vanguard_titan_bomber");
        let p = [-8600., -200.];
        s.units[0].pos = [-8700., -200.];
        s.units[1].pos = p;
        s.units[1].kind = soft_target();
        s.fire_direct(0, 0, Mark::Unit(1), false);
        s.units[1].hp = 0.;
        s.tick = s.pending_shots[0].landing;
        s.land_shots();
        assert!(s.map().cleared(p));
        assert_eq!(s.kills, [0, 0]);
    }

    #[test]
    fn a_lethal_round_cannot_dig_through_the_vehicle_it_kills() {
        for name in ["sdf_behemoth", "sdf_tremor_cannon"] {
            let mut s = ready_gunner(name);
            let pos = [-8600., -200.];
            s.units[1].pos = pos;
            s.units[1].hp = 0.01;
            s.rng = 2;
            if name == "sdf_behemoth" {
                s.units[0].pos = [-8678., -200.];
                s.fire_direct(0, 0, Mark::Unit(1), false);
                s.tick = s.pending_shots[0].landing;
                s.land_shots();
            } else {
                s.units[0].pos = [-6700., -200.];
                s.launch_shell(0, 0, ShellKind::Howitzer, pos, false, false);
                s.pending_shells[0].aim = pos;
                s.tick = s.pending_shells[0].landing;
                s.land_shells();
            }
            assert!(!s.units[1].alive(), "{name}");
            assert!(s.terrain.craters().is_empty(), "{name}");
        }
    }

    #[test]
    fn artillery_damages_a_surviving_tank_without_digging_through_its_hull() {
        let mut s = ready_gunner("sdf_tremor_cannon");
        let pos = [-8600., -200.];
        s.units[0].pos = [-6700., -200.];
        s.units[1].pos = pos;
        s.launch_shell(0, 0, ShellKind::Howitzer, pos, false, false);
        s.pending_shells[0].aim = pos;
        s.tick = s.pending_shells[0].landing;
        s.land_shells();
        assert!(s.units[1].alive() && s.units[1].hp < 1000.);
        assert!(s.terrain.craters().is_empty());
    }

    #[test]
    fn a_repeated_strike_cannot_expand_an_existing_hole_under_tracks() {
        let mut s = ready_gunner("sdf_tremor_cannon");
        let p = [-8600., -200.];
        s.terrain.dig(p, 8., [true; 2]);
        s.units[0].pos = [-6700., -200.];
        s.units[1].pos = [-8584., -200.];
        // The second round would fit alone but the merged bowl would not.
        let aim = [-8602., -200.];
        s.launch_shell(0, 0, ShellKind::Howitzer, aim, false, false);
        s.pending_shells[0].aim = aim;
        s.tick = s.pending_shells[0].landing;
        s.land_shells();
        assert_eq!(s.terrain.craters().len(), 1);
        assert_eq!(s.terrain.craters()[0].radius, 8.);
    }

    #[test]
    fn a_tank_can_clear_a_bridge_wreck_with_attack_ground() {
        let mut s = ready_gunner("sdf_bastion_mbt");
        let bridge = [-2100., 0.];
        assert!(s.map().shore(bridge) < 0. && s.map().walkable(bridge));
        s.units[0].pos = [-2200., 0.];
        s.units[1].pos = bridge;
        s.units[1].hp = 0.;
        assert!(s.finish_damage(1, 1, 0));
        s.units.pop();
        s.tick += 1;
        let keep = s.building(0).unwrap();
        assert_eq!(s.wrecks[0].hp, keep.max_hp / f32::from(keep.tier_count()));
        assert!(s.wreck_cover(bridge));
        assert!(s.command(0, &[1], Action::AttackGround(bridge), false));
        for _ in 0..120 * HZ {
            s.step();
            if s.wrecks.is_empty() {
                break;
            }
        }
        assert!(s.wrecks.is_empty(), "the cannon should clear the road");
        assert!(!s.wreck_cover(bridge));
        assert_eq!(s.kills, [1, 0]);
        assert_eq!(s.units[0].kills, 1);
        assert!(s.command(0, &[1], Action::Fast([-2000., 0.]), false));
        for _ in 0..30 * HZ {
            s.step();
            assert_eq!(s.units[0].pos[1], 0., "the cleared lane should be straight");
            if s.units[0].orders.is_empty() {
                break;
            }
        }
        assert_eq!(s.units[0].pos, [-2000., 0.]);
    }

    #[test]
    fn rifle_fire_and_smoke_shells_cannot_clear_a_wreck() {
        let mut s = ready_gunner("sdf_mortar_team");
        let aim = [-2100., 0.];
        s.units[0].pos = [-2200., 0.];
        s.units[1].pos = aim;
        let wreck = Wreck::from_unit(&s.units.pop().unwrap(), 1);
        s.wrecks.push(wreck);
        for _ in 0..100 {
            s.fire_direct(0, 1, Mark::Ground(aim), false);
        }
        s.launch_shell(0, 0, ShellKind::Mortar, aim, false, true);
        s.pending_shells[0].aim = aim;
        s.tick = s.pending_shells[0].landing;
        s.land_shots();
        s.land_shells();
        assert_eq!(s.wrecks, [wreck]);
    }

    #[test]
    fn artillery_damages_each_old_wreck_once_with_falloff_and_spares_new_losses() {
        let mut s = ready_gunner("sdf_tremor_cannon");
        let centre = [-2100., 0.];
        s.units[0].pos = [-4600., 0.];
        s.units[1].pos = centre;
        s.units[1].hp = 0.01;
        let hull = Wreck::from_unit(&s.units[1], 1);
        for (id, offset) in [(3, -10.), (4, 29.), (5, 54.)] {
            s.wrecks.push(Wreck {
                id,
                pos: [centre[0] + offset, 0.],
                ..hull
            });
        }
        s.wrecks[0].hp = 1.;
        s.next_id = 6;
        s.launch_shell(0, 0, ShellKind::Howitzer, centre, false, false);
        s.pending_shells[0].aim = centre;
        s.tick = s.pending_shells[0].landing;
        s.rng = 7;
        s.land_shells();
        let ids: Vec<_> = s.wrecks.iter().map(|w| w.id).collect();
        assert_eq!(ids, [4, 5, 2]);
        assert!(s.wrecks[0].hp > 0. && s.wrecks[0].hp < Wreck::MAX_HP);
        assert_eq!(s.wrecks[1].hp, Wreck::MAX_HP);
        assert_eq!(s.wrecks[2].hp, Wreck::MAX_HP);
        assert_eq!(s.kills, [1, 0]);
    }

    #[test]
    fn a_destroyed_tank_shelters_infantry_beside_it_for_the_round() {
        let (mut s, _) = armoured_pair();
        s.units[0].pos = [-8600., -200.];
        s.units[1].pos = [-8593., -200.];
        s.units[1].kind = soft_target();
        assert_eq!(s.units[1].cover(&s), 0.);
        s.units[0].hp = 0.;
        assert!(s.finish_damage(0, 2, 1));
        s.units.remove(0);
        assert_eq!(s.units[0].cover(&s), 0., "same blast");
        s.tick = s.regulation() - 1;
        assert_eq!(s.units[0].cover(&s), 0.4);
        assert_eq!(s.units[0].concealment_delay(&s), Some(0));
        s.units[0].pos[0] += 3.;
        assert_eq!(s.units[0].cover(&s), 0.);
        s.units[0].pos[0] -= 3.;
        s.units[0].mounted = Some(3);
        assert_eq!(s.units[0].cover(&s), 0.);
        s.units[0].mounted = None;
        s.units[0].close.flight_ticks = 1;
        assert_eq!(s.units[0].cover(&s), 0.);
        s.units[0].close.flight_ticks = 0;
        s.units[0].kind = s.wrecks[0].kind;
        assert_eq!(s.units[0].cover(&s), 0.);
    }

    #[test]
    fn shelter_morale_loss_scales_with_exposure_and_the_side_of_the_shot() {
        let (mut s, mut shot) = armoured_pair();
        s.units[1].kind = soft_target();
        s.units[1].hp = s.units[1].data().hp;
        s.units[1].pos = [-2107., 0.];
        s.units[0].pos = [-2000., 0.];
        s.wrecks.push(Wreck {
            id: 3,
            pos: [-2100., 0.],
            kind: s.units[0].kind,
            ..Default::default()
        });
        for _ in 0..2 * HZ {
            s.tick += 1;
            s.advance_shelter();
        }
        shot.accuracy = 0.;
        shot.morale_loss = 100.;
        for (east, low, expected) in [(true, true, 94.), (true, false, 89.5), (false, true, 85.)] {
            s.units[0].pos[0] = if east { -2000. } else { -2200. };
            s.units[1].morale = 100.;
            for man in &mut s.units[1].shelter {
                man.low = low;
            }
            assert_eq!(s.resolve(0, Mark::Unit(1), 0., &shot, false), Outcome::Miss);
            assert!((s.units[1].morale - expected).abs() < 0.001);
        }
    }

    #[test]
    fn only_destroyed_ground_vehicles_leave_hulls() {
        for (name, expected) in [
            ("sdf_trooper", false),
            ("sdf_light_howitzer", false),
            ("support_fob", false),
            ("sdf_falcon_gunship_at", false),
            ("works_armoured_train", false),
            ("sdf_centurion_apc", true),
            ("vanguard_scout_skimmer", true),
            ("support_truck", true),
            ("vanguard_spur", true),
        ] {
            let (mut s, _) = armoured_pair();
            s.units[1].kind = catalog().units.iter().position(|u| u.id == name).unwrap();
            s.units[1].hp = 0.;
            assert!(s.finish_damage(1, 1, 0));
            assert_eq!(s.wrecks.len(), usize::from(expected), "{name}");
        }
    }

    #[test]
    fn terrain_destruction_cover_only_protects_foot_squads_inside_the_bowl() {
        let (mut s, _) = armoured_pair();
        let p = [-8600., -200.];
        s.units[0].pos = p;
        s.units[1].pos = p;
        s.units[1].kind = soft_target();
        // Place the troops in pre-existing cover. Live rounds would be
        // intercepted by the tank standing at the centre of this fixture.
        s.terrain.dig(p, 8., [true; 2]);
        assert_eq!(s.units[0].cover(&s), 0.);
        assert_eq!(s.units[1].cover(&s), 0.4);
        assert_eq!(s.units[1].concealment_delay(&s), Some(0));
        s.units[1].pos[0] += 9.;
        assert_eq!(s.units[1].cover(&s), 0.);
        s.terrain.dig(p, 8., [true; 2]);
        s.terrain.dig(p, 8., [true; 2]);
        assert_eq!(s.terrain.craters().len(), 1);
        assert_eq!(s.units[1].cover(&s), 0.4);
        s.units[1].close.flight_ticks = 1;
        assert_eq!(s.units[1].cover(&s), 0.);
        for _ in 0..20 {
            s.terrain.dig(p, 8., [true; 2]);
        }
        assert_eq!(s.terrain.craters()[0].radius, maps::Crater::MAX_RADIUS);
        assert!(!maps::get(s.map_id).cleared(p));
    }

    #[test]
    fn terrain_destruction_is_independent_of_wall_damage_and_excludes_water() {
        let (mut s, mut w) = armoured_pair();
        w.accuracy = 1.;
        w.terrain_destruction = None;
        let before = s.buildings[0];
        s.resolve(0, Mark::Structure(0), 0., &w, false);
        assert!(s.buildings[0] < before);
        assert!(s.terrain.craters().is_empty());
        s.dig_clear_ground(8., [2200., -2600.], [true; 2]);
        assert!(s.terrain.craters().is_empty());
    }

    #[test]
    fn direct_rounds_and_bombs_wait_for_contact_even_without_a_client() {
        for (name, ticks) in [
            ("vanguard_command_squad", 8),
            ("sdf_bastion_mbt", 8),
            ("vanguard_titan_bomber", 21),
        ] {
            let mut s = ready_gunner(name);
            s.combat_history = None;
            s.units[1].kind = soft_target();
            s.units[1].pos = [100., 0.];
            let before = s.units[1].clone();
            s.fire_direct(0, 0, Mark::Unit(1), false);
            s.tick += ticks - 1;
            s.land_shots();
            assert_eq!(s.units[1], before, "{name}");
            s.tick += 1;
            s.land_shots();
            assert!(s.units[1].morale < before.morale, "{name}");
            assert!(s.pending_shots.is_empty());
        }
    }

    #[test]
    fn a_sidestep_clear_of_a_cannon_round_avoids_the_hit() {
        let mut s = ready_gunner("sdf_bastion_mbt");
        let aim = [500., 0.];
        s.units[1].pos = aim;
        s.rng = 0;
        s.fire_direct(0, 0, Mark::Unit(1), false);
        s.units[1].pos[1] += 12.;
        let before = s.units[1].clone();
        s.tick = s.pending_shots[0].landing;
        s.land_shots();
        assert_eq!(s.units[1].hp, before.hp);
        assert_eq!(s.units[1].morale, before.morale);
        let miss = s.for_seat(0).combat.last().unwrap().impact.unwrap();
        assert_eq!(miss.outcome, Outcome::Miss);
        assert_eq!(miss.pos, aim);
        assert_eq!(miss.unit, None);
    }

    #[test]
    fn an_unguided_round_leads_visible_motion_and_cannot_correct_for_a_reversal() {
        let mut s = ready_gunner("sdf_bastion_mbt");
        s.units[1].pos = [500., 0.];
        s.units[1].last_step = [0., 0.5];
        s.rng = 0;
        s.fire_direct(0, 0, Mark::Unit(1), false);
        let view = s.for_seat(0);
        assert!(view.guidance.is_empty());
        let ShotStage::Flying { aim, landing, .. } = view.combat[0].source.unwrap().stage else {
            panic!("expected a visible round")
        };
        assert_eq!(aim, [500., 0.5 * (landing - s.tick) as f32]);
        for direction in [1., -1.] {
            let mut pass = s.clone();
            while pass.tick < landing {
                pass.tick += 1;
                pass.units[1].pos[1] += direction * 0.5;
                pass.land_shots();
            }
            assert_eq!(pass.units[1].hp < s.units[1].hp, direction > 0.);
        }
    }

    #[test]
    fn pilots_only_evade_incoming_guided_fire_and_watch_for_a_second_missile() {
        let mut s = ready_gunner("sdf_skysweeper");
        let fighter = catalog()
            .units
            .iter()
            .position(|u| u.id == "vanguard_star_fighter")
            .unwrap();
        s.units[1].kind = fighter;
        s.units[1].pos = [1800., 0.];
        s.units[1].veterancy = 2;
        s.fire_direct(0, 0, Mark::Unit(1), false);
        let warning = |s: &State, tick| s.units[1].missile_warning(&s.pending_shots, tick);
        assert_eq!(warning(&s, s.tick + 6), None);
        s.units[0].kind = catalog()
            .units
            .iter()
            .position(|u| u.id == "sdf_horizon")
            .unwrap();
        s.fire_direct(0, 0, Mark::Unit(1), false);
        let first = s.pending_shots.last().unwrap().landing;
        assert!(warning(&s, s.tick + 6).is_some());
        let mut wingman = s.units[1].clone();
        wingman.id = 3;
        assert_eq!(wingman.missile_warning(&s.pending_shots, first), None);
        s.tick += 10;
        s.fire_direct(0, 0, Mark::Unit(1), false);
        s.tick = first;
        s.land_shots();
        assert!(warning(&s, first + 1).is_some());
        assert_eq!(warning(&s, first + 11), None);
    }

    #[test]
    fn atgm_response_follows_hull_launcher_equipment_across_the_catalogue() {
        let mut s = ready_gunner("vanguard_missile_tank");
        s.units[0].ammo.fill(0);
        s.units[0].pos = [-5900., -300.];
        s.units[1].pos = [-4900., -300.];
        s.units[1].heading = std::f32::consts::PI;
        for (kind, data) in catalog().units.iter().enumerate() {
            if data.can_fly() {
                continue;
            }
            let mut run = s.clone();
            run.units[1].kind = kind;
            run.fire_direct(0, 0, Mark::Unit(1), false);
            run.tick += HZ / 5;
            let vehicle = &run.units[1];
            assert_eq!(
                vehicle
                    .missile_warning(&run.pending_shots, run.tick)
                    .is_some(),
                vehicle.has_launcher(),
                "{}",
                data.id
            );
            if vehicle.has_launcher() {
                run.advance_units();
                assert!(run.units[1].smoke_spent, "{}", data.id);
                assert_eq!(run.canisters.len(), 3, "{}", data.id);
                assert!(run.units[1].last_step[0] > 0., "{}", data.id);
            }
        }
    }

    #[test]
    fn auto_smoke_switch_controls_both_responses_without_spending_a_charge() {
        let mut s = ready_gunner("vanguard_missile_tank");
        s.units[0].ammo.fill(0);
        s.units[1].pos = [100., 0.];
        s.units[1].heading = std::f32::consts::PI;
        let mut squad = s.units[1].clone();
        squad.kind = soft_target();
        squad.id = 3;
        squad.pos = [100., 40.];
        s.units.push(squad);
        assert_eq!(
            s.command_count(2, &[2, 3], Action::AutoSmoke(false), true),
            1
        );
        assert!(s.units[1].orders.is_empty());
        assert!(s.units[1].auto_smoke_disabled);
        assert!(!s.units[2].auto_smoke_disabled);
        assert!(s.for_seat(2).units.iter().any(|u| u.auto_smoke_disabled));
        assert!(s.for_seat(1).units.iter().all(|u| !u.auto_smoke_disabled));
        s.fire_direct(0, 0, Mark::Unit(1), false);
        s.tick += HZ / 5;
        s.advance_units();
        assert_eq!(s.units[1].pos, [100., 0.]);
        assert!(!s.units[1].smoke_spent);
        assert!(s.canisters.is_empty());
        assert!(s.command(2, &[2], Action::AutoSmoke(true), false));
        s.tick += 1;
        s.advance_units();
        assert!(s.units[1].pos[0] > 100.);
        assert_eq!(s.canisters.len(), 3);
        assert!(s.command(2, &[2], Action::AutoSmoke(false), false));
        let pos = s.units[1].pos;
        s.tick += 1;
        s.advance_units();
        assert_eq!(s.units[1].pos, pos);
        assert!(s.units[1].smoke_spent);
    }

    #[test]
    fn atgm_warning_uses_one_hull_salvo_and_reverses_until_impact() {
        let mut s = ready_gunner("vanguard_missile_tank");
        s.units[0].ammo.fill(0);
        s.rng = 5; // Avoid a rout from this close-range shot.
        s.units[0].pos = [-5000., 0.];
        s.units[1].pos = [-4900., 0.];
        s.units[1].heading = std::f32::consts::PI;
        s.units[1].orders = vec![Action::Fast([-4920., 0.]), Action::Fast([-4940., 0.])];
        let orders = s.units[1].orders.clone();
        s.plan(1);
        s.fire_direct(0, 0, Mark::Unit(1), false);
        let landing = s.pending_shots[0].landing;
        while s.tick < landing {
            s.tick += 1;
            s.advance_smoke();
            s.advance_units();
        }
        assert!(s.units[1].smoke_spent);
        assert_eq!(s.canisters.len(), 3);
        assert!(
            s.units[1].morale < 100.,
            "nearby shot arrives before the screen"
        );
        assert!(s.units[1].last_step[0] > 0.);
        assert_eq!(s.units[1].orders, orders);
        s.tick += 1;
        s.advance_units();
        assert!(s.units[1].last_step[0] < 0.);
    }

    #[test]
    fn atgm_reversal_still_works_when_empty_but_ignores_tank_shells() {
        for (gun, guided) in [("vanguard_missile_tank", true), ("sdf_bastion_mbt", false)] {
            let mut s = ready_gunner(gun);
            s.units[0].ammo.fill(0);
            s.units[1].pos = [1000., 0.];
            s.units[1].heading = std::f32::consts::PI;
            s.units[1].smoke_spent = guided;
            s.fire_direct(0, 0, Mark::Unit(1), false);
            s.tick += HZ / 5;
            s.advance_units();
            assert_eq!(s.units[1].pos[0] > 1000., guided);
            assert!(s.canisters.is_empty());
        }
    }

    #[test]
    fn atgm_cannot_resume_tracking_after_smoke_or_loss_of_the_launcher() {
        let mut s = ready_gunner("vanguard_missile_tank");
        s.units[1].pos = [100., 0.];
        s.fire_direct(0, 0, Mark::Unit(1), false);
        // The team still sees the tank from the original firing position.
        let mut spotter = s.units[0].clone();
        spotter.id = 3;
        s.units.push(spotter);
        for smoke in [true, false] {
            let mut pass = s.clone();
            if smoke {
                pass.units[0].pos = [0., 60.];
                pass.smoke.push(SmokeScreen {
                    team: 1,
                    pos: [50., 30.],
                    radius: SmokeCanister::radius(false),
                    start: s.tick,
                    end: s.tick + CANISTER_SMOKE_TICKS,
                });
            } else {
                pass.units[0].hp = 0.;
            }
            assert!(pass.visible(&pass.units[1]));
            pass.tick += 1;
            pass.land_shots();
            let lost = pass.for_seat(1).guidance[0].1;
            pass.smoke.clear();
            pass.units[0].hp = 100.;
            pass.units[1].pos[1] += 15.;
            pass.tick += 1;
            pass.land_shots();
            assert_eq!(pass.for_seat(1).guidance[0].1, lost);
        }
    }

    #[test]
    fn atgm_smoke_break_makes_contact_rare_but_possible() {
        let mut s = ready_gunner("vanguard_missile_tank");
        s.units[0].ammo.fill(0);
        s.units[0].pos = [-5900., -300.];
        s.units[1].pos = [-4900., -300.];
        assert!(s.clear_sight(s.units[0].pos, s.units[1].pos));
        s.fire_direct(0, 0, Mark::Unit(1), false);
        let screen = s.tick + HZ / 5 + SmokeCanister::flight_ticks(false);
        let landing = s.pending_shots[0].landing;
        assert!(screen < landing);
        while s.tick + 1 < screen {
            s.step();
        }
        assert!(s.clear_sight(s.units[0].pos, s.units[1].pos));
        let mut contacts = 0;
        let mut hits = 0;
        for seed in 0..100 {
            let mut pass = s.clone();
            pass.rng = seed;
            pass.step();
            assert!(!pass.clear_sight(pass.units[0].pos, pass.units[1].pos));
            while pass.tick < landing {
                pass.step();
            }
            contacts += usize::from(pass.units[1].morale < s.units[1].morale);
            hits += usize::from(pass.units[1].hp < s.units[1].hp);
        }
        assert!((1..30).contains(&contacts), "{contacts}");
        assert!(hits > 0);
    }

    #[test]
    fn guided_ground_missile_adjusts_only_visible_launch_reports() {
        let mut s = ready_gunner("vanguard_missile_tank");
        s.units[1].pos = [100., 0.];
        s.fire_direct(0, 0, Mark::Unit(1), false);
        let launch = s.for_seat(0);
        assert_eq!(launch.guidance, [(launch.combat[0].id, [100., 0.])]);
        s.units[1].pos[1] += 10.;
        s.tick += 1;
        s.land_shots();
        let visible = s.for_seat(0);
        assert!((0.2..0.25).contains(&visible.guidance[0].1[1]));
        s.units.remove(0);
        assert!(s.for_seat(0).guidance.is_empty());
        assert_eq!(s.for_seat(1).guidance.len(), 1);
    }

    #[test]
    fn a_departed_target_cannot_transfer_a_hit_to_its_replacement() {
        let mut s = ready_gunner("sdf_bastion_mbt");
        s.fire_direct(0, 0, Mark::Unit(1), false);
        s.units[1].id = 3;
        let replacement = s.units[1].clone();
        s.tick = s.pending_shots[0].landing;
        s.land_shots();
        assert_eq!(s.units[1], replacement);
        assert!(s.for_seat(0).combat.iter().all(|e| e.impact.is_none()));
    }

    #[test]
    fn ground_fire_checks_the_aim_point_after_movement() {
        let mut s = ready_gunner("sdf_bastion_mbt");
        let aim = [80., 0.];
        s.units[1].pos = aim;
        s.fire_direct(0, 0, Mark::Ground(aim), false);
        s.units.push(Unit {
            id: 3,
            ..s.units[1].clone()
        });
        s.units[1].pos = [88., 0.];
        s.tick = s.pending_shots[0].landing;
        s.land_shots();
        assert_eq!(s.units[1].morale, 100.);
        assert!(s.units[2].morale < 100.);
        assert_eq!(
            s.for_seat(1)
                .combat
                .last()
                .unwrap()
                .impact
                .unwrap()
                .unit
                .unwrap()
                .id,
            3
        );
    }

    #[test]
    fn simultaneous_shots_credit_a_kill_only_once() {
        let mut s = ready_gunner("sdf_bastion_mbt");
        s.units[1].kind = soft_target();
        s.units[1].hp = 0.01;
        s.rng = 0;
        for _ in 0..2 {
            s.fire_direct(0, 0, Mark::Unit(1), false);
        }
        assert_eq!(s.kills, [0, 0]);
        s.tick = s.pending_shots[0].landing;
        s.land_shots();
        assert_eq!(s.kills, [1, 0]);
        assert_eq!(s.units[0].kills, 1);
        assert_eq!(
            s.for_seat(1)
                .combat
                .iter()
                .filter(|e| e.impact.is_some())
                .count(),
            1
        );
    }

    #[test]
    fn both_bastion_guns_survive_one_filtered_tick() {
        let mut s = ready_gunner("sdf_bastion_mbt");
        s.units[1].kind = soft_target();
        assert!(s.engage(0, Some(Action::Attack(2))));
        for seat in [0, 1, 2] {
            let reports = s.for_seat(seat).combat;
            assert_eq!(reports.len(), 2);
            assert_eq!(reports[0].source.unwrap().slot, 0);
            assert_eq!(reports[1].source.unwrap().slot, 1);
            assert!(reports[0].id < reports[1].id);
            assert_eq!(reports, s.for_seat(seat).combat);
            assert!(reports.iter().all(|e| e.impact.is_none()));
            let ShotStage::Flying {
                target: Some(unit), ..
            } = reports[0].source.unwrap().stage
            else {
                panic!("missing observed target");
            };
            assert_eq!(unit.owner, if seat == 2 { 1 } else { 2 });
        }
        assert!(s.for_seat(1).combat_history.is_none());
        assert!(s.for_seat(1).pending_shots.is_empty());
        assert_eq!(s.pending_shots.len(), 2);
        assert!(s.apply(0, Order::Forfeit));
        for seat in [0, 1, 2] {
            assert!(s.apply(seat, Order::Rematch));
        }
        assert!(s.combat_history.is_some());
        assert!(s.for_seat(1).combat.is_empty());
        assert!(s.pending_shots.is_empty());
    }

    #[test]
    fn a_teammates_recon_tightens_unit_and_ground_fire_to_the_same_minimum() {
        let mut s = ready_gunner("sdf_tremor_cannon");
        s.phase = Phase::Lobby;
        assert!(s.add_guest(0, s.decks[0].clone()));
        s.phase = Phase::Playing;
        s.units[0].pos = [-8000., 0.];
        // A non-recon spotter keeps the enemy visible in both cases.
        s.units.push(Unit {
            id: 3,
            team: 0,
            owner: 0,
            pos: [40., 0.],
            ..s.units[1].clone()
        });
        s.units.push(Unit {
            id: 4,
            team: 0,
            owner: 3,
            pos: [100., 0.],
            kind: catalog()
                .units
                .iter()
                .position(|u| u.id == "vanguard_recon")
                .unwrap(),
            ..s.units[1].clone()
        });
        let w = &s.units[0].data().weapons[0];
        let profile = w.artillery.unwrap();
        let ordinary = profile.spread(8000. / w.range, false);
        for action in [Action::Attack(2), Action::AttackGround([0., 0.])] {
            let mut widest = 0_f32;
            for seed in 1..=32 {
                let fire = |guided: bool| {
                    let mut scene = s.clone();
                    scene.rng = seed;
                    if !guided {
                        scene.units[3].pos = [5000., 0.];
                    }
                    if matches!(action, Action::AttackGround(_)) {
                        scene.units[0].target = None;
                        scene.units[0].weapons[0].target = None;
                    }
                    assert!(scene.engage(0, Some(action)));
                    assert_eq!(scene.pending_shells.len(), 1);
                    distance(scene.pending_shells[0].aim, [0., 0.])
                };
                let (guided, unassisted) = (fire(true), fire(false));
                assert!(guided <= profile.min_spread && unassisted <= ordinary);
                assert!((guided / profile.min_spread - unassisted / ordinary).abs() < 1e-5);
                widest = widest.max(unassisted);
            }
            assert!(widest > ordinary * 0.9);
        }
    }

    #[test]
    fn mortar_damage_waits_for_landing_and_hits_the_units_now_in_the_area() {
        let mut s = ready_gunner("sdf_mortar_team");
        s.units[0].pos = [-1000., 0.];
        s.units[1].pos = [0., 0.];
        let before = s.units[1].clone();
        let ammo = s.units[0].ammo[0];
        assert!(s.engage(0, Some(Action::Attack(2))));
        assert_eq!(s.units[0].ammo[0], ammo - 1);
        assert_eq!(s.units[1], before, "no effects at launch");
        let view = s.for_seat(0);
        assert!(view.combat.iter().all(|e| e.impact.is_none()));
        assert!(view.pending_shells.is_empty());
        assert_eq!(view.shells.len(), 1);
        let shell = s.pending_shells[0];
        let [cx, cz] = shell.aim;
        let landing = shell.landing;
        s.units[1].pos = [36., 0.];
        for (id, x) in [(3, 0.), (4, 10.), (5, 25.)] {
            s.units.push(Unit {
                id,
                pos: [cx + x, cz],
                ..before.clone()
            });
        }
        // Remove the gun and shift every surviving index while the shell is in flight.
        s.units.remove(0);
        for u in &mut s.units {
            u.return_fire = true;
        }
        s.tick = landing - 2;
        s.step();
        assert!(
            s.units
                .iter()
                .all(|u| u.hp == before.hp && u.morale == before.morale)
        );
        s.step();
        for i in [0, 3] {
            assert_eq!(s.units[i].hp, before.hp);
            assert_eq!(s.units[i].morale, before.morale);
        }
        for i in [1, 2] {
            assert!(s.units[i].hp < before.hp && s.units[i].morale < before.morale);
        }
        assert!(
            s.units[1].hp < s.units[2].hp,
            "damage falls off with distance"
        );
        let after = s.units[1].hp;
        s.step();
        assert_eq!(s.units[1].hp, after);
    }

    #[test]
    fn ground_salvos_hit_both_sides_but_spare_aircraft_passengers_and_protected_units() {
        let mut s = ready_gunner("sdf_tremor_cannon");
        s.combat_history = None;
        s.units[0].pos = [-4000., 0.];
        s.units[0].target = None;
        s.units[0].weapons[0].target = None;
        let mut tank = s.units[1].clone();
        s.units[1].pos = [500., 0.];
        assert!(s.engage(0, Some(Action::AttackGround([0., 0.]))));
        // Empty when fired. A friendly and an enemy arrive together.
        tank.pos = s.pending_shells[0].aim;
        s.units[1].pos = tank.pos;
        s.units.push(Unit {
            id: 3,
            team: 0,
            owner: 0,
            ..tank.clone()
        });
        s.units.push(Unit {
            id: 4,
            mounted: Some(2),
            ..tank.clone()
        });
        s.units.push(Unit {
            id: 5,
            kind: catalog()
                .units
                .iter()
                .position(|u| u.id == "sdf_falcon_gunship_at")
                .unwrap(),
            ..tank.clone()
        });
        s.units.push(Unit {
            id: 6,
            pos: [tank.pos[0] + 49., tank.pos[1]],
            ..tank.clone()
        });
        s.tick += 5 * HZ;
        s.units.push(Unit {
            id: 7,
            born: s.tick,
            ..tank.clone()
        });
        s.land_shells();
        assert!(s.units[1].hp < tank.hp);
        assert_eq!(s.units[2].hp, s.units[1].hp);
        for u in &s.units[3..] {
            assert_eq!(u.hp, tank.hp);
            assert_eq!(u.morale, tank.morale);
        }
        assert!(s.pending_shells.is_empty());
    }

    #[test]
    fn a_blast_damages_nearby_defences_and_leaves_distant_cover_intact() {
        let mut s = ready_gunner("sdf_tremor_cannon");
        s.units[0].pos = [-6200., 0.];
        s.launch_shell(0, 0, ShellKind::Howitzer, [-2200., 0.], false, false);
        let [x, y] = s.pending_shells[0].aim;
        let start = s.buildings.len();
        for z in [0., 20., 60.] {
            let d = Defense {
                pos: [x, y + z],
                heading: 0.,
                heavy: true,
            };
            s.defenses.push(d);
            s.buildings.push(d.max_hp());
        }
        let hp = s.buildings[start];
        assert_eq!(&s.buildings[start..], &[hp; 3]);
        s.tick += 5 * HZ;
        s.land_shells();
        assert!(s.buildings[start] < s.buildings[start + 1]);
        assert!(s.buildings[start + 1] < hp);
        assert_eq!(s.buildings[start + 2], hp);
        assert!(s.building_damage.keys().all(|&b| b < start));
    }

    #[test]
    fn a_tank_can_drive_clear_before_the_mortar_lands() {
        let mut s = ready_gunner("sdf_mortar_team");
        s.units[0].pos = [-6200., 0.];
        s.units[0].return_fire = true;
        s.units[1].pos = [-2200., 0.];
        s.units[1].return_fire = true;
        let hp = s.units[1].hp;
        s.launch_shell(0, 0, ShellKind::Mortar, s.units[1].pos, false, false);
        assert!(s.apply(
            2,
            Order::Command {
                ids: vec![2],
                action: Action::Move([-2020., 0.]),
                queue: false
            }
        ));
        let shell = s.pending_shells[0];
        for _ in s.tick..shell.landing {
            s.step();
        }
        assert!(s.pending_shells.is_empty());
        assert!(distance(s.units[1].pos, shell.aim) > 20.);
        assert_eq!(s.units[1].hp, hp);
        assert_eq!(s.units[1].morale, 100.);
        let view = s.for_seat(2);
        assert!(view.combat.iter().any(|e| e.tick == s.tick
            && e.impact.is_some_and(|hit| hit.pos == shell.aim
                && matches!(
                    hit.outcome,
                    Outcome::Detonation {
                        kind: ShellKind::Mortar,
                        radius: 20
                    }
                ))));
    }

    #[test]
    fn blind_shells_cross_only_current_enemy_sight_without_sharing_either_endpoint() {
        let mut s = ready_gunner("sdf_tremor_cannon");
        s.units[0].pos = [-4000., 0.];
        s.units[0].target = None;
        s.units[0].weapons[0].target = None;
        assert!(s.engage(0, Some(Action::AttackGround([4000., 0.]))));
        let own = s.for_seat(0);
        assert!(own.combat[0].impact.is_none());
        assert!(s.for_seat(1).combat.is_empty());
        assert!(s.for_seat(1).shells.is_empty());
        let launch = s.tick;
        let shell = s.pending_shells[0];
        let flight_ticks =
            ShellKind::Howitzer.travel_seconds(distance(s.units[0].pos, shell.aim)) * HZ as f32;
        s.tick += (flight_ticks * 0.5).round() as u32;
        for seat in [0, 1, 2] {
            let view = s.for_seat(seat);
            assert_eq!(view.shells.len(), 1);
            let shell = view.shells[0];
            let midpoint =
                glam::Vec2::from(s.units[0].pos).lerp(s.pending_shells[0].aim.into(), 0.5);
            let actual = glam::vec2(shell.position[0], shell.position[2]);
            assert!(actual.distance(midpoint) < SHELL_METRES_PER_SECOND / HZ as f32);
            assert!(shell.position[1] > 0.);
            assert_eq!(shell.kind, ShellKind::Howitzer);
            let forward = glam::Vec3::from(shell.direction);
            assert!(forward.is_normalized() && forward.x > 0.);
        }
        s.units[1].hp = 0.;
        assert!(s.for_seat(1).shells.is_empty());
        assert_eq!(s.for_seat(0).shells.len(), 1);
        s.tick = launch + flight_ticks.ceil() as u32;
        assert!(s.for_seat(0).shells.is_empty());
    }

    #[test]
    fn spotting_a_hidden_mortar_later_does_not_reveal_the_origin_of_the_strike() {
        let mut s = ready_gunner("sdf_mortar_team");
        s.units[0].pos = [-4000., 0.];
        // A spotter closer to the objective directs the mortar.
        s.units.push(Unit {
            id: 3,
            pos: [0., 0.],
            ..s.units[0].clone()
        });
        assert!(s.engage(0, Some(Action::Attack(2))));
        assert!(s.units[0].shot.is_some());
        assert_eq!(s.for_seat(0).combat[0].source.unwrap().unit.id, 1);
        assert!(s.for_seat(1).combat.is_empty());
        // The incoming shell appears before the impact, even though the gun
        // was hidden. Moving the gun cannot change the original observation.
        let ticks = s.pending_shells[0].landing - s.tick;
        assert!(ticks > 5 * HZ);
        s.tick += ticks - 1;
        s.units[0].pos = [0., 0.];
        let incoming = s.for_seat(1);
        assert_eq!(incoming.shells.len(), 1);
        assert!(incoming.combat.is_empty());
        s.tick += 1;
        for stream in Arc::make_mut(s.combat_history.as_mut().unwrap()) {
            stream.expire(s.tick);
        }
        s.land_shells();
        let view = s.for_seat(1);
        assert!(view.shells.is_empty());
        assert!(
            view.combat
                .iter()
                .all(|e| e.source.is_none() && e.tick == s.tick)
        );
        assert_eq!(
            view.combat
                .iter()
                .filter(|e| e.impact.and_then(|h| h.unit).is_some_and(|u| u.id == 2))
                .count(),
            1
        );
        assert_eq!(
            view.combat
                .iter()
                .filter(|e| e.impact.is_some_and(|h| matches!(
                    h.outcome,
                    Outcome::Detonation {
                        kind: ShellKind::Mortar,
                        ..
                    }
                )))
                .count(),
            1
        );
        s.tick += 1;
        let later = s.for_seat(1);
        assert_eq!(later.combat, view.combat);
        assert!(
            later
                .units
                .iter()
                .find(|u| u.id == 1)
                .unwrap()
                .shot
                .is_none()
        );
    }

    #[test]
    fn a_blind_structure_order_does_not_confirm_an_unseen_strike() {
        let mut s = ready_gunner("sdf_mortar_team");
        let target = s.building(0).unwrap().pos;
        let offset = if target[0] < 0. { 4000. } else { -4000. };
        s.units[0].pos = [target[0] + offset, target[1]];
        s.units[0].heading = if offset > 0. { PI } else { 0. };
        s.units[0].target = None;
        s.units[0].weapons[0].target = None;
        s.units[1].pos = [target[0] + 2. * offset, target[1]];
        assert!(s.engage(0, Some(Action::AttackBuilding(0))));
        let own = s.for_seat(0);
        assert_eq!(own.combat.len(), 1);
        assert!(own.combat[0].source.is_some());
        assert!(own.combat[0].impact.is_none());
        assert!(s.for_seat(1).combat.is_empty());
        let hp = s.buildings[0];
        let mut blind = s.clone();
        blind.tick += 6 * HZ;
        blind.land_shells();
        assert!(blind.buildings[0] < hp);
        assert!(blind.for_seat(0).combat.iter().all(|e| e.impact.is_none()));
        // A spotter arriving in flight sees the impact, never an early result.
        s.units.push(Unit {
            id: 3,
            pos: target,
            ..s.units[0].clone()
        });
        assert_eq!(s.buildings[0], hp);
        s.tick += 6 * HZ;
        s.land_shells();
        assert_eq!(s.buildings[0], blind.buildings[0]);
        let own = s.for_seat(0);
        assert!(
            own.combat
                .iter()
                .filter_map(|e| e.impact)
                .any(|hit| hit.unit.is_none()
                    && hit.pos == target
                    && matches!(hit.outcome, Outcome::StructureHit | Outcome::Destroyed))
        );
        assert!(s.for_seat(1).combat.is_empty());
    }

    #[test]
    fn a_multi_round_discharge_reports_the_strongest_outcome_once() {
        let mut s = ready_gunner("sdf_militia");
        s.units[1].kind = soft_target();
        assert!(s.units[0].data().weapons[0].count > 1);
        let mut control = s.clone();
        control.combat_history = None;
        let mut expected = Outcome::Unaffected;
        let w = &s.units[0].data().weapons[0];
        for _ in 0..w.count {
            expected = expected.max(control.resolve(0, Mark::Unit(1), 0., w, false));
        }
        assert!(s.engage(0, Some(Action::Attack(2))));
        let view = s.for_seat(0);
        assert_eq!(view.combat.len(), 1);
        assert_eq!(view.combat[0].impact.unwrap().outcome, expected);
        assert_eq!(control.rng, s.rng);
        assert_eq!(control.units[1].hp, s.units[1].hp);
    }

    #[test]
    fn lethal_shot_survives_model_removal_but_spawn_protection_is_unaffected() {
        let mut s = ready_gunner("sdf_bastion_mbt");
        s.units[1].born = s.tick;
        assert!(s.engage(0, Some(Action::Attack(2))));
        s.tick = s.pending_shots[0].landing;
        s.land_shots();
        let hits: Vec<_> = s
            .for_seat(0)
            .combat
            .into_iter()
            .filter_map(|e| e.impact)
            .collect();
        assert!(!hits.is_empty());
        assert!(hits.iter().all(|hit| hit.outcome == Outcome::Unaffected));
        s.units[1].born = 0;
        s.units[1].hp = 0.01;
        for _ in 0..20 {
            s.units[0].timers.fill(0.);
            assert!(s.engage(0, Some(Action::Attack(2))));
            s.tick += Projectile::Round.ticks(0.);
            s.land_shots();
            if !s.units[1].alive() {
                break;
            }
        }
        s.advance_units();
        assert_eq!(s.units.len(), 1);
        for seat in [0, 1, 2] {
            let view = s.for_seat(seat);
            assert_eq!(
                view.combat
                    .iter()
                    .filter(|e| e
                        .impact
                        .is_some_and(|hit| hit.outcome == Outcome::Destroyed))
                    .count(),
                1
            );
        }
    }

    #[test]
    fn direct_fire_loses_accuracy_with_range_unless_guided() {
        // An intact structure isolates the hit roll from cover and armour.
        for (unit, slot, rank, moving, expected) in [
            ("sdf_bastion_mbt", 0, 0, false, [0.90, 0.50, 0.35, 0.20]),
            ("sdf_bastion_mbt", 0, 1, false, [0.95, 0.55, 0.40, 0.25]),
            ("sdf_bastion_mbt", 0, 2, false, [1.00, 0.60, 0.45, 0.30]),
            ("sdf_bastion_mbt", 0, 0, true, [0.36, 0.20, 0.14, 0.08]),
            ("sdf_bastion_mbt", 0, 2, true, [0.46, 0.30, 0.24, 0.18]),
            ("vanguard_missile_tank", 0, 0, false, [0.60; 4]),
            ("vanguard_missile_tank", 0, 1, false, [0.65; 4]),
            ("vanguard_talon_strike", 1, 0, true, [0.33; 4]),
            ("vanguard_talon_strike", 1, 2, true, [0.43; 4]),
        ] {
            let mut s = ready_gunner(unit);
            s.units[0].veterancy = rank;
            let weapon = &s.units[0].data().weapons[slot];
            for (fraction, chance) in [0.1, 0.5, 0.75, 1.].into_iter().zip(expected) {
                let mut hits = 0;
                for seed in 0..10000 {
                    s.rng = seed;
                    s.buildings[0] = 1000.;
                    let result = s.resolve(
                        0,
                        Mark::Structure(0),
                        fraction * weapon.range,
                        weapon,
                        moving,
                    );
                    hits += u32::from(result == Outcome::StructureHit);
                }
                let observed = hits as f32 / 10000.;
                assert!(
                    (observed - chance).abs() < 0.015,
                    "{} at {fraction} range, rank={rank}, moving={moving}: expected {chance}, got {observed}",
                    weapon.id
                );
            }
        }
    }

    #[test]
    fn a_confirmed_armoured_hit_costs_health_and_a_miss_only_lowers_morale() {
        let (mut s, mut shot) = armoured_pair();
        let hp = s.units[1].hp;
        shot.accuracy = 1.;
        shot.moving_accuracy = Some(0.);
        s.resolve(0, Mark::Unit(1), 0., &shot, true);
        assert_eq!(s.units[1].hp, hp);
        assert_eq!(s.units[0].points_destroyed, 0);
        assert!(s.units[1].morale < 100.);
        s.resolve(0, Mark::Unit(1), 0., &shot, false);
        assert!(s.units[1].hp < hp);
    }

    #[test]
    fn promotion_uses_own_price_and_caps_each_kill_at_one_rank() {
        let (mut s, _) = armoured_pair();
        let u = &mut s.units[0];
        let cost = u.data().cost;
        u.credit_kill(cost * 4);
        assert_eq!(u.veterancy, 1);
        u.credit_kill(cost - 1);
        assert_eq!(u.veterancy, 1);
        u.credit_kill(1);
        assert_eq!((u.veterancy, u.kills, u.points_destroyed), (2, 3, cost * 5));
    }

    #[test]
    fn partial_kills_carry_over_and_a_purchased_veteran_can_reach_elite() {
        let (mut s, _) = armoured_pair();
        let cost = s.units[0].data().cost;
        for (rank, u) in s.units.iter_mut().enumerate() {
            u.veterancy = rank as u32;
            u.credit_kill(cost - 1);
            assert_eq!(u.veterancy, rank as u32);
            u.credit_kill(2);
            assert_eq!((u.veterancy, u.promotion_points), (rank as u32 + 1, 1));
            u.credit_kill(cost - 1);
            assert_eq!(u.veterancy, 2);
            assert_eq!(u.promotion_cost(), None);
        }
    }

    #[test]
    fn kill_points_add_each_destroyed_enemy_price_and_ignore_friendly_fire() {
        let (mut s, mut shot) = armoured_pair();
        let tank = s.units[1].data().cost;
        let truck = catalog()
            .units
            .iter()
            .position(|u| u.id == "sdf_transport_truck")
            .unwrap();
        let price = catalog().units[truck].cost;
        assert!(tank > 2 * price);
        shot.accuracy = 1.;
        for (team, kind, kills, value) in [
            (1, s.units[1].kind, 1, tank),
            (1, truck, 2, tank + price),
            (0, truck, 2, tank + price),
        ] {
            s.units[1].team = team;
            s.units[1].kind = kind;
            s.units[1].hp = 0.01;
            let gun = Gun::at_launch(&s.units[0], false);
            let roll = BlastRoll {
                centre: s.units[1].pos,
                accuracy: 0.,
                penetration: 0.,
                critical: 0.,
            };
            assert_eq!(
                s.resolve_impact(gun, Mark::Unit(1), 0., &shot, Some(roll)),
                Outcome::Destroyed
            );
            assert_eq!(
                (s.units[0].kills, s.units[0].points_destroyed),
                (kills, value)
            );
        }
    }

    #[test]
    fn an_evacuating_plane_can_be_shot_down_before_it_exits() {
        let (mut s, mut hit) = armoured_pair();
        let plane = &mut s.units[1];
        plane.kind = catalog()
            .units
            .iter()
            .position(|u| u.category == "AIR")
            .unwrap();
        plane.air_slot = Some(0);
        plane.hp = 0.1;
        plane.evacuate(100000.);
        hit.accuracy = 1.;
        assert_eq!(
            s.resolve(0, Mark::Unit(1), 0., &hit, false),
            Outcome::Destroyed
        );
        s.advance_units();
        assert_eq!(s.kills, [1, 0]);
        assert_eq!(s.air_slots(1).count(), 0);
        assert!(s.hangar.is_empty());
    }

    #[test]
    fn sustained_hits_can_destroy_a_panicked_unit() {
        let (mut s, mut shot) = armoured_pair();
        let hp = s.units[1].hp;
        shot.accuracy = 1.;
        for _ in 0..200 {
            let destroyed = s.resolve(0, Mark::Unit(1), 0., &shot, false) == Outcome::Destroyed;
            if s.units[1].routing {
                assert!(s.units[1].hp < hp);
            }
            if destroyed {
                break;
            }
        }
        assert!(s.units[1].routing);
        assert!(!s.units[1].alive());
        assert_eq!(s.kills, [1, 0]);
    }
}

#[cfg(test)]
mod manpads_tests {
    use super::*;

    #[test]
    fn reserve_teams_keep_their_training_cap_after_kills() {
        for (id, rank) in [("sdf_manpads_reserve", 0), ("sdf_manpads", 2)] {
            let kind = catalog().units.iter().position(|u| u.id == id).unwrap();
            let mut u = Unit {
                kind,
                hp: 4.,
                ..Default::default()
            };
            for _ in 0..7 {
                u.credit_kill(10);
            }
            assert_eq!((u.kills, u.veterancy), (7, rank));
        }
    }

    #[test]
    fn rank_sets_hit_odds_and_exact_damage_even_at_the_range_limit() {
        let find = |id: &str| catalog().units.iter().position(|u| u.id == id).unwrap();
        let mut s = State::default();
        for (team, name) in ["sdf_manpads", "vanguard_raven_hunter"]
            .into_iter()
            .enumerate()
        {
            s.units.push(Unit {
                id: team as u32 + 1,
                team,
                kind: find(name),
                hp: 4.,
                morale: 100.,
                ..Default::default()
            });
        }
        let w = &s.units[0].data().weapons[0];
        for (rank, accuracy, damage) in [(0, 0.30, 4.), (1, 0.55, 5.), (2, 0.80, 6.)] {
            s.units[0].veterancy = rank;
            for range in [1., 2100.] {
                let mut hits = 0;
                for seed in 0..10000 {
                    s.rng = seed;
                    s.units[1].hp = 8.;
                    s.resolve(0, Mark::Unit(1), range, w, false);
                    let loss = 8. - s.units[1].hp;
                    assert!(loss == 0. || loss == damage, "rank {rank}, loss {loss}");
                    hits += u32::from(loss > 0.);
                }
                assert!((hits as f32 / 10000. - accuracy).abs() < 0.015);
            }
        }
    }
}

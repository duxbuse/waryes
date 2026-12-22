//! Combat uses the shared Stellar Siege profiles and one deterministic match
//! stream. Only currently observed contacts may be selected or tracked.
use super::*;
use catalog::{AirDefence, Weapon};
mod mounts;

#[derive(Clone, Copy)]
enum Mark {
    Unit(usize),
    Structure(usize),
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
        }
    }
    fn class(self, s: &State) -> TargetClass {
        match self {
            Self::Unit(j) => s.units[j].target_class(),
            Self::Structure(_) | Self::Ground(_) => TargetClass::Ground,
        }
    }
}

impl Unit {
    fn facing_armour(&self, origin: Point, d: f32, anti_air: bool) -> f32 {
        let dot = ((self.pos[0] - origin[0]) * self.heading.cos()
            + (self.pos[1] - origin[1]) * self.heading.sin())
            / d.max(0.0001);
        let face = if dot < -0.7 {
            0
        } else if dot > 0.7 {
            2
        } else {
            1
        };
        let armour = self.data().armor[face];
        if anti_air && self.airborne() {
            armour * 0.25
        } else {
            armour
        }
    }

    /// At this threshold suppression prevents weapon discharge.
    pub fn suppressed(&self) -> bool {
        self.suppression >= 80.
    }

    /// A quiet foot unit benefits from extra stealth in woods and occupied sites.
    /// Return the remaining exposure in ticks, or None outside that cover.
    pub fn concealment_delay(&self, state: &State) -> Option<u32> {
        (self.present() && self.on_foot() && self.cover(state) > maps::WOODLAND_THRESHOLD)
            .then(|| self.exposure_ticks(state.tick))
    }

    fn exposure_ticks(&self, tick: u32) -> u32 {
        self.shot.map_or(0, |(when, _)| {
            (3 * HZ).saturating_sub(tick.saturating_sub(when))
        })
    }

    fn cover(&self, state: &State) -> f32 {
        if let Some(site) = self.building.and_then(|b| state.building(b)) {
            if site.heavy { 0.8 } else { 0.5 }
        } else {
            state.map().cover(self.pos)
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

    fn power(&self) -> f32 {
        let count = self.data().model_count.max(1) as f32;
        (self.hp / self.data().hp * count).ceil().clamp(1., count) / count
    }

    fn promote(&mut self) {
        self.kills += 1;
        let rank = if self.kills >= 7 {
            2
        } else {
            u32::from(self.kills >= 3)
        };
        let rank = rank.min(self.data().max_veterancy.unwrap_or(2));
        if rank > self.veterancy {
            self.veterancy = rank;
            self.hp = (self.hp + self.data().hp * 0.2).min(self.data().hp);
            self.morale = (self.morale + 30.).min(100.);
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

    pub(super) fn can_reach(&self, class: TargetClass, d: f32) -> bool {
        self.data()
            .weapons
            .iter()
            .enumerate()
            .any(|(slot, w)| self.ammo.get(slot).is_some_and(|&n| n > 0) && w.matches(class, d))
    }

    fn can_engage(&self, target: &Unit, d: f32, slot: Option<usize>) -> bool {
        let class = target.target_class();
        self.data().weapons.iter().enumerate().any(|(index, w)| {
            slot.is_none_or(|s| s == index)
                && self.ammo.get(index).is_some_and(|&n| n > 0)
                && w.matches(class, d)
                && w.pierces_at(self, target, d)
        })
    }
}

impl AirDefence {
    // A target class modifier for the game’s instant hit roll. A fast pass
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
            || self.strength(d) > target.facing_armour(shooter.pos, d, aa.is_some())
    }

    /// Required aim time for a contact in this weapon's range and target class.
    pub fn lock_ticks(&self, shooter: &Unit, contact: &Unit) -> Option<u32> {
        let class = contact.target_class();
        self.matches(class, distance(shooter.pos, contact.pos))
            .then(|| self.aim_ticks(class).ceil() as u32)
    }

    fn aim_ticks(&self, class: TargetClass) -> f32 {
        let seconds = match class {
            TargetClass::Plane => self.plane_aim.unwrap_or(self.aim),
            _ => self.aim,
        };
        seconds * HZ as f32
    }

    fn matches(&self, class: TargetClass, d: f32) -> bool {
        self.damage > 0.
            && match class {
                TargetClass::Ground => self.ground && d <= self.range,
                TargetClass::Plane => self.air && d <= self.range,
                TargetClass::Helicopter => {
                    self.air && d <= self.helicopter_range.unwrap_or(self.range)
                }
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
    fn firing_position(&self, u: &Unit, target: Point) -> Option<Point> {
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
        if u.elapsed >= 3 * HZ {
            return false;
        }
        let destination = if u.elapsed == 0 {
            self.firing_position(u, target)
        } else {
            u.path.last().copied().filter(|&p| {
                u.can_reach(TargetClass::Ground, distance(p, target)) && self.clear_sight(p, target)
            })
        };
        let map = self.map();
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
        self.map()
            .clear_sight_with(from, to, |id| self.buildings[id] > 0.)
    }

    pub(super) fn visible(&self, u: &Unit) -> bool {
        if !u.present() {
            return false;
        }
        let fired = u.exposure_ticks(self.tick) > 0;
        let manpads = u.data().air_defence == Some(AirDefence::Manpads);
        let airborne = u.airborne();
        let cover = if u.on_foot() { u.cover(self) } else { 0. };
        // Foot units gain one tier in woodland or occupied sites, capped
        // at Exceptional. The terrain's own concealment still applies.
        let stealth = if !fired && cover > maps::WOODLAND_THRESHOLD {
            u.data().covered_stealth
        } else {
            u.data().stealth
        };
        self.units.iter().any(|observer| {
            if observer.team == u.team || !observer.present() {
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
            let reduction = if observer.on_foot() { 0.55 } else { 1. };
            let profile = observer.data();
            let sight = if airborne {
                profile.air_optics.unwrap_or(profile.sight)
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
            let optics =
                (sight * (1. - exposure * stealth) * (1. - exposure * cover * reduction)).next_up();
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
                && (observer.looks_up_at(u) || self.ground_lane(observer, u.pos, distance_limit))
        })
    }

    fn contact(&self, i: usize, j: usize, limit: f32, slot: Option<usize>) -> Option<f32> {
        let u = &self.units[i];
        let target = &self.units[j];
        if target.team == u.team || !target.present() {
            return None;
        }
        let d = distance(u.pos, target.pos);
        if d >= limit {
            return None;
        }
        if !u.can_engage(target, d, slot) || !self.visible(target) {
            return None;
        }
        ((u.indirect() && slot.is_none_or(|s| s == 0))
            || u.looks_up_at(target)
            || u.airborne()
            || self.clear_sight(u.pos, target.pos))
        .then_some(d)
    }

    // A mount already tracking a second contact can finish its burst when
    // the primary disappears, even between scheduled acquisition scans.
    fn secondary_contact(&self, i: usize) -> Option<usize> {
        let u = &self.units[i];
        if u.return_fire || u.target.is_none() {
            return None;
        }
        u.weapons.iter().enumerate().find_map(|(slot, lock)| {
            let j = self.index(lock.target.filter(|&id| Some(id) != u.target)?)?;
            self.contact(i, j, f32::INFINITY, Some(slot)).map(|_| j)
        })
    }

    fn auto_target(&mut self, i: usize) -> Option<usize> {
        let u = &self.units[i];
        let role = u.data().air_defence;
        let tank = u.data().category == "TNK" && u.data().weapons.len() > 1;
        let preferred_target = |target: &Unit| {
            role.map_or_else(
                || tank && target.data().category == "TNK",
                |r| r.prefers(target),
            )
        };
        let pinned = if u.return_fire { u.retaliate } else { u.target };
        let current = pinned
            .and_then(|id| self.index(id))
            .filter(|&j| self.contact(i, j, f32::INFINITY, None).is_some())
            .or_else(|| self.secondary_contact(i));
        if let Some(j) = current
            && (u.return_fire
                || u.scan > self.tick
                || !tank && role.is_none()
                || preferred_target(&self.units[j]))
        {
            return Some(j);
        }
        if u.return_fire {
            self.units[i].retaliate = None;
            return None;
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
            if let Some(d) = self.contact(i, j, limit, None) {
                nearest = d;
                preferred = priority;
                best = Some(j);
            }
        }
        best
    }

    #[cfg(test)]
    pub(super) fn engage(&mut self, i: usize, action: Option<Action>) -> bool {
        let traffic = movement::Traffic::new(&self.units);
        self.engage_in_traffic(i, action, &traffic)
    }

    // Returns true when the unit is holding position to fight or pursuing
    // a contact. A finished explicit attack is advanced by perform().
    pub(super) fn engage_in_traffic(
        &mut self,
        i: usize,
        action: Option<Action>,
        traffic: &movement::Traffic,
    ) -> bool {
        let u = &self.units[i];
        if u.data().weapons.is_empty() {
            return false;
        }
        let mark = match action {
            Some(Action::Attack(id)) => {
                if let Some(j) = self.index(id).filter(|&j| self.visible(&self.units[j])) {
                    Mark::Unit(j)
                } else if u.orders.len() == 1
                    && let Some(j) = self.secondary_contact(i)
                {
                    self.units[i].orders.clear();
                    Mark::Unit(j)
                } else {
                    return false;
                }
            }
            Some(Action::AttackGround(p)) => Mark::Ground(p),
            Some(Action::AttackBuilding(b)) if self.buildings[b] > 0. => Mark::Structure(b),
            None | Some(Action::AttackMove(_)) => {
                if let Some(j) = self.auto_target(i) {
                    Mark::Unit(j)
                } else {
                    if self.units[i].aim != 0 {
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
        let map = self.map();
        // A teammate may be spotting a hidden target for the aircraft.
        let clear = u.airborne()
            || matches!(mark, Mark::Unit(j) if u.looks_up_at(&self.units[j]))
            || self.clear_sight(u.pos, pos);
        // A longer-range rifle must not stop a deliberate approach before
        // the squad's shorter-range anti-tank weapon can get a shot.
        let in_range = match mark {
            Mark::Unit(j) if matches!(action, Some(Action::Attack(_))) => {
                let enemy = &self.units[j];
                if u.can_engage(enemy, d, None) {
                    true
                } else {
                    let armour = enemy.facing_armour(u.pos, d, u.data().air_defence.is_some());
                    let can_close = u.data().weapons.iter().zip(&u.ammo).any(|(w, &ammo)| {
                        ammo > 0
                            && w.matches(class, 0.)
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
            if u.building.is_some() || !u.can_reach(class, 0.) {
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
            Mark::Structure(_) | Mark::Ground(_) => None,
        };
        let u = &mut self.units[i];
        if matches!(action, Some(Action::Attack(_))) {
            u.path.clear();
            u.elapsed = 0;
        }
        if u.target != target {
            u.aim = 0;
            u.target = target;
        }
        u.aim += 1;
        if !u.plane() && !u.data().weapons.iter().any(|w| w.turret) && d > 0. {
            let angle = (pos[1] - u.pos[1]).atan2(pos[0] - u.pos[0]);
            let turn = (angle - u.heading + PI).rem_euclid(2. * PI) - PI;
            let remain = (u.data().weapons[0].aim_ticks(class) - u.aim as f32 + 1.).max(1.);
            u.heading += turn / remain;
        }
        let data = u.data();
        u.weapons.resize(data.weapons.len(), WeaponState::default());
        // A queued fire mission gives each eligible weapon one complete
        // volley. The quickest gun must not cancel a slower gun's first shot.
        let queued = matches!(mark, Mark::Ground(_)) && u.orders.len() > 1;
        let mut pending = false;
        for (slot, w) in data.weapons.iter().enumerate() {
            let Some(mark) = self.mount_target(i, slot, mark, clear) else {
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
            if !self.units[i].track(slot, target, class) {
                pending = true;
                continue;
            }
            let pos = mark.pos(self);
            let u = &mut self.units[i];
            let d = distance(u.pos, pos);
            u.discharge(slot);
            pending |= u.weapons[slot].left > 0;
            u.supply = 0;
            u.shot = Some((self.tick, pos));
            if class == TargetClass::Plane && !u.airborne() && data.air_defence.is_some() {
                u.plane_launch = target.map(|id| (self.tick, id));
            }
            // Resolve at discharge. Never acquire a lock on an unseen unit
            // or use its position to steer a follow-up shot.
            let impact = if let Mark::Ground(p) = mark {
                let radius = if self.units[i].indirect() { 35. } else { 6. };
                self.units
                    .iter()
                    .enumerate()
                    .filter(|(j, t)| {
                        *j != i && t.present() && !t.airborne() && distance(t.pos, p) <= radius
                    })
                    .min_by_key(|(_, t)| (distance(t.pos, p).to_bits(), t.id))
                    .map(|(j, _)| Mark::Unit(j))
                    .or_else(|| self.building_at(p).map(Mark::Structure))
                    .unwrap_or(mark)
            } else {
                mark
            };
            let reports = self.combat_history.as_ref().map(|_| {
                let target = match impact {
                    Mark::Unit(j) => Some(j),
                    Mark::Structure(_) | Mark::Ground(_) => None,
                };
                self.observe_discharge(i, slot, target, pos)
            });
            let mut outcome = Outcome::Unaffected;
            for _ in 0..w.count {
                outcome = outcome.max(self.resolve(i, impact, d, w));
                if outcome == Outcome::Destroyed {
                    break;
                }
            }
            if let Some(reports) = reports {
                self.record_discharge(reports, outcome);
            }
            if outcome == Outcome::Destroyed && matches!(mark, Mark::Structure(_)) {
                return true;
            }
        }
        !queued || pending
    }

    fn resolve(&mut self, i: usize, mark: Mark, d: f32, w: &Weapon) -> Outcome {
        let u = &self.units[i];
        let origin = u.pos;
        let id = u.id;
        let power = u.power();
        let cover = match mark {
            Mark::Unit(j) if self.units[j].airborne() => 0.,
            Mark::Unit(j) => self.units[j].cover(self).min(0.8),
            Mark::Ground(_) => return Outcome::Miss,
            Mark::Structure(_) => 0.,
        };
        let ratio = d / w.range.max(1.);
        let aa = u.data().air_defence;
        let matchup = match (aa, mark) {
            (Some(role), Mark::Unit(j)) => role.accuracy_factor(&self.units[j]),
            _ => 1.,
        };
        // MANPADS use the card's rank values throughout their range. A hit
        // takes a fixed number of HP, without a second armour or critical roll.
        let fixed = aa == Some(AirDefence::Manpads);
        let chance = if fixed {
            w.accuracy_at(u.veterancy)
        } else {
            w.accuracy * matchup * (1. - 0.3 * ratio) * (1. - cover) * (0.5 + u.morale / 200.)
        };
        let hit = draw(&mut self.rng) < chance.clamp(0., 1.);
        let scale = if fixed { 1. } else { 1. + 0.5 * (1. - ratio) };
        let points = (w.damage_at(u.veterancy) * scale).round();
        match mark {
            Mark::Ground(_) => Outcome::Miss,
            Mark::Structure(b) => {
                if hit {
                    self.buildings[b] = (self.buildings[b] - points * power).max(0.);
                    if self.buildings[b] == 0. {
                        let site = self.building(b).unwrap();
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
                        return Outcome::Destroyed;
                    }
                    Outcome::StructureHit
                } else {
                    Outcome::Miss
                }
            }
            Mark::Unit(j) => {
                let defense = self.units[j]
                    .building
                    .and_then(|b| self.building(b))
                    .map_or(1., |site| if site.heavy { 0.25 } else { 0.5 });
                let t = &mut self.units[j];
                if t.return_fire {
                    t.retaliate = Some(id);
                }
                if t.born != 0 && self.tick.saturating_sub(t.born) < 2 * HZ {
                    return Outcome::Unaffected;
                }
                let armor = t.facing_armour(origin, d, aa.is_some());
                let strength = w.strength(d);
                let penetrated = hit && (fixed || draw(&mut self.rng) * strength > armor);
                let damage = if fixed && hit {
                    points
                } else if penetrated {
                    let base = if draw(&mut self.rng) < 0.1 {
                        2. * points
                    } else {
                        points
                    };
                    ((base - (armor - strength * 0.5).max(0.)) * defense).max(1.) * power
                } else if hit {
                    // Even a glancing hit wears down the unit. Keep this
                    // below a normal hit and respect cover and squad losses.
                    (points * 0.1).min(1.) * defense * power
                } else {
                    0.
                };
                let suppression = w.suppression
                    * power
                    * if penetrated {
                        1.
                    } else if hit {
                        0.3
                    } else {
                        0.15
                    };
                t.hp = (t.hp - damage).max(0.);
                t.suppression = (t.suppression + suppression).min(100.);
                t.morale = (t.morale - suppression - damage * 0.5).max(0.);
                t.supply = 0;
                if !t.alive() {
                    self.bot_memory.record_loss(t, self.tick);
                    self.kills[1 - t.team] += 1;
                    self.units[i].promote();
                    return Outcome::Destroyed;
                }
                if t.morale <= 0. && !t.routing && !t.evacuating() {
                    t.routing = true;
                    t.stop();
                }
                if penetrated {
                    Outcome::Penetration
                } else if hit {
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
        assert!(!s.units[0].can_engage(&s.units[1], 550., None));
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
        for _ in 0..120 {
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
            let owner = reports[0].impact.unwrap().unit.unwrap().owner;
            assert_eq!(owner, if seat == 2 { 1 } else { 2 });
        }
        assert!(s.for_seat(1).combat_history.is_none());
        assert!(s.apply(0, Order::Forfeit));
        for seat in [0, 1, 2] {
            assert!(s.apply(seat, Order::Rematch));
        }
        assert!(s.combat_history.is_some());
        assert!(s.for_seat(1).combat.is_empty());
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
        let view = s.for_seat(1);
        assert_eq!(view.combat.len(), 1);
        assert!(view.combat[0].source.is_none());
        assert_eq!(view.combat[0].impact.unwrap().unit.unwrap().id, 2);
        s.units[0].pos = [0., 0.];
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
        assert_eq!(s.for_seat(0).combat[0].source.unwrap().unit.id, 1);
    }

    #[test]
    fn a_blind_structure_order_does_not_confirm_an_unseen_strike() {
        let mut s = ready_gunner("sdf_mortar_team");
        let target = s.building(0).unwrap().pos;
        let offset = if target[0] < 0. { 4000. } else { -4000. };
        s.units[0].pos = [target[0] + offset, target[1]];
        s.units[0].target = None;
        s.units[0].weapons[0].target = None;
        s.units[1].pos = [target[0] + 2. * offset, target[1]];
        assert!(s.engage(0, Some(Action::AttackBuilding(0))));
        let own = s.for_seat(0);
        assert_eq!(own.combat.len(), 1);
        assert!(own.combat[0].source.is_some());
        assert!(own.combat[0].impact.is_none());
        assert!(s.for_seat(1).combat.is_empty());
        // The same aim point is observable with a spotter at the site.
        s.units.push(Unit {
            id: 3,
            pos: target,
            ..s.units[0].clone()
        });
        s.units[0].timers.fill(0.);
        assert!(s.engage(0, Some(Action::AttackBuilding(0))));
        let own = s.for_seat(0);
        let strike = own.combat[1].impact.unwrap();
        assert_eq!(strike.pos, target);
        assert!(strike.unit.is_none());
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
            expected = expected.max(control.resolve(0, Mark::Unit(1), 0., w));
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
        assert!(
            s.for_seat(0)
                .combat
                .iter()
                .all(|e| e.impact.unwrap().outcome == Outcome::Unaffected)
        );
        s.units[1].born = 0;
        s.units[1].hp = 0.01;
        for _ in 0..20 {
            s.units[0].timers.fill(0.);
            assert!(s.engage(0, Some(Action::Attack(2))));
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
                    .filter(|e| e.impact.unwrap().outcome == Outcome::Destroyed)
                    .count(),
                1
            );
        }
    }

    #[test]
    fn a_confirmed_armoured_hit_costs_health_and_a_miss_only_suppresses() {
        let (mut s, mut shot) = armoured_pair();
        let hp = s.units[1].hp;
        shot.accuracy = 0.;
        s.resolve(0, Mark::Unit(1), 0., &shot);
        assert_eq!(s.units[1].hp, hp);
        assert!(s.units[1].suppression > 0.);
        shot.accuracy = 1.;
        s.resolve(0, Mark::Unit(1), 0., &shot);
        assert!(s.units[1].hp < hp);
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
        assert_eq!(s.resolve(0, Mark::Unit(1), 0., &hit), Outcome::Destroyed);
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
            let destroyed = s.resolve(0, Mark::Unit(1), 0., &shot) == Outcome::Destroyed;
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
                u.promote();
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
                    s.resolve(0, Mark::Unit(1), range, w);
                    let loss = 8. - s.units[1].hp;
                    assert!(loss == 0. || loss == damage, "rank {rank}, loss {loss}");
                    hits += u32::from(loss > 0.);
                }
                assert!((hits as f32 / 10000. - accuracy).abs() < 0.015);
            }
        }
    }
}

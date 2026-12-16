//! Combat uses the shared Stellar Siege profiles and one deterministic match
//! stream. Only currently observed contacts may be selected or tracked.
use super::*;
use catalog::Weapon;

#[derive(Clone, Copy)]
enum Mark {
    Unit(usize),
    Structure(usize),
}

impl Mark {
    fn pos(self, s: &State) -> Point {
        match self {
            Self::Unit(j) => s.units[j].pos,
            Self::Structure(b) => s.building(b).expect("validated site").pos,
        }
    }
    fn airborne(self, s: &State) -> bool {
        matches!(self,Self::Unit(j) if s.units[j].airborne())
    }
}

impl Unit {
    fn cover(&self, state: &State) -> f32 {
        if let Some(site) = self.building.and_then(|b| state.building(b)) {
            if site.heavy { 0.8 } else { 0.5 }
        } else {
            state.map().cover(self.pos)
        }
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
        if rank > self.veterancy {
            self.veterancy = rank;
            self.hp = (self.hp + self.data().hp * 0.2).min(self.data().hp);
            self.morale = (self.morale + 30.).min(100.);
        }
    }

    fn can_reach(&self, air: bool, d: f32) -> bool {
        self.data()
            .weapons
            .iter()
            .enumerate()
            .any(|(slot, w)| self.ammo.get(slot).is_some_and(|&n| n > 0) && w.matches(air, d))
    }
}

impl Weapon {
    fn matches(&self, air: bool, d: f32) -> bool {
        self.damage > 0. && d <= self.range && if air { self.air } else { self.ground }
    }
}

impl State {
    pub fn clear_sight(&self, from: Point, to: Point) -> bool {
        self.map()
            .clear_sight_with(from, to, |id| self.buildings[id] > 0.)
    }

    pub(super) fn visible(&self, u: &Unit) -> bool {
        if !u.present() {
            return false;
        }
        let exposure = if u
            .shot
            .is_some_and(|(tick, _)| self.tick.saturating_sub(tick) < 3 * HZ)
        {
            0.35
        } else {
            1.
        };
        let cover = if u.on_foot() { u.cover(self) } else { 0. };
        self.units.iter().any(|observer| {
            if observer.team == u.team || !observer.present() {
                return false;
            }
            let reduction = if observer.on_foot() { 0.55 } else { 1. };
            let distance_limit = observer.data().sight
                * (1. - exposure * u.data().stealth)
                * (1. - exposure * cover * reduction);
            let dx = u.pos[0] - observer.pos[0];
            let dz = u.pos[1] - observer.pos[1];
            dx * dx + dz * dz <= distance_limit * distance_limit
                && (u.airborne() || observer.airborne() || self.clear_sight(observer.pos, u.pos))
        })
    }

    fn contact(&self, i: usize, j: usize, limit: f32) -> Option<f32> {
        let u = &self.units[i];
        let target = &self.units[j];
        if target.team == u.team || !target.present() {
            return None;
        }
        let d = distance(u.pos, target.pos);
        if d >= limit || !u.can_reach(target.airborne(), d) || !self.visible(target) {
            return None;
        }
        (u.indirect() || target.airborne() || u.airborne() || self.clear_sight(u.pos, target.pos))
            .then_some(d)
    }

    fn auto_target(&mut self, i: usize) -> Option<usize> {
        let u = &self.units[i];
        let pinned = if u.return_fire { u.retaliate } else { u.target };
        if let Some(j) = pinned.and_then(|id| self.index(id))
            && self.contact(i, j, f32::INFINITY).is_some()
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
        self.units[i].scan = self.tick + if u.orders.is_empty() { HZ } else { HZ / 4 };
        let mut best = None;
        let mut nearest = f32::INFINITY;
        for j in 0..self.units.len() {
            if let Some(d) = self.contact(i, j, nearest) {
                nearest = d;
                best = Some(j);
            }
        }
        best
    }

    // Returns true when the unit is holding position to fight or pursuing
    // a contact. A finished explicit attack is advanced by perform().
    pub(super) fn engage(&mut self, i: usize, action: Option<Action>) -> bool {
        let u = &self.units[i];
        if u.data().weapons.is_empty() {
            return false;
        }
        let mark = match action {
            Some(Action::Attack(id)) => {
                let Some(j) = self.index(id) else {
                    return false;
                };
                if !self.visible(&self.units[j]) {
                    return false;
                }
                Mark::Unit(j)
            }
            Some(Action::AttackBuilding(b)) if self.buildings[b] > 0. => Mark::Structure(b),
            None | Some(Action::AttackMove(_)) => {
                if let Some(j) = self.auto_target(i) {
                    Mark::Unit(j)
                } else {
                    self.units[i].target = None;
                    self.units[i].aim = 0;
                    return false;
                }
            }
            _ => return false,
        };
        let u = &self.units[i];
        let pos = mark.pos(self);
        let d = distance(u.pos, pos);
        let air = mark.airborne(self);
        let map = self.map();
        let clear = air || u.airborne() || self.clear_sight(u.pos, pos);
        if !u.can_reach(air, d) || (!clear && matches!(mark, Mark::Structure(_)) && !u.indirect()) {
            if u.building.is_some() || !u.can_reach(air, 0.) {
                return false;
            }
            let u = &mut self.units[i];
            let goal = if u.airborne() {
                pos
            } else {
                map.nearby_ground(pos).unwrap_or(pos)
            };
            if u.path.is_empty() || self.tick.is_multiple_of(HZ) && u.path.last() != Some(&goal) {
                u.path = if u.airborne() {
                    vec![goal]
                } else {
                    map.route(u.pos, goal, false)
                };
            }
            if u.path.is_empty() {
                return false;
            }
            u.aim = 0;
            u.move_tick(map, false);
            return true;
        }
        if !clear && !u.indirect() {
            return true;
        }
        let target = match mark {
            Mark::Unit(j) => Some(self.units[j].id),
            Mark::Structure(_) => None,
        };
        let u = &mut self.units[i];
        if u.target != target {
            u.aim = 0;
            u.target = target;
        }
        u.aim += 1;
        if !u.data().weapons.iter().any(|w| w.turret) && d > 0. {
            let angle = (pos[1] - u.pos[1]).atan2(pos[0] - u.pos[0]);
            let turn = (angle - u.heading + PI).rem_euclid(2. * PI) - PI;
            let remain = (u.data().weapons[0].aim * HZ as f32 - u.aim as f32 + 1.).max(1.);
            u.heading += turn / remain;
        }
        let data = u.data();
        for (slot, w) in data.weapons.iter().enumerate() {
            let u = &mut self.units[i];
            if !w.matches(air, d)
                || slot > 0 && !clear
                || (u.aim as f32) < w.aim * HZ as f32
                || u.suppression >= 80.
                || u.timers.get(slot).is_none_or(|&t| t > 0.000001)
                || u.ammo[slot] == 0
            {
                continue;
            }
            u.timers[slot] += if w.rate > 0. {
                60. / w.rate
            } else if w.reload > 0. {
                w.reload
            } else {
                f32::MAX
            };
            u.ammo[slot] -= 1;
            // SimUnit.release schedules repeating slots by cooldown alone.
            // Count rounds within a clip without permanently disabling them.
            if u.ammo[slot] == 0 && (w.rate > 0. || w.reload > 0.) {
                u.ammo[slot] = w.ammo;
            }
            u.supply = 0;
            u.shot = Some((self.tick, pos));
            for _ in 0..w.count {
                if self.resolve(i, mark, d, w) {
                    return true;
                }
            }
        }
        true
    }

    fn resolve(&mut self, i: usize, mark: Mark, d: f32, w: &Weapon) -> bool {
        let u = &self.units[i];
        let origin = u.pos;
        let id = u.id;
        let power = u.power();
        let cover = match mark {
            Mark::Unit(j) => self.units[j].cover(self),
            Mark::Structure(_) => 0.,
        };
        let ratio = d / w.range.max(1.);
        let chance = w.accuracy * (1. - 0.3 * ratio) * (1. - cover) * (0.5 + u.morale / 200.);
        let hit = draw(&mut self.rng) <= chance.clamp(0., 1.);
        let scale = 1. + 0.5 * (1. - ratio);
        let points = (w.damage * scale).round();
        match mark {
            Mark::Structure(b) => {
                if hit {
                    self.buildings[b] = (self.buildings[b] - points * power).max(0.);
                    if self.buildings[b] == 0. {
                        let exit = self.building(b).and_then(|site| site.exit(self.map()));
                        for occupant in self.units.iter_mut().filter(|u| u.building == Some(b)) {
                            if let Some(p) = exit {
                                occupant.pos = p;
                            }
                            occupant.building = None;
                            occupant.dug_in = false;
                            if matches!(occupant.orders.first(), Some(Action::Ungarrison)) {
                                occupant.stop();
                            }
                        }
                        return true;
                    }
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
                    return false;
                }
                let dot = ((t.pos[0] - origin[0]) * t.heading.cos()
                    + (t.pos[1] - origin[1]) * t.heading.sin())
                    / d.max(0.0001);
                let armor = t.data().armor[if dot < -0.7 {
                    0
                } else if dot > 0.7 {
                    2
                } else {
                    1
                }];
                let strength = w.penetration * scale;
                let penetrated = hit && draw(&mut self.rng) * strength > armor;
                let mut damage = 0.;
                if penetrated {
                    let base = if draw(&mut self.rng) < 0.1 {
                        2. * points
                    } else {
                        points
                    };
                    damage = ((base - (armor - strength * 0.5).max(0.)) * defense).max(1.) * power;
                }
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
                    self.kills[1 - t.team] += 1;
                    self.units[i].promote();
                    return true;
                }
                if t.morale <= 0. && !t.routing {
                    t.routing = true;
                    t.stop();
                }
            }
        }
        false
    }
}

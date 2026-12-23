//! Fire missions use current team contacts and friendly positions only.
use super::*;
use glam::Vec2;

// The widest blind counter-battery pattern reaches 216 m from its
// reported gun. Leave space for both tows to unload off their waypoints.
pub(super) const GUN_GAP: f32 = 240.;
const TARGET_GAP: f32 = GUN_GAP + 10.;

impl State {
    // Include incoming guns and planned drops, so the next order does not
    // reserve the same firing position while a gun is still hitching.
    pub(super) fn gun_sites(&self, team: usize, except: Option<u32>) -> Vec<Point> {
        let mut sites: Vec<_> = self
            .units
            .iter()
            .filter(|u| {
                u.team == team
                    && u.alive()
                    && !u.returning
                    && Some(u.id) != except
                    && u.can_counter_battery()
            })
            .map(|u| {
                u.mounted
                    .and_then(|id| self.index(id))
                    .map_or(u, |j| &self.units[j])
                    .firing_position(true)
            })
            .collect();
        sites.extend(self.inbound().filter(|d| d.team == team).filter_map(|d| {
            let unit = &catalog().units[self.account(d.owner).0.cards[d.card].unit];
            (unit.deployment.is_some() && unit.weapons[0].artillery.is_some()).then_some(d.pos)
        }));
        sites
    }

    pub(super) fn battery_site(
        &self,
        team: usize,
        unit: &UnitType,
        id: Option<u32>,
        preferred: Point,
        target: Option<Point>,
    ) -> Point {
        if unit.deployment.is_none() || unit.weapons[0].artillery.is_none() {
            return preferred;
        }
        let sites = self.gun_sites(team, id);
        let clear = |p| sites.iter().all(|&q| distance(p, q) >= GUN_GAP);
        if clear(preferred) {
            return preferred;
        }
        let map = self.map();
        let weapon = &unit.weapons[0];
        // Stay on the same range line where possible, within a short
        // resupply drive of the other guns covering this objective.
        for radius in [TARGET_GAP, TARGET_GAP * 1.25, TARGET_GAP * 2.] {
            for n in [0, 6, 1, -1, 5, -5, 2, -2, 4, -4, 3, -3] {
                let delta = Vec2::from_angle((n as f32) * PI / 6.).perp() * radius;
                let p = (Vec2::from(preferred) + delta).to_array();
                if clear(p)
                    && target.is_none_or(|aim| weapon.in_ground_range(distance(p, aim)))
                    && map.walkable(p)
                {
                    return p;
                }
            }
        }
        preferred
    }

    pub(super) fn disperse_gun(&mut self, i: usize) -> bool {
        let u = &self.units[i];
        if !u.can_counter_battery() || !u.can_take_waypoint() || !u.orders.is_empty() {
            return false;
        }
        // Keep the first crew in place. Never interrupt an active mission.
        if !self.units.iter().any(|other| {
            other.team == u.team
                && other.present()
                && other.id != u.id
                && other.can_counter_battery()
                && (other.owner != u.owner || other.id < u.id || !other.orders.is_empty())
                && distance(other.firing_position(true), u.pos)
                    < GUN_GAP - 2. * crate::battle::movement::DRAWBAR
        }) {
            return false;
        }
        let target = u.shot.map(|(_, p)| p);
        let p = self.battery_site(u.team, u.data(), Some(u.id), u.pos, target);
        let facing = target.map_or(Facing::Heading(u.heading), Facing::Towards);
        p != u.pos && self.move_facing(u.owner, u.id, Travel::Fast, p, facing, false)
    }

    pub(in crate::battle) fn relocate_batteries(&mut self, owner: usize) {
        for i in 0..self.units.len() {
            let u = &self.units[i];
            if u.owner != owner
                || u.battery.position != Emplacement::Fired
                || !u.orders.is_empty()
                || !u.can_take_waypoint()
                || !u.can_counter_battery()
            {
                continue;
            }
            if let Some((_, target)) = u.shot
                && let Some(dest) = self.next_firing_position(u, target)
                && self.move_facing(
                    owner,
                    u.id,
                    Travel::Fast,
                    dest,
                    Facing::Towards(target),
                    false,
                )
                && let Some(plan) = self.bot_memory.plans.get_mut(owner)
            {
                plan.report.battery_moves += 1;
            }
        }
    }

    // Move across the firing line. Prefer a clear escape that keeps the
    // previous target in reach, with cover and room for the truck to turn.
    fn next_firing_position(&self, gun: &Unit, target: Point) -> Option<Point> {
        let map = self.map();
        let from = Vec2::from(gun.pos);
        let left = (Vec2::from(target) - from).normalize_or(Vec2::X).perp();
        let side = if (gun.id + self.tick / HZ).is_multiple_of(2) {
            left
        } else {
            -left
        };
        let mobile = gun.data().speed > 10. || gun.last_tow.is_some();
        let step = if mobile { 185. } else { 70. };
        let weapon = &gun.data().weapons[0];
        let sites = self.gun_sites(gun.team, Some(gun.id));
        let mut best = None;
        for radius in [step, step * 0.7] {
            for turn in [0., 4., 1., -1., 3., -3., 2., -2.] {
                let axis = Vec2::from_angle(turn * PI / 4.).rotate(side);
                let p = (from + axis * radius).to_array();
                if !map.walkable(p) || !map.segment_open(gun.pos, p) {
                    continue;
                }
                let clear = !self.units.iter().any(|u| {
                    u.team == gun.team
                        && u.present()
                        && u.id != gun.id
                        && distance(p, u.path.last().copied().unwrap_or(u.pos)) < 60.
                });
                let nearest = sites
                    .iter()
                    .map(|&q| distance(p, q))
                    .fold(f32::INFINITY, f32::min);
                let score = (
                    nearest >= GUN_GAP,
                    clear,
                    weapon.in_ground_range(distance(p, target)),
                    nearest <= TARGET_GAP * 1.3,
                    radius + map.cover(p) * 40.,
                );
                if best.is_none_or(|(old, _)| score > old) {
                    best = Some((score, p));
                }
            }
        }
        best.map(|(_, p)| p)
    }
}

impl Plan {
    pub fn fire_support(
        &mut self,
        s: &mut State,
        i: usize,
        contacts: &[Contact],
        requests: &[Point],
    ) -> bool {
        let u = &s.units[i];
        let (id, owner) = (u.id, u.owner);
        if u.can_counter_battery() && !u.battery.counter_battery {
            s.command(owner, &[id], Action::CounterBattery(true), false);
        }
        let u = &s.units[i];
        // Let an ordered screen finish aiming, even across multiple decisions.
        if matches!(u.orders.first(), Some(Action::SmokeShell(_))) {
            return true;
        }
        if let Some(&Action::AttackGround(aim)) = u.orders.first()
            && u.can_counter_battery()
        {
            if !s.barrage_risks_allies(u, aim, false) {
                return true;
            }
            s.command(owner, &[id], Action::Stop, false);
        }
        let u = &s.units[i];
        // A long reload can leave an old aim point hundreds of metres
        // behind a vehicle. Pick a fresh contact when we can start the lock.
        if u.can_counter_battery() && !u.ready_to_aim() {
            return true;
        }
        if let Some((p, until)) = self.smoke_mission(s, u, contacts, requests)
            && s.command(owner, &[id], Action::SmokeShell(p), false)
        {
            self.screens.push((p, until));
            self.report.smoke_missions += 1;
            return true;
        }
        let u = &s.units[i];
        let (target, danger_close) = s.artillery_target(u, contacts);
        let hold = danger_close && target.is_none();
        let change_fire = hold != u.return_fire;
        let current = u.orders.first().copied();
        if change_fire {
            s.command(owner, &[id], Action::ReturnFire(hold), false);
        }
        if let Some(order) = target {
            return current == Some(order) || s.command(owner, &[id], order, false);
        }
        if matches!(current, Some(Action::Attack(_) | Action::AttackBuilding(_))) {
            s.command(owner, &[id], Action::Stop, false);
        }
        // Keep a dispersed gun in place while it still covers the objective.
        let gun = &s.units[i];
        gun.can_counter_battery()
            && self.focus.is_none_or(|zone| {
                gun.data().weapons[0].in_ground_range(distance(gun.pos, s.map().zones[zone].pos))
            })
    }

    fn smoke_mission(
        &self,
        s: &State,
        u: &Unit,
        contacts: &[Contact],
        requests: &[Point],
    ) -> Option<(Point, u32)> {
        let w = u.data().weapons.first()?;
        if let (Some(load), Some(profile), Some(kind)) =
            (w.smoke, w.artillery, ShellKind::from_weapon(&w.id))
            && !u.suppressed()
            && u.ammo.first().is_some_and(|&n| n * 5 > w.ammo)
            && !contacts.iter().any(|c| {
                !c.airborne
                    && (c.commander || (!u.on_foot() && c.ground_aa()))
                    && w.in_ground_range(distance(u.pos, c.pos))
            })
            && u.ready_to_aim()
        {
            for &p in requests {
                if u.smoke_mount(p) != Some(0)
                    || self
                        .screens
                        .iter()
                        .any(|&(q, _)| distance(p, q) < load.radius)
                {
                    continue;
                }
                let range = distance(u.pos, p);
                let spread = profile.spread(range / w.range, s.recon_guides(u.team, p));
                if spread > load.radius {
                    continue;
                }
                // Reserve the lane until expected impact. Once it lands the
                // ordinary sight check prevents a second smoke request.
                let seconds = u.battery_turn_delay(p)
                    + w.aim_at(u.veterancy)
                    + kind.travel_seconds(range + spread)
                    + 2.;
                return Some((p, s.tick + (seconds * HZ as f32).ceil() as u32));
            }
        }
        None
    }
}

impl State {
    // A return-fire order keeps auto-acquisition from immediately undoing
    // a decision to withhold a risky shot. Recheck at the next review.
    fn artillery_target(&self, u: &Unit, contacts: &[Contact]) -> (Option<Action>, bool) {
        let Some(w) = u.data().weapons.first() else {
            return (None, false);
        };
        if !w.ground || u.ammo.first().is_none_or(|&n| n == 0) {
            return (None, false);
        }
        let mut best = None;
        let mut danger_close = false;
        for c in contacts {
            let d = distance(u.pos, c.pos);
            if c.airborne || !w.in_ground_range(d) {
                continue;
            }
            let target = &self.units[self.index(c.id).expect("current contact")];
            let counter = u.can_counter_battery() && target.is_battery();
            let mut score = if c.commander {
                12
            } else if counter {
                11
            } else if c.ground_aa() {
                10
            } else if c.building.is_some() {
                5
            } else {
                1
            };
            if let Some(profile) = w.artillery {
                let guided = self.recon_guides(u.team, c.pos);
                let radius = f32::from(profile.blast_radius);
                if self.barrage_risks_allies(u, c.pos, false) {
                    danger_close = true;
                    continue;
                }
                let neighbours = contacts
                    .iter()
                    .filter(|other| {
                        !other.airborne && other.id != c.id && distance(c.pos, other.pos) < radius
                    })
                    .count();
                score += neighbours.min(3) * 2 + usize::from(guided) * 2;
                // Spread support fire between distinct targets before
                // sending several crews after the same contact.
                if !c.commander && self.units.iter().any(|ally| {
                    ally.team == u.team && ally.id != u.id && ally.can_counter_battery()
                        && matches!(ally.orders.first(),Some(Action::AttackGround(p)) if distance(*p,c.pos)<radius)
                }) {
                    score /= 4;
                }
            } else if !c.ground_aa() && c.building.is_none() {
                continue;
            }
            let order = if u.can_counter_battery() {
                Action::AttackGround(c.pos)
            } else {
                c.building
                    .map_or(Action::Attack(c.id), Action::AttackBuilding)
            };
            if matches!(order, Action::Attack(_)) && !w.can_penetrate(u, target) {
                continue;
            }
            // Keep aiming at an equally valuable target instead of restarting
            // the weapon clock whenever two contacts swap distance order.
            let key = (score, u.orders.first() == Some(&order));
            if best.is_none_or(|(rank, range, _)| key > rank || key == rank && d < range) {
                best = Some((key, d, order));
            }
        }
        (best.map(|(_, _, order)| order), danger_close)
    }
}

#[test]
fn a_deployed_mortar_holds_a_position_covering_the_objective() {
    let mut s = State::default();
    let kind = catalog()
        .units
        .iter()
        .position(|u| u.id == "sdf_mortar_team")
        .unwrap();
    let mortar = &catalog().units[kind];
    s.units.push(Unit {
        kind,
        hp: mortar.hp,
        ammo: mortar.weapons.iter().map(|w| w.ammo).collect(),
        ..Default::default()
    });
    let flag = s.map().zones[0].pos;
    s.units[0].pos = [flag[0] - 1800., flag[1]];
    let mut plan = Plan::default();
    plan.focus = Some(0);
    assert!(plan.fire_support(&mut s, 0, &[], &[]));
    s.units[0].pos = [flag[0] - 6100., flag[1]];
    assert!(!plan.fire_support(&mut s, 0, &[], &[]));
}

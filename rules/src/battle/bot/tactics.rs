//! Per-unit choices shared by all deck styles.
use super::*;
use glam::Vec2;

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Contact {
    pub id: u32,
    pub pos: Point,
    pub building: Option<usize>,
    pub dug_in: bool,
    pub airborne: bool,
    pub commander: bool,
    pub train: bool,
    pub direct_range: f32,
    pub confidence: f32,
    pub plane_range: f32,
    pub helicopter_range: f32,
}

impl Contact {
    pub fn spotted(u: &Unit) -> Self {
        let mut c = Self {
            id: u.id,
            confidence: 1.,
            pos: u.pos,
            building: u.building,
            dug_in: u.dug_in,
            airborne: u.airborne(),
            commander: u.data().commander,
            train: u.train(),
            ..Default::default()
        };
        // Weapon profiles are public. Never inspect a contact's remaining ammo.
        c.direct_range = u
            .data()
            .weapons
            .iter()
            .filter(|w| w.ground && w.damage > 0. && w.artillery.is_none())
            .map(|w| w.range)
            .fold(0., f32::max);
        if !u.can_fly() && u.data().air_defence.is_some() {
            for w in u.data().weapons.iter().filter(|w| w.air) {
                c.plane_range = c.plane_range.max(w.range);
                c.helicopter_range = c
                    .helicopter_range
                    .max(w.helicopter_range.unwrap_or(w.range));
            }
        }
        c
    }

    pub fn ground_aa(&self) -> bool {
        self.plane_range > 0. || self.helicopter_range > 0.
    }

    fn blocks(&self, from: Point, dest: Point, plane: bool) -> bool {
        let radius = if plane {
            self.plane_range
        } else {
            self.helicopter_range
        };
        if radius == 0. {
            return false;
        }
        let start = Vec2::from(from);
        let path = Vec2::from(dest) - start;
        let delta = Vec2::from(self.pos) - start;
        let t = (delta.dot(path) / path.length_squared().max(1.)).clamp(0., 1.);
        // An aircraft already inside the circle may still fly out of it.
        (delta - path * t).length() <= radius && (t > 0. || distance(dest, self.pos) <= radius)
    }
}

pub(super) fn safe_flight(contacts: &[Contact], from: Point, to: Point, plane: bool) -> bool {
    !contacts.iter().any(|c| c.blocks(from, to, plane))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Role {
    Infantry,
    Recon,
    Armour,
    AntiAir,
    Helicopter,
    Plane,
    Other,
}

impl Role {
    pub fn of(u: &UnitType) -> Self {
        match u.category.as_str() {
            "INF" => Self::Infantry,
            "REC" => Self::Recon,
            "TNK" if u.weapons.iter().any(|w| w.ground && w.range >= 1500.) => Self::Armour,
            "AA" => Self::AntiAir,
            "HEL" => Self::Helicopter,
            "AIR" => Self::Plane,
            _ => Self::Other,
        }
    }
}

fn vulnerable(u: &Unit, owner: usize) -> bool {
    u.owner == owner
        && u.present()
        && !u.routing
        && !u.can_fly()
        && !u.train()
        && (u.suppressed() || u.hp < 0.35 * u.data().hp || u.data().commander)
}

impl State {
    pub(super) fn contacts(&self, team: usize) -> Vec<Contact> {
        self.units
            .iter()
            .filter(|u| u.team != team && self.visible(u))
            .map(Contact::spotted)
            .collect()
    }

    pub(super) fn needs_smoke(&self, owner: usize) -> bool {
        self.units.iter().any(|u| {
            !u.smoke_spent && vulnerable(u, owner) && (u.has_grenade() || u.has_launcher())
        })
    }

    pub(super) fn exposed_to(&self, u: &Unit, enemy: &Contact) -> bool {
        let d = distance(u.pos, enemy.pos);
        d > 8.
            && d <= enemy.direct_range
            && if enemy.airborne {
                !smoke_blocks(&self.smoke, enemy.pos, u.pos)
            } else {
                self.clear_sight(enemy.pos, u.pos)
            }
    }

    // Pick a short approach for the squad. Individual soldiers choose their
    // own side of the obstacle once they arrive. A guard stays on its flag.
    pub(super) fn nearby_shelter(
        &self,
        u: &Unit,
        at: Option<usize>,
        craters: &[maps::Crater],
    ) -> Option<Point> {
        if !u.on_foot()
            || u.indirect()
            || u.dug_in
            || u.suppressed()
            || !matches!(u.orders.as_slice(), [] | [Action::Move(_)])
            || (!u.orders.is_empty() && u.target.is_none())
        {
            return None;
        }
        if self.sheltering_wreck(u.pos).is_some_and(|w| w.seen[u.team]) {
            return Some(u.pos);
        }
        let map = self.map();
        if map.cover(u.pos) > maps::WOODLAND_THRESHOLD || map.infantry_cover(u.pos) {
            return Some(u.pos);
        }
        let reach = u.data().field_mps() * 8.;
        let from = Vec2::from(u.pos);
        let mut best = None;
        let mut nearest = reach * reach;
        let mut consider = |p: Vec2| {
            let d = from.distance_squared(p);
            if d > nearest {
                return;
            }
            if let Some(j) = at {
                let z = &map.zones[j];
                if !inside(p.into(), self.zone_position(z.pos), z.size) {
                    return;
                }
            }
            if map.segment_open(u.pos, p.into()) {
                nearest = d;
                best = Some(p.into());
            }
        };
        for w in self.wrecks.iter().filter(|w| w.seen[u.team]) {
            consider(Vec2::from(w.pos).move_towards(from, w.radius() + 2.));
        }
        for c in craters {
            if c.depth(c.pos) >= 0.45 {
                consider(c.pos.into());
            }
        }
        // Aim just clear of the collision box, even at a corner.
        let approach = |centre: Vec2, half: Vec2| {
            from.clamp(centre - half, centre + half)
                .move_towards(from, 1.5)
        };
        for (pos, half) in map.nearby_trunks(u.pos, reach + 3.) {
            consider(approach(pos.into(), Vec2::splat(half)));
        }
        for b in map.structures_near(u.pos, reach + 2.) {
            if let Some(site) = self.building(b)
                && site.hp > 0.
            {
                let half = Vec2::from(site.size) * 0.5 + map.wall_clearance();
                consider(approach(site.pos.into(), half));
            }
        }
        // Keep a squad already moving into cover from continually reforming.
        best.map(|p| {
            if !u.shelter.is_empty() || nearest < 1. {
                u.pos
            } else {
                p
            }
        })
    }

    pub(super) fn screen_exposed(
        &mut self,
        owner: usize,
        contacts: &[Contact],
        plan: &mut Plan,
    ) -> Vec<Point> {
        let mut requests = Vec::new();
        for i in 0..self.units.len() {
            let u = &self.units[i];
            if !vulnerable(u, owner) {
                continue;
            }
            let Some(threat) = contacts
                .iter()
                .filter(|c| self.exposed_to(u, c))
                .min_by(|a, b| distance(a.pos, u.pos).total_cmp(&distance(b.pos, u.pos)))
            else {
                continue;
            };
            if u.smoke_spent || !(u.has_grenade() || u.has_launcher()) {
                // A shell aimed at a retreating unit will land well behind it.
                if u.path.is_empty() && (u.suppressed() || u.data().commander) {
                    requests.push(u.pos);
                }
                continue;
            }
            let action = if u.has_grenade() {
                let from = Vec2::from(u.pos);
                let toward = Vec2::from(threat.pos) - from;
                Action::SmokeGrenade((from + (toward * 0.5).clamp_length_max(12.)).into())
            } else {
                Action::HullSmoke
            };
            if self.command(owner, &[u.id], action, false) {
                plan.report.personal_smoke += 1;
            }
        }
        // Place a screen on the defender's side of a contested lane.
        // A moving assault would leave smoke at its own position behind.
        for threat in contacts.iter().filter(|c| c.dug_in || c.building.is_some()) {
            if let Some(u) = self.units.iter().find(|u| {
                u.owner == owner
                    && u.present()
                    && !u.routing
                    && !u.can_fly()
                    && !u.indirect()
                    && u.path.last().is_some_and(|&p| {
                        distance(p, threat.pos) + 120. < distance(u.pos, threat.pos)
                    })
                    && self.exposed_to(u, threat)
            }) {
                let p = Vec2::from(threat.pos);
                requests.push((p + (Vec2::from(u.pos) - p).normalize_or_zero() * 20.).into());
            }
        }
        requests
    }

    // A contested flag signals the presence of another commander without
    // revealing its location. Search the edges for artillery contacts.
    pub(super) fn scout_patrol(&self, u: &Unit, j: usize) -> Option<Point> {
        let map = self.map();
        let z = &map.zones[j];
        let points = [
            [0.46, 0.],
            [0.42, 0.4],
            [0., 0.45],
            [-0.35, 0.35],
            [-0.45, 0.],
            [-0.35, -0.35],
            [0., -0.45],
            [0.42, -0.4],
        ];
        let positions = points
            .into_iter()
            .map(|[x, y]| {
                [
                    z.pos[0] - sign(u.team) * x * z.size[0],
                    z.pos[1] - sign(u.team) * y * z.size[1],
                ]
            })
            .filter(|&p| map.walkable(p))
            .collect::<Vec<_>>();
        if positions.len() < 2 {
            return None;
        }
        let next = positions
            .iter()
            .position(|&p| distance(p, u.pos) < 200.)
            .map_or(0, |n| (n + 1) % positions.len());
        Some(positions[next])
    }

    pub(super) fn field_role(&self, u: &Unit) -> Role {
        if u.data().capacity > 0
            && let Some(squad) = self
                .units
                .iter()
                .find(|s| s.mounted == Some(u.id) && s.alive())
        {
            return Role::of(squad.data());
        }
        Role::of(u.data())
    }

    // A brief sighting of a commander or a train can matter more than the
    // nearest escort. Preserve the march behind the attack if contact breaks.
    pub(super) fn intercept(&mut self, i: usize, contacts: &[Contact]) -> bool {
        let u = &self.units[i];
        if u.can_fly()
            || u.indirect()
            || u.return_fire
            || u.suppressed()
            || !matches!(u.orders.as_slice(), [] | [Action::Move(_)])
        {
            return false;
        }
        let Some(c) = contacts
            .iter()
            .filter(|c| !c.airborne && (c.commander || c.train))
            .filter(|c| {
                self.index(c.id).is_some_and(|j| {
                    u.can_engage(&self.units[j], distance(u.pos, c.pos), None, false)
                }) && self.clear_sight(u.pos, c.pos)
            })
            .max_by_key(|c| c.commander)
        else {
            return false;
        };
        let (owner, id, march) = (u.owner, u.id, u.orders.first().copied());
        if u.target == Some(c.id) {
            return true;
        }
        if !self.command(owner, &[id], Action::Attack(c.id), false) {
            return false;
        }
        if let Some(order) = march {
            self.command(owner, &[id], order, true);
        }
        true
    }

    // Use the same short, unobstructed sidestep as a player's direct attack.
    // Order just the step so a retreating contact can't draw a tank off its flag.
    pub(super) fn armour_lane(&self, u: &Unit, contacts: &[Contact]) -> Option<Point> {
        if Role::of(u.data()) != Role::Armour
            || u.target.is_some()
            || u.suppressed()
            || u.return_fire
            || !u.orders.is_empty()
            || !u.path.is_empty()
        {
            return None;
        }
        let mut lane = None;
        for c in contacts.iter().filter(|c| !c.airborne) {
            let target = &self.units[self.index(c.id)?];
            if !u.can_engage(target, distance(u.pos, c.pos), None, false) {
                continue;
            }
            if self.clear_sight(u.pos, c.pos) {
                return None;
            }
            lane = lane.or_else(|| self.firing_position(u, c.pos));
        }
        lane
    }

    pub(super) fn field_position(
        &self,
        team: usize,
        role: Role,
        unit: &UnitType,
        j: usize,
        flag: &Objective,
        dest: Point,
    ) -> Point {
        let map = self.map();
        let z = &map.zones[j];
        let rear = sign(team);
        if unit.deployment.is_some()
            && let Some(w) = unit.weapons.first()
            && let Some(profile) = w.artillery
        {
            // Without a spotter, keep even the edge of the spread circle
            // within one blast radius. Leave room for targets beyond the flag.
            let spread_budget = f32::from(profile.blast_radius) * 0.85 - profile.min_spread;
            let fraction =
                (spread_budget / (profile.max_spread - profile.min_spread).max(1.)).clamp(0.2, 0.8);
            let edge = map.size * 0.44;
            for scale in [1., 0.85, 0.7, 0.55] {
                let x = (dest[0] + rear * w.range * fraction * scale).clamp(-edge, edge);
                let p = [x, dest[1]];
                if w.in_ground_range(distance(p, z.pos)) && map.walkable(p) {
                    return p;
                }
            }
        }
        if role == Role::AntiAir
            && let Some(p) = flag.armour
        {
            let escort = [p[0] + rear * 350., p[1]];
            if inside(escort, z.pos, z.size) && map.walkable(escort) {
                return escort;
            }
            return p;
        }
        if role == Role::Armour {
            // Keep direct weapons in reach of the objective. A secondary
            // siege mortar can fire from much farther back than a tank gun.
            let range = unit
                .weapons
                .iter()
                .filter(|w| w.ground && w.artillery.is_none())
                .map(|w| w.range)
                .fold(0., f32::max);
            for fraction in [0.8, 0.55, 0.3] {
                let d = range * fraction;
                for (x, y) in [(1., 0.), (0.8, 0.6), (0.8, -0.6)] {
                    let p = [dest[0] + rear * d * x, dest[1] + d * y];
                    if inside(p, z.pos, z.size)
                        && map.walkable(p)
                        && map.cover(p) <= maps::WOODLAND_THRESHOLD
                        && self.clear_sight(p, z.pos)
                    {
                        return p;
                    }
                }
            }
        }
        if matches!(role, Role::Infantry | Role::Recon)
            && !unit.skimmer()
            && let Some(p) = flag.woods
        {
            return p;
        }
        dest
    }
}

impl State {
    /// Stop a march only for a currently visible target within one short
    /// rush. Never consult hidden garrison occupants or ammunition.
    pub(super) fn assault_orders(&mut self, owner: usize) {
        for i in 0..self.units.len() {
            let a = &self.units[i];
            if a.owner != owner
                || !(a.data().jump_pack() || a.data().assault_bike())
                || !a.present()
                || a.routing
                || a.suppressed()
                || a.return_fire
                || a.building.is_some()
                || a.close.flight_ticks > 0
                || a.close.engaged
                || a.close.planting > 0
                || !matches!(
                    a.orders.as_slice(),
                    [] | [Action::Move(_) | Action::Fast(_) | Action::DigIn]
                )
            {
                continue;
            }
            let jump = a.data().jump_pack() && a.close.jump_ready <= self.tick;
            let covered = self.map().cover(a.pos) > maps::WOODLAND_THRESHOLD;
            let reach = if jump {
                JUMP_RANGE
            } else if a.data().assault_bike() {
                if covered { 155. } else { 85. }
            } else {
                30.
            };
            let Some((_, target)) = self
                .units
                .iter()
                .filter_map(|t| {
                    if t.team == a.team
                        || !t.present()
                        || t.close.flight_ticks > 0
                        || t.close.fuse > 0
                    {
                        return None;
                    }
                    let d = distance(a.pos, t.pos);
                    if d > reach
                        || !(t.infantry_target() || t.vehicle_target() && a.sticky_ammo() > 0)
                        || t.building.is_some_and(|b| !jump || !self.roof_entry(a, b))
                        || !self.visible(t)
                    {
                        return None;
                    }
                    let exposed_rear = t.vehicle_target() && t.hull_face(a.pos, d) == 2;
                    let score = d - if exposed_rear || t.data().commander {
                        40.
                    } else {
                        0.
                    };
                    Some((score, t))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
            else {
                continue;
            };
            let (id, attack) = (a.id, Action::Attack(target.id));
            let d = distance(a.pos, target.pos);
            let mut via = None;
            if target.vehicle_target() && d > 8. && target.hull_face(a.pos, d) != 2 {
                let facing = Vec2::from_angle(target.heading);
                let rear = Vec2::from(target.pos) - facing * 5.;
                if !self.map().walkable(rear.into()) {
                    continue;
                }
                if jump && distance(a.pos, rear.into()) <= JUMP_RANGE {
                    via = Some(rear.into());
                } else if a.data().assault_bike() {
                    // Angle past the side before turning in behind the hull.
                    let flank = [1., -1.]
                        .map(|s| rear + facing.perp() * s * 14.)
                        .into_iter()
                        .find(|p| {
                            self.map().segment_open(a.pos, (*p).into())
                                && self.map().segment_open((*p).into(), rear.into())
                        });
                    let Some(p) = flank else { continue };
                    if !self.command(owner, &[id], Action::Fast(p.into()), false) {
                        continue;
                    }
                    self.command(owner, &[id], Action::Fast(rear.into()), true);
                    self.command(owner, &[id], attack, true);
                    continue;
                } else {
                    continue;
                }
            }
            if let Some(p) = via {
                if self.command(owner, &[id], Action::Fast(p), false) {
                    self.command(owner, &[id], attack, true);
                }
            } else {
                self.command(owner, &[id], attack, false);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn infantry_seek_surveyed_craters_standing_trees_and_intact_walls() {
        let mut s = State::default();
        let mut squad = Unit {
            kind: catalog()
                .units
                .iter()
                .position(|u| u.id == "sdf_trooper")
                .unwrap(),
            pos: [-8600., -200.],
            hp: 16.,
            morale: 100.,
            ..Default::default()
        };
        let bowl = [-8580., -200.];
        s.terrain.dig(bowl, 8., [false, true]);
        let shelter = |s: &State| s.nearby_shelter(&squad, None, s.terrain.observed(0).craters());
        assert!(shelter(&s).is_none());
        s.terrain.reveal(0, 0);
        let p = shelter(&s).expect("dash to the bowl");
        assert!(s.map().infantry_cover(p));

        // Two trunks bordering the open western approach on Black Isle.
        squad.pos = [-8850., -500.];
        let p = s.nearby_shelter(&squad, None, &[]).expect("tree line");
        assert!(s.map().segment_open(squad.pos, p));
        assert!(!s.map().nearby_trunks(p, 3.).is_empty());

        squad.pos = [-7725., -100.];
        let p = s.nearby_shelter(&squad, None, &[]).expect("near wall");
        assert!(s.map().segment_open(squad.pos, p));
        let id = s
            .map()
            .structures_near(p, 3.)
            .into_iter()
            .find(|&b| s.building(b).unwrap().distance_to(p) < 3.)
            .unwrap();
        s.buildings[id] = 0.;
        assert!(s.nearby_shelter(&squad, None, &[]).is_none());
    }

    #[test]
    fn routes_use_each_aircraft_class_and_reopen_when_aa_is_gone() {
        let contacts = [Contact {
            pos: [0., 1000.],
            plane_range: 750.,
            helicopter_range: 2100.,
            ..Default::default()
        }];
        let (start, end) = ([-5000., 0.], [5000., 0.]);
        assert!(safe_flight(&contacts, start, end, true));
        assert!(!safe_flight(&contacts, start, end, false));
        assert!(safe_flight(&[], start, end, false));
        assert!(safe_flight(&contacts, [0., 0.], [0., -5000.], false));
    }

    #[test]
    fn reinforcements_stage_howitzers_within_effective_unguided_range() {
        let s = State::default();
        let gun = catalog()
            .units
            .iter()
            .find(|u| u.id == "sdf_tremor_cannon")
            .unwrap();
        let w = &gun.weapons[0];
        let profile = w.artillery.unwrap();
        let z = &s.map().zones[5];
        for team in [0, 1] {
            let p = s.field_position(team, Role::of(gun), gun, 5, &Objective::default(), z.pos);
            assert!(s.map().walkable(p));
            assert!((p[0] - z.pos[0]) * sign(team) > z.size[0] * 0.5);
            let spread = profile.spread(distance(p, z.pos) / w.range, false);
            assert!(spread <= f32::from(profile.blast_radius));
        }
    }

    #[test]
    fn scouts_can_watch_red_hill_through_a_two_tree_screen() {
        let mut s = State::default();
        assert!(s.apply(
            0,
            Order::Setup {
                map: 2,
                difficulty: 1
            }
        ));
        let j = s
            .map()
            .zones
            .iter()
            .position(|z| z.name == "Red Hill")
            .unwrap();
        let flag = s.map().zones[j].pos;
        let woods = s.objectives(0, &vec![None; s.zones.len()], &[])[j]
            .woods
            .expect("woodland overlooking the flag");
        assert!(s.clear_sight(woods, flag));
        assert!(!s.clear_sight(flag, woods));
    }

    #[test]
    fn tanks_find_open_sight_lines_and_squads_use_woodland_on_the_playable_maps() {
        let mut s = State::default();
        let tank = catalog()
            .units
            .iter()
            .find(|u| u.id == "sdf_behemoth")
            .unwrap();
        let infantry = catalog()
            .units
            .iter()
            .find(|u| u.id == "sdf_trooper")
            .unwrap();
        let skimmer = catalog()
            .units
            .iter()
            .find(|u| u.id == "vanguard_swift_skimmer_auto")
            .unwrap();
        let mut cover = 0;
        for map in 0..maps::COUNT {
            assert!(s.apply(0, Order::Setup { map, difficulty: 1 }));
            let flags = s.objectives(0, &vec![None; s.zones.len()], &[]);
            let mut open = 0;
            for (j, flag) in flags.iter().enumerate() {
                let z = &s.map().zones[j];
                let p = s.field_position(0, Role::of(tank), tank, j, flag, z.pos);
                if p != z.pos {
                    assert!(inside(p, z.pos, z.size) && s.map().walkable(p));
                    assert!(s.map().cover(p) <= maps::WOODLAND_THRESHOLD);
                    assert!(distance(p, z.pos) <= tank.weapons[0].range && s.clear_sight(p, z.pos));
                    open += 1;
                }
                if flag.woods.is_some() {
                    assert_eq!(
                        s.field_position(0, Role::of(skimmer), skimmer, j, flag, z.pos),
                        z.pos
                    );
                    let p = s.field_position(0, Role::of(infantry), infantry, j, flag, z.pos);
                    assert!(inside(p, z.pos, z.size) && s.map().walkable(p));
                    assert!(s.map().cover(p) > maps::WOODLAND_THRESHOLD);
                    assert!(
                        s.clear_sight(p, z.pos),
                        "map {map}, zone {j} at {:?} cannot be seen from {p:?}",
                        z.pos
                    );
                    cover += 1;
                }
            }
            assert!(open > 0, "map {map}");
        }
        assert!(cover > 0);
    }
}

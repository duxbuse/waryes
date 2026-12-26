//! Close attacks share one squad position. Resolve hits after movement so
//! withdrawing, getting out of reach and crossing a lane use the same tick.
use super::*;
use glam::Vec2;
use movement::Traffic;

pub const JUMP_RANGE: f32 = 120.;
pub const JUMP_COOLDOWN: u32 = 5 * HZ;
pub const JUMP_TICKS: u32 = HZ;
pub const PLANT_TICKS: u32 = 5 * HZ / 4;
pub(super) const MIN_TRAVEL_JUMP: f32 = 12.;
const REACH: f32 = 8.;
const PLANT_RANGE: f32 = 6.;
pub const CHARGE_RUN_UP: f32 = 30.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CloseCombat {
    pub engaged: bool,
    pub jump_ready: u32,
    pub flight_ticks: u32,
    pub planting: u32,
    pub fuse: u32,
    #[serde(skip)]
    host: ContactState,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct ContactState {
    opponent: Option<u32>,
    strike: u32,
    pursuit: u32,
    run: f32,
    direction: Point,
    crash_ready: u32,
    landing: Point,
    roof: Option<usize>,
    landed: Option<u32>,
    bomb: Option<(u32, usize)>,
}

impl CloseCombat {
    pub(super) fn filter(&mut self, own: bool) {
        self.host = ContactState::default();
        if !own {
            self.jump_ready = 0;
            self.planting = 0;
        }
    }

    pub fn height(&self) -> f32 {
        let t = self.flight_ticks as f32 / JUMP_TICKS as f32;
        4. * t * (1. - t) * 14.
    }
}

impl Unit {
    pub fn infantry_target(&self) -> bool {
        self.on_foot() || self.data().assault_bike()
    }

    pub fn vehicle_target(&self) -> bool {
        !self.infantry_target()
            && !self.can_fly()
            && !self.train()
            && !self.data().towed()
            && self.data().speed > 0.
    }

    pub fn sticky_ammo(&self) -> u32 {
        self.data()
            .sticky_slot()
            .and_then(|k| self.ammo.get(k))
            .copied()
            .unwrap_or(0)
    }

    fn fighting(&self) -> bool {
        self.present() && !self.suppressed() && !self.routing && self.close.flight_ticks == 0
    }

    fn escaping(&self) -> bool {
        matches!(self.orders.first(), Some(Action::Fast(_))) && self.data().assault_bike()
    }

    fn can_ram(&self) -> bool {
        self.vehicle_target() && !self.can_strafe() && self.present()
    }
}

impl State {
    // Authored roofs have room for a boarding party even if both defending
    // slots are occupied. Never query the unseen side to approve an order.
    pub(super) fn roof_entry(&self, u: &Unit, b: usize) -> bool {
        u.data().jump_pack()
            && self.building(b).is_some_and(|site| {
                !site.defensive
                    && site.hp > 0.
                    && self
                        .units
                        .iter()
                        .filter(|v| v.team == u.team && v.present() && v.building == Some(b))
                        .count()
                        < site.capacity
            })
    }

    fn launch_pack(&mut self, i: usize, goal: Point, roof: Option<usize>) -> bool {
        let u = &self.units[i];
        if !u.data().jump_pack()
            || self.tick < u.close.jump_ready
            || !u.fighting()
            || u.building.is_some()
        {
            return false;
        }
        let from = Vec2::from(u.pos);
        let dest = from.move_towards(goal.into(), JUMP_RANGE);
        let Some(landing) = roof.map(|_| goal).or_else(|| {
            // Back off from a blocked endpoint rather than snapping past the range limit.
            (0..=12)
                .map(|n| dest.move_towards(from, n as f32 * 3.))
                .find(|p| self.map().walkable((*p).into()))
                .map(Point::from)
        }) else {
            return false;
        };
        if distance(u.pos, landing) > JUMP_RANGE + 0.001 {
            return false;
        }
        let u = &mut self.units[i];
        u.clear_aim();
        u.path.clear();
        u.close.host.opponent = None;
        u.close.host.landing = landing;
        u.close.host.roof = roof;
        u.close.flight_ticks = JUMP_TICKS;
        u.close.jump_ready = self.tick + JUMP_COOLDOWN;
        u.close.planting = 0;
        u.elapsed = 0;
        u.movement_residual = [0.; 2];
        true
    }

    pub(super) fn fly_pack(&mut self, i: usize) {
        let u = &mut self.units[i];
        let dest = u.close.host.landing;
        let gap = Vec2::from(dest) - Vec2::from(u.pos);
        if gap.length_squared() > 0.01 {
            u.heading = gap.to_angle();
        }
        u.pos = (Vec2::from(u.pos) + gap / u.close.flight_ticks as f32).into();
        u.close.flight_ticks -= 1;
        if u.close.flight_ticks != 0 {
            return;
        }
        u.pos = dest;
        u.close.host.landed = Some(self.tick);
        if let Some(b) = u.close.host.roof.take() {
            // A replacement move in mid-flight cancels entry, not the arc.
            let garrison = u.orders.first() == Some(&Action::Garrison(b));
            if (garrison || matches!(u.orders.first(), Some(Action::Attack(_))))
                && self.roof_entry(&self.units[i], b)
            {
                self.units[i].building = Some(b);
                if garrison {
                    self.next_order(i);
                } else {
                    // An attack may have movement orders queued behind it.
                    // Stationed troops need an explicit exit before moving.
                    self.units[i].stop();
                }
                return;
            }
            if let Some(p) = self.map().nearby_ground(dest) {
                self.units[i].pos = p
            }
        }
        if !self.units[i].routing {
            self.plan(i);
        }
    }

    /// Attacks by assault troops close through pistol range. Fast Move keeps
    /// its destination and jumps again on cooldown, even across a long lane.
    pub(super) fn close_order(&mut self, i: usize, traffic: &Traffic) -> bool {
        let u = &self.units[i];
        let action = u.orders.first().copied();
        if let Some(Action::Fast(p)) = action {
            return (distance(u.pos, p) >= MIN_TRAVEL_JUMP || u.close.engaged)
                && self.launch_pack(i, p, None);
        }
        if u.close.engaged {
            if matches!(
                action,
                Some(Action::Ungarrison | Action::Move(_) | Action::Reverse(_))
            ) {
                return false;
            }
            if let Some(j) = u.close.host.opponent.and_then(|id| self.index(id))
                && (self.in_contact(i, j) && self.units[j].fighting()
                    || self.units[j].close.flight_ticks > 0
                        && self.units[j].close.host.opponent == Some(u.id))
            {
                self.units[i].clear_aim();
                return true;
            }
        }
        if !u.data().melee() || u.building.is_some() {
            return false;
        }
        if let Some(Action::Garrison(b)) = action {
            if !self.roof_entry(u, b) {
                return false;
            }
            let pos = self.building(b).unwrap().pos;
            if distance(u.pos, pos) <= JUMP_RANGE {
                // Wait for the pack, even if the door is held by enemies.
                self.launch_pack(i, pos, Some(b));
            } else if u.path.is_empty() {
                self.next_order(i);
            } else {
                let map = &self.map().clone();
                self.units[i].drive(map, false, traffic);
            }
            return true;
        }
        let Some(Action::Attack(id)) = action else {
            return false;
        };
        let Some(j) = self.index(id) else {
            return false;
        };
        let target = &self.units[j];
        let vehicle = target.vehicle_target();
        if !(target.infantry_target() || vehicle && u.sticky_ammo() > 0) {
            return false;
        }
        if !self.visible(target) {
            self.next_order(i);
            return true;
        }
        if u.suppressed() || u.return_fire {
            self.units[i].close.planting = 0;
            return true;
        }
        let pos = target.pos;
        let gap = distance(u.pos, pos);
        let roof = target.building;
        if let Some(b) = roof
            && !self.roof_entry(u, b)
        {
            return false;
        }
        if vehicle && target.close.fuse != 0 {
            self.next_order(i);
            return true;
        }
        if roof.is_none()
            && gap
                <= if vehicle && u.close.planting == 0 {
                    PLANT_RANGE
                } else {
                    REACH
                }
            && self.map().segment_open(u.pos, pos)
        {
            let u = &mut self.units[i];
            u.path.clear();
            u.clear_aim();
            u.heading = (Vec2::from(pos) - Vec2::from(u.pos)).to_angle();
            return true;
        }
        // Land on the approach side of a vehicle. Its turning hull can
        // still change which plate the bomb reaches before attachment.
        let landing = if vehicle {
            Vec2::from(pos)
                .move_towards(u.pos.into(), PLANT_RANGE - 1.)
                .into()
        } else {
            pos
        };
        self.units[i].close.planting = 0;
        if gap <= JUMP_RANGE && self.launch_pack(i, landing, roof) {
            return true;
        }
        let map = &self.map().clone();
        let u = &mut self.units[i];
        if u.path.is_empty() || self.tick.is_multiple_of(HZ / 4) && u.path.last() != Some(&pos) {
            let goal = map.nearby_ground(pos).unwrap_or(pos);
            u.path = map.route(u.pos, goal, false);
        }
        u.clear_aim();
        u.drive(map, false, traffic);
        true
    }

    fn in_contact(&self, i: usize, j: usize) -> bool {
        let (a, b) = (&self.units[i], &self.units[j]);
        a.team != b.team
            && b.present()
            && b.close.flight_ticks == 0
            && a.building == b.building
            && distance(a.pos, b.pos) <= REACH
            && (a.building.is_some() || self.map().segment_open(a.pos, b.pos))
    }

    fn charge_target(&self, i: usize) -> Option<usize> {
        let a = &self.units[i];
        let Action::Attack(id) = *a.orders.first()? else {
            return None;
        };
        let j = self.index(id)?;
        let target = &self.units[j];
        (target.vehicle_target()
            && target.close.fuse == 0
            && self.in_contact(i, j)
            && (a.close.planting > 0 || distance(a.pos, target.pos) <= PLANT_RANGE))
            .then_some(j)
    }

    fn plant(&mut self, i: usize, j: usize) {
        let a = &mut self.units[i];
        a.close.planting += 1;
        if a.close.planting < PLANT_TICKS {
            return;
        }
        a.close.planting = 0;
        let slot = a.data().sticky_slot().unwrap();
        a.ammo[slot] -= 1;
        let (id, pos) = (a.id, a.pos);
        a.shot = Some((self.tick, pos));
        let t = &mut self.units[j];
        let face = t.hull_face(pos, distance(pos, t.pos));
        t.close.host.bomb = Some((id, face));
        t.close.fuse = self.tick + STICKY_FUSE_TICKS;
        self.next_order(i);
    }

    fn contact_hit(&mut self, source: u32, j: usize, damage: f32, morale: f32) {
        let t = &self.units[j];
        if !t.present() || t.spawn_protected(self.tick) {
            return;
        }
        let team = 1 - t.team;
        let reports = self.combat_history.as_ref().map(|_| {
            let seen = self.visible(t);
            [0, 1].map(|side| CombatEvent {
                id: 0,
                tick: self.tick,
                source: None,
                impact: (seen || side == t.team).then(|| Impact {
                    pos: t.pos,
                    unit: Some(t.into()),
                    outcome: Outcome::Unaffected,
                }),
            })
        });
        let t = &mut self.units[j];
        t.hp = (t.hp - damage).max(0.);
        t.morale = (t.morale - morale).max(0.);
        let killed = self.finish_damage(j, source, team);
        if let Some(report) = reports {
            self.record_discharge(
                report,
                if killed {
                    Outcome::Destroyed
                } else {
                    Outcome::Penetration
                },
            );
        }
    }

    fn melee_target(&self, i: usize) -> Option<usize> {
        let a = &self.units[i];
        let ordered = match a.orders.first() {
            Some(Action::Attack(id)) => Some(*id),
            _ => None,
        };
        self.units
            .iter()
            .enumerate()
            .filter(|(j, b)| {
                b.team != a.team
                    && (b.infantry_target() || b.data().melee() && a.sticky_ammo() == 0)
                    && self.in_contact(i, *j)
            })
            .min_by_key(|(_, b)| {
                (
                    Some(b.id) != ordered,
                    Some(b.id) != a.close.host.opponent,
                    distance(a.pos, b.pos).to_bits(),
                    b.id,
                )
            })
            .map(|(j, _)| j)
    }

    fn duel(&mut self, i: usize, j: usize, traffic: &Traffic) {
        let a = &self.units[i];
        let id = a.id;
        let fast = matches!(a.orders.first(), Some(Action::Fast(_)))
            && (a.data().assault_bike() || a.data().jump_pack());
        let bike = a.data().assault_bike();
        let charge = bike && a.close.host.run >= CHARGE_RUN_UP;
        let landed = a.close.host.landed == Some(self.tick);
        let jump = a.data().jump_pack()
            && a.building.is_none()
            && self.tick >= a.close.jump_ready
            && !fast;
        let previous = a.close.host.opponent == Some(self.units[j].id);
        let power = a.power();
        if charge {
            self.units[i].close.host.run = 0.;
            self.contact_hit(id, j, 5., 30.);
        }
        if landed {
            self.contact_hit(id, j, 4. * power, 20. * power);
        }
        if fast || !self.units[j].alive() {
            return;
        }
        let b = &self.units[j];
        let fleeing = b.routing
            || matches!(b.orders.first(), Some(Action::Ungarrison))
            || (Vec2::from(b.pos) - traffic.start(j))
                .dot(Vec2::from(b.pos) - Vec2::from(self.units[i].pos))
                > 0.;
        let enemy = b.id;
        if jump && !b.escaping() {
            self.launch_pack(i, b.pos, None);
        }
        let a = &mut self.units[i];
        a.close.engaged = true;
        a.close.host.opponent = Some(enemy);
        if !previous {
            a.close.host.strike = a.close.host.strike.max(self.tick + HZ / 2);
        }
        if !jump && self.tick >= a.close.host.strike {
            a.close.host.strike = self.tick + HZ * 3 / 2;
            a.shot = Some((self.tick, a.pos));
            self.contact_hit(id, j, 4. * power, 16. * power);
        }
        let b = &mut self.units[j];
        if !b.alive() || b.escaping() {
            return;
        }
        b.close.engaged = true;
        if b.close.host.opponent != Some(id) {
            b.close.host.strike = b
                .close
                .host
                .strike
                .max(self.tick + if b.data().melee() { HZ / 2 } else { HZ });
        }
        b.close.host.opponent = Some(id);
        if !b.data().melee() && b.fighting() && !fleeing && self.tick >= b.close.host.strike {
            b.close.host.strike = self.tick + 2 * HZ;
            let strength = b.power();
            self.contact_hit(enemy, i, strength, 4. * strength);
        }
    }

    fn bike_run(&mut self, i: usize, traffic: &Traffic) {
        let a = &mut self.units[i];
        let delta = Vec2::from(a.pos) - traffic.start(i);
        let h = &mut a.close.host;
        if delta.length() < catalog::metres_per_second(60.) * STEP {
            h.run = 0.;
            return;
        }
        let dir = delta.normalize();
        if dir.dot(h.direction.into()) < 0.94 {
            h.run = 0.;
            h.direction = dir.into();
        }
        h.run += delta.length();
    }

    fn resolve_melee(&mut self, i: usize, traffic: &Traffic) {
        if self.units[i].data().assault_bike() {
            self.bike_run(i, traffic);
        }
        let a = &self.units[i];
        // Only a repeat slam carries a lock through flight. A travel jump
        // clears the opponent at take-off.
        if a.close.flight_ticks > 0
            && let Some(j) = a.close.host.opponent.and_then(|id| self.index(id))
            && self.in_contact(i, j)
            && !self.units[j].escaping()
        {
            self.units[i].close.engaged = true;
            self.units[j].close.engaged = true;
            return;
        }
        if !a.fighting() || a.return_fire && a.close.host.opponent.is_none() {
            self.units[i].close.planting = 0;
            return;
        }
        // A withdrawal can cross the edge of reach in one tick. Check
        // the previous lock before looking for a new contact.
        if let Some(j) = a.close.host.opponent.and_then(|id| self.index(id))
            && self.tick >= a.close.host.pursuit
            && !a.escaping()
        {
            let b = &self.units[j];
            let away = Vec2::from(b.pos) - traffic.start(j);
            if b.present()
                && !b.escaping()
                && b.close.flight_ticks == 0
                && (b.routing
                    || matches!(b.orders.first(), Some(Action::Ungarrison))
                    || away.dot(Vec2::from(b.pos) - traffic.start(i)) > 0.)
            {
                let chase = a.orders.is_empty() && a.building.is_none() && self.visible(b);
                let target = b.id;
                self.contact_hit(a.id, j, 10. * a.power(), 35.);
                if chase && self.units[j].alive() {
                    self.units[i].orders.push(Action::Attack(target));
                }
                self.units[i].close.host.pursuit = self.tick + HZ;
            }
        }
        if let Some(j) = self.melee_target(i) {
            self.units[i].close.planting = 0;
            self.duel(i, j, traffic);
            return;
        }
        let a = &self.units[i];
        if a.sticky_ammo() > 0
            && let Some(j) = self.charge_target(i)
            && Vec2::from(a.pos) == traffic.start(i)
        {
            self.plant(i, j);
        } else {
            self.units[i].close.planting = 0;
        }
    }

    pub(super) fn resolve_contacts(&mut self, traffic: &Traffic) {
        for j in 0..self.units.len() {
            let t = &mut self.units[j];
            t.close.engaged = false;
            if t.close.fuse != 0 && t.close.fuse <= self.tick {
                t.close.fuse = 0;
                if let Some((id, face)) = t.close.host.bomb.take() {
                    let damage = [4., 12., t.hp][face];
                    self.contact_hit(id, j, damage, 20.);
                }
            }
        }
        if self.units.len() < 2 {
            if let Some(u) = self.units.first_mut() {
                u.close.host.opponent = None;
                u.close.planting = 0;
            }
            return;
        }
        for i in 0..self.units.len() {
            if self.units[i].present() && self.units[i].data().melee() {
                self.resolve_melee(i, traffic);
            }
        }
        for u in &mut self.units {
            if !u.close.engaged {
                u.close.host.opponent = None;
            }
        }
        self.collisions(traffic);
    }

    fn collisions(&mut self, traffic: &Traffic) {
        for i in 0..self.units.len() {
            let u = &self.units[i];
            if !u.can_ram() || u.close.host.crash_ready > self.tick {
                continue;
            }
            let travel = Vec2::from(u.pos) - traffic.start(i);
            let speed = travel.length() / STEP;
            if !(4.0..=u.data().road_mps() * 1.2).contains(&speed) {
                continue;
            }
            let dir = travel.normalize();
            for j in traffic.nearby_enemies(i, 18.) {
                let (a, b) = (&self.units[i], &self.units[j]);
                if !b.present()
                    || b.building.is_some()
                    || b.close.flight_ticks > 0
                    || b.close.host.crash_ready > self.tick
                {
                    continue;
                }
                let infantry = b.infantry_target();
                if !infantry && !b.can_ram() {
                    continue;
                }
                let diff = Vec2::from(b.pos) - Vec2::from(a.pos);
                let ahead = diff.dot(dir);
                let lateral = diff.dot(dir.perp());
                let radius = if infantry { 2.6 } else { 5. };
                if ahead < 0. || lateral.abs() >= radius || ahead > 15. {
                    continue;
                }
                let old = traffic.start(j) - traffic.start(i);
                if old.length_squared() <= radius * radius
                    || diff.length_squared() >= old.length_squared()
                {
                    continue;
                }
                if diff.length_squared() > radius * radius {
                    // A visible approach gives alert foot troops time to sidestep.
                    if infantry
                        && b.fighting()
                        && !b.close.engaged
                        && b.close.planting == 0
                        && self.clear_sight(a.pos, b.pos)
                    {
                        let side = if lateral < 0. { -1. } else { 1. };
                        let p = (Vec2::from(b.pos)
                            + dir.perp() * side * b.data().field_mps() * STEP)
                            .into();
                        if self.map().segment_open(b.pos, p) {
                            self.units[j].pos = p;
                        }
                    }
                    continue;
                }
                if !self.map().segment_open(a.pos, b.pos) {
                    continue;
                }
                let (driver, victim) = (a.id, b.id);
                let crash_ready = self.tick + 2 * HZ;
                self.units[i].close.host.crash_ready = crash_ready;
                self.units[j].close.host.crash_ready = crash_ready;
                self.contact_hit(
                    driver,
                    j,
                    if infantry { 7. } else { 2. },
                    if infantry { 35. } else { 8. },
                );
                if !infantry {
                    self.contact_hit(victim, i, 2., 8.);
                }
                break;
            }
        }
    }
}

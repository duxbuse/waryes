use super::*;
use Action::*;

mod flight;
pub(super) use flight::MissileWarning;
mod pickup;
mod preview;
pub use preview::DrivePreview;
pub(super) mod steering;
pub use steering::WheelRoute;
mod tow;
pub(super) mod tracked;
pub use tracked::TrackedTurn;
pub(super) mod wheels;
pub(super) use tow::DRAWBAR;
mod traffic;
pub(super) use traffic::Traffic;
pub(super) use traffic::radius as hull_radius;

const BOARDING_RANGE: f32 = 3.;

/// Fastest step that leaves enough room to brake to the requested exit
/// speed. Integrate the mean speed over this tick, including the distance
/// used by the tick that switches from acceleration to braking.
pub(super) fn drive_step(
    speed: f32,
    cap: f32,
    acceleration: f32,
    braking: f32,
    distance: f32,
    end_speed: f32,
) -> (f32, f32) {
    if acceleration <= 0. || braking <= 0. {
        return (distance.min(cap * STEP), 0.);
    }
    let half = 0.5 * braking * STEP;
    // v1² + b dt (v0 + v1) <= v_exit² + 2 b d
    let safe = (end_speed * end_speed + 2. * braking * distance - 2. * half * speed + half * half)
        .max(0.)
        .sqrt()
        - half;
    let next = cap.min(safe.max(end_speed)).clamp(
        (speed - braking * STEP).max(0.),
        speed + acceleration * STEP,
    );
    let step = (speed + next) * 0.5 * STEP;
    if speed > end_speed + braking * STEP {
        // Leave the last millimetre for the final braking tick. A
        // rounded waypoint must not consume an extra tick of speed.
        let margin = (distance * 0.5).min(0.001);
        (step.min(distance - margin), next)
    } else if step >= distance || distance < 0.002 {
        (distance, end_speed.min(next))
    } else {
        (step, next)
    }
}

/// Scale the requested direction to fit the hover drive's speed ellipse.
/// Side thrust is a third of forward speed in either gear. Reverse halves
/// only the speed along the hull. The resulting step stays on the route.
pub(super) fn hover_speed_factor(lateral: f32, reverse: bool) -> f32 {
    const SIDE_SPEED: f32 = 1. / 3.;
    let along_speed: f32 = if reverse { 0.5 } else { 1. };
    let side_sq = lateral * lateral;
    ((1. - side_sq) / along_speed.powi(2) + side_sq * SIDE_SPEED.recip().powi(2))
        .sqrt()
        .recip()
}

/// Compare time to stop at the marker at full thrust and at the strafe
/// limit. Both profiles start at the actual drive speed.
fn hover_arrival_times(
    distance: f32,
    speed: f32,
    cruise: f32,
    strafe_limit: f32,
    acceleration: f32,
    braking: f32,
) -> (f32, f32) {
    // Solve d = (peak² - speed²) / (2a) + peak² / (2b).
    let ramp = acceleration.recip() + braking.recip();
    let peak = ((2. * distance + speed * speed / acceleration) / ramp).sqrt();
    let fastest = (peak - speed) / acceleration + peak / braking;
    // Cruise to cover the area cut off the speed triangle by each limit.
    let seconds = |limit: f32| fastest + 0.5 * (peak - limit).max(0.).powi(2) * ramp / limit;
    (seconds(cruise), seconds(strafe_limit))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Evasion {
    Air(MissileWarning),
    ReverseFrom(Point),
}

impl UnitType {
    /// Ground vehicles and helicopters gain the same percentage of
    /// their base acceleration and braking rates at each crew tier.
    pub fn drive_bonus_percent(rank: u32) -> u32 {
        5 * rank.min(catalog::MAX_VETERANCY)
    }

    pub fn acceleration(&self, rank: u32) -> f32 {
        self.acceleration_mps2 * (100 + Self::drive_bonus_percent(rank)) as f32 / 100.
    }

    pub fn braking(&self, rank: u32) -> f32 {
        self.braking_mps2 * (100 + Self::drive_bonus_percent(rank)) as f32 / 100.
    }

    /// Ground crews improve their road and field speed. Aircraft cruise at rated speed.
    pub fn speed_factor(&self, rank: u32) -> f32 {
        if self.can_fly() {
            1.
        } else {
            1. + 0.2 * self.veterancy_bonus * rank as f32
        }
    }

    pub fn turn_factor(&self, rank: u32) -> f32 {
        if self.category == "AIR" {
            1.
        } else {
            1. + self.veterancy_bonus * 0.3 * rank as f32
        }
    }

    /// Maximum heading change in radians per game second.
    pub fn turn_rate(&self, rank: u32) -> f32 {
        f32::from(self.turn_deg_per_sec).to_radians() * self.turn_factor(rank)
    }

    /// Applies to morale recovery both in combat and while routing.
    pub fn recovery_factor(&self, rank: u32) -> f32 {
        1. + self.veterancy_bonus * rank as f32
    }
}

impl Travel {
    pub(super) fn order_at(self, p: Point) -> Action {
        match self {
            Self::Normal => Move(p),
            Self::Fast => Fast(p),
            Self::Reverse => Reverse(p),
        }
    }
}

impl Action {
    /// These orders can follow an existing route. Stop always acts immediately.
    pub fn queueable(self) -> bool {
        self.waypoint().is_some()
            || matches!(
                self,
                Attack(_)
                    | AttackGround(_)
                    | AttackBuilding(_)
                    | SmokeShell(_)
                    | Unload
                    | Ungarrison
                    | Face(_)
                    | Garrison(_)
                    | Mount(_)
                    | Resupply(_)
                    | Refill
            )
    }

    fn waypoint(self) -> Option<Point> {
        match self {
            Move(p) | Fast(p) | Reverse(p) | UnloadAt(p) => Some(p),
            _ => None,
        }
    }

    fn at(self, p: Point) -> Self {
        match self {
            Reposition(_) => Reposition(p),
            Move(_) => Move(p),
            Fast(_) => Fast(p),
            UnloadAt(_) => UnloadAt(p),
            Reverse(_) => Reverse(p),
            _ => self,
        }
    }
}

impl Unit {
    /// Whether a player can start a move before choosing its destination.
    pub fn can_take_waypoint(&self) -> bool {
        self.data().speed > 0.
            && self.present()
            && !self.routing
            && !self.returning
            && self.building.is_none()
    }

    /// A specific building must still have space for the unit's team.
    pub fn can_enter_building(&self) -> bool {
        self.can_take_waypoint() && self.on_foot()
    }

    pub fn firing_position(&self, queued: bool) -> Point {
        if queued && let Some(p) = self.orders.iter().rev().find_map(|a| a.waypoint()) {
            return p;
        }
        self.pos
    }

    fn can_append(&self, action: Action) -> bool {
        // A passenger cannot act until unloaded. Stationed troops can
        // still fire, but must leave cover before any further movement.
        self.orders.len() < MAX_ORDERS
            && self
                .orders
                .iter()
                .enumerate()
                .all(|(i, order)| match order {
                    Mount(_) if self.data().towed() => match self.orders.get(i + 1) {
                        None => matches!(action, Fast(_)),
                        // Fast unhitches at the destination. A supply stop and
                        // its follow-up orders belong to the deployed crew.
                        Some(Fast(_)) => {
                            matches!(action, AttackGround(_) | Resupply(_))
                                || self.orders[i + 2..]
                                    .iter()
                                    .any(|a| matches!(a, Resupply(_)))
                        }
                        _ => false,
                    },
                    Mount(_) => false,
                    DigIn | Garrison(_) => {
                        matches!(
                            action,
                            Attack(_) | AttackBuilding(_) | AttackGround(_) | SmokeShell(_)
                        )
                    }
                    _ => true,
                })
    }

    fn clear_route(&mut self) {
        self.hover_station = None;
        self.wheel_route = None;
        self.tracked_turn = None;
        self.close.planting = 0;
        self.defense_heading = None;
        self.path.clear();
        self.movement_residual = [0.; 2];
        self.orders.clear();
        self.battery.end_mission();
        self.returning = false;
        self.elapsed = 0;
    }

    pub(super) fn stop(&mut self) {
        self.clear_route();
        self.clear_aim();
        self.drive_speed = 0.;
        self.braking = false;
    }

    pub(super) fn brake(&mut self, map: &maps::Map, traffic: &Traffic) {
        let next = (self.drive_speed - self.data().braking(self.veterancy) * STEP).max(0.);
        let step = (self.drive_speed + next) * (0.5 * STEP);
        let delta = glam::Vec2::from_angle(self.drive_bearing) * step;
        let point = (glam::Vec2::from(self.pos) + delta).to_array();
        if (self.airborne() && point.iter().all(|n| n.abs() <= map.size * 0.5))
            || !self.airborne()
                && map.segment_open(self.pos, point)
                && traffic.clear_step(self, point)
        {
            self.drive_speed = next;
            self.pos = point;
            self.after_move();
        } else {
            // Collision avoidance always takes precedence over rolling out.
            self.drive_speed = 0.;
        }
        self.braking = self.drive_speed > 0.;
    }

    fn route_to(&self, map: &maps::Map, to: Point) -> Vec<Point> {
        let fast = matches!(
            self.orders.first(),
            Some(Fast(_) | UnloadAt(_) | Sell | Pickup(_))
        );
        self.route_from(map, self.pos, to, fast)
    }

    fn route_from(&self, map: &maps::Map, from: Point, to: Point, fast: bool) -> Vec<Point> {
        let data = self.data();
        if self.can_fly() {
            vec![to]
        } else if fast && data.speed > 0. {
            map.route_with_field_cost(from, to, data.road / data.speed)
        } else {
            map.route(from, to, false)
        }
    }

    // Foot squads, walkers and hovering units can step or strafe while
    // maintaining their facing. A rolling chassis needs to steer its rear.
    pub(super) fn can_strafe(&self) -> bool {
        let data = self.data();
        data.hovers()
            || self.on_foot()
            || data.id.contains("_walker")
            || data.id.starts_with("vanguard_exo_armor")
            || data.towed()
    }

    #[cfg(test)]
    pub(super) fn move_tick(&mut self, map: &maps::Map, reverse: bool) {
        self.drive(map, reverse, &Traffic::default());
    }

    pub(super) fn drive(&mut self, map: &maps::Map, reverse: bool, traffic: &Traffic) {
        let Some(&next) = self.path.first() else {
            return;
        };
        let data = self.data();
        if self.landing_ticks > 0 {
            self.landing_ticks -= 1;
            return;
        }
        if self.plane() {
            self.fly(map.size, Some(next), reverse);
            return;
        }
        if self.pos != next && self.pack() {
            return;
        }
        let braking = data.braking(self.veterancy);
        let distance = distance(self.pos, next);
        if distance < 0.002
            && !data.wheeled()
            && self.drive_speed <= braking * STEP
            && (self.airborne()
                || map.segment_open(self.pos, next) && traffic.clear_step(self, next))
        {
            self.pos = next;
            self.path.remove(0);
            self.tracked_turn = None;
            self.movement_residual = [0.; 2];
            self.drive_speed = 0.;
            return;
        }
        let stride = if self.airborne() {
            // Cruise is the airframe's rated speed at every crew rank.
            data.road_mps() * STEP
        } else {
            let pace = if map.paved(self.pos) {
                data.road_mps()
            } else {
                data.field_mps()
            };
            pace * STEP * data.speed_factor(self.veterancy)
        };
        if data.wheeled() {
            self.drive_wheels(
                map,
                traffic,
                next,
                reverse,
                stride,
                self.arrival_heading(next),
            );
            return;
        }
        let nose = self.heading;
        let direction = glam::Vec2::from(next) - glam::Vec2::from(self.pos);
        let hover_step = |direction: glam::Vec2| {
            let lateral = glam::Vec2::from_angle(nose).perp_dot(direction);
            stride * hover_speed_factor(lateral, reverse)
        };
        let cap = if data.hovers() {
            hover_step(direction.normalize_or_zero())
        } else if reverse {
            stride * 0.5
        } else {
            stride
        };
        let finish = self.arrival_heading(next);
        if data.tracked() && self.follow_turn(map, traffic, next, reverse, finish, cap / STEP) {
            return;
        }
        let acceleration = data.acceleration(self.veterancy);
        let exit = self.through_speed(next, cap / STEP);
        let (step, mut speed) = drive_step(
            self.drive_speed,
            cap / STEP,
            acceleration,
            braking,
            distance,
            exit,
        );
        // Near the map edge each f32 addition rounds to a few millimetres.
        // Carry that error into the next tick on the checked segment.
        let delta = if distance > step {
            [0, 1].map(|i| (next[i] - self.pos[i]) * step / distance + self.movement_residual[i])
        } else {
            [0.; 2]
        };
        let p = if distance > step {
            [0, 1].map(|i| self.pos[i] + delta[i])
        } else {
            next
        };
        let (mut point, passing) = if self.airborne() || distance == 0. {
            (p, None)
        } else {
            match traffic.steer(self, map, next, p) {
                traffic::Step::Direct => (p, None),
                traffic::Step::Pass { point, axis } if data.hovers() => {
                    // A passing tangent can be more sideways than the route.
                    let cap = hover_step(axis);
                    let step = glam::Vec2::from(self.pos).move_towards(point.into(), cap);
                    speed = speed.min(cap / STEP);
                    if !traffic.clear_step(self, step.into()) {
                        return;
                    }
                    (step.into(), Some(axis))
                }
                traffic::Step::Pass { point, axis } => (point, Some(axis)),
                traffic::Step::Wait => {
                    self.drive_speed = 0.;
                    return;
                }
                traffic::Step::Arrived => {
                    self.path.remove(0);
                    self.movement_residual = [0.; 2];
                    self.drive_speed = 0.;
                    return;
                }
            }
        };
        let backing = reverse && !self.can_strafe();
        if (!reverse || backing || finish.is_some()) && distance > 0. {
            let travel = passing.unwrap_or(direction);
            let mut angle = if backing { -travel } else { travel }.to_angle();
            if let Some(final_heading) = finish
                && self.can_strafe()
            {
                if !data.hovers() {
                    angle = final_heading;
                } else {
                    if reverse {
                        angle += PI;
                    }
                    // Include the rounding error carried into the next step
                    // so the estimated arrival tick stays stable.
                    let left = (direction - glam::Vec2::from(self.movement_residual)).length();
                    let cruise = stride / STEP * if reverse { 0.5 } else { 1. };
                    let yaw = ((final_heading - nose + PI).rem_euclid(2. * PI) - PI).abs();
                    // Holding the nose allows the current diagonal speed.
                    // While turning to the requested heading, even the most
                    // sideways part of the turn supports full side thrust.
                    let limit = if yaw < 1e-5 {
                        passing.map_or(cap, hover_step) / STEP
                    } else {
                        stride / 3. / STEP
                    };
                    let (arrival, strafe) = hover_arrival_times(
                        left,
                        self.drive_speed,
                        cruise,
                        limit,
                        acceleration,
                        braking,
                    );
                    // A turn away costs one tick now and one to undo. Allow
                    // for a partial turn on routes too short to line up fully.
                    let turn_time = yaw / data.turn_rate(self.veterancy);
                    let strafe_is_as_fast = self.drive_speed <= limit + 1e-5
                        && (strafe / STEP).ceil() <= (arrival / STEP).ceil();
                    if strafe_is_as_fast || arrival <= turn_time + 2. * STEP {
                        angle = final_heading;
                    }
                }
            }
            let mut turn = (angle - self.heading + PI).rem_euclid(2. * PI) - PI;
            if data.hovers() && finish.is_some() && speed * STEP > stride / 3. + 1e-6 {
                // Invert the thrust ellipse. When turning across a fast
                // approach, brake enough to support the next tick's yaw.
                let along = if reverse { 4. } else { 1. };
                let limit = (((stride / (speed * STEP)).powi(2) - along) / (9. - along))
                    .clamp(0., 1.)
                    .sqrt()
                    .asin();
                let offset = (nose - travel.to_angle() + PI / 2.).rem_euclid(PI) - PI / 2.;
                turn = turn.clamp((-limit - offset).min(0.), (limit - offset).max(0.));
            }
            let heading = self.heading;
            let aligned = self.turn_hull(heading, turn);
            if aligned || passing.is_some() {
                self.tracked_turn = None;
            }
            // Tracks drive along the hull axis. A waypoint on the flank
            // calls for a pivot first, including when backing into it.
            if data.tracked() && !aligned {
                self.movement_residual = [0.; 2];
                if passing.is_none() || turn.abs() > 5_f32.to_radians() || distance < step * 2. {
                    self.drive_speed = 0.;
                    return;
                }
                let axis = glam::Vec2::from_angle(self.heading);
                let along = if backing { -step } else { step };
                point = (glam::Vec2::from(self.pos) + axis * along).into();
                if !traffic.clear_step(self, point) || !map.segment_open(self.pos, point) {
                    self.tracked_turn = None;
                    self.drive_speed = 0.;
                    return;
                }
            }
        }
        // Sweep even the last short hop. A fast tick may span a trunk.
        if !self.airborne() && !map.segment_open(self.pos, point) {
            self.drive_speed = 0.;
            self.movement_residual = [0.; 2];
            self.path = self.route_to(map, *self.path.last().unwrap());
            return;
        }
        self.movement_residual = if point == p && point != next {
            [0, 1].map(|i| delta[i] - (point[i] - self.pos[i]))
        } else {
            [0.; 2]
        };
        // A rounded final step can already equal the waypoint while
        // there is still a fraction of one tick of braking left.
        self.drive_speed = if point == next {
            speed.min(exit).max(self.drive_speed - braking * STEP)
        } else {
            speed
        };
        if self.pos != point {
            self.drive_bearing = (point[1] - self.pos[1]).atan2(point[0] - self.pos[0]);
            self.after_move();
        }
        self.pos = point;
        if point == next && self.drive_speed <= exit {
            self.path.remove(0);
        }
    }

    pub(super) fn through_speed(&self, next: Point, cap: f32) -> f32 {
        let following = self.path.get(1).copied().or(match self.orders.as_slice() {
            [Move(_) | Fast(_), Move(p) | Fast(p), ..] | [Reverse(_), Reverse(p), ..] => Some(*p),
            _ => None,
        });
        let Some(goal) = following else {
            return 0.;
        };
        let incoming = glam::Vec2::from(next) - glam::Vec2::from(self.pos);
        let outgoing = glam::Vec2::from(goal) - glam::Vec2::from(next);
        if incoming
            .normalize_or_zero()
            .dot(outgoing.normalize_or_zero())
            < 0.999
        {
            return 0.;
        }
        cap.min((2. * self.data().braking(self.veterancy) * outgoing.length()).sqrt())
    }
}

impl State {
    /// A remote order must not reveal a hidden occupant. Check all occupants
    /// at the door, even if no friendly observer can see inside.
    pub fn available_building(&self, b: usize, team: usize) -> bool {
        let Some(site) = self.building(b) else {
            return false;
        };
        let mut slots = site.capacity;
        for u in self
            .units
            .iter()
            .filter(|u| u.alive() && u.building == Some(b))
        {
            if u.team != team && !self.visible(u) {
                continue;
            }
            if u.team != team || slots <= 1 {
                return false;
            }
            slots -= 1;
        }
        site.hp > 0. && self.known_site(team, b)
    }

    pub(super) fn passengers(&self, id: u32) -> usize {
        self.units.iter().filter(|u| u.mounted == Some(id)).count()
    }

    /// Per-unit eligibility in this snapshot. Dispatch also checks ownership,
    /// deployment refunds, queue limits and the chosen ground destination.
    pub fn may_order(&self, u: &Unit, action: Action) -> bool {
        self.may_order_in_plan(u, action, false)
    }

    /// Project the gun at the end of a plan containing a supply stop.
    /// This is only a preview. Actual stock and range are checked again
    /// when the crew reaches the source and when it fires.
    pub fn after_resupply(&self, u: &Unit, queued: bool) -> Option<Unit> {
        if !queued || !u.orders.iter().any(|a| matches!(a, Resupply(_))) {
            return None;
        }
        let mut crew = u.clone();
        crew.orders.clear();
        crew.elapsed = 0;
        for &order in &u.orders {
            if let Some(pos) = order.waypoint() {
                crew.pos = pos;
            } else if let Resupply(id) = order
                && let Some(j) = self.index(id)
            {
                let other = &self.units[j];
                if let Some((source, _)) = crew.supply_pair(other)
                    && source.id == other.id
                    && source.supply_points > 0
                {
                    if let Some(pos) = self.supply_destination(&crew, other) {
                        crew.pos = pos;
                    }
                    crew.repair_and_rearm(other.supply_points);
                }
            }
        }
        Some(crew)
    }

    // Entering a targeting mode has no aim point yet. Using the unit's
    // own position here would disable every indirect weapon.
    pub fn can_select_fire(&self, u: &Unit, smoke: bool) -> bool {
        if self.phase != Phase::Playing || !u.present() || u.train() || u.routing || u.returning {
            return false;
        }
        if smoke {
            return u
                .data()
                .weapons
                .iter()
                .zip(&u.ammo)
                .any(|(w, &n)| n > 0 && w.smoke.is_some());
        }
        if u.is_battery() {
            u.ammo.first().is_some_and(|&n| n > 0)
        } else {
            u.has_weapon_for(combat::TargetClass::Ground) || self.unloading_shooter(u).is_some()
        }
    }

    /// A queued Q can follow a pickup, even while the carrier is empty.
    pub fn can_queue_unload(&self, u: &Unit) -> bool {
        if self.phase != Phase::Playing || !u.can_take_waypoint() {
            return false;
        }
        if matches!(u.orders.last(), Some(Mount(_))) {
            return self.formation_mover(u.id, true).is_some();
        }
        if u.data().capacity == 0
            || (self.passengers(u.id) == 0 && !u.orders.iter().any(|a| matches!(a, Pickup(_))))
        {
            return false;
        }
        let end = u
            .orders
            .iter()
            .rev()
            .find_map(|a| a.waypoint())
            .unwrap_or(u.pos);
        self.map().walkable(end)
    }

    /// Preview and dispatch agree on who will shoot after a drop. Never
    /// issue orders to passengers belonging to another commander.
    pub fn unloading_shooter(&self, carrier: &Unit) -> Option<&Unit> {
        if carrier.data().capacity == 0 || !carrier.can_take_waypoint() {
            return None;
        }
        let drop = carrier
            .orders
            .iter()
            .rev()
            .find(|a| !matches!(a, FireAfterUnload(_) | Face(_)))?;
        if !matches!(drop, Unload | UnloadAt(_) | Fast(_)) {
            return None;
        }
        self.units.iter().find(|u| {
            u.owner == carrier.owner
                && u.alive()
                && (u.mounted == Some(carrier.id)
                    || carrier.orders.contains(&Pickup(u.id))
                        && u.orders.contains(&Mount(carrier.id)))
                && (!matches!(drop, Fast(_)) || u.data().towed())
                && u.has_weapon_for(combat::TargetClass::Ground)
        })
    }

    pub fn may_order_in_plan(&self, u: &Unit, action: Action, queue: bool) -> bool {
        if u.train() {
            return false;
        }
        if matches!(action, AutoSmoke(_)) {
            return u.present() && u.has_launcher();
        }
        if matches!(action, AutoEvade(_)) {
            return u.present() && u.can_fly();
        }
        if action == Flares {
            return self.phase == Phase::Playing
                && u.present()
                && u.airborne()
                && u.auto_evade_disabled
                && !u.flares_spent;
        }
        if let Face(facing) = action {
            return u.can_take_waypoint()
                && !u.plane()
                && match facing {
                    Facing::Heading(angle) => angle.is_finite(),
                    Facing::Towards(p) => p
                        .iter()
                        .all(|x| x.is_finite() && x.abs() <= self.map().size * 0.5),
                };
        }
        if let Reposition(p) = action {
            return self.phase == Phase::Lobby
                && u.present()
                && self.deployable(u.owner, u.card, p);
        }
        if let UnloadAt(p) = action
            && (u.data().capacity == 0
                || !self.map().walkable(p)
                || !(self.passengers(u.id) > 0
                    || queue && u.orders.iter().any(|a| matches!(a, Pickup(_)))))
        {
            return false;
        }
        if let Some(p) = action.waypoint() {
            return u.can_take_waypoint()
                && p.iter()
                    .all(|x| x.is_finite() && x.abs() <= self.map().size * 0.5)
                && (u.can_fly() || self.map().walkable(p));
        }
        if u.evacuating() {
            return false;
        }
        if action == Evacuate {
            return self.phase == Phase::Playing && u.present() && u.plane();
        }
        if !u.present() || u.routing || u.returning && action != Stop {
            return false;
        }
        if self.phase != Phase::Playing
            && !matches!(action, Stop | ReturnFire(_) | Garrison(_) | Mount(_))
        {
            return false;
        }
        // Replacing an exit leaves the squad in cover. Only a queued
        // attack after that exit can rely on moving into range.
        let plan = self.after_resupply(
            u,
            queue
                && matches!(
                    action,
                    Attack(_) | AttackGround(_) | AttackBuilding(_) | SmokeShell(_)
                ),
        );
        let u = plan.as_ref().unwrap_or(u);
        let origin = u.firing_position(queue);
        let can_attack = |class, pos, looking_up: bool| {
            if u.building.is_none() || queue && u.orders.first() == Some(&Ungarrison) {
                return u.can_approach(class, distance(origin, pos));
            }
            u.can_reach(class, distance(u.pos, pos))
                && (looking_up || u.indirect() || self.clear_sight(u.pos, pos))
        };
        match action {
            FaceDefense(angle) => angle.is_finite() && u.orders.first() == Some(&DigIn),
            SmokeShell(p) => self.valid_smoke_point(p) && u.smoke_mount_from(origin, p).is_some(),
            SmokeGrenade(p) => {
                self.valid_smoke_point(p)
                    && u.has_grenade()
                    && !u.smoke_spent
                    && distance(u.pos, p) <= GRENADE_RANGE
            }
            HullSmoke => u.has_launcher() && !u.smoke_spent,
            CounterBattery(_) => u.can_counter_battery(),
            AutoRefill(_) => u.data().mobile_supply(),
            AttackGround(p) => {
                p.iter()
                    .all(|v| v.is_finite() && v.abs() <= self.map().size * 0.5)
                    && if u.is_battery() {
                        u.ammo.first().is_some_and(|&n| n > 0)
                            && distance(origin, p) >= u.data().weapons[0].minimum_range()
                            && (u.building.is_none()
                                || queue && u.orders.first() == Some(&Ungarrison)
                                || distance(u.pos, p) <= u.data().weapons[0].range)
                    } else {
                        can_attack(combat::TargetClass::Ground, p, false)
                    }
            }
            Attack(id) => self.index(id).is_some_and(|i| {
                let target = &self.units[i];
                target.team != u.team
                    && (can_attack(target.target_class(), target.pos, u.looks_up_at(target))
                        || u.building.is_none()
                            && u.data().melee()
                            && (target.infantry_target()
                                || target.vehicle_target() && u.sticky_ammo() > 0))
                    && self.visible(target)
            }),
            AttackBuilding(id) => self.building(id).is_some_and(|site| {
                site.hp > 0.
                    && self.known_site(u.team, id)
                    && can_attack(combat::TargetClass::Ground, site.pos, false)
            }),
            Garrison(b) => {
                u.can_enter_building()
                    && (self.available_building(b, u.team) || self.roof_entry(u, b))
            }
            Ungarrison => u.building.is_some(),
            Refill => {
                u.can_take_waypoint()
                    && u.data().mobile_supply()
                    && (u.supply_points < u.data().supply_capacity
                        || queue && u.orders.iter().any(|a| matches!(a, Resupply(_))))
                    && self.nearest_fob(u).is_some()
            }
            Resupply(id) => self.index(id).is_some_and(|j| {
                u.supply_pair(&self.units[j]).is_some_and(|(source, _)| {
                    source.supply_points > 0 || queue && source.id == u.id && self.plans_refill(u)
                })
            }),
            Mount(id) => {
                u.can_board()
                    && u.building.is_none()
                    && self.index(id).is_some_and(|i| {
                        let carrier = &self.units[i];
                        carrier.team == u.team
                            && carrier.present()
                            && !carrier.returning
                            && (!u.data().towed() || self.hitch_available(u, carrier))
                            && self.passengers(id) < carrier.data().capacity as usize
                    })
            }
            Unload if queue => self.can_queue_unload(u),
            Unload => self.passengers(u.id) > 0 && self.map().walkable(u.pos),
            FireAfterUnload(p) => {
                queue
                    && p.iter()
                        .all(|v| v.is_finite() && v.abs() <= self.map().size * 0.5)
                    && self.unloading_shooter(u).is_some_and(|crew| {
                        !crew.is_battery()
                            || distance(origin, p) >= crew.data().weapons[0].minimum_range()
                    })
            }
            DigIn => u.data().category == "INF" && u.on_foot() && u.building.is_none(),
            Sell => {
                u.data().capacity > 0 && u.data().weapons.is_empty() && self.passengers(u.id) == 0
            }
            Stop | ReturnFire(_) => true,
            _ => false,
        }
    }

    /// A queued drag after boarding belongs to the vehicle. Use the same
    /// vehicle for the preview and the host, even if pickup finishes in transit.
    pub fn formation_mover(&self, id: u32, queue: bool) -> Option<&Unit> {
        let u = &self.units[self.index(id)?];
        if queue {
            let carrier = u.mounted.or_else(|| match u.orders.last() {
                Some(Mount(id)) => Some(*id),
                _ => None,
            });
            if let Some(id) = carrier {
                let vehicle = &self.units[self.index(id)?];
                return (vehicle.owner == u.owner
                    && (u.mounted.is_some() || matches!(vehicle.orders.first(), Some(Pickup(_)))))
                .then_some(vehicle);
            }
        }
        Some(u)
    }

    pub(super) fn move_facing(
        &mut self,
        owner: usize,
        id: u32,
        movement: Travel,
        dest: Point,
        facing: Facing,
        queue: bool,
    ) -> bool {
        let Some(i) = self
            .formation_mover(id, queue)
            .and_then(|u| self.index(u.id))
        else {
            return false;
        };
        let u = &self.units[i];
        let id = u.id;
        let face = Face(facing);
        // A fast move can insert a hitch ahead of the waypoint. Reserve
        // room for it before modifying either the gun or its transport.
        let hitch = movement == Travel::Fast
            && u.data().towed()
            && !matches!(u.orders.last(), Some(Mount(_)));
        if !dest
            .iter()
            .all(|x| x.is_finite() && x.abs() <= self.map().size * 0.5)
            || !self.may_order(u, face)
            || queue && u.orders.len() + 2 + usize::from(hitch) > MAX_ORDERS
            || !self.command(owner, &[id], movement.order_at(dest), queue)
        {
            return false;
        }
        self.units[i].orders.push(face);
        true
    }

    pub(super) fn drawn_formation_count(
        &mut self,
        owner: usize,
        movement: Travel,
        slots: &[(u32, Point)],
        queue: bool,
    ) -> usize {
        if slots.is_empty() || slots.len() > self.units.len() {
            return 0;
        }
        let mut seen = std::collections::HashSet::new();
        for &(id, dest) in slots {
            if !seen.insert(id)
                || !dest
                    .iter()
                    .all(|x| x.is_finite() && x.abs() <= self.map().size * 0.5)
                || self.index(id).is_none_or(|i| {
                    self.units[i].owner != owner || self.units[i].team != self.side(owner)
                })
            {
                return 0;
            }
        }
        let mut accepted = 0;
        seen.clear();
        for &(id, dest) in slots {
            if let Some(u) = self.formation_mover(id, queue)
                && seen.insert(u.id)
            {
                accepted += self.command_count(owner, &[u.id], movement.order_at(dest), queue);
            }
        }
        accepted
    }

    pub(super) fn command(
        &mut self,
        owner: usize,
        ids: &[u32],
        action: Action,
        queue: bool,
    ) -> bool {
        self.command_count(owner, ids, action, queue) > 0
    }

    pub(super) fn command_count(
        &mut self,
        owner: usize,
        ids: &[u32],
        action: Action,
        queue: bool,
    ) -> usize {
        if let AutoEvade(enabled) = action
            && self.ready_flight(owner, ids)
        {
            for plane in &mut self.hangar {
                if plane.owner == owner && ids.contains(&plane.id) {
                    plane.crew.auto_evade_disabled = !enabled;
                }
            }
            return ids.len();
        }
        let Some(indices) = self.command_indices(owner, ids) else {
            return 0;
        };
        if matches!(action, FireAfterUnload(_)) {
            return 0;
        }
        if let Mount(clicked) = action
            && indices
                .iter()
                .any(|&i| self.units[i].id == clicked && self.units[i].data().capacity > 0)
        {
            return self.group_pickup(owner, indices, queue);
        }
        // A squad can plan both the drop and its next target before pickup.
        // The carrier owns the plan until it actually unloads the crew.
        if queue && matches!(action, Unload | UnloadAt(_) | AttackGround(_)) {
            let mut direct = Vec::new();
            let mut carriers = Vec::new();
            for i in indices {
                let u = &self.units[i];
                if action == Unload && u.building.is_some() {
                    direct.push(i);
                    continue;
                }
                let Some(j) = self
                    .formation_mover(u.id, true)
                    .and_then(|actor| self.index(actor.id))
                else {
                    continue;
                };
                if matches!(action, AttackGround(_))
                    && self.unloading_shooter(&self.units[j]).is_none()
                {
                    direct.push(i);
                } else if !carriers.contains(&j) {
                    carriers.push(j);
                }
            }
            let (own, drop) = match action {
                AttackGround(p) => (action, FireAfterUnload(p)),
                _ => (Ungarrison, action),
            };
            return self.command_units(owner, direct, own, true)
                + self.command_units(owner, carriers, drop, true);
        }
        self.command_units(owner, indices, action, queue)
    }

    pub(super) fn toggle_fire_count(&mut self, owner: usize, ids: &[u32]) -> usize {
        let Some(indices) = self.command_indices(owner, ids) else {
            return 0;
        };
        // Decide on the host so two rapid presses work between snapshots.
        let hold = indices.iter().any(|&i| {
            let u = &self.units[i];
            !u.return_fire && self.may_order(u, ReturnFire(true))
        });
        self.command_units(owner, indices, ReturnFire(hold), false)
    }

    /// Reject a stale or foreign selection before either half can act.
    /// Resolve both halves against the same pre-order state.
    pub(super) fn split_command_count(
        &mut self,
        owner: usize,
        ids: &[u32],
        test: fn(&Unit) -> bool,
        yes: Action,
        no: Action,
    ) -> usize {
        let Some(indices) = self.command_indices(owner, ids) else {
            return 0;
        };
        let (first, second) = indices.into_iter().partition(|&i| test(&self.units[i]));
        self.command_units(owner, first, yes, false) + self.command_units(owner, second, no, false)
    }

    fn command_indices(&self, owner: usize, ids: &[u32]) -> Option<Vec<usize>> {
        if ids.is_empty() || ids.len() > self.units.len() {
            return None;
        }
        let mut indices = Vec::with_capacity(ids.len());
        for &id in ids {
            let i = self.index(id)?;
            let u = &self.units[i];
            if u.owner != owner || u.team != self.side(owner) || indices.contains(&i) {
                return None;
            }
            indices.push(i);
        }
        Some(indices)
    }

    fn command_units(
        &mut self,
        owner: usize,
        mut indices: Vec<usize>,
        action: Action,
        queue: bool,
    ) -> usize {
        let queue = queue && (action.queueable() || matches!(action, FireAfterUnload(_)));
        if action == Sell && self.phase == Phase::Lobby {
            return if self.refund_deployment(owner, &indices) {
                indices.len()
            } else {
                0
            };
        }
        // Resolve blocked endpoints on the host for local and network moves.
        // An air-only order can still target open water or an obstacle.
        let action = match action.waypoint() {
            Some(p) if indices.iter().any(|&i| !self.units[i].can_fly()) => self
                .map()
                .nearby_ground(p)
                .map_or(action, |dest| action.at(dest)),
            _ => action,
        };
        // Check ownership of the entire selection before changing orders. A
        // mixed friendly group may include units that cannot perform a task.
        indices.retain(|&i| {
            let u = &self.units[i];
            self.may_order_in_plan(u, action, queue) && (!queue || u.can_append(action))
        });
        if indices.is_empty() {
            return 0;
        }
        // Reserve before assigning formation slots. A gun and its truck
        // share one destination, even if both are selected.
        let mut tows = Vec::new();
        if matches!(action, Fast(_)) {
            for &i in &indices {
                if self.units[i].data().towed()
                    && let Some(truck) = self.reserve_tow(i, queue)
                {
                    tows.push((i, truck));
                }
            }
            indices.retain(|&i| !tows.iter().any(|&(_, id)| id == self.units[i].id));
        }
        let mut spots = match action {
            Reposition(p) => Some(p),
            _ => action.waypoint(),
        }
        .map(|p| self.point_slots(p, &indices, matches!(action, Reposition(_))))
        .unwrap_or_default();
        if spots.len() > 2 {
            // Keep the lead unit on the click, including at gates and flags.
            assign_flanks(
                indices[1..].iter().map(|&i| &self.units[i]),
                &mut spots[1..],
                queue,
            );
        }
        let mut spots = spots.into_iter();
        let size = self.map().size;
        let mut accepted = indices.len();
        let mut supply_arrivals = Vec::new();
        for i in indices {
            let action = spots.next().map_or(action, |p| action.at(p));
            // The previous assignment can have reserved the only drawbar.
            if matches!(action, Reposition(_) | Mount(_)) && !self.may_order(&self.units[i], action)
            {
                accepted -= 1;
                continue;
            }
            let u = &mut self.units[i];
            match action {
                FaceDefense(angle) => u.defense_heading = Some(angle.rem_euclid(2. * PI)),
                Reposition(p) => {
                    let Some(p) = self.reposition_spot(&self.units[i], p) else {
                        accepted -= 1;
                        continue;
                    };
                    let u = &mut self.units[i];
                    let id = u.id;
                    u.stop();
                    u.pos = p;
                    for k in 0..self.units.len() {
                        if self.units[k].mounted == Some(id) {
                            self.follow_carrier(k, i);
                        }
                    }
                }
                SmokeGrenade(p) => self.deploy_smoke(i, Some(p)),
                HullSmoke => self.deploy_smoke(i, None),
                Flares => self.deploy_flares(i, self.tick),
                AutoSmoke(enabled) => u.auto_smoke_disabled = !enabled,
                AutoEvade(enabled) => u.auto_evade_disabled = !enabled,
                Stop => {
                    let speed = u.drive_speed;
                    u.stop();
                    u.drive_speed = speed;
                    u.braking = speed > 0.;
                }
                // A repeated group order starts the remaining squads without
                // erasing work or attacks already queued behind the dig.
                DigIn if u.orders.first() == Some(&DigIn) => {}
                Evacuate => u.evacuate(size),
                AutoRefill(value) => u.auto_refill = value,
                CounterBattery(value) => {
                    if u.battery.counter_battery != value {
                        u.battery.counter_battery = value;
                        u.battery.answered.clear();
                        u.scan = 0;
                        if u.battery.automatic {
                            self.next_order(i);
                        } else if u.orders.is_empty() {
                            u.clear_aim();
                        }
                    }
                }
                ReturnFire(value) => {
                    u.return_fire = value;
                    u.retaliate = None;
                }
                Unload if !queue => {
                    if self.unload(i, false) {
                        self.units[i].stop();
                    } else {
                        accepted -= 1;
                    }
                }
                _ => {
                    // A direct fast move already replaced the gun's plan
                    // with Mount. Keep it ahead of the destination.
                    if !queue && !tows.iter().any(|&(gun, _)| gun == i) {
                        let speed = u.drive_speed;
                        // Redirecting a march needn't restart an active lock.
                        if action.waypoint().is_some() && u.target.is_some() {
                            u.clear_route();
                        } else {
                            u.stop();
                        }
                        u.drive_speed = speed;
                        u.braking = speed > 0.
                            && action.waypoint().is_none_or(|dest| {
                                let offset = glam::Vec2::from(dest) - glam::Vec2::from(u.pos);
                                let progress = glam::Vec2::from_angle(u.drive_bearing)
                                    .dot(offset.normalize_or_zero());
                                if offset.length()
                                    < speed.powi(2) / (2. * u.data().braking(u.veterancy))
                                {
                                    true
                                } else if u.data().wheeled() {
                                    (u.heading - u.drive_bearing).cos().is_sign_negative()
                                        != matches!(action, Reverse(_))
                                } else {
                                    progress < if u.data().tracked() { 0.999 } else { 0. }
                                }
                            });
                    }
                    u.orders.push(action);
                    if u.orders.len() == 1 {
                        if matches!(action, Resupply(_)) {
                            supply_arrivals.push(i);
                        } else {
                            self.plan(i);
                        }
                    }
                }
            }
        }
        // All recipients must see the rest of the group before reserving
        // positions. Fill the inner spaces with the nearest arrivals first.
        if let Resupply(id) = action
            && let Some(j) = self.index(id)
        {
            let center = self.units[j].pos;
            supply_arrivals.sort_unstable_by_key(|&i| {
                let u = &self.units[i];
                (distance(u.pos, center).to_bits(), u.id)
            });
            for i in supply_arrivals {
                self.plan(i);
            }
        }
        if let Mount(id) = action
            && let Some(j) = self.index(id)
        {
            self.request_pickup(j, owner, queue);
        }
        accepted
    }

    /// Arrange a drawn line before submitting its explicit unit-to-slot pairs.
    /// A receiving host always honours the submitted pairs, even after latency.
    pub fn align_line(&self, slots: &mut [(u32, Point)], queue: bool) {
        if slots.len() < 2 {
            return;
        }
        let mut points: Vec<_> = slots.iter().map(|s| s.1).collect();
        let units = slots
            .iter()
            .filter_map(|&(id, _)| self.index(id).map(|i| &self.units[i]));
        assign_flanks(units, &mut points, queue);
        for (slot, point) in slots.iter_mut().zip(points) {
            slot.1 = point;
        }
    }

    fn point_slots(&self, center: Point, indices: &[usize], deployment: bool) -> Vec<Point> {
        if indices.len() <= 1 {
            return vec![center];
        }
        let spacing = indices
            .iter()
            .map(|&i| &self.units[i])
            .filter(|u| !u.can_fly())
            .map(traffic::formation_spacing)
            .reduce(f32::max);
        match spacing {
            None => self.group_slots(center, indices.len(), true, None),
            Some(_) if deployment => self.formation(center, indices.len()),
            Some(pitch) => self.group_slots(center, indices.len(), false, Some(pitch)),
        }
    }

    /// Keep wide spacing for initial deployment and separate CPU groups on a flag.
    pub(super) fn formation(&self, center: Point, count: usize) -> Vec<Point> {
        self.group_slots(center, count, false, None)
    }

    fn group_slots(
        &self,
        center: Point,
        count: usize,
        air_only: bool,
        clearance: Option<f32>,
    ) -> Vec<Point> {
        if count <= 1 {
            return vec![center];
        }
        let map = self.map();
        let zone = map.zones.iter().find(|z| inside(center, z.pos, z.size));
        let mut spots = vec![center];
        // A ground move starts at hull clearance and cannot compress further.
        // Wider formations can shrink to fit a narrow crossing or flag.
        let pitches: &[f32] = if let Some(pitch) = clearance {
            &[pitch]
        } else {
            &[1., 0.5, 0.25, 0.125, 0.0625].map(|scale| (map.size * 0.016).min(230.) * scale)
        };
        for &pitch in pitches {
            for layer in 1..=8 {
                for slot in 0..layer * 6 {
                    let angle = slot as f32 * PI / (layer * 3) as f32;
                    let r = pitch * layer as f32;
                    let p = [center[0] + r * angle.cos(), center[1] + r * angle.sin()];
                    if zone.is_some_and(|z| !inside(p, z.pos, z.size))
                        || p.iter().any(|v| v.abs() > map.size * 0.5)
                        || !air_only && (!map.walkable(p) || !map.segment_open(center, p))
                        || spots.iter().any(|&q| distance(p, q) < pitch * 0.9)
                    {
                        continue;
                    }
                    spots.push(p);
                    if spots.len() == count {
                        return spots;
                    }
                }
            }
        }
        spots
    }

    pub(super) fn plan(&mut self, i: usize) {
        // Resolve a queued trip at departure, after preceding moves.
        let u = &self.units[i];
        if u.orders.first() == Some(&Refill) {
            self.units[i].orders[0] = self.refill_leg(u, u.pos);
        }
        let u = &self.units[i];
        let Some(&action) = u.orders.first() else {
            return;
        };
        let pos = u.pos;
        let mut supply_center = None;
        let dest = match action {
            DigIn => {
                self.units[i].defense_heading = Some(u.heading);
                return;
            }
            Sell => Some(self.nearest_entry(u.team, pos)),
            Garrison(b) => self
                .building(b)
                .and_then(|site| self.map().nearby_ground(site.pos)),
            Mount(id) => self.index(id).map(|j| self.units[j].pos),
            Resupply(id) | Refilling { fob: id, .. } => self.index(id).and_then(|j| {
                let target = &self.units[j];
                supply_center = Some(target.pos);
                self.supply_destination(u, target)
            }),
            _ => action.waypoint(),
        };
        if let Some(p) = dest {
            let path = if let Some(center) = supply_center {
                self.supply_route(u, center, p)
            } else {
                u.route_to(self.map(), p)
            };
            let u = &mut self.units[i];
            u.returning = action == Sell;
            u.dug_in = false;
            u.path = path;
        } else if supply_center.is_some() {
            self.units[i].path.clear();
        }
    }

    pub(super) fn next_order(&mut self, i: usize) {
        let u = &mut self.units[i];
        u.wheel_route = None;
        u.tracked_turn = None;
        u.battery.end_mission();
        u.close.planting = 0;
        if !matches!(
            u.orders.as_slice(),
            [Move(_) | Fast(_), Move(_) | Fast(_), ..] | [Reverse(_), Reverse(_), ..]
        ) {
            u.drive_speed = 0.;
        }
        let waypoint = u.orders.first().and_then(|a| a.waypoint()).is_some();
        if !u.orders.is_empty() {
            // Consume only the targets attached to this drop. Later legs
            // may have their own unload and fire orders.
            let targets = u.orders[1..]
                .iter()
                .take_while(|a| matches!(a, FireAfterUnload(_)))
                .count();
            u.orders.drain(..1 + targets);
        }
        u.elapsed = 0;
        u.path.clear();
        if !waypoint || u.orders.first().is_some_and(|a| a.waypoint().is_none()) {
            u.clear_aim();
        }
        u.returning = false;
        self.plan(i);
        // Only wake an existing reservation. A newer Stop or move on the
        // carrier must not be undone when a squad reaches a queued Mount.
        if let Some(&Mount(id)) = self.units[i].orders.first()
            && let Some(j) = self.index(id)
            && matches!(self.units[j].orders.first(), Some(Pickup(_)))
            && self.units[j].path.is_empty()
            && self.map().walkable(self.units[j].pos)
        {
            self.assign_pickup(j);
        }
    }

    fn unload(&mut self, i: usize, planned: bool) -> bool {
        let map = self.map();
        let mut pos = self.units[i].pos;
        // A destroyed airborne carrier can be above water. Resolve an
        // emergency landing at the nearest valid shore or crossing.
        if !map.walkable(pos) {
            pos = (1..=200)
                .flat_map(|ring| {
                    (0..16).map(move |index| {
                        let a = index as f32 * PI / 8.;
                        let r = ring as f32 * map.size / 200.;
                        [pos[0] + a.cos() * r, pos[1] + a.sin() * r]
                    })
                })
                .find(|&p| map.walkable(p))
                .unwrap_or_else(|| self.nearest_entry(self.units[i].team, pos));
        }
        let carrier = &self.units[i];
        let id = carrier.id;
        let owner = carrier.owner;
        let mut plan = carrier.orders.iter().skip(1).peekable();
        let facing = if planned && matches!(plan.peek(), Some(Face(_))) {
            plan.next().copied()
        } else {
            None
        };
        let targets: Vec<_> = plan
            .map_while(|a| match a {
                FireAfterUnload(p) if planned => Some(AttackGround(*p)),
                _ => None,
            })
            .collect();
        let mut unloaded = false;
        for j in 0..self.units.len() {
            if self.units[j].mounted != Some(id) {
                continue;
            }
            let mut rng = self.rng;
            let gun = &self.units[j];
            let point = if gun.hitched() {
                self.clear_exit(gun, pos, self.units[i].heading + PI, tow::DRAWBAR, None)
            } else {
                self.dismount_position(i, gun, pos, &mut rng)
            };
            if point.is_none() && self.units[i].alive() {
                continue;
            }
            self.rng = rng;
            let drop_facing = facing.filter(|_| gun.hitched());
            let u = &mut self.units[j];
            u.pos = point.unwrap_or(pos);
            if u.hitched() {
                u.last_tow = Some(id);
            }
            u.mounted = None;
            u.after_move();
            // The gun can already have a facing and a volley from the
            // original tow order. A new truck drag supersedes its facing.
            if !planned
                || !matches!(
                    u.orders.first(),
                    Some(Face(_) | AttackGround(_) | Resupply(_))
                )
            {
                u.stop();
            }
            if let Some(face) = drop_facing {
                if matches!(u.orders.first(), Some(Face(_))) {
                    u.orders[0] = face;
                } else {
                    u.orders.insert(0, face);
                }
            }
            if !targets.is_empty()
                && u.owner == owner
                && u.has_weapon_for(combat::TargetClass::Ground)
            {
                u.orders
                    .extend(targets.iter().take(MAX_ORDERS - u.orders.len()));
            }
            unloaded = true;
        }
        unloaded
    }

    pub(super) fn leave_site(&mut self, i: usize, site: Site) -> bool {
        let door = site.exit(self.map());
        let exit =
            door.and_then(|p| self.clear_exit(&self.units[i], p, site.heading, 0., Some(site)));
        if exit.is_none() && site.hp > 0. {
            return false;
        }
        let u = &mut self.units[i];
        u.pos = exit.or(door).unwrap_or(site.pos);
        u.building = None;
        u.after_move();
        u.dug_in = false;
        true
    }

    fn perform(&mut self, i: usize, action: Action, traffic: &Traffic) {
        let map = &self.map().clone();
        if matches!(action, Mount(_) | Garrison(_) | Ungarrison) && self.units[i].pack() {
            return;
        }
        match action {
            Move(_) | Fast(_) | UnloadAt(_) | Reverse(_) | Sell => {
                let u = &self.units[i];
                let shared_gate = action == Sell
                    && traffic.at_entrance(u, self.nearest_entry(u.team, u.pos), map);
                if !shared_gate {
                    self.units[i].drive(map, matches!(action, Reverse(_)), traffic);
                    if !self.units[i].path.is_empty() {
                        return;
                    }
                }
                if let UnloadAt(p) | Fast(p) = action
                    && distance(self.units[i].pos, p) < 30.
                    && !matches!(
                        self.units[i].orders.as_slice(),
                        [_, Unload, ..] | [_, Face(_), Unload, ..]
                    )
                    && (matches!(action, UnloadAt(_))
                        || self
                            .units
                            .iter()
                            .any(|gun| gun.mounted == Some(self.units[i].id) && gun.hitched()))
                    && map.walkable(self.units[i].pos)
                {
                    self.unload(i, true);
                }
                if action == Sell {
                    let u = &self.units[i];
                    if shared_gate || distance(u.pos, self.nearest_entry(u.team, u.pos)) <= 5. {
                        if u.owner < 2 {
                            self.credits[u.owner] += u.data().cost;
                        } else {
                            self.cpu[u.owner - 2].credits += u.data().cost;
                        }
                        self.units[i].hp = 0.;
                    }
                }
            }
            Unload => {
                if self.passengers(self.units[i].id) > 0
                    && map.walkable(self.units[i].pos)
                    && !self.unload(i, true)
                {
                    return;
                }
            }
            Face(facing) => {
                let u = &mut self.units[i];
                if u.data().wheeled() {
                    // Return to the starting point on the requested bearing.
                    if u.path.is_empty() {
                        u.path.push(u.pos);
                    }
                    u.drive(map, false, traffic);
                    if !u.path.is_empty() {
                        return;
                    }
                } else if !u.turn_to_face(facing) {
                    return;
                }
                // A normal haul turns the truck first. Pass that heading
                // through to the gun when the player queued Q next.
                if self.units[i].orders.get(1) == Some(&Unload) {
                    let id = self.units[i].id;
                    for gun in &mut self.units {
                        if gun.mounted == Some(id) && gun.hitched() && gun.orders.is_empty() {
                            gun.orders.push(Face(facing));
                        }
                    }
                }
            }
            Resupply(id) | Refilling { fob: id, .. } => {
                let u = &self.units[i];
                let target = self.index(id).map(|j| &self.units[j]);
                // A direct FOB visit stays one-way even if it needs a
                // second base. A round trip keeps the original post.
                let next_leg = match action {
                    Refilling { home, .. }
                        if u.supply_points == u.data().supply_capacity
                            || target.and_then(Unit::active_supply_radius).is_none() =>
                    {
                        Some(self.refill_leg(u, home))
                    }
                    Resupply(_)
                        if u.data().mobile_supply()
                            && u.supply_points < u.data().supply_capacity
                            && target.is_some_and(|base| {
                                base.data().id == "support_fob" && base.supply_points == 0
                            }) =>
                    {
                        self.nearest_fob(u).map(|j| Resupply(self.units[j].id))
                    }
                    _ => None,
                };
                if let Some(leg) = next_leg {
                    let u = &mut self.units[i];
                    u.orders[0] = leg;
                    u.refill_ticks = 0;
                    u.elapsed = 0;
                    u.path.clear();
                    return self.plan(i);
                }
                if let Some(other) = target
                    && let Some((source, recipient)) = u.supply_pair(other)
                    && source.supply_points > 0
                {
                    let radius = source.data().supply_radius();
                    let target = other.pos;
                    // Continue to the reserved spot after crossing the ring.
                    // If traffic holds us up, accept any stop inside it.
                    let remaining = distance(u.pos, target);
                    let inside = remaining <= radius;
                    let parked = u.elapsed >= traffic::APPROACH_TIME
                        || u.path.last().is_none_or(|&p| {
                            distance(u.pos, p) < 0.1 || distance(target, p) > radius
                        });
                    if inside && parked {
                        if source.can_service(recipient) {
                            self.units[i].path.clear();
                            return;
                        }
                    } else {
                        let retry =
                            u.elapsed > 0 && u.elapsed.is_multiple_of(traffic::APPROACH_TIME);
                        let near = remaining < radius + 2. * traffic::formation_spacing(u);
                        if retry
                            || u.path.is_empty()
                            || self.tick.is_multiple_of(HZ / 2)
                                && u.path.last().is_some_and(|&p| {
                                    distance(p, target) > radius || !self.supply_space(u, p)
                                })
                        {
                            self.plan(i);
                        }
                        let u = &mut self.units[i];
                        u.elapsed = if near { u.elapsed.saturating_add(1) } else { 0 };
                        if inside || !u.path.is_empty() {
                            u.drive(map, false, traffic);
                            return;
                        }
                    }
                }
            }
            Pickup(id) => return self.drive_pickup(i, id, traffic),
            Mount(id) => {
                if let Some(j) = self.index(id)
                    && self.may_order(&self.units[i], action)
                {
                    let dest = self.units[j].pos;
                    let paired = self.units[j].orders.first() == Some(&Pickup(self.units[i].id));
                    if !paired && self.units[i].data().towed() && self.units[i].orders.len() > 1 {
                        // A newer truck order cancelled the pickup. Let the
                        // crew move the gun itself instead of hijacking it.
                        return self.next_order(i);
                    }
                    if distance(self.units[i].pos, dest) < BOARDING_RANGE {
                        if paired && self.units[j].drive_speed > 0. {
                            return;
                        }
                        let gun = &mut self.units[i];
                        if gun.elapsed < gun.hitch_ticks() {
                            gun.elapsed += 1;
                            return;
                        }
                        return self.finish_pickup(i, j, paired);
                    } else {
                        // A helicopter crossing water can still reach its
                        // landing point. Start the timeout only if stranded.
                        let carrier = &self.units[j];
                        if carrier.can_fly()
                            && !map.walkable(dest)
                            && carrier.path.last().is_some_and(|&p| map.walkable(p))
                        {
                            self.units[i].path.clear();
                            self.units[i].elapsed = 0;
                            return;
                        }
                        let squad = &self.units[i];
                        if squad.path.is_empty() && squad.elapsed.is_multiple_of(HZ / 4)
                            || (!paired || carrier.can_fly())
                                && self.tick.is_multiple_of(HZ)
                                && squad.path.last() != Some(&dest)
                        {
                            self.plan(i);
                        }
                        let squad = &mut self.units[i];
                        if !squad.path.is_empty() {
                            squad.elapsed = 0;
                            squad.drive(map, false, traffic);
                            return;
                        }
                        if squad.elapsed < 3 * HZ {
                            squad.elapsed += 1;
                            return;
                        }
                    }
                }
            }
            Garrison(b) => {
                if self.available_building(b, self.units[i].team)
                    && let Some(site) = self.building(b)
                {
                    let u = &mut self.units[i];
                    let at_door = map.nearby_ground(site.pos).is_some_and(|door| {
                        distance(u.pos, door) <= 2. || traffic.at_entrance(u, door, map)
                    });
                    if !at_door && distance(u.pos, site.pos) > 2. {
                        if !u.path.is_empty() {
                            u.drive(map, false, traffic);
                            return;
                        }
                    } else if !self.units.iter().any(|other| {
                        other.alive()
                            && other.building == Some(b)
                            && other.team != self.units[i].team
                    }) {
                        let u = &mut self.units[i];
                        u.elapsed += 1;
                        if u.elapsed < u.data().entry_ticks() {
                            return;
                        }
                        u.pos = site.pos;
                        u.after_move();
                        u.building = Some(b);
                        u.dug_in = site.defensive;
                    }
                }
            }
            Ungarrison => {
                self.units[i].elapsed += 1;
                if self.units[i].elapsed < self.units[i].data().entry_ticks() {
                    return;
                }
                if let Some(site) = self.units[i].building.and_then(|b| self.building(b))
                    && !self.leave_site(i, site)
                {
                    // Wait under cover until the doorway clears.
                    self.units[i].elapsed -= HZ / 4;
                    return;
                }
            }
            DigIn => {
                self.units[i].elapsed += 1;
                if self.units[i].elapsed < DIG_IN_TICKS {
                    return;
                }
                self.dig_in(i);
            }
            _ => {}
        }
        self.next_order(i);
    }

    fn evade_missile(&mut self, i: usize, evasion: Evasion, traffic: &Traffic) {
        let map = &self.map().clone();
        match evasion {
            Evasion::Air(warning) => {
                if !self.units[i].flares_spent {
                    // Automatic reactions only see the previous completed tick.
                    self.deploy_flares(i, self.tick - 1);
                }
                self.units[i].evade(map.size, warning);
            }
            Evasion::ReverseFrom(origin) => {
                use glam::Vec2;
                let u = &self.units[i];
                let pos = Vec2::from(u.pos);
                let threat = (Vec2::from(origin) - pos)
                    .try_normalize()
                    .unwrap_or_else(|| Vec2::from_angle(u.heading));
                if !u.smoke_spent {
                    self.launch_smoke(i, None, threat.to_angle());
                }
                let u = &mut self.units[i];
                u.clear_aim();
                // Use normal reverse speed, steering and clearance. Keep the
                // planned route intact, including orders given during the dodge.
                let edge = Vec2::splat(map.size * 0.5);
                let goal = (pos - threat * 15.).clamp(-edge, edge);
                let path = std::mem::replace(&mut u.path, vec![goal.into()]);
                u.drive(map, true, traffic);
                u.path = path;
            }
        }
    }

    pub(super) fn advance_units(&mut self) {
        let map = &self.map().clone();
        self.service_units();
        let zone_offset = self.zone_slide_offset();
        let mut traffic = Traffic::new(&self.units, &self.wrecks);
        for i in 0..self.units.len() {
            if !self.units[i].present() || self.units[i].train() {
                continue;
            }
            let u = &mut self.units[i];
            let start = u.pos;
            let heading = u.heading;
            let evasion = u.missile_warning(&self.pending_shots, self.tick);
            if u.plane() {
                if u.needs_evac(self.tick, map.size) {
                    u.evacuate(map.size);
                }
                if u.evacuating() && evasion.is_none() {
                    u.drive(map, false, &traffic);
                    continue;
                }
            }
            u.advance_battery();
            for cooldown in &mut u.timers {
                *cooldown = if *cooldown > 0. { *cooldown - STEP } else { 0. };
            }
            if let Some(warning) = evasion {
                self.evade_missile(i, warning, &traffic);
                traffic.finish(i, &self.units[i]);
                continue;
            }
            if u.braking {
                u.brake(map, &traffic);
                if !u.braking {
                    self.plan(i);
                }
                traffic.finish(i, &self.units[i]);
                continue;
            }
            if u.resume_hover() {
                traffic.finish(i, u);
                continue;
            }
            if u.close.flight_ticks > 0 {
                self.fly_pack(i);
                traffic.finish(i, &self.units[i]);
                continue;
            }
            if u.morale < Unit::MAX_MORALE {
                self.recover(i, &traffic);
            }
            if !self.units[i].routing {
                if self.units[i].battery.counter_battery {
                    self.counter_battery(i);
                }
                if self.close_order(i, &traffic) {
                    traffic.finish(i, &self.units[i]);
                    continue;
                }
                // Player orders take priority. Capture the post only when
                // the vehicle is empty and ready to leave.
                let u = &self.units[i];
                if u.auto_refill
                    && u.supply_points == 0
                    && u.orders.is_empty()
                    && u.can_take_waypoint()
                    && let leg @ Refilling { .. } = self.refill_leg(u, u.pos)
                {
                    self.units[i].orders.push(leg);
                    self.plan(i);
                }
                let action = self.units[i].orders.first().copied();
                // Only deliberate attacks and normal moves can hold the unit
                // in place. Other orders run first so a traffic stop counts
                // as stationary and a shot never replaces the planned route.
                if let Some(order) = action
                    && (matches!(
                        order,
                        Attack(_) | AttackBuilding(_) | AttackGround(_) | SmokeShell(_)
                    ) || matches!(order, Move(_)) && !self.units[i].return_fire)
                {
                    if !self.engage_in_traffic(i, action, &traffic, start, heading) {
                        self.perform(i, order, &traffic);
                    }
                } else {
                    if let Some(action) = action {
                        self.perform(i, action, &traffic);
                    }
                    if self.units[i].present()
                        && !matches!(action, Some(Face(_)))
                        && !matches!(self.units[i].orders.first(), Some(Face(_)))
                    {
                        self.engage_in_traffic(i, None, &traffic, start, heading);
                    }
                }
            }
            let u = &mut self.units[i];
            if u.plane() {
                if u.pos == start {
                    u.fly(map.size, None, false);
                }
            } else if u.data().helicopter
                && u.data().commander
                && !u.landed()
                && !u.routing
                && u.orders.is_empty()
                && u.pos == start
                && map
                    .zones
                    .iter()
                    .any(|z| inside(u.pos, [z.pos[0] + zone_offset, z.pos[1]], z.size))
                && map.walkable(u.pos)
            {
                u.landing_ticks += 1;
            }
            traffic.finish(i, u);
        }
        // Sample all ground positions after movement, before unloading
        // passengers from destroyed vehicles or removing combat losses.
        self.resolve_contacts(&traffic);
        traffic.record_motion(&mut self.units);
        self.observe_incoming();
        self.land_shells();
        self.land_shots();
        self.land_crashes();
        for i in 0..self.units.len() {
            if let Some(id) = self.units[i].mounted
                && let Some(carrier) = self.index(id)
            {
                if !self.units[carrier].alive() {
                    self.unload(carrier, false);
                } else {
                    self.follow_carrier(i, carrier);
                }
            }
        }
        // Resolve losses before crediting a departure, including hits from
        // units later in this tick's update order.
        self.units.retain_mut(|u| {
            if !u.alive() {
                return false;
            }
            if u.evacuating() && u.path.is_empty() {
                self.hangar.push(u.service(self.tick));
                return false;
            }
            if u.plane() && !u.returning && u.needs_evac(self.tick, map.size) {
                u.evacuate(map.size);
            }
            true
        });
    }

    fn recover(&mut self, i: usize, traffic: &Traffic) {
        let map = &self.map().clone();
        let u = &self.units[i];
        let commander = self.units.iter().any(|c| {
            c.team == u.team
                && c.id != u.id
                && c.present()
                && c.data().commander
                && distance(c.pos, u.pos) <= c.data().aura
        });
        let gain = u.data().recovery_factor(u.veterancy);
        if !u.routing {
            self.units[i].morale = (u.morale + 2. * gain * STEP + if commander { 0.1 } else { 0. })
                .min(Unit::MAX_MORALE);
            return;
        }
        let hidden = !self.visible(u);
        let enemy_exists = self
            .units
            .iter()
            .any(|other| other.present() && other.team != u.team);
        let rate = 2. * if hidden { 2. } else { 1. } * if map.cover(u.pos) > 0. { 2. } else { 1. };
        let u = &mut self.units[i];
        u.morale += STEP * (rate * gain + if commander { 10. } else { 0. });
        if u.morale >= Unit::RALLY_MORALE || !enemy_exists {
            u.routing = false;
            u.morale = Unit::RALLY_MORALE;
            u.path.clear();
            return;
        }
        if u.path.is_empty() && u.building.is_none() {
            let dest = [
                (u.pos[0] + sign(u.team) * 100.).clamp(-map.size / 2., map.size / 2.),
                u.pos[1],
            ];
            if u.can_fly() || map.walkable(dest) {
                u.path = u.route_to(map, dest);
            }
        }
        u.drive(map, false, traffic);
    }
}

/// Swapping two destinations reduces the total squared travel precisely when
/// the start and end separations point in opposite directions. Keep ties stable
/// and bound the work during a drag. Air-only slots may sit over open water.
fn assign_flanks<'a>(units: impl Iterator<Item = &'a Unit>, spots: &mut [Point], queue: bool) {
    let origins: Vec<_> = units
        .take(spots.len())
        .map(|u| {
            let start = if queue {
                u.orders
                    .iter()
                    .rev()
                    .find_map(|a| a.waypoint())
                    .unwrap_or(u.pos)
            } else {
                u.pos
            };
            (glam::Vec2::from(start), u.can_fly())
        })
        .collect();
    if origins.len() != spots.len() {
        return;
    }
    for _ in 0..4 {
        let mut changed = false;
        for (i, &(a, flying)) in origins.iter().enumerate() {
            for (j, &(b, other_flying)) in origins[..i].iter().enumerate() {
                if flying == other_flying
                    && (a - b).dot(glam::Vec2::from(spots[i]) - glam::Vec2::from(spots[j])) < -0.01
                {
                    spots.swap(i, j);
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_crew_tier_adds_five_percent_to_acceleration_and_braking() {
        let map = maps::get(0);
        let goal = [-8600., 0.];
        for (kind, data) in catalog()
            .units
            .iter()
            .enumerate()
            .filter(|(_, d)| d.acceleration_mps2 > 0.)
        {
            for (veterancy, factor) in [(0, 1.), (1, 1.05), (2, 1.10)] {
                let mut u = Unit {
                    kind,
                    veterancy,
                    pos: [-9000., 0.],
                    path: vec![goal],
                    orders: vec![Fast(goal)],
                    ..Default::default()
                };
                u.move_tick(map, false);
                let gain = u.drive_speed / STEP;
                assert!(
                    (gain - data.acceleration_mps2 * factor).abs() < 0.0001,
                    "{} rank {veterancy} accelerated at {gain}",
                    data.id
                );
                let speed = 5.;
                u.drive_speed = speed;
                u.brake(map, &Traffic::default());
                assert!(
                    (u.drive_speed - (speed - data.braking_mps2 * factor * STEP)).abs() < 1e-5,
                    "{} rank {veterancy} braking did not match the crew bonus",
                    data.id
                );
            }
        }
    }

    #[test]
    fn elite_tracks_get_the_acceleration_bonus_during_a_rolling_start_in_either_gear() {
        let kind = catalog()
            .units
            .iter()
            .position(|d| d.id == "sdf_behemoth")
            .unwrap();
        let goal = [-8000., 60.];
        for reverse in [false, true] {
            let mut tank = Unit {
                kind,
                veterancy: 2,
                pos: [-8000., 0.],
                path: vec![goal],
                orders: vec![if reverse { Reverse(goal) } else { Fast(goal) }],
                ..Default::default()
            };
            for _ in 0..6 * HZ {
                tank.move_tick(maps::get(0), reverse);
                if tank.drive_speed > 0. {
                    break;
                }
            }
            assert!(tank.heading.cos().abs() > 0.1);
            assert!((tank.drive_speed / STEP - 3.3).abs() < 0.0001);
        }
    }

    #[test]
    fn behemoth_accelerates_and_brakes_instead_of_switching_speed_in_one_tick() {
        let map = maps::get(0);
        let goal = [-8600., 0.];
        let mut tank = Unit {
            kind: catalog()
                .units
                .iter()
                .position(|u| u.id == "sdf_behemoth")
                .unwrap(),
            pos: [-9000., 0.],
            path: vec![goal],
            orders: vec![Fast(goal)],
            ..Default::default()
        };
        let cruise = tank.data().road_mps();
        let mut speeds = Vec::new();
        for _ in 0..40 * HZ {
            let last = tank.pos;
            tank.move_tick(map, false);
            speeds.push(distance(tank.pos, last) / STEP);
            if tank.path.is_empty() {
                break;
            }
        }
        assert_eq!(tank.pos, goal);
        assert!(speeds[0] < cruise * 0.01, "started at {} m/s", speeds[0]);
        assert!(speeds[HZ as usize] > speeds[0]);
        assert!(speeds.iter().any(|&s| (s - cruise).abs() < 0.1));
        assert!(speeds.last().unwrap() < &(cruise * 0.01));
    }

    #[test]
    fn every_tracked_chassis_rolls_through_clear_fast_and_reverse_turns() {
        use glam::Vec2;
        let map = maps::get(0);
        let start = [-8000., 0.];
        let goal = [-8000., 60.];
        assert!(map.paved(start) && map.segment_open(start, goal));
        for (kind, data) in catalog()
            .units
            .iter()
            .enumerate()
            .filter(|(_, u)| u.tracked())
        {
            // Sideways and directly behind the selected gear's travel direction.
            for (reverse, initial) in [(false, 0.), (true, 0.), (false, -PI / 2.), (true, PI / 2.)]
            {
                let sign = if reverse { -1. } else { 1. };
                let mut tank = Unit {
                    kind,
                    pos: start,
                    heading: initial,
                    path: vec![goal],
                    orders: vec![if reverse { Reverse(goal) } else { Fast(goal) }],
                    ..Default::default()
                };
                // Self-propelled guns still pack after firing before steering.
                if tank.is_battery() {
                    tank.battery.position = battery::Emplacement::Fired;
                    for _ in 0..tank.pack_ticks() {
                        tank.move_tick(map, reverse);
                        assert_eq!((tank.pos, tank.heading), (start, initial));
                        tank.advance_battery();
                    }
                }
                let limit = data.turn_rate(0) * STEP;
                let mut excursion = 0_f32;
                for _ in 0..20 * HZ {
                    let (old, heading, speed) = (tank.pos, tank.heading, tank.drive_speed);
                    tank.move_tick(map, reverse);
                    let step = Vec2::from(tank.pos) - Vec2::from(old);
                    assert!((tank.heading - heading).abs() <= limit + 1e-5);
                    let pace = if map.paved(old) {
                        data.road_mps()
                    } else {
                        data.field_mps()
                    };
                    let stride = pace * STEP * if reverse { 0.5 } else { 1. };
                    assert!(
                        step.length() <= stride.max(speed * STEP) + 0.001,
                        "{}",
                        data.id
                    );
                    assert!(map.segment_open(old, tank.pos));
                    if old == start && old != tank.pos {
                        let remaining = (heading.sin() * sign).acos();
                        assert!(
                            remaining > limit && remaining < PI / 2.,
                            "{} at {}°",
                            data.id,
                            remaining.to_degrees()
                        );
                    }
                    let axis = Vec2::from_angle((heading + tank.heading) * 0.5);
                    assert!(
                        step.dot(axis) * sign + 0.001 >= 0.999 * step.length(),
                        "{}",
                        data.id
                    );
                    excursion = excursion.max((tank.pos[0] - start[0]).abs());
                    if tank.path.is_empty() {
                        break;
                    }
                }
                assert!(
                    excursion > 0.5,
                    "{} reverse={reverse}, excursion {excursion}",
                    data.id
                );
                assert_eq!(tank.pos, goal, "{} reverse={reverse}", data.id);
            }
        }
    }

    #[test]
    fn behemoth_pivots_fully_if_the_arc_would_cross_a_bridge_edge_or_a_parked_ally() {
        let map = maps::get(0);
        let kind = catalog()
            .units
            .iter()
            .position(|u| u.id == "sdf_behemoth")
            .unwrap();
        // A bridge edge, a parked hull on the arc and one on its straight exit.
        for (start, parked) in [
            ([-2200., 10.], None),
            ([-8000., 0.], Some([-7976., 10.5])),
            ([-8000., 0.], Some([-7953., 10.1])),
        ] {
            let goal = [start[0] + 60., start[1]];
            assert!(map.segment_open(start, goal));
            for reverse in [false, true] {
                let mut tank = Unit {
                    id: 1,
                    kind,
                    hp: 1.,
                    pos: start,
                    path: vec![goal],
                    heading: if reverse { -PI / 2. } else { PI / 2. },
                    orders: vec![if reverse { Reverse(goal) } else { Fast(goal) }],
                    ..Default::default()
                };
                let mut units = vec![tank.clone()];
                if let Some(pos) = parked {
                    let mut ally = tank.clone();
                    ally.id = 2;
                    ally.pos = pos;
                    ally.path.clear();
                    units.push(ally);
                }
                let traffic = Traffic::new(&units, &[]);
                for _ in 0..=6 * HZ {
                    tank.drive(map, reverse, &traffic);
                    assert!(
                        (tank.pos[1] - start[1]).abs() < 0.001,
                        "reverse={reverse} parked={parked:?}"
                    );
                }
                assert!(tank.pos[0] > start[0]);
            }
        }
    }

    #[test]
    fn normal_tank_move_still_pivots_before_driving_across_the_flank() {
        let kind = catalog()
            .units
            .iter()
            .position(|u| u.id == "sdf_behemoth")
            .unwrap();
        let start = [-4900., 0.];
        let goal = [-4900., 100.];
        let mut tank = Unit {
            kind,
            pos: start,
            orders: vec![Move(goal)],
            path: vec![goal],
            ..Default::default()
        };
        for _ in 0..6 * HZ - 1 {
            tank.move_tick(maps::get(0), false);
            assert_eq!(tank.pos, start);
        }
        tank.move_tick(maps::get(0), false);
        assert!(tank.pos[1] > 0.);
        assert!(tank.heading.sin() > 0.99999);
    }

    #[test]
    fn wheeled_apcs_follow_an_arc_instead_of_sliding_to_a_rear_waypoint() {
        let kind = catalog()
            .units
            .iter()
            .position(|u| u.id == "sdf_wheeled_apc_mk1")
            .unwrap();
        let goal = [-9100., 0.];
        let mut apc = Unit {
            kind,
            pos: [-9000., 0.],
            path: vec![goal],
            ..Default::default()
        };
        let mut lateral = 0_f32;
        for _ in 0..15 * HZ {
            let old = apc.pos;
            let heading = apc.heading;
            apc.move_tick(maps::get(0), false);
            let step = glam::Vec2::from(apc.pos) - glam::Vec2::from(old);
            // A sub-millimetre braking step can round to zero on one axis.
            assert!(
                step.length() <= 0.001
                    || step.dot(glam::Vec2::from_angle(heading)) >= 0.99 * step.length(),
                "misaligned step {step:?} at {pos:?}",
                pos = apc.pos
            );
            lateral = lateral.max(apc.pos[1].abs());
            if apc.path.is_empty() {
                break;
            }
        }
        assert_eq!(apc.pos, goal);
        assert!(lateral > 5.);
    }

    #[test]
    fn every_mobile_unit_steers_at_its_listed_rate_at_each_rank() {
        let map = maps::get(0);
        for (kind, data) in catalog().units.iter().enumerate() {
            if data.speed == 0. {
                assert_eq!(data.turn_deg_per_sec, 0, "{}", data.id);
                continue;
            }
            for veterancy in 0..=data.max_veterancy.unwrap_or(catalog::MAX_VETERANCY) {
                let mut u = Unit {
                    kind,
                    veterancy,
                    pos: [-9000., 0.],
                    path: vec![[-9000., if data.category == "AIR" { 3000. } else { 50. }]],
                    ..Default::default()
                };
                if data.wheeled() {
                    u.drive_speed = data.min_turn_radius_m() * data.turn_rate(veterancy);
                }
                u.move_tick(map, false);
                let actual = u.heading.to_degrees() / STEP;
                let expected = f32::from(data.turn_deg_per_sec) * data.turn_factor(veterancy);
                assert!(
                    expected > 0. && (actual - expected).abs() < 0.001,
                    "{} rank {veterancy} turned at {actual}°/s, expected {expected}°/s",
                    data.id
                );
            }
        }
    }

    #[test]
    fn reverse_keeps_front_armour_facing_forward_until_the_bend_on_both_flanks() {
        let map = maps::get(0);
        for id in ["sdf_bastion_mbt", "sdf_wheeled_apc_mk1"] {
            let kind = catalog().units.iter().position(|u| u.id == id).unwrap();
            for side in [-1., 1.] {
                let heading = if side > 0. { PI } else { 0. };
                let bend = [-4900. + side * 24., 0.];
                let end = [bend[0], side * 40.];
                let mut u = Unit {
                    kind,
                    pos: [-4900., 0.],
                    heading,
                    path: vec![bend, end],
                    ..Default::default()
                };
                for _ in 0..16 * HZ {
                    let straight = u.path.len() == 2;
                    let pos = u.pos;
                    u.move_tick(map, true);
                    if u.data().wheeled() || straight {
                        // The final braking fraction can round onto the bend
                        // one tick before the tracks come to rest.
                        assert!(
                            u.pos != pos || pos == bend && u.path.len() == 1 && u.drive_speed == 0.,
                            "{id} at {pos:?} straight={straight} speed={}",
                            u.drive_speed
                        );
                    }
                    assert!(map.segment_open(pos, u.pos));
                    if straight {
                        assert_eq!(u.heading, heading);
                    }
                    if u.path.is_empty() {
                        break;
                    }
                }
                assert_eq!(u.pos, end);
                assert!((u.heading.sin() + side).abs() < 0.04);
            }
        }
    }

    #[test]
    fn a_hovering_vehicle_can_strafe_at_a_third_of_its_forward_speed() {
        let map = maps::get(0);
        for (kind, data) in catalog()
            .units
            .iter()
            .enumerate()
            .filter(|(_, u)| u.helicopter || u.skimmer() || u.id == "vanguard_outrider")
        {
            for pos in [[-8000., 0.], [-8000., 60.]] {
                let pace = if data.helicopter || map.paved(pos) {
                    data.road_mps()
                } else {
                    data.field_mps()
                };
                for reverse in [false, true] {
                    for side in [-1., 1.] {
                        let mut u = Unit {
                            kind,
                            pos,
                            veterancy: 1,
                            drive_speed: pace * data.speed_factor(1) / 3.,
                            path: vec![[pos[0], pos[1] + side * 40.]],
                            ..Default::default()
                        };
                        u.move_tick(map, reverse);
                        let moved = (u.pos[1] - pos[1]) * side;
                        let forward = pace * STEP * data.speed_factor(u.veterancy);
                        assert!(
                            (moved - forward / 3.).abs() < 1e-5,
                            "{} moved {moved} of {forward}",
                            data.id
                        );
                        if reverse {
                            assert_eq!(u.heading, 0., "{}", data.id);
                        } else {
                            assert!((u.heading - side * data.turn_rate(1) * STEP).abs() < 1e-5);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn hovering_drivers_respect_side_thrust_through_a_large_finishing_turn() {
        for (kind, data) in catalog()
            .units
            .iter()
            .enumerate()
            .filter(|(_, d)| d.hovers())
        {
            for reverse in [false, true] {
                let goal = [-8500., 0.];
                let mut u = Unit {
                    kind,
                    pos: [-9000., 0.],
                    heading: if reverse { PI } else { 0. },
                    path: vec![goal],
                    orders: vec![
                        if reverse { Reverse(goal) } else { Fast(goal) },
                        Face(Facing::Heading(if reverse { 0. } else { PI })),
                    ],
                    ..Default::default()
                };
                for _ in 0..60 * HZ {
                    let speed = u.drive_speed;
                    let side = u.heading.sin().abs();
                    u.move_tick(maps::get(0), reverse);
                    assert!(
                        side * (speed + u.drive_speed) * 0.5 <= data.road_mps() / 3. + 0.001,
                        "{} reverse={reverse} side={side} speed={speed}",
                        data.id
                    );
                    if u.path.is_empty() {
                        break;
                    }
                }
                assert_eq!(u.pos, goal, "{} reverse={reverse}", data.id);
            }
        }
    }

    #[test]
    fn diagonal_hover_travel_shares_thrust_between_axes() {
        let map = maps::get(0);
        let kind = catalog()
            .units
            .iter()
            .position(|u| u.id == "vanguard_command_skimmer")
            .unwrap();
        for reverse in [false, true] {
            let start = glam::Vec2::new(-8000., 0.);
            let sign = if reverse { -1. } else { 1. };
            for angle in [0., PI / 6., PI / 4., PI / 3., PI / 2.] {
                let direction = glam::Vec2::new(sign * angle.cos(), angle.sin());
                let mut u = Unit {
                    kind,
                    pos: start.into(),
                    drive_speed: catalog().units[kind].road_mps()
                        * hover_speed_factor(angle.sin(), reverse),
                    path: vec![(start + direction * 120.).into()],
                    ..Default::default()
                };
                u.move_tick(map, reverse);
                let step = glam::Vec2::from(u.pos) - start;
                let pace = u.data().road_mps() * STEP;
                let along = pace * if reverse { 0.5 } else { 1. };
                assert!(step.dot(direction) > 0. && step.perp_dot(direction).abs() < 0.001);
                let load = (step.x / along).hypot(step.y / (pace / 3.));
                assert!((load - 1.).abs() < 0.002);
            }
        }
    }

    #[test]
    fn reverse_preserves_strafing_for_squads_walkers_and_helicopters() {
        for id in [
            "sdf_trooper",
            "sdf_scout_walker",
            "sdf_grav_lander",
            "vanguard_scout_skimmer",
        ] {
            let kind = catalog().units.iter().position(|u| u.id == id).unwrap();
            let mut u = Unit {
                kind,
                pos: [-4900., 0.],
                path: vec![[-4900., 40.]],
                ..Default::default()
            };
            u.move_tick(maps::get(0), true);
            assert!(u.pos[1] > 0.);
            assert_eq!(u.heading, 0.);
        }
    }

    #[test]
    fn reverse_pivots_first_then_backs_up_at_half_speed_on_each_surface() {
        let map = maps::get(0);
        let kind = catalog()
            .units
            .iter()
            .position(|u| u.id == "sdf_bastion_mbt")
            .unwrap();
        let mut tank = Unit {
            kind,
            pos: [-8000., 0.],
            path: vec![[-8000., 320.]],
            ..Default::default()
        };
        let start = tank.pos;
        let turn_step = tank.data().turn_rate(0) * STEP;
        let ticks = 3 * HZ;
        let mut speed: f32 = 0.;
        let mut travelled = 0.;
        let mut crossed = false;
        let data = tank.data();
        for tick in 1..=ticks + 5 * HZ {
            let old = tank.pos;
            tank.move_tick(map, true);
            let expected = (tick as f32 * turn_step).min(PI / 2.);
            assert!((tank.heading + expected).abs() < 1e-5, "tick {tick}");
            if old != tank.pos {
                assert!(tank.heading.sin() < -0.99);
                assert!(tank.pos[1] > old[1]);
                let cap = if map.paved(old) {
                    data.road_mps()
                } else {
                    crossed = true;
                    data.field_mps()
                } * 0.5;
                let next = cap.clamp(
                    speed - data.braking_mps2 * STEP,
                    speed + data.acceleration_mps2 * STEP,
                );
                travelled += (next + speed) * STEP * 0.5;
                speed = next;
                assert!((tank.drive_speed - speed).abs() < 0.001);
            }
        }
        assert!(crossed);
        assert!((distance(start, tank.pos) - travelled).abs() < 0.01);
        assert!((speed - data.field_mps() * 0.5).abs() < 0.001);
        assert!((tank.heading + PI / 2.).abs() < 0.01);
    }

    fn check_trip(map: &maps::Map, start: Point, destination: Point, id: &str, reverse: bool) {
        let kind = catalog()
            .units
            .iter()
            .position(|unit| unit.id == id)
            .unwrap();
        let mut unit = Unit {
            kind,
            pos: start,
            path: map.route(start, destination, false),
            ..Default::default()
        };
        let speed = unit.data().field_mps() * if reverse { 0.5 } else { 1. };
        let max_ticks = (2. * map.size / (speed * STEP)).ceil() as usize;
        for _ in 0..max_ticks {
            if unit.path.is_empty() {
                break;
            }
            let previous = unit.pos;
            let old_speed = unit.drive_speed;
            let waypoints = unit.path.len();
            unit.move_tick(map, reverse);
            assert!(map.walkable(unit.pos));
            assert!(map.segment_open(previous, unit.pos));
            if unit.pos == previous {
                // The first or last millimetre of a manoeuvre can round
                // away. Require the speed ramp or waypoint to advance.
                let stride = 0.5 * (old_speed + unit.drive_speed) * STEP;
                assert!(
                    unit.path.len() < waypoints
                        || (stride <= 0.002 && old_speed != unit.drive_speed),
                    "stuck at {:?}, speed {old_speed} -> {}, {:?}",
                    unit.pos,
                    unit.drive_speed,
                    unit.wheel_route
                );
            }
        }
        assert_eq!(unit.pos, destination);
        assert!(unit.path.is_empty());
        assert_eq!(unit.drive_speed, 0.);
    }

    #[test]
    fn transport_drives_around_trees_and_roofs_on_every_tick() {
        let map = maps::get(0);
        for [a, b] in [
            [[-10945., -17280.], [-10655., -17280.]],
            [[-1945., -1800.], [-1655., -1800.]],
        ] {
            let [a, b] = [a, b].map(|p| p.map(|x| x * 4. / 9.));
            assert!(!map.segment_open(a, b), "{a:?} to {b:?}");
            assert!(!map.clear_sight(a, b), "{a:?} to {b:?}");
            check_trip(map, a, b, "sdf_armored_transport", false);
            check_trip(map, b, a, "sdf_armored_transport", true);
        }
    }

    #[test]
    fn rounded_arrival_consumes_the_waypoint_on_the_same_tick() {
        let map = maps::scenery(3);
        let start = [-16_200., 1_800.];
        assert!(map.highway(start));
        // The last braking step rounds up to the next representable position.
        let mut mover = Unit {
            kind: catalog()
                .units
                .iter()
                .position(|u| u.id == "sdf_armored_transport")
                .unwrap(),
            pos: start,
            ..Default::default()
        };
        mover.heading = -PI;
        let step = 0.75 * (start[0].next_up() - start[0]);
        mover.drive_speed = 2. * step / STEP;
        assert!(mover.drive_speed <= mover.data().braking_mps2 * STEP);
        let destination = [start[0] + step, start[1]];
        assert!(distance(start, destination) > step);
        mover.path.push(destination);
        mover.move_tick(map, true);
        assert_eq!(mover.pos, destination);
        assert!(mover.path.is_empty());
        assert_eq!(mover.drive_speed, 0.);
    }

    #[test]
    fn transport_reaches_the_far_bank_of_bleak_sound() {
        // The original route clipped the water at the western bridgehead.
        let map = maps::get(3);
        check_trip(
            map,
            map.entries[0][1],
            [8800., -7200.],
            "sdf_armored_transport",
            false,
        );
    }

    #[test]
    fn slow_reverse_move_stays_on_course_across_the_crown() {
        // Hundreds of thousands of short steps used to drift off the planned
        // segment into the water and leave the unit replanning forever.
        let map = maps::get(4);
        check_trip(
            map,
            map.entries[1][1],
            [5_805.14, -18_586.691].map(|x| x * 4. / 9.),
            "sdf_trooper",
            true,
        );
    }
}

#[cfg(test)]
mod formation_tests {
    use super::*;

    #[test]
    fn air_only_point_formation_keeps_distinct_slots_over_water() {
        let mut s = State::default();
        let water = [-0.10, -0.15].map(|v| v * s.map().size);
        assert!(!s.map().ground(water));
        let kind = catalog()
            .units
            .iter()
            .position(|u| u.id == "sdf_grav_lander")
            .unwrap();
        for id in 1..=3 {
            s.units.push(Unit {
                id,
                kind,
                pos: s.map().entries[0][1],
                hp: 10.,
                ..Default::default()
            });
        }
        assert!(s.command(0, &[1, 2, 3], Move(water), false));
        assert_eq!(s.units[0].orders, [Move(water)]);
        for (i, u) in s.units.iter().enumerate() {
            assert!(!u.path.is_empty());
            assert!(s.units[..i].iter().all(|other| u.path != other.path));
        }
    }

    #[test]
    fn point_formation_keeps_the_leader_on_target_and_flanks_on_their_own_side() {
        let mut s = State::default();
        let center = s.map().entries[0][1];
        let kind = catalog()
            .units
            .iter()
            .position(|u| u.id == "sdf_bastion_mbt")
            .unwrap();
        s.units = (1..=3)
            .map(|id| Unit {
                id,
                kind,
                hp: 10.,
                ..Default::default()
            })
            .collect();
        let spots = s.point_slots(center, &[0, 1, 2], false);
        assert_eq!(spots.len(), 3);
        for (u, i) in s.units.iter_mut().zip([0, 2, 1]) {
            u.pos = spots[i];
        }
        assert!(s.command(0, &[1, 2, 3], Move(center), false));
        for u in &s.units {
            assert_eq!(u.orders, [Move(u.pos)]);
        }
        // During a queue, the preceding destinations are the departure points.
        let (a, b) = (s.units[1].pos, s.units[2].pos);
        s.units[1].pos = b;
        s.units[2].pos = a;
        assert!(s.command(0, &[1, 2, 3], Reverse(center), true));
        assert_eq!(s.units[1].orders, [Move(a), Reverse(a)]);
        assert_eq!(s.units[2].orders, [Move(b), Reverse(b)]);
    }

    #[test]
    fn formation_validates_the_entire_group_before_orders_change() {
        let mut s = State::default();
        for seat in 0..2 {
            assert!(s.apply(seat, Order::Starter));
        }
        let mut ours = s.units.iter().filter(|u| u.present() && u.owner == 0);
        let a = ours.next().unwrap().id;
        let b = ours.next().unwrap().id;
        let enemy = s.units.iter().find(|u| u.owner == 1).unwrap().id;
        let (p, q) = (s.map().entries[0][0], s.map().entries[0][1]);
        let line = |id, pos| Order::Formation {
            queue: false,
            movement: Travel::Reverse,
            slots: vec![(a, p), (id, pos)],
        };
        let before = s.clone();
        assert!(!s.apply(0, line(enemy, q)));
        assert!(!s.apply(0, line(a, q)));
        assert!(!s.apply(0, line(b, [f32::NAN, 0.])));
        assert_eq!(s, before);
        assert!(s.apply(0, line(b, q)));
        for (id, pos) in [(a, p), (b, q)] {
            assert_eq!(s.units[s.index(id).unwrap()].orders, vec![Reverse(pos)]);
        }
    }
}

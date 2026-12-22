use super::*;
use Action::*;

mod flight;
mod pickup;
mod traffic;
pub(super) use traffic::Traffic;

const BOARDING_RANGE: f32 = 3.;
const MAX_ORDERS: usize = 32;

impl UnitType {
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
        if self.category == "AIR" {
            std::f32::consts::FRAC_PI_4
        } else {
            self.rotation * self.turn_factor(rank)
        }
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
            Self::Attack => AttackMove(p),
            Self::Reverse => Reverse(p),
        }
    }
}

impl Action {
    /// These orders can follow an existing route. Immediate commands such as
    /// stop and unload still take effect on receipt.
    pub fn queueable(self) -> bool {
        self.waypoint().is_some()
            || matches!(
                self,
                Attack(_)
                    | AttackGround(_)
                    | AttackBuilding(_)
                    | SmokeShell(_)
                    | Garrison(_)
                    | Mount(_)
            )
    }

    fn waypoint(self) -> Option<Point> {
        match self {
            Move(p) | Fast(p) | Reverse(p) | AttackMove(p) | UnloadAt(p) => Some(p),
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
            AttackMove(_) => AttackMove(p),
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

    fn can_append(&self, action: Action) -> bool {
        // A passenger cannot act until unloaded. Stationed troops can
        // still fire, but must leave cover before any further movement.
        self.orders.len() < MAX_ORDERS
            && self.orders.iter().all(|order| match order {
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
        self.defense_heading = None;
        self.path.clear();
        self.movement_residual = [0.; 2];
        self.orders.clear();
        self.returning = false;
        self.elapsed = 0;
    }

    pub(super) fn stop(&mut self) {
        self.clear_route();
        self.clear_aim();
    }

    fn route_to(&self, map: &maps::Map, to: Point) -> Vec<Point> {
        let data = self.data();
        if self.can_fly() {
            vec![to]
        } else if matches!(
            self.orders.first(),
            Some(Fast(_) | UnloadAt(_) | Sell | Pickup(_))
        ) && data.speed > 0.
        {
            map.route_with_field_cost(self.pos, to, data.road / data.speed)
        } else {
            map.route(self.pos, to, false)
        }
    }

    // Foot squads, walkers and hovering units can step or strafe while
    // maintaining their facing. A rolling chassis needs to steer its rear.
    pub(super) fn can_strafe(&self) -> bool {
        let data = self.data();
        data.helicopter
            || self.on_foot()
            || data.id.contains("_walker")
            || data.id.starts_with("vanguard_exo_armor")
            || data.skimmer()
            || data.tags.iter().any(|t| t == "towed")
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
        let distance = distance(self.pos, next);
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
        let step = stride * if reverse { 0.5 } else { 1. };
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
        let (point, aim) = if self.airborne() || p == self.pos {
            (p, next)
        } else {
            match traffic.steer(self, map, next, p) {
                traffic::Step::Direct => (p, next),
                traffic::Step::Pass(q) => (q, q),
                traffic::Step::Wait => return,
                traffic::Step::Arrived => {
                    self.path.remove(0);
                    self.movement_residual = [0.; 2];
                    return;
                }
            }
        };
        let backing = reverse && !self.can_strafe();
        if (!reverse || backing) && distance > 0. {
            let (from, to) = if backing {
                (aim, self.pos)
            } else {
                (self.pos, aim)
            };
            let angle = (to[1] - from[1]).atan2(to[0] - from[0]);
            let turn = (angle - self.heading + PI).rem_euclid(2. * PI) - PI;
            let limit = data.turn_rate(self.veterancy) * STEP;
            self.heading += turn.clamp(-limit, limit);
        }
        // Sweep even the last short hop. A fast tick may span a trunk.
        if !self.airborne() && !map.segment_open(self.pos, point) {
            self.movement_residual = [0.; 2];
            self.path = self.route_to(map, *self.path.last().unwrap());
            return;
        }
        self.movement_residual = if point == p && point != next {
            [0, 1].map(|i| delta[i] - (point[i] - self.pos[i]))
        } else {
            [0.; 2]
        };
        self.pos = point;
        if point == next {
            self.path.remove(0);
        }
    }

    fn repair(&mut self, map: &maps::Map, sources: &[(u32, usize, Point, f32)]) {
        let data = self.data();
        if self.plane()
            || !self.orders.is_empty()
            || self.routing
            || self.building.is_some()
            || self.hp >= data.hp
                && self
                    .ammo
                    .iter()
                    .zip(&data.weapons)
                    .all(|(n, w)| *n == w.ammo)
            || !sources.iter().any(|&(id, team, p, r)| {
                id != self.id && team == self.team && distance(self.pos, p) <= r
            }) && !map.entries[self.team]
                .iter()
                .any(|&p| distance(self.pos, p) <= map.size * 0.008)
        {
            self.supply = 0;
            return;
        }
        self.supply += 1;
        if self.supply >= 4 * HZ {
            self.supply -= HZ;
            self.hp = (self.hp + data.hp * 0.1).min(data.hp);
            self.rearm();
        }
    }

    fn rearm(&mut self) {
        let data = self.data();
        for (n, w) in self.ammo.iter_mut().zip(&data.weapons) {
            *n = w.ammo;
        }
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

    fn may_order_in_plan(&self, u: &Unit, action: Action, queue: bool) -> bool {
        if u.train() {
            return false;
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
        let can_attack = |class, pos, looking_up: bool| {
            if u.building.is_none() || queue && u.orders.first() == Some(&Ungarrison) {
                return u.can_reach(class, 0.);
            }
            u.can_reach(class, distance(u.pos, pos))
                && (looking_up || u.indirect() || self.clear_sight(u.pos, pos))
        };
        match action {
            FaceDefense(angle) => angle.is_finite() && u.orders.first() == Some(&DigIn),
            SmokeShell(p) => self.valid_smoke_point(p) && u.smoke_mount(p).is_some(),
            SmokeGrenade(p) => {
                self.valid_smoke_point(p)
                    && u.has_grenade()
                    && !u.smoke_spent
                    && distance(u.pos, p) <= GRENADE_RANGE
            }
            HullSmoke => u.has_launcher() && !u.smoke_spent,
            AttackGround(p) => {
                p.iter()
                    .all(|v| v.is_finite() && v.abs() <= self.map().size * 0.5)
                    && can_attack(combat::TargetClass::Ground, p, false)
            }
            Attack(id) => self.index(id).is_some_and(|i| {
                let target = &self.units[i];
                target.team != u.team
                    && can_attack(target.target_class(), target.pos, u.looks_up_at(target))
                    && self.visible(target)
            }),
            AttackBuilding(id) => self.building(id).is_some_and(|site| {
                site.hp > 0.
                    && self.known_site(u.team, id)
                    && can_attack(combat::TargetClass::Ground, site.pos, false)
            }),
            Garrison(b) => u.can_enter_building() && self.available_building(b, u.team),
            Ungarrison => u.building.is_some(),
            Mount(id) => {
                u.on_foot()
                    && u.building.is_none()
                    && self.index(id).is_some_and(|i| {
                        let carrier = &self.units[i];
                        carrier.team == u.team
                            && carrier.present()
                            && !carrier.returning
                            && self.passengers(id) < carrier.data().capacity as usize
                    })
            }
            Unload => self.passengers(u.id) > 0 && self.map().walkable(u.pos),
            DigIn => u.data().category == "INF" && u.on_foot() && u.building.is_none(),
            Sell => {
                u.data().capacity > 0 && u.data().weapons.is_empty() && self.passengers(u.id) == 0
            }
            Stop | ReturnFire(_) => true,
            _ => false,
        }
    }

    pub(super) fn drawn_formation_count(
        &mut self,
        owner: usize,
        movement: Travel,
        slots: &[(u32, Point)],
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
        for &(id, dest) in slots {
            accepted += self.command_count(owner, &[id], movement.order_at(dest), false);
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
        let Some(indices) = self.command_indices(owner, ids) else {
            return 0;
        };
        if let Mount(clicked) = action
            && indices
                .iter()
                .any(|&i| self.units[i].id == clicked && self.units[i].data().capacity > 0)
        {
            let carriers = indices
                .iter()
                .copied()
                .filter(|&j| self.units[j].data().capacity > 0)
                .collect::<Vec<_>>();
            let mut count = 0;
            for i in indices {
                let u = &self.units[i];
                if !u.can_enter_building() {
                    continue;
                }
                let nearest = carriers
                    .iter()
                    .map(|&j| &self.units[j])
                    .filter(|c| {
                        self.may_order(u, Mount(c.id))
                            && self
                                .units
                                .iter()
                                .filter(|v| {
                                    v.id != u.id
                                        && (v.mounted == Some(c.id)
                                            || v.orders.contains(&Mount(c.id)))
                                })
                                .count()
                                < c.data().capacity as usize
                    })
                    .min_by_key(|c| (distance(u.pos, c.pos).to_bits(), c.id))
                    .map(|c| c.id);
                if let Some(id) = nearest {
                    count += self.command_units(owner, vec![i], Mount(id), queue);
                }
            }
            return count;
        }
        // A passenger can queue the drop before the two units meet.
        if queue && matches!(action, UnloadAt(_)) {
            let mut carriers = Vec::new();
            for i in indices {
                let u = &self.units[i];
                let j = match u.orders.last() {
                    Some(Mount(id)) => self.index(*id),
                    _ => Some(i),
                };
                if let Some(j) = j
                    && self.units[j].owner == owner
                    && !carriers.contains(&j)
                {
                    carriers.push(j);
                }
            }
            return self.command_units(owner, carriers, action, true);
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
        let queue = queue && action.queueable();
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
        let mut spots = match action {
            Reposition(p) => Some(p),
            _ => action.waypoint(),
        }
        .map(|p| {
            let air_only = indices.iter().all(|&i| self.units[i].can_fly());
            self.group_slots(p, indices.len(), air_only)
        })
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
        for i in indices {
            let action = spots.next().map_or(action, |p| action.at(p));
            if matches!(action, Reposition(_)) && !self.may_order(&self.units[i], action) {
                accepted -= 1;
                continue;
            }
            let u = &mut self.units[i];
            match action {
                FaceDefense(angle) => u.defense_heading = Some(angle.rem_euclid(2. * PI)),
                Reposition(p) => {
                    let id = u.id;
                    u.stop();
                    u.pos = p;
                    for squad in &mut self.units {
                        if squad.mounted == Some(id) {
                            squad.pos = p;
                        }
                    }
                }
                SmokeGrenade(p) => self.deploy_smoke(i, Some(p)),
                HullSmoke => self.deploy_smoke(i, None),
                Stop => u.stop(),
                // A repeated group order starts the remaining squads without
                // erasing work or attacks already queued behind the dig.
                DigIn if u.orders.first() == Some(&DigIn) => {}
                Evacuate => u.evacuate(size),
                ReturnFire(value) => {
                    u.return_fire = value;
                    u.retaliate = None;
                }
                Unload => {
                    if self.unload(i) {
                        self.units[i].stop();
                    } else {
                        accepted -= 1;
                    }
                }
                _ => {
                    if !queue {
                        // Redirecting a march needn't restart an active lock.
                        if action.waypoint().is_some() && u.target.is_some() {
                            u.clear_route();
                        } else {
                            u.stop();
                        }
                    }
                    u.orders.push(action);
                    if u.orders.len() == 1 {
                        self.plan(i);
                    }
                }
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
    pub fn align_line(&self, slots: &mut [(u32, Point)]) {
        if slots.len() < 2 {
            return;
        }
        let mut points: Vec<_> = slots.iter().map(|s| s.1).collect();
        let units = slots
            .iter()
            .filter_map(|&(id, _)| self.index(id).map(|i| &self.units[i]));
        assign_flanks(units, &mut points, false);
        for (slot, point) in slots.iter_mut().zip(points) {
            slot.1 = point;
        }
    }

    /// Expand a group around its order point, retaining access to the same
    /// flag and compressing around narrow crossings. The first unit goes to
    /// the exact click, which is important for boarding and relay objectives.
    pub(super) fn formation(&self, center: Point, count: usize) -> Vec<Point> {
        self.group_slots(center, count, false)
    }

    fn group_slots(&self, center: Point, count: usize, air_only: bool) -> Vec<Point> {
        if count <= 1 {
            return vec![center];
        }
        let map = self.map();
        let zone = map.zones.iter().find(|z| inside(center, z.pos, z.size));
        let mut spots = vec![center];
        let spacing = (map.size * 0.016).min(230.);
        for scale in [1., 0.5, 0.25, 0.125, 0.0625] {
            let pitch = spacing * scale;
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

    fn plan(&mut self, i: usize) {
        let u = &self.units[i];
        let Some(&action) = u.orders.first() else {
            return;
        };
        let pos = u.pos;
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
            _ => action.waypoint(),
        };
        if let Some(p) = dest {
            let path = u.route_to(self.map(), p);
            let u = &mut self.units[i];
            u.returning = action == Sell;
            u.dug_in = false;
            u.path = path;
        }
    }

    fn next_order(&mut self, i: usize) {
        let u = &mut self.units[i];
        let waypoint = u.orders.first().and_then(|a| a.waypoint()).is_some();
        if !u.orders.is_empty() {
            u.orders.remove(0);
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

    fn unload(&mut self, i: usize) -> bool {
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
        let id = self.units[i].id;
        let mut unloaded = false;
        for j in 0..self.units.len() {
            if self.units[j].mounted != Some(id) {
                continue;
            }
            let mut rng = self.rng;
            let point = self.dismount_position(i, &self.units[j], pos, &mut rng);
            if point.is_none() && self.units[i].alive() {
                continue;
            }
            self.rng = rng;
            let u = &mut self.units[j];
            u.pos = point.unwrap_or(pos);
            u.mounted = None;
            u.stop();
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
        u.dug_in = false;
        true
    }

    fn perform(&mut self, i: usize, action: Action, traffic: &Traffic) {
        let map = self.map();
        match action {
            Move(_) | Fast(_) | UnloadAt(_) | AttackMove(_) | Reverse(_) | Sell => {
                let u = &self.units[i];
                let shared_gate = action == Sell
                    && traffic.at_entrance(u, self.nearest_entry(u.team, u.pos), map);
                if !shared_gate {
                    self.units[i].drive(map, matches!(action, Reverse(_)), traffic);
                    if !self.units[i].path.is_empty() {
                        return;
                    }
                }
                if let UnloadAt(p) = action
                    && distance(self.units[i].pos, p) < 30.
                    && map.walkable(self.units[i].pos)
                {
                    self.unload(i);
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
            Pickup(id) => return self.drive_pickup(i, id, traffic),
            Mount(id) => {
                if let Some(j) = self.index(id)
                    && self.may_order(&self.units[i], action)
                {
                    let dest = self.units[j].pos;
                    let paired = self.units[j].orders.first() == Some(&Pickup(self.units[i].id));
                    if distance(self.units[i].pos, dest) < BOARDING_RANGE {
                        self.units[i].mounted = Some(id);
                        self.units[i].pos = dest;
                        if paired {
                            self.assign_pickup(j);
                        }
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

    pub(super) fn advance_units(&mut self) {
        let map = self.map();
        let mut sources = Vec::new();
        let mut trucks = Vec::new();
        for u in &self.units {
            let radius = u.data().supply_radius();
            if radius > 0. && u.present() && u.orders.is_empty() && !u.routing {
                let source = (u.id, u.team, u.pos, radius);
                sources.push(source);
                if u.data().id == "support_truck" {
                    trucks.push(source);
                }
            }
        }
        let mut traffic = Traffic::new(&self.units);
        for i in 0..self.units.len() {
            if !self.units[i].present() || self.units[i].train() {
                continue;
            }
            let u = &mut self.units[i];
            let start = u.pos;
            let heading = u.heading;
            if u.plane() {
                if u.needs_evac(self.tick, map.size) {
                    u.evacuate(map.size);
                }
                if u.evacuating() {
                    u.drive(map, false, &traffic);
                    continue;
                }
            }
            u.repair(map, &sources);
            u.service_smoke(&trucks);
            for cooldown in &mut u.timers {
                *cooldown = if *cooldown > 0. { *cooldown - STEP } else { 0. };
            }
            if u.morale < 100. {
                self.recover(i, &traffic);
            }
            if !self.units[i].routing {
                let action = self.units[i].orders.first().copied();
                // Only deliberate attacks and attack-move can hold the unit
                // in place. Other orders run first so a traffic stop counts
                // as stationary and a shot never replaces the planned route.
                if let Some(order) = action
                    && (matches!(
                        order,
                        Attack(_) | AttackBuilding(_) | AttackGround(_) | SmokeShell(_)
                    ) || matches!(order, AttackMove(_)) && !self.units[i].return_fire)
                {
                    if !self.engage_in_traffic(i, action, &traffic, start, heading) {
                        self.perform(i, order, &traffic);
                    }
                } else {
                    if let Some(action) = action {
                        self.perform(i, action, &traffic);
                    }
                    if self.units[i].present() {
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
                && map.zones.iter().any(|z| inside(u.pos, z.pos, z.size))
                && map.walkable(u.pos)
            {
                u.landing_ticks += 1;
            }
            traffic.finish(i, u);
        }
        // Sample all ground positions after movement, before unloading
        // passengers from destroyed vehicles or removing combat losses.
        self.land_shells();
        for i in 0..self.units.len() {
            if let Some(id) = self.units[i].mounted
                && let Some(carrier) = self.index(id)
            {
                if !self.units[carrier].alive() {
                    self.unload(carrier);
                } else {
                    self.units[i].pos = self.units[carrier].pos;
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
        let map = self.map();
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
            self.units[i].morale =
                (u.morale + 2. * gain * STEP + if commander { 0.1 } else { 0. }).min(100.);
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
        if u.morale >= 30. || !enemy_exists {
            u.routing = false;
            u.morale = 30.;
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
                for _ in 0..10 * HZ {
                    let straight = u.path.len() == 2;
                    let pos = u.pos;
                    u.move_tick(map, true);
                    assert_ne!(u.pos, pos);
                    assert!(map.segment_open(pos, u.pos));
                    if straight {
                        assert_eq!(u.heading, heading);
                    }
                    if u.path.is_empty() {
                        break;
                    }
                }
                assert_eq!(u.pos, end);
                assert!((u.heading.sin() + side).abs() < 1e-4);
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
    fn reverse_steers_into_a_sideways_retreat_without_delaying_or_slowing_it() {
        let map = maps::get(0);
        let kind = catalog()
            .units
            .iter()
            .position(|u| u.id == "sdf_bastion_mbt")
            .unwrap();
        let mut tank = Unit {
            kind,
            pos: [-2200., 0.],
            path: vec![[-2200., 320.]],
            ..Default::default()
        };
        let start = tank.pos;
        let mut sideways = 0.;
        let mut paved_ticks = 0;
        for _ in 0..2 * HZ {
            let old = tank.pos;
            paved_ticks += u32::from(map.paved(old));
            let heading = tank.heading;
            tank.move_tick(map, true);
            assert!(tank.pos[1] > old[1]);
            assert!((tank.heading - heading).abs() <= tank.data().rotation * STEP + 1e-5);
            if tank.heading.cos().abs() > std::f32::consts::FRAC_1_SQRT_2 {
                sideways += distance(old, tank.pos);
            }
        }
        let travelled = distance(start, tank.pos);
        eprintln!(
            "Bastion reversed {travelled:.1} m in two seconds, {sideways:.1} m off axis by over 45 degrees"
        );
        // The turn crosses the edge of the road. Reverse must retain
        // half the listed speed on each surface throughout the turn.
        assert!((1..2 * HZ).contains(&paved_ticks));
        let field_ticks = 2 * HZ - paved_ticks;
        let expected = (tank.data().road_mps() * paved_ticks as f32
            + tank.data().field_mps() * field_ticks as f32)
            * STEP
            * 0.5;
        assert!((travelled - expected).abs() < 0.1);
        assert!(sideways < 5.);
        assert!((tank.heading + PI / 2.).abs() < 1e-4);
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
            unit.move_tick(map, reverse);
            assert!(map.walkable(unit.pos));
            assert!(map.segment_open(previous, unit.pos));
            assert_ne!(unit.pos, previous, "stuck at {:?}", unit.pos);
        }
        assert_eq!(unit.pos, destination);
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
        // One reverse step rounds up to the next representable position.
        let mut mover = Unit {
            kind: catalog()
                .units
                .iter()
                .position(|u| u.id == "sdf_armored_transport")
                .unwrap(),
            pos: start,
            ..Default::default()
        };
        let step = mover.data().road_mps() * STEP * 0.5;
        let destination = [start[0] + step, start[1]];
        assert!(distance(start, destination) > step);
        mover.path.push(destination);
        mover.move_tick(map, true);
        assert_eq!(mover.pos, destination);
        assert!(mover.path.is_empty());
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
        let spots = s.formation(center, 3);
        assert_eq!(spots.len(), 3);
        let kind = catalog()
            .units
            .iter()
            .position(|u| u.id == "sdf_bastion_mbt")
            .unwrap();
        s.units = [0, 2, 1]
            .into_iter()
            .enumerate()
            .map(|(index, i)| Unit {
                id: index as u32 + 1,
                pos: spots[i],
                kind,
                hp: 10.,
                ..Default::default()
            })
            .collect();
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

use super::*;
use Action::*;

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
    fn waypoint(self) -> Option<Point> {
        match self {
            Move(p) | Fast(p) | Reverse(p) | AttackMove(p) => Some(p),
            _ => None,
        }
    }

    fn at(self, p: Point) -> Self {
        match self {
            Move(_) => Move(p),
            Fast(_) => Fast(p),
            Reverse(_) => Reverse(p),
            AttackMove(_) => AttackMove(p),
            _ => self,
        }
    }
}

impl Unit {
    pub(super) fn stop(&mut self) {
        self.path.clear();
        self.movement_residual = [0.; 2];
        self.orders.clear();
        self.returning = false;
        self.elapsed = 0;
        self.target = None;
        self.aim = 0;
    }

    pub(super) fn move_tick(&mut self, map: &maps::Map, reverse: bool) {
        let Some(&next) = self.path.first() else {
            return;
        };
        let data = self.data();
        let distance = distance(self.pos, next);
        if !reverse && distance > 0. {
            let angle = (next[1] - self.pos[1]).atan2(next[0] - self.pos[0]);
            let turn = (angle - self.heading + PI).rem_euclid(2. * PI) - PI;
            let limit =
                data.rotation * STEP * (1. + data.veterancy_bonus * 0.3 * self.veterancy as f32);
            self.heading += turn.clamp(-limit, limit);
        }
        // MatchRules.travelMetresPerSecond uses the listed road pace on
        // kilometre boards. Fast orders affect the route, not this scale.
        let step = data.road
            * STEP
            * (1. + 0.2 * data.veterancy_bonus * self.veterancy as f32)
            * if reverse { 0.5 } else { 1. };
        // Sweep the final short hop as well. A fast tick may completely
        // span a tree, leaving both endpoints clear.
        if !self.airborne() && distance <= step && !map.segment_open(self.pos, next) {
            self.movement_residual = [0.; 2];
            self.path = map.route(self.pos, *self.path.last().unwrap(), false);
            return;
        }
        if distance > step {
            // At 50 km from the origin each f32 addition rounds to 4 mm.
            // Carry that error into the next tick so a long diagonal move
            // stays on the segment the route planner checked.
            let delta = [0, 1]
                .map(|i| (next[i] - self.pos[i]) * step / distance + self.movement_residual[i]);
            let p = [0, 1].map(|i| self.pos[i] + delta[i]);
            if !self.airborne() && !map.segment_open(self.pos, p) {
                self.movement_residual = [0.; 2];
                if let Some(&end) = self.path.last() {
                    self.path = map.route(self.pos, end, false);
                }
                return;
            }
            if p != next {
                self.movement_residual = [0, 1].map(|i| delta[i] - (p[i] - self.pos[i]));
                self.pos = p;
                return;
            }
        }
        self.pos = next;
        self.movement_residual = [0.; 2];
        self.path.remove(0);
    }

    fn repair(&mut self, map: &maps::Map) {
        let data = self.data();
        if !self.orders.is_empty()
            || self.routing
            || self.building.is_some()
            || self.hp >= data.hp
                && self
                    .ammo
                    .iter()
                    .zip(&data.weapons)
                    .all(|(n, w)| *n == w.ammo)
            || !map.entries[self.team]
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
            for (n, w) in self.ammo.iter_mut().zip(&data.weapons) {
                *n = w.ammo;
            }
        }
    }
}

impl State {
    /// The HUD checks its filtered snapshot. Authority checks again before entry.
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
            if u.team != team || slots <= 1 {
                return false;
            }
            slots -= 1;
        }
        site.hp > 0.
    }

    pub(super) fn passengers(&self, id: u32) -> usize {
        self.units.iter().filter(|u| u.mounted == Some(id)).count()
    }

    fn may_order(&self, u: &Unit, action: Action) -> bool {
        if !u.present() || u.routing || u.returning && action != Stop {
            return false;
        }
        if let Some(p) = action.waypoint() {
            return u.building.is_none()
                && p.iter()
                    .all(|x| x.is_finite() && x.abs() <= self.map().size * 0.5)
                && (u.airborne() || self.map().walkable(p));
        }
        if self.phase != Phase::Playing
            && !matches!(action, Stop | ReturnFire(_) | Garrison(_) | Mount(_))
        {
            return false;
        }
        match action {
            Attack(id) => {
                !u.data().weapons.is_empty()
                    && self.index(id).is_some_and(|i| {
                        self.units[i].team != u.team && self.visible(&self.units[i])
                    })
            }
            AttackBuilding(id) => {
                self.buildings.get(id).is_some_and(|&hp| hp > 0.)
                    && u.data().weapons.iter().any(|w| w.ground && w.damage > 0.)
            }
            Garrison(b) => {
                u.building.is_none() && u.on_foot() && self.available_building(b, u.team)
            }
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

    pub(super) fn drawn_formation(
        &mut self,
        owner: usize,
        movement: Travel,
        slots: &[(u32, Point)],
    ) -> bool {
        if slots.is_empty() || slots.len() > self.units.len() {
            return false;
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
                return false;
            }
        }
        let mut accepted = false;
        for &(id, dest) in slots {
            accepted |= self.command(owner, &[id], movement.order_at(dest), false);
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
        if ids.is_empty() || ids.len() > self.units.len() {
            return false;
        }
        let mut indices = Vec::with_capacity(ids.len());
        for &id in ids {
            let Some(i) = self.index(id) else {
                return false;
            };
            let u = &self.units[i];
            if u.owner != owner || u.team != self.side(owner) || indices.contains(&i) {
                return false;
            }
            indices.push(i);
        }
        if action == Sell && self.phase == Phase::Lobby {
            return self.refund_deployment(owner, &indices);
        }
        // Resolve blocked endpoints on the host for local and network moves.
        // An air-only order can still target open water or an obstacle.
        let action = match action.waypoint() {
            Some(p) if indices.iter().any(|&i| !self.units[i].airborne()) => self
                .map()
                .nearby_ground(p)
                .map_or(action, |dest| action.at(dest)),
            _ => action,
        };
        // Check ownership of the entire selection before changing orders. A
        // mixed friendly group may include units that cannot perform a task.
        indices.retain(|&i| {
            let u = &self.units[i];
            self.may_order(u, action)
                && (!queue || u.orders.len() < 32)
                && !(queue
                    && action.waypoint().is_some()
                    && u.orders
                        .iter()
                        .any(|a| matches!(a, DigIn | Garrison(_) | Mount(_))))
        });
        if indices.is_empty() {
            return false;
        }
        let mut spots = action
            .waypoint()
            .map(|p| self.formation(p, indices.len()))
            .unwrap_or_default()
            .into_iter();
        for i in indices {
            let action = spots.next().map_or(action, |p| action.at(p));
            let u = &mut self.units[i];
            match action {
                Stop => u.stop(),
                ReturnFire(value) => {
                    u.return_fire = value;
                    u.retaliate = None;
                }
                Unload => {
                    u.stop();
                    self.unload(i);
                }
                _ => {
                    if !queue
                        || !(action.waypoint().is_some()
                            || matches!(action, Attack(_) | AttackBuilding(_)))
                    {
                        u.stop();
                    }
                    u.orders.push(action);
                    if u.orders.len() == 1 {
                        self.plan(i);
                    }
                }
            }
        }
        true
    }

    /// Expand a group around its order point, retaining access to the same
    /// flag and compressing around narrow crossings. The first unit goes to
    /// the exact click, which is important for boarding and relay objectives.
    pub(super) fn formation(&self, center: Point, count: usize) -> Vec<Point> {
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
                        || !map.walkable(p)
                        || !map.segment_open(center, p)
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
            Sell => Some(self.nearest_entry(u.team, pos)),
            Garrison(b) => self
                .building(b)
                .and_then(|site| self.map().nearby_ground(site.pos)),
            Mount(id) => self.index(id).map(|j| self.units[j].pos),
            _ => action.waypoint(),
        };
        if let Some(p) = dest {
            let path = if u.airborne() {
                vec![p]
            } else {
                self.map().route(pos, p, matches!(action, Fast(_) | Sell))
            };
            let u = &mut self.units[i];
            u.returning = action == Sell;
            u.dug_in = false;
            u.path = path;
        }
    }

    fn next_order(&mut self, i: usize) {
        let u = &mut self.units[i];
        if !u.orders.is_empty() {
            u.orders.remove(0);
        }
        u.elapsed = 0;
        u.path.clear();
        u.aim = 0;
        u.target = None;
        u.returning = false;
        self.plan(i);
    }

    fn unload(&mut self, i: usize) {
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
        for u in &mut self.units {
            if u.mounted != Some(id) {
                continue;
            }
            let angle = draw(&mut self.rng) * 2. * PI;
            let radius = 3. + draw(&mut self.rng) * 2.;
            let point = [pos[0] + radius * angle.cos(), pos[1] + radius * angle.sin()];
            u.pos = if map.walkable(point) { point } else { pos };
            u.mounted = None;
            u.stop();
        }
    }

    fn perform(&mut self, i: usize, action: Action) {
        let map = self.map();
        match action {
            Move(_) | Fast(_) | AttackMove(_) | Reverse(_) | Sell => {
                self.units[i].move_tick(map, matches!(action, Reverse(_)));
                if !self.units[i].path.is_empty() {
                    return;
                }
                if action == Sell {
                    let u = &self.units[i];
                    if distance(u.pos, self.nearest_entry(u.team, u.pos)) <= 5. {
                        if u.owner < 2 {
                            self.credits[u.owner] += u.data().cost;
                        } else {
                            self.cpu[u.owner - 2].credits += u.data().cost;
                        }
                        self.units[i].hp = 0.;
                    }
                }
            }
            Mount(id) => {
                if let Some(j) = self.index(id)
                    && self.may_order(&self.units[i], action)
                {
                    let dest = self.units[j].pos;
                    if distance(self.units[i].pos, dest) < 3. {
                        self.units[i].mounted = Some(id);
                        self.units[i].pos = dest;
                    } else {
                        if self.units[i].path.is_empty()
                            || self.tick.is_multiple_of(HZ)
                                && self.units[i].path.last() != Some(&dest)
                        {
                            self.plan(i);
                        }
                        self.units[i].move_tick(map, false);
                        return;
                    }
                }
            }
            Garrison(b) => {
                if self.available_building(b, self.units[i].team)
                    && let Some(site) = self.building(b)
                {
                    let u = &mut self.units[i];
                    let at_door = map
                        .nearby_ground(site.pos)
                        .is_some_and(|door| distance(u.pos, door) <= 2.);
                    if !at_door && distance(u.pos, site.pos) > 2. {
                        if !u.path.is_empty() {
                            u.move_tick(map, false);
                            return;
                        }
                    } else {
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
                if let Some(exit) = self.units[i]
                    .building
                    .and_then(|b| self.building(b))
                    .and_then(|site| site.exit(map))
                {
                    self.units[i].pos = exit;
                    self.units[i].building = None;
                    self.units[i].dug_in = false;
                }
            }
            DigIn => {
                self.units[i].elapsed += 1;
                if self.units[i].elapsed < 30 * HZ {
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
        for i in 0..self.units.len() {
            if !self.units[i].present() {
                continue;
            }
            let u = &mut self.units[i];
            u.repair(map);
            let gain = 1. + u.data().veterancy_bonus * u.veterancy as f32;
            u.suppression = (u.suppression - 5. * gain * STEP).max(0.);
            for cooldown in &mut u.timers {
                *cooldown = if *cooldown > 0. { *cooldown - STEP } else { 0. };
            }
            if u.morale < 100. {
                self.recover(i);
            }
            if self.units[i].routing {
                continue;
            }
            let action = self.units[i].orders.first().copied();
            // Return fire runs alongside a move, boarding or digging order.
            // Only a deliberate attack or normal attack-move makes it halt.
            if self.units[i].return_fire && !matches!(action, Some(Attack(_) | AttackBuilding(_))) {
                self.engage(i, None);
            } else if self.engage(i, action) {
                continue;
            }
            if let Some(action) = action {
                self.perform(i, action);
            }
        }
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
        self.units.retain(Unit::alive);
    }

    fn recover(&mut self, i: usize) {
        let map = self.map();
        let u = &self.units[i];
        let commander = self.units.iter().any(|c| {
            c.team == u.team
                && c.id != u.id
                && c.present()
                && c.data().commander
                && distance(c.pos, u.pos) <= c.data().aura
        });
        if !u.routing {
            self.units[i].morale =
                (u.morale + 2. * STEP + if commander { 0.1 } else { 0. }).min(100.);
            return;
        }
        let hidden = !self.visible(u);
        let enemy_exists = self
            .units
            .iter()
            .any(|other| other.present() && other.team != u.team);
        let rate = 2. * if hidden { 2. } else { 1. } * if map.cover(u.pos) > 0. { 2. } else { 1. };
        let u = &mut self.units[i];
        u.morale += STEP
            * (rate * (1. + u.data().veterancy_bonus * u.veterancy as f32)
                + if commander { 10. } else { 0. });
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
            if map.walkable(dest) {
                u.path = map.route(u.pos, dest, false);
            }
        }
        u.move_tick(map, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let speed = unit.data().road * if reverse { 0.5 } else { 1. };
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
            [[-24145., -38300.], [-23855., -38300.]],
            [[-4145., -3996.], [-3855., -3996.]],
        ] {
            assert!(!map.segment_open(a, b));
            assert!(!map.clear_sight(a, b));
            check_trip(map, a, b, "sdf_armored_transport", false);
            check_trip(map, b, a, "sdf_armored_transport", true);
        }
    }

    #[test]
    fn rounded_arrival_consumes_the_waypoint_on_the_same_tick() {
        let map = maps::get(3);
        let start = map.entries[0][1];
        // One reverse step rounds up to the next representable position.
        let destination = [start[0] + 2. / 3., start[1]];
        check_trip(map, start, destination, "sdf_armored_transport", true);
    }

    #[test]
    fn transport_reaches_the_far_bank_of_bleak_sound() {
        // The original route clipped the water at the western bridgehead.
        let map = maps::get(3);
        check_trip(
            map,
            map.entries[0][1],
            [44_000., -36_000.],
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
            [16_125.389, -51_629.7],
            "sdf_trooper",
            true,
        );
    }
}

#[cfg(test)]
mod formation_tests {
    use super::*;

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

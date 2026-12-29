//! Commander decisions use public capture status and the same contact checks
//! as human orders. A CPU has exactly the same income, deck and arrival queues.
use super::*;
mod centre;
mod command;
mod deployment;
mod groups;
mod support;
use groups::Task;
mod objectives;
mod purchases;
mod recovery;
mod strategy;
mod style;
mod tactics;
mod transport;
mod travel;
use command::{Preference, command_card, commander_limit};
use objectives::Objective;
use strategy::Plan;
use style::PlayStyle;
use tactics::{Contact, Role, safe_flight};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BotMemory {
    plans: Vec<Plan>,
    pickups: Vec<transport::Pickup>,
    losses: Vec<purchases::Loss>,
}

impl State {
    pub fn bot(&mut self, seat: usize) {
        if seat > 1 {
            return;
        }
        let team = self.team(seat);
        match self.phase {
            Phase::Lobby if !self.ready[seat] => {
                if !self.units.iter().any(|u| u.owner == team) && !self.bot_opening(team) {
                    self.apply(seat, Order::Starter);
                }
                self.apply(seat, Order::Ready);
            }
            Phase::Playing => self.think(team, self.difficulty),
            _ => {}
        }
    }

    pub(super) fn think(&mut self, owner: usize, difficulty: usize) {
        // Deliveries append at the end of the previous step. Choose a route
        // before their first movement tick, even between strategy decisions.
        if self.tick > 0 {
            let map = &self.map().clone();
            for u in self
                .units
                .iter_mut()
                .rev()
                .take_while(|u| u.born == self.tick)
            {
                if u.owner == owner {
                    u.plan_march(map);
                }
            }
        }
        // Escape on a short reaction clock, independent of the strategy
        // review. This also covers automatic counter-battery and smoke.
        if self.tick.is_multiple_of(HZ / 2) {
            self.relocate_batteries(owner);
        }
        // Strategy review and tactical reaction periods, in seconds.
        const PERIODS: [(u32, u32); DIFFICULTIES.len()] = [(12, 3), (7, 2), (4, 1)];
        let (review_seconds, reaction_seconds) = PERIODS[difficulty];
        let interval = review_seconds * HZ;
        let review = self.tick.is_multiple_of(interval) || self.tick.is_multiple_of(INCOME_TICKS);
        let reaction = reaction_seconds * HZ;
        if review || self.tick.is_multiple_of(reaction) {
            self.assault_orders(owner);
        }
        if review || self.tick.is_multiple_of(reaction) && self.needs_smoke(owner) {
            if self.bot_memory.plans.len() <= owner {
                self.bot_memory.plans.resize_with(owner + 1, Plan::default);
            }
            let mut plan = std::mem::take(&mut self.bot_memory.plans[owner]);
            if review {
                self.decide(owner, &mut plan);
            } else {
                // Personal smoke is an immediate order. Don't advance strategy,
                // purchase, retask or refresh contact memory between reviews.
                self.screen_exposed(owner, &self.contacts(self.side(owner)), &mut plan);
            }
            self.bot_memory.plans[owner] = plan;
        }
    }

    fn decide(&mut self, owner: usize, plan: &mut Plan) {
        let team = self.side(owner);
        let map = &self.map().clone();
        let style = PlayStyle::from_deck(self.account(owner).0);
        let swift = matches!(style, PlayStyle::Recon | PlayStyle::AirPower);
        let enemies = self.contacts(team);
        let terrain = self.terrain.observed(team);
        let contact_distance = if swift { 1000. } else { 850. };
        let close_to_enemy = |pos| {
            enemies
                .iter()
                .any(|e| distance(e.pos, pos) < contact_distance)
        };
        plan.screens.retain(|&(_, until)| until > self.tick);
        let screens = self.screen_exposed(owner, &enemies, plan);
        self.resume_transports(owner, &close_to_enemy);
        let mut assigned = self.command_targets(team);
        let risks = plan.risks(self.tick, &enemies);
        let mut flags = self.objectives(owner, &assigned, &risks);
        plan.update(self, owner, &mut flags);
        plan.prepare_centre(self, owner, style);
        plan.recovering.retain(|&id| self.index(id).is_some());
        plan.paused.retain(|&id| self.index(id).is_some());
        let local_style =
            PlayStyle::for_objective(self.account(owner).0, plan.focus.map(|j| &flags[j]));
        plan.report.secondary_style_decisions += u32::from(local_style != style);
        plan.coordinate(self, owner, local_style, &flags);
        let screen = centre::screen(self, owner, style);
        let mut screen_roles = [
            Some(Role::Recon),
            Some(Role::AntiAir),
            Some(Role::Helicopter),
        ];
        plan.releasing.retain(|&id| self.index(id).is_some());
        self.request_supply_vehicle(owner, plan);
        let supplied = self.supply_batteries(owner);
        let mut free = Vec::new();
        let mut relay = self
            .relay
            .as_ref()
            .filter(|r| !r.resolved && r.can_pull(team))
            .map(|r| r.pos);
        for i in 0..self.units.len() {
            let u = &self.units[i];
            if u.owner != owner || !u.present() || u.train() || u.routing || u.returning {
                continue;
            }
            let id = u.id;
            if u.close.engaged
                || u.close.flight_ticks > 0
                || u.missile_warning(&self.pending_shots, self.tick + 1)
                    .is_some()
                || u.data().melee() && matches!(u.orders.last(), Some(Action::Attack(_)))
            {
                continue;
            }
            if u.data().supply_capacity > 0 || supplied.contains(&id) {
                continue;
            }
            if u.can_counter_battery()
                && matches!(
                    u.orders.first(),
                    Some(Action::Mount(_) | Action::Fast(_) | Action::Face(_))
                )
            {
                continue;
            }
            if self
                .bot_memory
                .pickups
                .iter()
                .any(|p| p.squad == id || p.carrier == id)
                || self.disperse_gun(i)
                || plan.maintain(self, i, close_to_enemy(self.units[i].pos))
            {
                continue;
            }
            let u = &self.units[i];
            let at = map
                .zones
                .iter()
                .position(|z| inside(u.pos, self.zone_position(z.pos), z.size));
            if u.building.is_some() {
                // Free an excess garrison only if it can actually reach the
                // objective. Keep the last guard on the flag.
                if !plan.defending()
                    && u.orders.is_empty()
                    && !u.data().commander
                    && let Some(j) = at
                    && flags[j].guards > 1
                    && flags[j].contacts == 0
                    && self.zones[j].owner == Some(team)
                    && let Some(k) = plan.focus
                    && k != j
                    && distance(u.pos, map.zones[k].pos)
                        < u.data().field_mps() * ((self.duration() - self.tick) / HZ) as f32
                    && self.command(owner, &[id], Action::Ungarrison, false)
                {
                    flags[j].guards -= 1;
                    plan.releasing.push(id);
                }
                continue;
            }
            // A movement order is legal only after the exit has completed.
            if let Some(n) = plan.releasing.iter().position(|&v| v == id) {
                plan.releasing.swap_remove(n);
                if let Some(j) = plan.focus
                    && !plan.defending()
                    && at != Some(j)
                {
                    free.push((i, Some(j)));
                    continue;
                }
            }
            let close = close_to_enemy(u.pos);
            let loaded = u.data().capacity > 0 && self.passengers(id) > 0;
            if self.direct_commander(i, at, loaded, &mut assigned, plan, &risks) {
                continue;
            }
            let u = &self.units[i];
            if u.data().capacity > 0 {
                // Park with the deployed gun and honour its next pickup.
                if matches!(u.orders.first(), Some(Action::Pickup(_)))
                    || !loaded
                        && self
                            .units
                            .iter()
                            .any(|gun| gun.last_tow == Some(id) && gun.present())
                {
                    continue;
                }
                if loaded
                    && let Some(gun) = self
                        .units
                        .iter()
                        .find(|gun| gun.mounted == Some(id) && gun.can_counter_battery())
                {
                    if gun.hitched() {
                        if u.orders.is_empty() {
                            self.command(owner, &[id], Action::Unload, false);
                        }
                    } else if !matches!(u.orders.first(), Some(Action::UnloadAt(_))) {
                        // Mortars ride as passengers. Drop them behind the
                        // push, outside the first line of direct fire.
                        let zone = plan.focus.unwrap_or_else(|| {
                            (0..map.zones.len())
                                .min_by_key(|&j| distance(map.zones[j].pos, u.pos).to_bits())
                                .unwrap()
                        });
                        let dest = self.field_position(
                            team,
                            Role::Other,
                            gun.data(),
                            zone,
                            &flags[zone],
                            map.zones[zone].pos,
                        );
                        let dest = self.battery_site(
                            team,
                            gun.data(),
                            Some(gun.id),
                            dest,
                            Some(map.zones[zone].pos),
                        );
                        self.command(owner, &[id], Action::UnloadAt(dest), false);
                    }
                    continue;
                }
            }
            if loaded && self.drop_passengers(i, at, close) {
                continue;
            }
            if plan
                .centre
                .as_ref()
                .is_some_and(|c| c.secure(self, i, at, &risks))
            {
                continue;
            }
            let u = &self.units[i];
            if !loaded && u.data().weapons.is_empty() {
                self.command(owner, &[id], Action::Sell, false);
                continue;
            }
            if u.data().towed() && matches!(u.orders.first(), Some(Action::Mount(_))) {
                continue;
            }
            if u.indirect() && plan.fire_support(self, i, &enemies, &screens) {
                continue;
            }
            if !loaded && self.intercept(i, &enemies) {
                continue;
            }
            let u = &self.units[i];
            let exposed = u.on_foot() && enemies.iter().any(|c| self.exposed_to(u, c));
            let shelter = if exposed || at.is_some() {
                self.nearby_shelter(u, at, terrain.craters())
            } else {
                None
            };
            if exposed && let Some(p) = shelter {
                if p == u.pos {
                    continue;
                }
                // A normal move stops to fire. Dash first, then resume
                // the squad's original march if the contact breaks.
                let march = u.orders.first().copied();
                if self.command(owner, &[id], Action::Fast(p), false) {
                    if let Some(order) = march {
                        self.command(owner, &[id], order, true);
                    }
                    continue;
                }
            }
            let u = &self.units[i];
            if !loaded
                && let Some(p) = self.armour_lane(u, &enemies)
                && self.command(owner, &[id], Action::Move(p), false)
            {
                plan.report.lane_changes += 1;
                continue;
            }
            let u = &self.units[i];
            if u.can_fly() && !loaded {
                let goal = u.path.last().copied().unwrap_or(u.pos);
                if !safe_flight(&risks, u.pos, goal, u.plane()) {
                    free.push((i, None));
                    continue;
                }
            }
            if let Some(p) = relay
                && !u.can_fly()
                && distance(p, u.pos) < u.data().road_mps() * 60.
            {
                relay = None;
                self.command(owner, &[id], Action::Move(p), false);
                continue;
            }
            if let Some(j) = screen
                && at.is_none()
                && !close
                && u.orders.is_empty()
                && (!u.can_fly() || safe_flight(&risks, u.pos, map.zones[j].pos, false))
            {
                let role = self.field_role(u);
                if let Some(slot) = screen_roles.iter_mut().find(|r| **r == Some(role)) {
                    *slot = None;
                    free.push((i, Some(j)));
                    continue;
                }
            }
            if !close && let Some(task) = plan.task(self, u) {
                match task {
                    Task::Wait => {
                        if !u.orders.is_empty() {
                            self.command(owner, &[id], Action::Stop, false);
                        }
                    }
                    Task::Rally(p) => {
                        if u.path.last() != Some(&p) {
                            self.command(owner, &[id], Action::Fast(p), false);
                        }
                    }
                    Task::Advance(j) => {
                        let z = &map.zones[j];
                        if !u.path.last().is_some_and(|&p| inside(p, z.pos, z.size)) {
                            free.push((i, Some(j)));
                        }
                    }
                }
                continue;
            }
            if !u.path.is_empty() || !u.orders.is_empty() {
                continue;
            }
            if let Some(j) = at {
                let z = &map.zones[j];
                if matches!(style, PlayStyle::InfantrySupport | PlayStyle::AirPower)
                    && self.zones[j].contested
                    && !close
                    && !loaded
                    && Role::of(u.data()) == Role::Recon
                    && let Some(p) = self.scout_patrol(u, j)
                    && self.command(owner, &[id], Action::Move(p), false)
                {
                    flags[j].incoming += 1;
                    continue;
                }
                let u = &self.units[i];
                if u.on_foot()
                    && let Some(b) = (0..self.buildings.len()).find(|&b| {
                        self.building(b)
                            .is_some_and(|house| inside(house.pos, z.pos, z.size))
                            && self.buildings[b] > 0.
                            && self.known_site(team, b)
                            && !enemies.iter().any(|e| e.building == Some(b))
                            && !self
                                .units
                                .iter()
                                .any(|f| f.team == team && f.building == Some(b))
                    })
                {
                    let guard = objectives::can_guard(u);
                    if self.command(owner, &[id], Action::Garrison(b), false) {
                        flags[j].incoming += 1;
                        flags[j].guards += usize::from(guard);
                    }
                    continue;
                }
                let c = &self.zones[j];
                if c.owner != Some(team)
                    || c.contested
                    || flags[j].hold(u, z.points)
                    || close
                    || (u.on_foot() && flags[j].incoming == 0)
                {
                    if let Some(p) = shelter
                        && p != u.pos
                    {
                        self.command(owner, &[id], Action::Fast(p), false);
                    }
                    flags[j].incoming += 1;
                    continue;
                }
            }
            free.push((i, None));
        }
        // Plan escorts after the units they protect, regardless of spawn order.
        free.sort_by_key(|&(i, _)| self.field_role(&self.units[i]) == Role::AntiAir);
        for (i, assignment) in free {
            let u = &self.units[i];
            let role = self.field_role(u);
            // Nearby friendly flags normally win on travel cost. Send spare
            // ground troops with the commander once the guards are in place.
            let push_support = plan.pressing()
                && !u.can_fly()
                && !u.indirect()
                && matches!(role, Role::Infantry | Role::Recon | Role::Armour);
            let Some(j) = assignment
                .or_else(|| {
                    plan.focus
                        .filter(|&j| push_support && flags[j].needs_reinforcements())
                })
                .or_else(|| self.priority(team, u.pos, &flags, style, role, &risks))
            else {
                let fallback = if u.plane() {
                    Action::Evacuate
                } else {
                    Action::Move(self.nearest_entry(team, u.pos))
                };
                self.command(owner, &[u.id], fallback, false);
                continue;
            };
            let mut dest = map.zones[j].objective;
            if flags[j].incoming > 0 && !u.can_counter_battery() {
                dest = self
                    .formation(dest, 1 + flags[j].incoming)
                    .pop()
                    .unwrap_or(dest);
            }
            dest = self.field_position(team, role, u.data(), j, &flags[j], dest);
            dest = self.battery_site(team, u.data(), Some(u.id), dest, Some(map.zones[j].pos));
            if u.indirect()
                && let Some(w) = u.data().weapons.first()
                && w.artillery.is_none()
            {
                let behind = [
                    (dest[0] + sign(team) * w.range * 0.8).clamp(-map.size * 0.44, map.size * 0.44),
                    dest[1],
                ];
                if map.walkable(behind) {
                    dest = behind;
                }
            }
            let loaded = self.passengers(u.id) > 0;
            let tow = u.data().towed() && u.last_tow.is_some() && distance(u.pos, dest) > 300.;
            // Armed mechanized escorts stop to fight. Other loaded
            // transports keep moving until the passengers can deploy.
            let escort = style == PlayStyle::Mechanized && !u.data().weapons.is_empty();
            let action =
                if tow || loaded && !escort || u.data().jump_pack() || u.data().assault_bike() {
                    Action::Fast(dest)
                } else {
                    Action::Move(dest)
                };
            let nearby = close_to_enemy(u.pos);
            if self.command(owner, &[u.id], action, false) {
                if !nearby {
                    self.units[i].plan_march(map);
                }
                flags[j].support(role, dest);
                flags[j].incoming += 1;
                if push_support {
                    flags[j].approaching += 1;
                }
            }
        }
        let gate = map.entries[team][1];
        if !self.replace_commander(owner, gate, &assigned, plan) {
            return;
        }
        let mut free_slots = self.free_air_slots(owner).len();
        let mut priority_support = plan.reinforcement_target(self, team, &flags);
        let mut ordered = 0;
        while ordered < 8 {
            let Some(j) = priority_support
                .take()
                .or_else(|| self.priority(team, gate, &flags, style, Role::Other, &enemies))
            else {
                break;
            };
            let dest = map.zones[j].pos;
            if !flags[j].flight_blocked
                && let Some(a) = self
                    .hangar
                    .iter()
                    .find(|a| a.owner == owner && a.ready <= self.tick)
            {
                self.relaunch(owner, a.id, dest, None, Travel::Normal);
                flags[j].incoming += 1;
                ordered += 1;
                continue;
            }
            let Some(purchase) = plan.purchase(
                self,
                owner,
                j,
                &flags[j],
                if plan.focus == Some(j) {
                    local_style
                } else {
                    style
                },
                free_slots > 0,
            ) else {
                // Saving for a specialist is intentional. Otherwise try the
                // next priority instead of abandoning every reachable flag.
                if plan.saving.is_some() {
                    break;
                }
                flags[j].no_purchase = true;
                continue;
            };
            let request = purchase.item;
            let card = self.account(owner).0.cards[request.card];
            let unit = &catalog().units[card.unit];
            if !self.order_purchase(owner, purchase, plan) {
                break;
            }
            ordered += 1;
            flags[j].support(Role::of(unit), request.pos);
            if unit.category == "AIR" {
                free_slots -= 1;
            }
            flags[j].incoming += 1;
        }
        // A CPU's purchase loop is its complete loading decision.
        self.send_train(owner);
    }
}

impl State {
    // CPUs use a tactical opening. Human players can buy a starter.
    // All costs and stock are charged normally.
    pub(super) fn bot_opening(&mut self, owner: usize) -> bool {
        let team = self.side(owner);
        let mut seed = self.rng ^ 0x6bdf41;
        let all = catalog();
        let (deck, mut funds, stock) = self.account(owner);
        let style = PlayStyle::from_deck(deck);
        let escort = matches!(style, PlayStyle::Mechanized | PlayStyle::InfantrySupport);
        let air = style == PlayStyle::AirPower;
        let opening = deck.opening_cards();
        let cards = |role: &str| {
            let mut group = (0..deck.cards.len())
                .filter(|&i| {
                    let data = &all.units[deck.cards[i].unit];
                    !data.commander && data.category == role && !data.weapons.is_empty()
                })
                .collect::<Vec<_>>();
            group.sort_by_key(|&i| (!opening.contains(&i), !style.prefers(deck.cards[i])));
            group
        };
        let map = self.map();
        let width = map.size;
        let base = sign(team) * width * DEPLOYMENT_FRONT;
        let mut available = stock.to_vec();
        let mut flags = map.zones.iter().map(|z| z.pos).collect::<Vec<_>>();
        flags.sort_by(|&a, &b| distance([base, 0.], a).total_cmp(&distance([base, 0.], b)));
        let mut commanders = Vec::new();
        let preferences = [
            Preference::Flying,
            Preference::Ground,
            Preference::TransportedSquad,
        ];
        for (flag, preference) in flags
            .into_iter()
            .zip(preferences)
            .take(commander_limit(deck))
        {
            if let Some(i) = command_card(deck, &available, preference, funds) {
                commanders.push((i, flag));
                available[i] -= 1;
            }
        }
        let mut stock = stock.to_vec();
        let mut batch = Vec::new();
        let lane = if owner < 2 {
            0.
        } else {
            let n = self.cpu[..owner - 2]
                .iter()
                .filter(|c| c.team == team)
                .count();
            [0.08, -0.08, 0.04, -0.04][n]
        };
        // A base cannot be bought after deployment. Reserve its cost now.
        let fob = deck.cards.iter().enumerate().find_map(|(i, card)| {
            if stock[i] == 0 || card.cost() > funds || all.units[card.unit].id != "support_fob" {
                return None;
            }
            let line = [base + sign(team) * 300., lane * width];
            let pos = deployment::fob_site(self, owner, i, line)?;
            funds -= card.cost();
            stock[i] -= 1;
            Some((i, pos))
        });
        let mut place = |i: usize, side: f32, depth: f32, spread: Point, alternate: bool| {
            let cost = deck.cards[i].cost();
            if funds < cost || stock[i] == 0 {
                return;
            }
            let axis = if alternate && batch.len() % 2 != 0 {
                -1.
            } else {
                1.
            };
            let z = lane * width + axis * width * side + (draw(&mut seed) - 0.5) * spread[0];
            let x = base + sign(team) * width * 0.15 * depth + (draw(&mut seed) - 0.5) * spread[1];
            let edge = self.deployment_edge(owner, i);
            let pos = [1., 0.75, 0.5, 0.25, 0.]
                .into_iter()
                .map(|f| {
                    if f > 0. && edge != base {
                        [base + (edge - base) * f, z]
                    } else {
                        [x, z]
                    }
                })
                .find(|&p| self.deployable(owner, i, p));
            if let Some(p) = pos {
                batch.push((i, p));
                funds -= cost;
                stock[i] -= 1;
            }
        };
        let airlift = air
            && commanders.iter().any(|&(i, _)| {
                let c = deck.cards[i];
                all.units[c.transport.unwrap_or(c.unit)].helicopter
            });
        for (i, flag) in commanders {
            place(i, flag[1] / width, 0.02, [3., 5.], false);
        }
        let infantry = cards("INF");
        let recon = cards("REC");
        let mut armor = cards("TNK");
        // Fund the battery before buying a third infantry squad for a tank push.
        let push = style == PlayStyle::TankPush;
        let screens = if push && fob.is_some() { 2 } else { 3 };
        for (n, &i) in infantry.iter().take(screens).enumerate() {
            if airlift && n < 2 && deck.cards[i].transport.is_some() {
                place(i, 0., 0.02, [3., 5.], false);
            } else {
                place(i, (n as f32 - 1.) * 0.7 / 3., 0.2, [3., 5.], false);
            }
        }
        if push {
            // Prefer a three-tank platoon that leaves at least 40% for
            // command and support. Keep deck order within each price band
            // and allow expensive tanks if the roster needs them.
            armor.sort_by_key(|&i| deck.cards[i].cost() > START_CREDITS / 5);
        }
        let column = push || style == PlayStyle::InfantrySupport;
        for (n, &i) in recon.iter().take(2).enumerate() {
            if column && n == 0 {
                place(i, 0., 0.03, [3., 5.], false);
            } else {
                place(i, 0.35, 0.1, [3., 5.], true);
            }
        }
        // Protect slow columns and fast scout flanks before heavy equipment
        // consumes the budget. Mounted AA cannot fire from its transport.
        let early_cover = column || style == PlayStyle::Recon;
        let mut aa = cards("AA");
        let mut helicopters = cards("HEL").into_iter().take(if air { 3 } else { 1 });
        if early_cover {
            aa.sort_by_key(|&i| {
                let card = deck.cards[i];
                (
                    card.transport.is_some(),
                    std::cmp::Reverse(all.units[card.unit].road as u32),
                )
            });
            if let Some(&i) = aa.first() {
                place(i, 0., 0.01, [8., 5.], false);
            }
            if let Some(i) = helicopters.next() {
                place(i, 0., 0.05, [15., 10.], false);
            }
        }
        // One ground battery cannot keep up with both scouting parties.
        if style == PlayStyle::Recon
            && let Some(i) = cards("AIR")
                .into_iter()
                .find(|&i| all.units[deck.cards[i].unit].weapons.iter().any(|w| w.air))
        {
            place(i, 0., 0.05, [12., 10.], false);
        }
        let armor_count = if push { 3 } else { 2 };
        for &i in armor.iter().take(armor_count) {
            place(i, if push { 0. } else { -0.15 }, 0.5, [5., 8.], !push);
        }
        // Leave room for screens and spotters. A fire-support opening
        // pairs a mobile tube with a longer-range battery.
        let mut batteries = cards("ART");
        batteries.sort_by_key(|&i| {
            let c = deck.cards[i];
            let gun = &all.units[c.unit];
            (gun.weapons[0].smoke.is_none(), c.cost())
        });
        if let Some(&i) = batteries.first() {
            place(i, 0., 0.1, [5., 5.], false);
        }
        if style == PlayStyle::InfantrySupport
            && let Some(&i) = batteries
                .iter()
                .find(|&&i| all.units[deck.cards[i].unit].weapons[0].range >= 15000.)
        {
            place(i, -0.25, 0.85, [5., 5.], true);
        }
        for i in aa
            .into_iter()
            .take(if escort { 2 } else { 1 })
            .skip(usize::from(early_cover))
        {
            place(i, 0., 0.75, [8., 5.], false);
        }
        for i in helicopters {
            place(i, 0., 0.9, [15., 10.], false);
        }
        if style == PlayStyle::InfantrySupport
            && let Some(&i) = infantry.iter().find(|&&i| {
                deck.cards[i]
                    .transport
                    .is_some_and(|t| !all.units[t].weapons.is_empty())
            })
        {
            for flank in [-0.25, 0.25] {
                place(i, flank, 0.1, [3., 5.], false);
            }
        }
        for i in infantry
            .into_iter()
            .skip(screens)
            .chain(armor.into_iter().skip(armor_count))
            .chain(recon.into_iter().skip(2))
            .chain(cards("LOG"))
        {
            place(i, 0., 0.5, [width * 0.4, width * 0.045], false);
        }
        if air {
            for i in cards("AIR").into_iter().take(1) {
                place(i, 0., 0.9, [15., 10.], false);
            }
        }
        batch.extend(fob);
        deployment::stage_columns(self, owner, &mut batch);
        self.purchase(owner, &batch)
    }
}

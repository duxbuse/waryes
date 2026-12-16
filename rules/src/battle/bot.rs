//! Commander decisions use public capture status and the same contact checks
//! as human orders. A CPU has exactly the same income, deck and arrival queues.
use super::*;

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
        let interval = [720, 420, 240][difficulty];
        if self.tick.is_multiple_of(interval) || self.tick.is_multiple_of(INCOME_TICKS) {
            self.decide(owner);
        }
    }

    fn decide(&mut self, owner: usize) {
        let team = self.side(owner);
        let map = self.map();
        let division = &catalog().divisions[self.account(owner).0.division].id;
        let swift = division.contains("scout") || division.contains("airborne");
        let column = if division.contains("scout") {
            2.
        } else if division.contains("heavy") || division.contains("assault") {
            4.
        } else {
            3.
        };
        let enemies: Vec<_> = self
            .units
            .iter()
            .filter(|u| u.team != team && self.visible(u))
            .map(|u| (u.pos, u.building))
            .collect();
        let mut incoming = vec![0u32; map.zones.len()];
        let mut free = Vec::new();
        let mut relay = self
            .relay
            .as_ref()
            .filter(|r| r.recovered.is_none() && self.scores[team] < self.scores[1 - team])
            .map(|r| r.pos);
        for i in 0..self.units.len() {
            let u = &self.units[i];
            if u.owner != owner || !u.present() || u.routing || u.returning || u.building.is_some()
            {
                continue;
            }
            let id = u.id;
            let at = map.zones.iter().position(|z| inside(u.pos, z.pos, z.size));
            let close = enemies
                .iter()
                .any(|&(p, _)| distance(p, u.pos) < if swift { 1000. } else { 850. });
            let loaded = u.data().capacity > 0 && self.passengers(id) > 0;
            if loaded && (at.is_some() || close) {
                self.command(owner, &[id], Action::Unload, false);
                continue;
            }
            if !loaded && u.data().weapons.is_empty() {
                self.command(owner, &[id], Action::Sell, false);
                continue;
            }
            if let Some(p) = relay
                && distance(p, u.pos) < u.data().road * 60.
            {
                relay = None;
                self.command(owner, &[id], Action::Move(p), false);
                continue;
            }
            if let Some(p) = u.path.last() {
                if let Some(zone) = map.zones.iter().position(|z| inside(*p, z.pos, z.size)) {
                    incoming[zone] += 1;
                }
                continue;
            }
            if !u.orders.is_empty() {
                continue;
            }
            if let Some(j) = at {
                let z = &map.zones[j];
                if u.on_foot()
                    && let Some(b) = (0..self.buildings.len()).find(|&b| {
                        self.building(b)
                            .is_some_and(|house| inside(house.pos, z.pos, z.size))
                            && self.buildings[b] > 0.
                            && !enemies.iter().any(|e| e.1 == Some(b))
                            && !self
                                .units
                                .iter()
                                .any(|f| f.team == team && f.building == Some(b))
                    })
                {
                    self.command(owner, &[id], Action::Garrison(b), false);
                    continue;
                }
                let c = &self.zones[j];
                if c.owner != Some(team)
                    || c.contested
                    || close
                    || (u.on_foot() && incoming[j] == 0)
                {
                    incoming[j] += 1;
                    continue;
                }
            }
            if u.indirect()
                && let Some(b) = enemies.iter().find_map(|(_, b)| *b)
            {
                self.command(owner, &[id], Action::AttackBuilding(b), false);
                continue;
            }
            free.push(i);
        }
        let threat = map
            .zones
            .iter()
            .map(|z| {
                enemies
                    .iter()
                    .filter(|(p, _)| distance(*p, z.pos) < 800.)
                    .count() as f32
            })
            .collect::<Vec<_>>();
        for i in free {
            let u = &self.units[i];
            let j = self.priority(team, u.pos, &incoming, &threat, column);
            let mut dest = map.zones[j].pos;
            if incoming[j] > 0 {
                dest = self
                    .formation(dest, 1 + incoming[j] as usize)
                    .pop()
                    .unwrap_or(dest);
            }
            if u.indirect()
                && let Some(w) = u.data().weapons.first()
            {
                let behind = [
                    (dest[0] + sign(team) * w.range * 0.8).clamp(-map.size * 0.44, map.size * 0.44),
                    dest[1],
                ];
                if map.walkable(behind) {
                    dest = behind;
                }
            }
            let action = if self.passengers(u.id) > 0
                && !(division.ends_with("mechanized") && !u.data().weapons.is_empty())
                || !u.ammo.iter().any(|&a| a > 0)
            {
                Action::Move(dest)
            } else {
                Action::AttackMove(dest)
            };
            if self.command(owner, &[u.id], action, false) {
                incoming[j] += 1;
            }
        }
        let gate = map.entries[team][1];
        for n in 0..8 {
            let j = self.priority(team, gate, &incoming, &threat, column);
            let dest = map.zones[j].pos;
            let travel = distance(self.nearest_entry(team, dest), dest);
            let needed = ["TNK", "INF", "REC", "INF", "AA", "ART"]
                [(self.tick as usize / INCOME_TICKS as usize + n) % 6];
            let (deck, credit, stock) = self.account(owner);
            let card = deck
                .cards
                .iter()
                .enumerate()
                .filter(|(index, c)| {
                    let mover = &catalog().units[c.transport.unwrap_or(c.unit)];
                    stock[*index] > 0
                        && c.cost() <= credit
                        && travel / mover.road.max(1.) + 3. * ((n + 1) as f32)
                            < ((self.duration() - self.tick) / HZ) as f32
                })
                .min_by_key(|(_, c)| {
                    let u = &catalog().units[c.unit];
                    let active = self
                        .units
                        .iter()
                        .filter(|f| f.team == team && f.kind == c.unit)
                        .count();
                    (u.category != needed, active, u32::MAX - c.cost())
                });
            let Some((index, _)) = card else {
                break;
            };
            if !self.purchase(owner, &[(index, dest)]) {
                break;
            }
            incoming[j] += 1;
        }
    }

    fn priority(
        &self,
        team: usize,
        pos: Point,
        incoming: &[u32],
        threat: &[f32],
        column: f32,
    ) -> usize {
        let map = self.map();
        let value = |i: usize| {
            let z = &map.zones[i];
            let c = &self.zones[i];
            let behind = self.scores[team] < self.scores[1 - team];
            let weight = if c.contested || c.capturing == Some(1 - team) {
                1.25
            } else if c.owner == Some(team) {
                0.1
            } else if behind && c.owner.is_some() {
                1.3
            } else {
                1.
            };
            let demand = 1. + incoming[i] as f32 / (column + threat[i].min(column));
            let cost = 1. + distance(pos, z.pos) * 5. / map.size;
            weight * (z.points as f32).sqrt() / (demand * cost).powi(2)
        };
        (0..map.zones.len())
            .max_by(|&a, &b| value(a).total_cmp(&value(b)))
            .unwrap()
    }
}

// Roster preferences affect the order of available cards only.
fn preference(division: &str, id: &str) -> usize {
    let order: &[&str] = match division {
        "sdf_7th_mechanized" => &[
            "sdf_trooper_mech",
            "sdf_stormtrooper_mech",
            "sdf_trooper",
            "sdf_bastion_mbt_hunter",
            "sdf_bastion_mbt_rotary",
        ],
        "sdf_212th_heavy_armor" => &[
            "sdf_bastion_mbt_hunter",
            "sdf_bastion_mbt_rotary",
            "sdf_stormtrooper_mech",
        ],
        "sdf_45th_siege" => &[
            "sdf_bastion_mbt_siege",
            "sdf_barrage_launcher",
            "sdf_stormtrooper",
            "sdf_skysweeper",
        ],
        "sdf_101st_airborne" => &["sdf_stormtrooper_airborne", "sdf_falcon_gunship_rotary"],
        "vanguard_1st_veteran" => &["vanguard_infantry_fusion", "vanguard_iron_walker_assault"],
        "vanguard_2nd_battle" => &[
            "vanguard_infantry",
            "vanguard_infantry_ion",
            "vanguard_hunter_tank",
            "vanguard_ion_battery",
        ],
        "vanguard_8th_assault" => &[
            "vanguard_swift_skimmer_fusion",
            "vanguard_infantry_fusion",
            "vanguard_raven_hunter",
        ],
        "vanguard_10th_scout" => &[
            "vanguard_recon_sniper",
            "vanguard_swift_skimmer_missile",
            "vanguard_hunter_tank_laser",
            "vanguard_recon_bike",
            "vanguard_infantry_recon",
        ],
        _ => &[],
    };
    order.iter().position(|&s| s == id).unwrap_or(order.len())
}

impl State {
    // CPUs use a tactical opening. Human players have an editable starter group.
    // All costs and stock are charged normally.
    pub(super) fn bot_opening(&mut self, owner: usize) -> bool {
        let team = self.side(owner);
        let mut seed = self.rng ^ 0x6bdf41;
        let all = catalog();
        let (deck, mut funds, stock) = self.account(owner);
        let division = all.divisions[deck.division].id.as_str();
        let escort = matches!(division, "sdf_7th_mechanized" | "sdf_45th_siege");
        let air = division == "sdf_101st_airborne";
        let opening = deck
            .groups
            .first()
            .filter(|_| all.starters.iter().any(|d| d.id == deck.id));
        let cards = |role: &str| {
            let mut group = (0..deck.cards.len())
                .filter(|&i| {
                    let data = &all.units[deck.cards[i].unit];
                    data.category == role && !data.weapons.is_empty()
                })
                .collect::<Vec<_>>();
            group.sort_by_key(|&i| {
                (
                    !opening.is_some_and(|g| g.cards.contains(&i)),
                    preference(division, &all.units[deck.cards[i].unit].id),
                )
            });
            group
        };
        let map = self.map();
        let width = map.size;
        let base = sign(team) * width * 0.35;
        let mut stock = stock.to_vec();
        let mut batch = Vec::new();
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
            let lane = if owner < 2 {
                0.
            } else {
                let n = self.cpu[..owner - 2]
                    .iter()
                    .filter(|c| c.team == team)
                    .count();
                [0.08, -0.08, 0.04, -0.04][n]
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
        let infantry = cards("INF");
        let recon = cards("REC");
        let armor = cards("TNK");
        for (n, &i) in infantry.iter().take(3).enumerate() {
            place(i, (n as f32 - 1.) * 0.7 / 3., 0.2, [3., 5.], false);
        }
        for &i in recon.iter().take(2) {
            place(i, 0.35, 0.1, [3., 5.], true);
        }
        for &i in armor.iter().take(2) {
            place(i, -0.15, 0.5, [5., 8.], true);
        }
        for i in cards("ART").into_iter().take(2) {
            place(i, -0.25, 0.85, [5., 5.], true);
        }
        for i in cards("AA").into_iter().take(if escort { 2 } else { 1 }) {
            place(i, 0., 0.75, [8., 5.], false);
        }
        for i in cards("HEL").into_iter().take(if air { 3 } else { 1 }) {
            place(i, 0., 0.9, [15., 10.], false);
        }
        if division == "sdf_45th_siege"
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
            .skip(3)
            .chain(armor.into_iter().skip(2))
            .chain(recon.into_iter().skip(2))
            .chain(cards("LOG"))
        {
            place(i, 0., 0.5, [width * 0.4, width * 0.045], false);
        }
        self.purchase(owner, &batch)
    }
}

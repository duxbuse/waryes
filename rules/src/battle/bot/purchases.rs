use super::*;
use std::collections::BTreeMap;
use travel::Purchase;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Loss {
    pub(super) owner: usize,
    kind: usize,
    pub(super) tick: u32,
    pub(super) pos: Point,
}

impl BotMemory {
    pub(in crate::battle) fn record_loss(&mut self, unit: &Unit, tick: u32) {
        self.losses.retain(|l| tick - l.tick < INCOME_TICKS);
        self.losses.push(Loss {
            owner: unit.owner,
            kind: unit.kind,
            pos: unit.pos,
            tick,
        });
    }
}

#[derive(Default)]
struct Coverage {
    deployed: usize,
    local: usize,
    approaching: usize,
    lost: usize,
}

impl State {
    // Count the purchased unit once, including cargo and pending deliveries.
    // A returning aircraft keeps its slot through service.
    fn coverage(&self, owner: usize, j: usize) -> BTreeMap<&'static str, Coverage> {
        let team = self.side(owner);
        let z = &self.map().zones[j];
        let mut roles = BTreeMap::<_, Coverage>::new();
        let mut count = |kind, pos: Option<Point>, goal: Option<Point>| {
            let u: &UnitType = &catalog().units[kind];
            if u.commander {
                return;
            }
            let r = roles.entry(u.category.as_str()).or_default();
            r.deployed += 1;
            if goal.is_some_and(|p| inside(p, z.pos, z.size)) {
                if pos.is_some_and(|p| inside(p, self.zone_position(z.pos), z.size)) {
                    r.local += 1;
                } else {
                    r.approaching += 1;
                }
            }
        };
        for u in &self.units {
            if u.team != team || !u.alive() || u.train() || u.routing || u.returning {
                continue;
            }
            let c = self.account(u.owner).0.cards[u.card];
            if c.unit != u.kind {
                continue;
            }
            let mover = u
                .mounted
                .and_then(|id| self.index(id))
                .map_or(u, |i| &self.units[i]);
            count(
                u.kind,
                Some(mover.pos),
                Some(mover.path.last().copied().unwrap_or(mover.pos)),
            );
        }
        for d in self.inbound() {
            if d.team == team {
                count(
                    self.account(d.owner).0.cards[d.card].unit,
                    None,
                    Some(d.pos),
                );
            }
        }
        for a in &self.hangar {
            if self.side(a.owner) == team {
                count(self.account(a.owner).0.cards[a.card].unit, None, None);
            }
        }
        for loss in &self.bot_memory.losses {
            if loss.owner == owner && self.tick - loss.tick < INCOME_TICKS {
                let data = &catalog().units[loss.kind];
                if !data.commander {
                    roles.entry(data.category.as_str()).or_default().lost += 1;
                }
            }
        }
        roles
    }

    #[cfg(test)]
    fn support_card(
        &self,
        owner: usize,
        j: usize,
        flag: &Objective,
        style: PlayStyle,
        air_slot: bool,
    ) -> Option<usize> {
        self.choose_card(
            owner,
            j,
            flag,
            style,
            Budget {
                stations: &Plan::default().rail_stations(self, owner),
                credit: self.account(owner).1,
                air_slot,
            },
        )
        .map(|r| r.item.card)
    }

    fn choose_card(
        &self,
        owner: usize,
        j: usize,
        flag: &Objective,
        style: PlayStyle,
        Budget {
            credit,
            air_slot,
            stations,
        }: Budget<'_>,
    ) -> Option<Purchase> {
        let team = self.side(owner);
        let (deck, _, stock) = self.account(owner);
        let dest = self.map().zones[j].objective;
        let coverage = self.coverage(owner, j);
        let empty = Coverage::default();
        let mut candidates = Vec::new();
        let urgency = if flag.contacts > 0 || self.zones[j].contested {
            1.
        } else {
            0.25
        };
        for (i, c) in deck.cards.iter().enumerate() {
            let unit = &catalog().units[c.unit];
            if stock[i] == 0
                || unit.commander
                || c.cost() > credit
                || (unit.category == "AIR" && (!air_slot || flag.flight_blocked))
                || (unit.category == "HEL" && flag.helicopter_blocked)
            {
                continue;
            }
            let role = unit.category.as_str();
            let r = coverage.get(role).unwrap_or(&empty);
            let base = match role {
                "INF"
                    if unit.jump_pack() && flag.urban
                        || unit.assault_bike() && flag.woods.is_some() =>
                {
                    6.5
                }
                "INF" if flag.urban || flag.woods.is_some() => 4. + c.veterancy as f32,
                "INF" => 4.,
                "TNK" => 3.,
                "REC" => 2.,
                "AA" if flag.air > 0 => 6.,
                "AA" if flag.air_risk >= 0.75 => 3.5,
                "AA" if flag.armour.is_some() && !flag.aa => 5.,
                "ART" if flag.enemy_aa => 5.,
                "HEL" if flag.contacts > 0 && self.zones[j].owner == Some(team) => 4.,
                // A gunship with air weapons can intercept a live air threat
                // well before ground support arrives, even on a neutral flag.
                "HEL" if flag.air > 0 && unit.weapons.iter().any(|w| w.air) => 3.,
                "AA" | "ART" => 1.7,
                "HEL" | "AIR" => 1.3,
                _ => continue,
            };
            // Once the local speciality is covered, look for complementary roles.
            let specialty = match (
                r.local + r.approaching,
                style.roles().iter().position(|&name| name == role),
            ) {
                // Batteries can support several flags from outside the zone.
                // Keep buying them alongside the infantry that provides vision.
                _ if role == "ART" && r.deployed >= 2 => 0.25,
                _ if style == PlayStyle::InfantrySupport && role == "ART" => 3.,
                (0, Some(0)) => 1.45,
                (0, Some(_)) => 1.2,
                _ => 1.,
            };
            let replacement = 1. + 0.15 * r.lost.min(2) as f32;
            let demand = base * specialty * replacement
                / (1. + r.local as f32 + 0.5 * r.approaching as f32 + 0.35 * r.deployed as f32);
            // In a crisis favour the earlier arrival. Otherwise prefer quality
            // and preserve the last copy of a card when alternatives are close.
            let value =
                demand.sqrt() * (1. + c.cost() as f32 / 600. + 0.05 * stock[i].min(3) as f32);
            let pos = self.field_position(team, Role::of(unit), unit, j, flag, dest);
            let pos = self.battery_site(team, unit, None, pos, Some(dest));
            // A train may outrun even a straight-line drive from the nearest gate.
            let minimum = if !stations.is_empty() && c.rail_eligible() {
                0.
            } else {
                distance(self.nearest_entry(team, pos), pos) / c.top_speed_mps()
            };
            let ceiling = value / (1. + urgency * minimum / 600.);
            candidates.push((ceiling, i, value, pos));
        }
        // Search in optimistic order. No route can beat travelling in a straight
        // line at top speed with no gate wait. Retain deck order on actual ties.
        candidates.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut best = None;
        let mut high = f32::NEG_INFINITY;
        for (ceiling, i, value, pos) in candidates {
            if ceiling < high {
                break;
            }
            let c = &deck.cards[i];
            let movement = if catalog().units[c.unit].assault_bike()
                || c.transport
                    .is_some_and(|t| style.use_roads(&catalog().units[t]))
            {
                Travel::Fast
            } else {
                Travel::Normal
            };
            let Some((purchase, arrival)) = self.purchase_route(owner, i, pos, movement, stations)
            else {
                continue;
            };
            let eta = (arrival - self.tick) as f32 / HZ as f32;

            let score = value / (1. + urgency * eta / 600.);
            if score > high || score == high && best.is_some_and(|r: Purchase| i < r.item.card) {
                high = score;
                best = Some(purchase);
            }
        }
        best
    }
}

struct Budget<'a> {
    stations: &'a [usize],
    credit: u32,
    air_slot: bool,
}

impl Plan {
    pub fn purchase(
        &mut self,
        s: &State,
        owner: usize,
        j: usize,
        flag: &Objective,
        style: PlayStyle,
        air_slot: bool,
    ) -> Option<Purchase> {
        let (deck, funds, _) = s.account(owner);
        let calm = !self.emergency(s, s.side(owner))
            && flag.contacts == 0
            && s.tick >= 2 * INCOME_TICKS
            && s.tick + 2 * INCOME_TICKS < s.regulation();
        let reserve = if calm && (self.defending() || self.pressing()) {
            INCOME / 2
        } else {
            0
        };
        let available = funds.saturating_sub(reserve);
        // In a quiet period compare this wave with a card we can afford
        // within two incomes. Re-evaluate if the situation, stock or route changes.
        let credit = if calm && funds >= reserve {
            available + 2 * INCOME
        } else {
            available
        };
        let stations = &self.rail_stations(s, owner);
        let Some(request) = s.choose_card(
            owner,
            j,
            flag,
            style,
            Budget {
                credit,
                air_slot,
                stations,
            },
        ) else {
            self.saving = None;
            return None;
        };
        let index = request.item.card;
        let card = deck.cards[index];
        let role = catalog().units[card.unit].category.as_str();
        if card.cost() > available {
            if style.roles().contains(&role) && card.cost() > INCOME && flag.incoming > 0 {
                if self.saving != Some(index) {
                    self.report.saved_for_card += 1;
                }
                self.saving = Some(index);
                return None;
            }
            self.saving = None;
            return s.choose_card(
                owner,
                j,
                flag,
                style,
                Budget {
                    stations,
                    credit: available,
                    air_slot,
                },
            );
        }
        self.report.savings_funded += u32::from(self.saving == Some(index));
        self.saving = None;
        Some(request)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn truck_only() -> State {
        let mut s = State::default();
        s.decks[0].cards[0].transport = Some(
            catalog()
                .units
                .iter()
                .position(|u| u.id == "sdf_transport_truck")
                .unwrap(),
        );
        s.remaining[0].fill(0);
        s.remaining[0][0] = 1;
        s
    }

    #[test]
    fn abbey_truck_has_time_by_road_but_not_across_the_field() {
        let mut s = truck_only();
        let abbey = s
            .map()
            .zones
            .iter()
            .position(|z| z.name == "Abbey")
            .unwrap();
        let pick = |s: &State| {
            s.support_card(
                0,
                abbey,
                &Objective::default(),
                PlayStyle::Mechanized,
                false,
            )
        };
        // The truck can reach Abbey in six minutes only by taking the road.
        s.tick = s.duration() - s.next_delivery_tick(0, 1) - 6 * 60 * HZ;
        assert_eq!(pick(&s), Some(0));
        s.tick += 2 * 60 * HZ;
        assert_eq!(pick(&s), None);
    }

    #[test]
    fn blocked_priority_keeps_the_plan_but_supports_a_reachable_flag() {
        let mut s = truck_only();
        s.phase = Phase::Playing;
        s.tick = s.duration() - 4 * INCOME_TICKS;
        s.zones[5].contested = true;
        let mut plan = Plan::default();
        s.decide(0, &mut plan);
        assert_eq!(plan.focus, Some(5));
        assert_eq!(s.deliveries.len(), 1);
        let d = &s.deliveries[0];
        assert!(s.delivery_arrival_tick(d).unwrap() < s.duration());
        assert!(matches!(d.gate, 0 | 2));
        assert_ne!(d.pos, s.map().zones[5].pos);
    }

    #[test]
    fn cpu_avoids_a_recently_ambushed_platform_then_reconsiders_it() {
        let mut s = truck_only();
        s.phase = Phase::Playing;
        let stop = &freight_line(s.map_id, 0).unwrap().stops[0];
        s.zones[stop.flag].owner = Some(0);
        let mut plan = Plan::default();
        let ambush = Contact {
            pos: stop.exit,
            direct_range: 500.,
            confidence: 1.,
            ..Default::default()
        };
        plan.risks(0, &[ambush]);
        assert!(plan.rail_stations(&s, 0).is_empty());
        s.tick = 10 * HZ;
        plan.risks(s.tick, &[]);
        assert!(plan.rail_stations(&s, 0).is_empty());
        s.tick = 30 * HZ;
        assert_eq!(plan.rail_stations(&s, 0), [0]);
        s.zones[stop.flag].contested = true;
        assert!(plan.rail_stations(&s, 0).is_empty());
    }

    #[test]
    fn a_train_can_beat_the_match_clock_when_every_gate_is_backed_up() {
        let mut s = truck_only();
        s.phase = Phase::Playing;
        let stop = &freight_line(s.map_id, 0).unwrap().stops[0];
        s.zones[stop.flag].owner = Some(0);
        for gate in 0..3 {
            s.deliveries.push(Delivery {
                gate,
                tick: s.duration(),
                ..Default::default()
            });
        }
        assert_eq!(
            s.support_card(
                0,
                stop.flag,
                &Objective::default(),
                PlayStyle::Mechanized,
                false
            ),
            Some(0)
        );
        s.bot(0);
        assert_eq!(s.train_for(0).unwrap().depart, Some(s.tick));
        assert_eq!(s.deliveries.len(), 3);
    }

    #[test]
    fn a_filled_queue_can_make_a_farther_gate_faster() {
        let mut s = truck_only();
        let request = |s: &State| {
            Plan::default()
                .purchase(s, 0, 5, &Objective::default(), PlayStyle::Mechanized, false)
                .unwrap()
                .item
        };
        assert_eq!(request(&s).gate, Some(1));
        s.deliveries.push(Delivery {
            gate: 1,
            tick: 30 * INCOME_TICKS,
            ..Default::default()
        });
        let r = request(&s);
        assert_ne!(r.gate, Some(1));
        s.phase = Phase::Playing;
        assert!(s.reinforce(0, &[r]));
        let d = &s.deliveries[1];
        assert_eq!(Some(d.gate), r.gate);
        // The unarmed truck should travel fast, even in a mechanized deck.
        assert_eq!(d.movement, Travel::Fast);
        assert!(s.delivery_arrival_tick(d).unwrap() < s.deliveries[0].tick);
    }

    #[test]
    fn pending_and_mounted_passengers_only_cover_the_flag_after_arrival() {
        let mut s = truck_only();
        let counts = |s: &State| {
            let roles = s.coverage(0, 5);
            let r = &roles["INF"];
            (r.local, r.approaching, r.deployed)
        };
        let pos = s.map().zones[5].pos;
        s.phase = Phase::Playing;
        s.deliveries.push(Delivery {
            gate: 1,
            pos,
            ..Default::default()
        });
        assert_eq!(counts(&s), (0, 1, 1));
        s.deliver();
        assert_eq!(counts(&s), (0, 1, 1));
        s.units[0].pos = pos;
        assert_eq!(counts(&s), (1, 0, 1));
    }

    #[test]
    fn chooses_the_quickest_road_from_either_side_on_every_map() {
        let mut s = truck_only();
        let mut found_detour = false;
        for i in 0..maps::COUNT {
            s.map_id = i;
            let map = s.map();
            for team in 0..2 {
                for z in map.zones.iter() {
                    let nearest = s.nearest_gate(team, z.pos);
                    let earliest = (0..map.entries[team].len())
                        .filter_map(|gate| {
                            estimate::travel_ticks(
                                map,
                                map.entries[team][gate],
                                z.pos,
                                s.decks[0].cards[0],
                                Travel::Fast,
                            )
                            .map(|dt| s.next_delivery_tick(team, gate) + dt)
                        })
                        .min()
                        .filter(|&tick| tick < s.duration());
                    let selected =
                        s.reinforcement_route(team, s.decks[0].cards[0], z.pos, Travel::Fast);
                    assert_eq!(
                        selected.map(|(_, tick)| tick),
                        earliest,
                        "{} {}",
                        map.name,
                        z.name
                    );
                    found_detour |= selected.is_some_and(|(gate, _)| gate != nearest);
                }
            }
        }
        assert!(found_detour);
    }

    #[test]
    fn local_gaps_and_style_preferences_change_the_purchase() {
        let mut s = State::default();
        let mut flag = Objective::default();
        let role = |s: &State, f: &Objective, style| {
            let i = s.support_card(0, 0, f, style, false).unwrap();
            catalog().units[s.decks[0].cards[i].unit].category.as_str()
        };
        assert_eq!(role(&s, &flag, PlayStyle::Mechanized), "INF");
        assert_eq!(role(&s, &flag, PlayStyle::TankPush), "TNK");
        let card = s
            .support_card(0, 0, &flag, PlayStyle::Mechanized, false)
            .unwrap();
        s.deliveries.push(Delivery {
            card,
            pos: s.map().zones[0].pos,
            ..Default::default()
        });
        assert_eq!(role(&s, &flag, PlayStyle::Mechanized), "TNK");
        flag.air = 1;
        flag.contacts = 1;
        // Pick air cover that can reach the crisis.
        let urgent = s
            .support_card(0, 0, &flag, PlayStyle::Mechanized, false)
            .unwrap();
        let response = &catalog().units[s.decks[0].cards[urgent].unit];
        assert!(matches!(response.category.as_str(), "AA" | "HEL"));
        assert!(response.weapons.iter().any(|w| w.air));
        flag.helicopter_blocked = true;
        assert_eq!(role(&s, &flag, PlayStyle::Mechanized), "AA");
        s.tick = s.duration() - HZ;
        assert_eq!(
            s.support_card(0, 0, &flag, PlayStyle::Mechanized, false),
            None
        );
    }

    #[test]
    fn loss_memory_is_private_to_the_owner_and_expires_after_one_income_period() {
        let mut s = State::default();
        let kind = catalog()
            .units
            .iter()
            .position(|u| u.id == "sdf_trooper")
            .unwrap();
        s.bot_memory.record_loss(
            &Unit {
                kind,
                ..Default::default()
            },
            0,
        );
        assert_eq!(s.coverage(0, 0)["INF"].lost, 1);
        assert!(s.coverage(1, 0).is_empty());
        assert_eq!(s.for_seat(1).bot_memory, BotMemory::default());
        s.tick = INCOME_TICKS;
        assert!(s.coverage(0, 0).is_empty());
    }

    #[test]
    fn fire_support_style_funds_artillery_alongside_its_infantry() {
        let s = State::default();
        let i = s
            .support_card(
                0,
                0,
                &Objective::default(),
                PlayStyle::InfantrySupport,
                false,
            )
            .unwrap();
        assert_eq!(catalog().units[s.decks[0].cards[i].unit].category, "ART");
    }

    #[test]
    fn plan_can_wait_two_incomes_for_a_specialist_and_then_buy_it() {
        let mut s = State::default();
        assert!(s.apply(0, Order::Deck(catalog().starters[1].clone())));
        let tank = s.decks[0]
            .cards
            .iter()
            .position(|c| catalog().units[c.unit].id == "sdf_behemoth")
            .unwrap();
        s.tick = 3 * INCOME_TICKS;
        s.credits[0] = 100;
        let flag = Objective {
            incoming: 2,
            ..Default::default()
        };
        let mut plan = Plan::default();
        assert_eq!(
            plan.purchase(&s, 0, 0, &flag, PlayStyle::TankPush, false)
                .map(|r| r.item.card),
            None
        );
        assert_eq!(plan.saving, Some(tank));
        s.credits[0] += 2 * INCOME;
        assert_eq!(
            plan.purchase(&s, 0, 0, &flag, PlayStyle::TankPush, false)
                .map(|r| r.item.card),
            Some(tank)
        );
    }
}

//! Opening moves around the central flags. Mobile scouts cover slow columns.
//! In a two-commander air opening, infantry prepares a guarded landing.
use super::*;

fn approaches(map: &maps::Map) -> impl Iterator<Item = (usize, &maps::Zone)> {
    map.zones
        .iter()
        .enumerate()
        .filter(|(_, z)| z.points > 1 && z.pos[0].abs() < map.size * 0.2)
}

fn main_approach(map: &maps::Map, team: usize) -> Option<usize> {
    approaches(map)
        .max_by_key(|(_, z)| {
            (
                z.points,
                std::cmp::Reverse(distance(map.entries[team][1], z.pos) as u32),
            )
        })
        .map(|(j, _)| j)
}

pub(super) fn screen(s: &State, owner: usize, style: PlayStyle) -> Option<usize> {
    if s.tick != 0 || !matches!(style, PlayStyle::TankPush | PlayStyle::InfantrySupport) {
        return None;
    }
    main_approach(s.map(), s.side(owner))
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Centre {
    flag: usize,
    flyer: u32,
    commander: u32,
    escorts: Vec<(u32, Point)>,
    squads: Vec<u32>,
    staging: Point,
    landing: Point,
    released: bool,
    until: u32,
}

impl Centre {
    fn new(s: &State, owner: usize) -> Option<Self> {
        let team = s.side(owner);
        let map = s.map();
        let lanes = approaches(map).collect::<Vec<_>>();
        let flag = main_approach(map, team)?;
        let z = &map.zones[flag];
        let owned = |u: &&Unit| u.owner == owner && u.alive();
        let (commander, flyer) = s
            .units
            .iter()
            .filter(owned)
            .filter(|u| u.data().commander)
            .find_map(|u| {
                let mover = match u.mounted {
                    Some(id) => &s.units[s.index(id)?],
                    None => u,
                };
                mover.can_fly().then_some((u.id, mover.id))
            })?;
        let squads: Vec<_> = s
            .units
            .iter()
            .filter(owned)
            .filter(|u| {
                u.mounted.is_some()
                    && u.data().category == "INF"
                    && !u.data().commander
                    && u.data().weapons.iter().any(|w| w.ground)
            })
            .take(2)
            .map(|u| u.id)
            .collect();
        if squads.is_empty() {
            return None;
        }
        let edge = z.pos[0] + sign(team) * z.size[0] * 0.5;
        let staging = [edge + sign(team) * 2500., z.pos[1]];
        if map.zones.iter().any(|f| inside(staging, f.pos, f.size)) {
            return None;
        }
        let landing = [0., 0.2, -0.2, 0.35, -0.35].into_iter().find_map(|y| {
            map.nearby_ground([edge - sign(team) * 500., z.pos[1] + y * z.size[1]])
                .filter(|&p| inside(p, z.pos, z.size))
        })?;
        let transport = &s.units[s.index(flyer)?];
        let escorts = Self::escorts(s, owner, flag, transport.pos, lanes);
        // Allow the commander to reach the staging point and land, with
        // two minutes for the initial capture, boarding and dismount.
        let metres = distance(transport.pos, staging) + distance(staging, landing);
        let flight = (metres / transport.data().road_mps() * HZ as f32).ceil() as u32;
        Some(Self {
            flag,
            commander,
            escorts,
            flyer,
            squads,
            staging,
            landing,
            released: false,
            until: (12 * INCOME_TICKS).max(flight + 120 * HZ),
        })
    }

    // Cover the main approach first. The next exposed flag is the one
    // on the flyer's side, as the ground commander covers the other lane.
    fn escorts(
        s: &State,
        owner: usize,
        flag: usize,
        start: Point,
        mut lanes: Vec<(usize, &maps::Zone)>,
    ) -> Vec<(u32, Point)> {
        let mut gunships = s
            .units
            .iter()
            .filter(|u| {
                u.owner == owner
                    && u.data().category == "HEL"
                    && u.data().capacity == 0
                    && !u.data().commander
            })
            .filter_map(|u| {
                u.data()
                    .weapons
                    .iter()
                    .filter(|w| w.ground)
                    .map(|w| w.range as u32)
                    .max()
                    .map(|range| (range, u.id))
            })
            .collect::<Vec<_>>();
        gunships.sort_unstable_by(|a, b| b.cmp(a));
        lanes.sort_by_key(|(j, z)| (*j != flag, distance(start, z.pos) as u32));
        gunships
            .into_iter()
            .zip(lanes)
            .map(|((range, id), (_, z))| {
                let offset = (range as f32 * 0.8).min(z.size[0] * 0.45);
                (
                    id,
                    [
                        z.pos[0] - sign(s.side(owner)) * (z.size[0] * 0.5 - offset),
                        z.pos[1],
                    ],
                )
            })
            .collect()
    }

    pub fn squad<'a>(&self, s: &'a State, u: &Unit) -> Option<(usize, &'a Unit)> {
        self.squads.iter().enumerate().find_map(|(slot, &id)| {
            let squad = &s.units[s.index(id)?];
            (id == u.id || squad.mounted == Some(u.id)).then_some((slot, squad))
        })
    }

    // Check actual dismounted defenders, never inbound transports. Nearby
    // sightings affect the approach even while the enemy is out of sight.
    fn ready(&self, s: &State, team: usize, risks: &[Contact]) -> bool {
        let z = &s.map().zones[self.flag];
        let defenders = s
            .units
            .iter()
            .filter(|u| {
                u.team == team
                    && u.present()
                    && !u.routing
                    && u.on_foot()
                    && u.building.is_some()
                    && objectives::can_guard(u)
                    && inside(u.pos, z.pos, z.size)
            })
            .count();
        defenders > 0
            && s.zones[self.flag].capturing != Some(1 - team)
            && !risks
                .iter()
                .any(|c| !c.airborne && distance(c.pos, self.landing) < 1800.)
            && defenders
                >= risks
                    .iter()
                    .filter(|c| !c.airborne && c.confidence == 1. && inside(c.pos, z.pos, z.size))
                    .count()
    }

    pub fn flight(
        &self,
        s: &mut State,
        i: usize,
        assigned: &mut [Option<u32>],
        risks: &[Contact],
    ) -> bool {
        let u = &s.units[i];
        if !self.released
            || (u.id != self.commander && u.id != self.flyer)
            || assigned[self.flag].is_some_and(|id| id != self.flyer && id != self.commander)
        {
            return false;
        }
        let (id, owner) = (u.id, u.owner);
        if u.on_foot() {
            return s
                .index(self.flyer)
                .is_some_and(|k| distance(u.pos, s.units[k].pos) < 30.)
                && s.command(owner, &[id], Action::Mount(self.flyer), false);
        }
        let dest = if self.ready(s, u.team, risks) {
            self.landing
        } else {
            self.staging
        };
        if !safe_flight(risks, u.pos, dest, false) {
            if !u.orders.is_empty() {
                s.command(owner, &[id], Action::Stop, false);
            }
            return true;
        }
        if u.path.last() != Some(&dest) {
            if distance(u.pos, dest) > 5. {
                s.command(owner, &[id], Action::Fast(dest), false);
            } else if !u.orders.is_empty() {
                s.command(owner, &[id], Action::Stop, false);
            }
        }
        if dest == self.landing {
            assigned[self.flag] = Some(id);
        }
        true
    }

    pub fn secure(&self, s: &mut State, i: usize, at: Option<usize>, risks: &[Contact]) -> bool {
        let u = &s.units[i];
        let z = &s.map().zones[self.flag];
        // Cover the road into the flag while the infantry dismounts.
        // A reported AA threat returns the gunship to normal air routing.
        if s.tick == 0
            && let Some(&(_, dest)) = self.escorts.iter().find(|&&(id, _)| id == u.id)
        {
            let (owner, id, team) = (u.owner, u.id, u.team);
            if !safe_flight(risks, u.pos, dest, false)
                || !s.command(owner, &[id], Action::AttackMove(dest), false)
            {
                return false;
            }
            // The lead gunship reaches the crossing well before the column.
            // Scout the middle approach outside the enemy deployment zone and
            // return to cover the landing. Normal threat checks still reroute
            // the patrol on any newly reported AA along its active leg.
            if self.escorts[0].0 == id {
                let gate = s.map().entries[1 - team][1];
                let front = -sign(team) * s.map().size * DEPLOYMENT_FRONT;
                let probe = [front * 2. / 3., gate[1] * 0.5];
                if safe_flight(risks, dest, probe, false)
                    && safe_flight(risks, probe, dest, false)
                    && s.command(owner, &[id], Action::AttackMove(probe), true)
                {
                    s.command(owner, &[id], Action::AttackMove(dest), true);
                }
            }
            return true;
        }
        let Some((slot, squad)) = self.squad(s, u) else {
            return false;
        };
        let (owner, id) = (u.owner, u.id);
        if u.on_foot() && at == Some(self.flag) {
            if !u.orders.is_empty() {
                return true;
            }
            let site = s.map().buildings.iter().enumerate().find(|(b, site)| {
                inside(site.pos, z.pos, z.size)
                    && distance(u.pos, site.pos) < 600.
                    && s.buildings[*b] > 0.
                    && !risks.iter().any(|c| c.building == Some(*b))
            });
            if let Some((b, _)) = site
                && s.command(owner, &[id], Action::Garrison(b), false)
            {
                return true;
            }
            return s.command(owner, &[id], Action::DigIn, false);
        }
        // Unload the first squad early. It can entrench by the landing
        // zone while the second transport continues to the far approach.
        let dest = if self.squads.len() == 1 {
            // One guard must cover both the landing and the forward half.
            [0.08, 0.16, 0.02]
                .into_iter()
                .filter_map(|offset| {
                    s.map().nearby_ground([
                        z.pos[0] - sign(u.team) * offset * z.size[0],
                        self.landing[1],
                    ])
                })
                .find(|&p| inside(p, z.pos, z.size) && distance(p, self.landing) < 1000.)
                .unwrap_or(self.landing)
        } else if slot == 0 {
            self.landing
        } else {
            // A commander can stop at the first metre of a flag. A position
            // deep inside a wide flag can be outside every squad weapon's range.
            let reach = squad
                .data()
                .weapons
                .iter()
                .filter(|w| w.ground)
                .map(|w| w.range)
                .fold(0., f32::max)
                .clamp(200., 1000.);
            let x =
                z.pos[0] - sign(u.team) * (z.size[0] * 0.5 - (reach * 0.6).min(z.size[0] * 0.35));
            let side = (reach * 0.25).min(z.size[1] * 0.35);
            [
                x,
                z.pos[0] - sign(u.team) * z.size[0] * 0.4,
                z.pos[0] - sign(u.team) * z.size[0] * 0.05,
            ]
            .into_iter()
            .flat_map(|x| {
                [side, 0., -side, z.size[1] * 0.45, -z.size[1] * 0.45]
                    .into_iter()
                    .map(move |offset| [x, z.pos[1] + offset])
            })
            .filter_map(|p| s.map().nearby_ground(p))
            .find(|&p| inside(p, z.pos, z.size) && (p[0] - z.pos[0]) * sign(u.team) < 0.)
            .unwrap_or(self.landing)
        };
        if u.can_fly() && !safe_flight(risks, u.pos, dest, false) {
            if !u.orders.is_empty() {
                s.command(owner, &[id], Action::Stop, false);
            }
            return true;
        }
        if !u.orders.is_empty() {
            return true;
        }
        s.command(
            owner,
            &[id],
            if u.on_foot() {
                Action::AttackMove(dest)
            } else {
                Action::Fast(dest)
            },
            false,
        )
    }
}

impl Plan {
    pub fn prepare_centre(&mut self, s: &State, owner: usize, style: PlayStyle) {
        if s.tick == 0 && style == PlayStyle::AirPower {
            self.centre = Centre::new(s, owner);
        }
        let Some(c) = self.centre.as_mut() else {
            return;
        };
        let team = s.side(owner);
        let Some(flyer) = s.index(c.flyer).map(|i| &s.units[i]) else {
            self.centre = None;
            return;
        };
        if s.tick >= c.until
            || s.zones[c.flag].owner == Some(team)
            || s.index(c.commander).is_none()
            || c.squads.iter().all(|&id| s.index(id).is_none())
        {
            self.centre = None;
            return;
        }
        c.released |= s.map().zones.iter().zip(&s.zones).any(|(z, control)| {
            control.owner == Some(team) && !control.contested && inside(flyer.pos, z.pos, z.size)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;

    fn opening(deck: usize) -> State {
        let mut s = State::default();
        assert!(s.apply(0, Order::Deck(catalog().starters[deck].clone())));
        s.bot(0);
        assert!(s.apply(1, Order::Ready));
        s.bot(0);
        s
    }

    #[test]
    fn air_power_sends_two_infantry_transports_to_the_middle_at_deployment() {
        for deck in [3, 6] {
            let s = opening(deck);
            let z = &s.map().zones[5];
            let count = s
                .units
                .iter()
                .filter(|u| {
                    s.passengers(u.id) > 0
                        && !catalog().units[s.decks[0].cards[u.card].unit].commander
                        && s.field_role(u) == Role::Infantry
                        && u.path.last().is_some_and(|&p| inside(p, z.pos, z.size))
                })
                .count();
            assert!(count >= 2, "deck {deck} sent {count}");
        }
    }

    #[test]
    fn opening_covers_both_the_landing_and_the_enemy_approach_on_each_map() {
        for map in 0..maps::COUNT {
            let mut s = State::fresh(1, map, 1, [3, 6].map(|i| catalog().starters[i].clone()));
            s.bot(0);
            s.bot(1);
            for team in 0..2 {
                s.bot(team);
                let c = s.bot_memory.plans[team]
                    .centre
                    .as_ref()
                    .unwrap_or_else(|| panic!("no plan on map {map} team {team}"));
                let z = &s.map().zones[c.flag];
                let drops = c
                    .squads
                    .iter()
                    .map(|&id| {
                        let carrier = s.units[s.index(id).unwrap()].mounted.unwrap();
                        *s.units[s.index(carrier).unwrap()].path.last().unwrap()
                    })
                    .collect::<Vec<_>>();
                assert!(drops.iter().all(|&p| inside(p, z.pos, z.size)));
                assert!(
                    drops.iter().any(|&p| distance(p, c.landing) < 1000.),
                    "no landing guard on map {map}"
                );
                assert!(
                    drops.iter().any(|&p| (p[0] - z.pos[0]) * sign(team) < 0.),
                    "no forward guard on map {map} for {team}, {drops:?} near {z:?}"
                );
            }
        }
    }

    #[test]
    fn airborne_scout_searches_the_edges_of_a_contested_flag() {
        let mut s = opening(6);
        let flag = s.bot_memory.plans[0].centre.as_ref().unwrap().flag;
        let scout = s
            .units
            .iter()
            .position(|u| Role::of(u.data()) == Role::Recon)
            .unwrap();
        s.tick = INCOME_TICKS;
        s.zones[flag].contested = true;
        s.zones[flag].owner = Some(0);
        let u = &mut s.units[scout];
        u.mounted = None;
        u.pos = maps::get(0).zones[flag].pos;
        u.orders.clear();
        u.path.clear();
        let goal = s.scout_patrol(&s.units[scout], flag).unwrap();
        s.bot(0);
        assert_eq!(
            s.units[scout].orders.first(),
            Some(&Action::AttackMove(goal))
        );
    }

    #[test]
    fn gunship_covers_the_far_approach_while_the_squads_move_up() {
        for deck in [3, 6] {
            let s = opening(deck);
            let z = &s.map().zones[5];
            let entrance = [z.pos[0] + z.size[0] * 0.5, z.pos[1]];
            assert!(s.units.iter().any(|u| u.can_fly()
                && !u.data().commander
                && !u.plane()
                && s.passengers(u.id) == 0
                && u.path.last().is_some_and(|&p| {
                    inside(p, z.pos, z.size)
                        && u.data().weapons.iter().any(|w| {
                            w.ground
                                && distance(p, entrance) <= w.range
                                && distance(p, entrance) >= (0.7 * w.range).min(z.size[0] * 0.44)
                        })
                })));
        }
    }

    #[test]
    fn spare_gunship_protects_the_open_flank_instead_of_doubling_up() {
        for deck in [3, 6] {
            let s = opening(deck);
            let z = &s.map().zones[4];
            let edge = [z.pos[0] + z.size[0] * 0.5, z.pos[1]];
            assert!(s.units.iter().any(|u| u.data().category == "HEL"
                && s.passengers(u.id) == 0
                && u.path.last().is_some_and(|&p| {
                    inside(p, z.pos, z.size)
                        && u.data()
                            .weapons
                            .iter()
                            .any(|w| w.ground && distance(p, edge) <= w.range)
                })));
        }
    }

    #[test]
    fn recon_covers_both_flanks_and_buys_air_protection_at_deployment() {
        let s = opening(7);
        let deployed = || s.units.iter().filter(|u| u.owner == 0 && u.present());
        for flank in [-1., 1.] {
            assert!(deployed().any(|u| s.field_role(u) == Role::Recon && u.pos[1] * flank > 0.));
        }
        assert!(s.deliveries.iter().any(|a| {
            a.crew.is_some()
                && a.owner == 0
                && catalog().units[s.decks[0].cards[a.card].unit]
                    .weapons
                    .iter()
                    .any(|w| w.air)
        }));
        assert!(deployed().any(|u| u.data().air_defence.is_some() && !u.on_foot()));
    }

    #[test]
    fn tank_push_affords_a_platoon_with_air_cover_and_artillery() {
        let s = opening(1);
        let deployed = |category: &str| {
            s.units
                .iter()
                .filter(|u| {
                    u.owner == 0
                        && u.present()
                        && !u.data().commander
                        && u.data().category == category
                })
                .count()
        };
        assert!(deployed("TNK") >= 3);
        assert!(deployed("AA") > 0 && deployed("HEL") > 0);
        assert!(deployed("ART") > 0);
    }

    #[test]
    fn slow_columns_start_with_a_mobile_air_screen_and_forward_scout() {
        for deck in [1, 2] {
            let s = opening(deck);
            let mobile = |u: &&Unit| u.present() && !u.data().commander;
            let front = s.map().size * DEPLOYMENT_FRONT;
            let z = &s.map().zones[5];
            let near_approach = |u: &&Unit| {
                u.pos[0].abs() <= front + 500.
                    && u.pos[1].abs() < 2000.
                    && u.path.last().is_some_and(|&p| inside(p, z.pos, z.size))
            };
            assert!(
                s.units
                    .iter()
                    .filter(mobile)
                    .filter(near_approach)
                    .any(|u| u.data().air_defence.is_some() && !u.on_foot() && !u.can_fly()),
                "deck {deck} has no mobile AA screening the approach"
            );
            assert!(
                s.units
                    .iter()
                    .filter(mobile)
                    .filter(near_approach)
                    .any(|u| s.field_role(u) == Role::Recon),
                "deck {deck} has no forward scout"
            );
            if deck == 1 {
                assert!(
                    s.units
                        .iter()
                        .filter(mobile)
                        .any(|u| u.data().category == "HEL")
                );
                assert!(
                    s.units
                        .iter()
                        .filter(mobile)
                        .filter(|u| u.data().category == "TNK")
                        .count()
                        >= 2
                );
            }
        }
    }

    #[test]
    fn lead_gunship_sweeps_the_approach_then_returns_to_cover_the_flag() {
        let s = opening(6);
        let centre = s.bot_memory.plans[0].centre.as_ref().unwrap();
        let (id, guard) = centre.escorts[0];
        let u = &s.units[s.index(id).unwrap()];
        let [
            Action::AttackMove(cover),
            Action::AttackMove(probe),
            Action::AttackMove(back),
        ] = u.orders[..]
        else {
            panic!("missing approach sweep: {:?}", u.orders);
        };
        assert_eq!((cover, back), (guard, guard));
        let zone = &s.map().zones[centre.flag];
        assert!(probe[0] > zone.pos[0] + zone.size[0] / 2.);
        assert!(probe[0] < s.map().size * DEPLOYMENT_FRONT);

        // A reported threat ahead cancels the sweep while retaining the
        // safe initial guard position.
        let mut wary = s.clone();
        let i = wary.index(id).unwrap();
        let threat = Contact {
            pos: probe,
            helicopter_range: 2500.,
            ..Default::default()
        };
        assert!(centre.secure(&mut wary, i, None, &[threat]));
        assert_eq!(wary.units[i].orders, [Action::AttackMove(guard)]);
    }

    #[test]
    fn opening_force_secures_cover_before_the_flyer_enters() {
        for deck in [3, 6] {
            let mut s = opening(deck);
            let z = &s.map().zones[5];
            let mut defended = false;
            while s.tick < 20 * INCOME_TICKS && s.zones[5].owner != Some(0) {
                s.step();
                if !s.tick.is_multiple_of(HZ) {
                    continue;
                }
                s.bot(0);
                let inside_flag = |u: &Unit| inside(u.pos, z.pos, z.size);
                defended |= s.units.iter().any(|u| {
                    u.building.is_some() && u.on_foot() && !u.data().commander && inside_flag(u)
                });
                if s.units
                    .iter()
                    .any(|u| u.data().commander && u.can_fly() && inside_flag(u))
                {
                    assert!(defended, "deck {deck} sent the command helicopter too soon");
                }
            }
            assert!(defended, "deck {deck} failed to prepare cover");
            assert_eq!(s.zones[5].owner, Some(0), "deck {deck}");
        }
    }

    #[test]
    fn airlifted_command_squad_reboards_and_unloads_at_the_prepared_flag() {
        for deck in [3, 6] {
            let mut d = catalog().starters[deck].clone();
            d.cards.retain(|c| {
                let u = &catalog().units[c.unit];
                !u.commander || !u.helicopter
            });
            let mut s = State::default();
            assert!(s.apply(0, Order::Deck(d)));
            s.bot(0);
            assert!(s.apply(1, Order::Ready));
            s.bot(0);
            let c = s.bot_memory.plans[0].centre.clone().unwrap();
            assert_ne!(c.commander, c.flyer);
            let mut remounted = false;
            while s.tick < 20 * INCOME_TICKS && s.zones[c.flag].owner != Some(0) {
                s.step();
                if s.tick.is_multiple_of(HZ) {
                    s.bot(0);
                    let cmd = &s.units[s.index(c.commander).unwrap()];
                    remounted |= s.zones[0].owner == Some(0) && cmd.mounted == Some(c.flyer);
                }
            }
            assert!(remounted);
            assert_eq!(s.zones[c.flag].owner, Some(0));
            let cmd = &s.units[s.index(c.commander).unwrap()];
            let z = &s.map().zones[c.flag];
            assert!(cmd.present() && inside(cmd.pos, z.pos, z.size));
        }
    }

    #[test]
    fn commander_waits_for_cover_and_a_clear_approach() {
        let mut s = opening(3);
        let mut c = s.bot_memory.plans[0].centre.clone().unwrap();
        c.released = true;
        let i = s.index(c.flyer).unwrap();
        let id = c.flyer;
        s.units[i].pos = c.staging;
        s.command(0, &[id], Action::Stop, false);
        let mut assigned = vec![None; s.zones.len()];
        assert!(c.flight(&mut s, i, &mut assigned, &[]));
        assert!(s.units[i].orders.is_empty());
        let squad = s.index(c.squads[0]).unwrap();
        s.units[squad].mounted = None;
        s.units[squad].pos = c.landing;
        assert!(!c.ready(&s, 0, &[]));
        s.dig_in(squad);
        assert!(c.ready(&s, 0, &[]));
        s.zones[c.flag].capturing = Some(1);
        assert!(!c.ready(&s, 0, &[]));
        s.zones[c.flag].capturing = None;
        let enemy = Contact {
            pos: c.landing,
            confidence: 0.5,
            ..Default::default()
        };
        assert!(!c.ready(&s, 0, &[enemy]));
        let aa = Contact {
            pos: c.landing,
            helicopter_range: 2000.,
            airborne: true,
            confidence: 1.,
            ..Default::default()
        };
        assert!(c.flight(&mut s, i, &mut assigned, &[aa]));
        assert!(s.units[i].orders.is_empty());
        assert!(c.flight(&mut s, i, &mut assigned, &[]));
        assert_eq!(s.units[i].path.last(), Some(&c.landing));
        assert_eq!(assigned[c.flag], Some(id));
        s.units[squad].routing = true;
        assert!(c.flight(&mut s, i, &mut assigned, &[]));
        assert!(s.units[i].orders.is_empty());
    }

    #[test]
    fn opening_does_not_hold_the_flyer_after_the_infantry_is_lost() {
        let mut s = opening(6);
        let mut plan = s.bot_memory.plans[0].clone();
        let c = plan.centre.as_ref().unwrap();
        s.units.retain(|u| !c.squads.contains(&u.id));
        s.tick = 7 * HZ;
        plan.prepare_centre(&s, 0, PlayStyle::AirPower);
        assert!(plan.centre.is_none());
    }

    #[test]
    fn stalled_airlift_releases_the_flyer_after_its_flight_window() {
        let mut s = opening(3);
        let mut plan = s.bot_memory.plans[0].clone();
        let until = plan.centre.as_ref().unwrap().until;
        // The shorter flight now fits within the minimum staging window.
        assert_eq!(until, 12 * INCOME_TICKS);
        s.tick = until - 1;
        plan.prepare_centre(&s, 0, PlayStyle::AirPower);
        assert!(plan.centre.is_some());
        s.tick += 1;
        plan.prepare_centre(&s, 0, PlayStyle::AirPower);
        assert!(plan.centre.is_none());
    }
}

use super::*;

#[derive(Default)]
pub(super) struct Objective {
    // Snapshot for the strategic review. The tactical incoming count below
    // also includes aircraft and idle units as they receive orders.
    pub local: usize,
    pub approaching: usize,
    pub incoming: usize,
    pub no_purchase: bool,
    pub guards: usize,
    pub contacts: usize,
    pub air: usize,
    pub priority: f32,
    pub losses: usize,
    pub risk: f32,
    pub air_risk: f32,
    pub commander: bool,
    pub urban: bool,
    pub woods: Option<Point>,
    pub armour: Option<Point>,
    pub aa: bool,
    pub enemy_aa: bool,
    pub flight_blocked: bool,
    pub helicopter_blocked: bool,
}

impl Objective {
    pub fn support_needed(&self) -> usize {
        self.contacts.max(3)
    }

    pub fn needs_reinforcements(&self) -> bool {
        self.local + self.approaching < self.support_needed()
    }

    pub fn support(&mut self, role: Role, p: Point) {
        match role {
            Role::Armour => {
                self.armour.get_or_insert(p);
            }
            Role::AntiAir => self.aa = true,
            _ => {}
        }
    }

    fn needed(&self, points: u32) -> usize {
        let minimum = usize::from(points > 1 || self.commander);
        minimum.max(self.contacts.min(3))
    }

    pub fn hold(&mut self, u: &Unit, points: u32) -> bool {
        if self.guards >= self.needed(points) || !can_guard(u) {
            return false;
        }
        self.guards += 1;
        true
    }
}

pub(super) fn can_guard(u: &Unit) -> bool {
    !u.airborne()
        && !u.data().commander
        && u.ammo.iter().any(|&n| n > 0)
        && u.data().weapons.iter().any(|w| w.ground)
}

impl State {
    pub(super) fn objectives(
        &self,
        owner: usize,
        targets: &[Option<u32>],
        enemies: &[Contact],
    ) -> Vec<Objective> {
        let team = self.side(owner);
        let map = self.map();
        let mut flags: Vec<_> = map
            .zones
            .iter()
            .enumerate()
            .map(|(j, z)| {
                // Include the entire rectangle and its approaches, even at the edges.
                let gate = map.entries[team][self.nearest_gate(team, z.pos)];
                let urban = map.buildings.iter().enumerate().any(|(b, site)| {
                    self.buildings[b] > 0.
                        && !site.settlement.is_farm()
                        && inside(site.pos, z.pos, z.size)
                });
                // Search out to the edges of this particular flag. A position
                // behind two trees can see the flag without being seen from it.
                let woods = [0., 0.125, 0.25, 0.375, 0.5]
                    .into_iter()
                    .flat_map(|fraction| {
                        let [x, y] = z.size.map(|width| width * fraction);
                        [
                            [x, 0.],
                            [-x, 0.],
                            [0., y],
                            [0., -y],
                            [x, y],
                            [-x, y],
                            [x, -y],
                            [-x, -y],
                        ]
                    })
                    .map(|[x, y]| [z.pos[0] + x, z.pos[1] + y])
                    .filter(|&p| {
                        map.cover(p) > maps::WOODLAND_THRESHOLD
                            && map.walkable(p)
                            && self.clear_sight(p, z.pos)
                    })
                    .min_by_key(|&p| self.clear_sight(z.pos, p));
                let mut flag = Objective {
                    urban,
                    woods,
                    flight_blocked: !safe_flight(enemies, gate, z.pos, true),
                    helicopter_blocked: !safe_flight(enemies, gate, z.pos, false),
                    commander: targets[j].is_some(),
                    ..Default::default()
                };
                for e in enemies {
                    if inside(e.pos, self.zone_position(z.pos), z.size.map(|w| w + 1600.)) {
                        if e.confidence < 1. {
                            flag.risk += e.confidence;
                            if e.airborne {
                                flag.air_risk += e.confidence;
                            }
                            continue;
                        }
                        flag.contacts += 1;
                        flag.air += usize::from(e.airborne);
                        flag.enemy_aa |= e.ground_aa();
                    }
                }
                flag
            })
            .collect();
        let zone_at = |p| map.zones.iter().position(|z| inside(p, z.pos, z.size));
        for u in &self.units {
            if u.team != team
                || !u.present()
                || u.train()
                || u.routing
                || u.returning
                || u.data().commander
            {
                continue;
            }
            let p = u.path.last().copied().unwrap_or(u.pos);
            if let Some(j) = zone_at(p) {
                flags[j].support(self.field_role(u), p);
                // Count a carrier and its passengers once. A unit travelling
                // inside the flag is already present, not a second arrival.
                if can_guard(u)
                    || (u.data().capacity > 0
                        && self.passengers(u.id) > 0
                        && !catalog().units[self.account(u.owner).0.cards[u.card].unit].commander)
                {
                    let z = &map.zones[j];
                    if !u.airborne() && inside(u.pos, self.zone_position(z.pos), z.size) {
                        flags[j].local += 1;
                    } else {
                        flags[j].approaching += 1;
                    }
                }
            }
            if let Some(&p) = u.path.last() {
                if let Some(j) = zone_at(p) {
                    flags[j].incoming += 1;
                }
            } else if (u.building.is_some() || u.owner != owner)
                && let Some(j) = zone_at(u.pos)
            {
                flags[j].incoming += 1;
                flags[j].guards += usize::from(can_guard(u));
            }
        }
        for d in self.inbound() {
            if d.team == team
                && let Some(j) = zone_at(d.pos)
            {
                flags[j].incoming += 1;
                let card = self.account(d.owner).0.cards[d.card];
                let data = &catalog().units[card.unit];
                flags[j].support(Role::of(data), d.pos);
                if !data.commander && !data.can_fly() && data.weapons.iter().any(|w| w.ground) {
                    flags[j].approaching += 1;
                }
            }
        }
        flags
    }

    pub(super) fn priority(
        &self,
        team: usize,
        pos: Point,
        flags: &[Objective],
        style: PlayStyle,
        role: Role,
        enemies: &[Contact],
    ) -> Option<usize> {
        let map = self.map();
        let value = |i: usize| {
            let z = &map.zones[i];
            let c = &self.zones[i];
            let f = &flags[i];
            let behind = self.scores[team] < self.scores[1 - team];
            let weight = if c.contested || c.capturing == Some(1 - team) {
                1.25
            } else if c.owner == Some(team) {
                if f.guards >= f.needed(z.points) && !(role == Role::Helicopter && f.contacts > 0) {
                    0.1
                } else if f.contacts > 0 {
                    1.2
                } else {
                    0.45
                }
            } else if behind && c.owner.is_some() {
                1.3
            } else {
                1.
            };
            let defended = c.owner == Some(team);
            let terrain = match role {
                Role::Infantry | Role::Recon if f.urban || f.woods.is_some() => 1.6,
                Role::Armour if f.urban || f.woods.is_some() => 0.7,
                Role::AntiAir if f.armour.is_some() && !f.aa => 12.,
                Role::AntiAir if f.air > 0 => 2.,
                Role::Helicopter
                    if defended && (f.contacts > 0 || c.contested || c.capturing.is_some()) =>
                {
                    16.
                }
                Role::Helicopter if defended => 2.,
                Role::Helicopter if c.owner.is_some() => 0.25,
                Role::Plane if f.contacts > 0 => 3.,
                _ => 1.,
            };
            let urban = if style == PlayStyle::UrbanInfantry && f.urban {
                1.5
            } else {
                1.
            };
            let group = match style {
                PlayStyle::Recon => 2.5,
                PlayStyle::TankPush => 4.,
                _ => 3.,
            };
            let demand = 1. + f.incoming as f32 / (group + (f.contacts as f32).min(group));
            let cost = 1. + distance(pos, z.pos) * 5. / map.size;
            f.priority * terrain * urban * weight * (z.points as f32).sqrt()
                / (demand * cost).powi(2)
        };
        (0..flags.len())
            .filter(|&j| !flags[j].no_purchase)
            .filter(|&j| {
                !matches!(role, Role::Plane | Role::Helicopter)
                    || safe_flight(enemies, pos, map.zones[j].pos, role == Role::Plane)
            })
            .max_by(|&a, &b| value(a).total_cmp(&value(b)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flag_edges_garrisons_and_queued_support_all_count() {
        let mut s = State::default();
        let z = &maps::get(s.map_id).zones[0];
        let p = [z.pos[0] + z.size[0] * 0.5, z.pos[1]];
        let card = s.decks[0]
            .cards
            .iter()
            .position(|c| catalog().units[c.unit].id == "sdf_trooper")
            .unwrap();
        let kind = s.decks[0].cards[card].unit;
        s.units.push(Unit {
            id: 1,
            card,
            kind,
            hp: 5.,
            pos: p,
            ammo: vec![3],
            building: Some(0),
            ..Default::default()
        });
        s.deliveries.push(Delivery {
            card,
            pos: p,
            ..Default::default()
        });
        let mut assignment = vec![None; s.zones.len()];
        assignment[0] = Some(4);
        let flags = s.objectives(
            0,
            &assignment,
            &[Contact {
                pos: p,
                airborne: true,
                confidence: 1.,
                ..Default::default()
            }],
        );
        let f = &flags[0];
        assert_eq!((f.guards, f.incoming, f.contacts, f.air), (1, 2, 1, 1));
        assert_eq!((f.local, f.approaching), (1, 1));
        assert!(f.commander);
        assert_eq!(flags[1].contacts, 0);

        // Walking within the flag is local support. Moving to a
        // different flag transfers the unit's commitment exactly once.
        s.deliveries.clear();
        s.units[0].building = None;
        s.units[0].path = vec![z.pos];
        let flags = s.objectives(0, &assignment, &[]);
        assert_eq!((flags[0].local, flags[0].approaching), (1, 0));
        s.units[0].path = vec![s.map().zones[1].pos];
        let flags = s.objectives(0, &assignment, &[]);
        assert_eq!((flags[0].local, flags[1].approaching), (0, 1));
        s.units[0].routing = true;
        let flags = s.objectives(0, &assignment, &[]);
        assert_eq!(flags[1].approaching, 0);
    }
}

//! Coordinate nearby mobile units without overriding a commander's capture,
//! a transport pickup, a local engagement or a mandatory return for service.
use super::*;
use strategy::PhasePlan;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    Assemble,
    Advance,
    Engage,
    Hold,
    Regroup,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Group {
    members: Vec<u32>,
    flag: usize,
    stage: Stage,
    rally: Point,
    since: u32,
    started: u32,
}

#[derive(Clone, Copy)]
pub(super) enum Task {
    Wait,
    Rally(Point),
    Advance(usize),
}

impl Group {
    fn transition(&mut self, stage: Stage, tick: u32) {
        if self.stage != stage {
            self.stage = stage;
            self.since = tick;
        }
    }
}

impl Plan {
    pub fn coordinate(&mut self, s: &State, owner: usize, style: PlayStyle, flags: &[Objective]) {
        let Some(focus) = self.focus else {
            self.groups.clear();
            self.reserve = None;
            return;
        };
        let team = s.side(owner);
        let map = s.map();
        let emergency = self.emergency(s, team);
        let eligible = |u: &Unit| {
            u.owner == owner
                && u.present()
                && !u.routing
                && !u.returning
                && u.building.is_none()
                && !u.data().commander
                && !u.can_fly()
                && !u.indirect()
                && !self
                    .centre
                    .as_ref()
                    .is_some_and(|c| c.squad(s, u).is_some())
                && !self.recovering.contains(&u.id)
                && !self.paused.contains(&u.id)
                && !catalog().units[s.account(owner).0.cards[u.card].unit].commander
                && !s
                    .bot_memory
                    .pickups
                    .iter()
                    .any(|p| p.carrier == u.id || p.squad == u.id)
                && matches!(
                    s.field_role(u),
                    Role::Infantry | Role::Recon | Role::Armour | Role::AntiAir
                )
        };
        let mut candidates = s
            .units
            .iter()
            .filter(|u| {
                eligible(u)
                    && (u.orders.is_empty() || s.tick.saturating_sub(u.born) < 30 * HZ)
                    && !map
                        .zones
                        .iter()
                        .any(|z| inside(u.pos, s.zone_position(z.pos), z.size))
            })
            .collect::<Vec<_>>();
        if let Some(id) = self.reserve
            && s.index(id).is_none_or(|i| !eligible(&s.units[i]))
        {
            self.reserve = None;
        }
        if self.reserve.is_none()
            && self.report.phase == PhasePlan::Consolidate
            && candidates.len() >= 3
        {
            self.reserve = candidates
                .iter()
                .filter(|u| !self.groups.iter().any(|g| g.members.contains(&u.id)))
                .max_by(|a, b| a.data().road.total_cmp(&b.data().road))
                .map(|u| u.id);
        }
        candidates.retain(|u| Some(u.id) != self.reserve);

        self.groups.retain_mut(|g| {
            let original = g.members.len();
            g.members
                .retain(|&id| s.index(id).is_some_and(|i| eligible(&s.units[i])));
            if g.members.is_empty() || s.tick - g.started >= 6 * INCOME_TICKS {
                return false;
            }
            let z = &map.zones[g.flag];
            let c = &s.zones[g.flag];
            let here = |id: &u32| {
                inside(
                    s.units[s.index(*id).unwrap()].pos,
                    s.zone_position(z.pos),
                    z.size,
                )
            };
            let arrived = g.members.iter().any(here);
            if arrived {
                g.transition(
                    if c.owner == Some(team) && !c.contested && flags[g.flag].contacts == 0 {
                        Stage::Hold
                    } else {
                        Stage::Engage
                    },
                    s.tick,
                );
                return s.tick - g.since < INCOME_TICKS;
            }
            if emergency && g.flag != focus {
                g.flag = focus;
                g.transition(Stage::Advance, s.tick);
                self.report.redirects += 1;
            } else if c.owner == Some(team)
                && g.flag != focus
                && !c.contested
                && flags[g.flag].contacts == 0
            {
                return false;
            } else if g.members.len() < original && g.members.len() == 1 && !emergency {
                g.rally = s.units[s.index(g.members[0]).unwrap()].pos;
                g.transition(Stage::Regroup, s.tick);
                self.report.groups_regrouped += 1;
            }
            true
        });
        candidates.retain(|u| !self.groups.iter().any(|g| g.members.contains(&u.id)));
        let desired = match style {
            PlayStyle::TankPush => [Role::Armour, Role::AntiAir, Role::Recon, Role::Infantry],
            PlayStyle::InfantrySupport | PlayStyle::UrbanInfantry => {
                [Role::Infantry, Role::Recon, Role::Infantry, Role::AntiAir]
            }
            _ => [Role::Infantry, Role::Armour, Role::AntiAir, Role::Recon],
        };
        // One main group and at most one supporting group per owner.
        if self.groups.len() < 2 && candidates.len() >= 2 {
            let anchor = candidates
                .iter()
                .min_by_key(|u| {
                    (
                        !u.orders.is_empty(),
                        distance(u.pos, map.zones[focus].pos) as u32,
                    )
                })
                .unwrap();
            let rally = anchor.pos;
            if candidates
                .iter()
                .filter(|u| distance(u.pos, rally) < 3500.)
                .count()
                >= 2
            {
                let flag = if self.groups.is_empty() || emergency {
                    focus
                } else {
                    s.priority(team, rally, flags, style, s.field_role(anchor), &[])
                        .unwrap()
                };
                self.groups.push(Group {
                    members: vec![],
                    flag,
                    stage: Stage::Assemble,
                    rally,
                    since: s.tick,
                    started: s.tick,
                });
                self.report.groups_formed += 1;
            }
        }
        for g in &mut self.groups {
            if !matches!(g.stage, Stage::Assemble | Stage::Regroup) {
                continue;
            }
            for role in desired {
                if g.members.len() >= desired.len() {
                    break;
                }
                let Some((index, u)) = candidates
                    .iter()
                    .enumerate()
                    .filter(|(_, u)| distance(u.pos, g.rally) < 3500.)
                    .min_by_key(|(_, u)| {
                        (s.field_role(u) != role, distance(u.pos, g.rally) as u32)
                    })
                else {
                    break;
                };
                g.members.push(u.id);
                candidates.remove(index);
            }
            let together = g
                .members
                .iter()
                .all(|&id| distance(s.units[s.index(id).unwrap()].pos, g.rally) < 650.);
            if emergency || s.tick - g.since >= 30 * HZ || (g.members.len() >= 2 && together) {
                g.transition(Stage::Advance, s.tick);
                self.report.groups_ready += 1;
            }
        }
        self.groups.retain(|g| !g.members.is_empty());
    }

    pub fn task(&mut self, s: &State, u: &Unit) -> Option<Task> {
        if self.reserve == Some(u.id) {
            if self.report.phase == PhasePlan::Consolidate {
                return Some(Task::Wait);
            }
            self.reserve = None;
            self.report.reserves_used += 1;
            return self.focus.map(Task::Advance);
        }
        let g = self.groups.iter().find(|g| g.members.contains(&u.id))?;
        let z = &s.map().zones[g.flag];
        if inside(u.pos, s.zone_position(z.pos), z.size) {
            return None;
        }
        match g.stage {
            Stage::Assemble | Stage::Regroup if distance(u.pos, g.rally) < 300. => Some(Task::Wait),
            Stage::Assemble | Stage::Regroup => Some(Task::Rally(g.rally)),
            _ => Some(Task::Advance(g.flag)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_group_redirects_to_a_flag_being_lost_and_rebuilds_after_a_loss() {
        let mut s = State::default();
        let card = s.decks[0]
            .cards
            .iter()
            .position(|c| {
                let u = &catalog().units[c.unit];
                Role::of(u) == Role::Armour && !u.commander
            })
            .unwrap();
        let pos = s.map().entries[0][1];
        for _ in 0..2 {
            assert!(s.apply(0, Order::Buy { card, pos }));
        }
        let flags = (0..s.zones.len())
            .map(|_| Objective::default())
            .collect::<Vec<_>>();
        let mut plan = Plan::default();
        plan.focus = Some(5);
        plan.coordinate(&s, 0, PlayStyle::TankPush, &flags);
        assert_eq!(plan.groups[0].stage, Stage::Advance);
        s.zones[0].owner = Some(0);
        s.zones[0].capturing = Some(1);
        plan.focus = Some(0);
        plan.coordinate(&s, 0, PlayStyle::TankPush, &flags);
        assert_eq!(plan.groups[0].flag, 0);
        s.zones[0].capturing = None;
        s.units.pop();
        plan.coordinate(&s, 0, PlayStyle::TankPush, &flags);
        assert_eq!(plan.groups[0].stage, Stage::Regroup);
        assert_eq!(plan.groups[0].members.len(), 1);
    }
}

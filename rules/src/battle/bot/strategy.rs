//! One private plan per CPU owner. Only observations from the current decision
//! can be used as targets. Older observations affect priorities and travel.
use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub(super) enum PhasePlan {
    #[default]
    Opening,
    Expand,
    Consolidate,
    Press,
    Defend,
    Attack,
    Counterattack,
    Urgent,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Report {
    pub(super) phase: PhasePlan,
    projected: [u32; 2],
    pub(super) personal_smoke: u32,
    pub(super) smoke_missions: u32,
    pub(super) battery_moves: u32,
    pub(super) lane_changes: u32,
    pub(super) rail_units: u32,
    pub(super) changes: u32,
    pub(super) reassignments: u32,
    pub(super) groups_formed: u32,
    pub(super) groups_ready: u32,
    pub(super) groups_regrouped: u32,
    pub(super) reserves_used: u32,
    pub(super) repairs: u32,
    pub(super) recovered: u32,
    pub(super) saved_for_card: u32,
    pub(super) savings_funded: u32,
    pub(super) secondary_style_decisions: u32,
    pub(super) redirects: u32,
    pub(super) memory_decisions: u32,
    pub(super) defensive_decisions: u32,
    pub(super) decisions: u32,
    pub(super) stalemates: u32,
    pub(super) disputed_focus_changes: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Contest {
    since: Option<u32>,
    stalled: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Plan {
    pub report: Report,
    pub focus: Option<usize>,
    pub centre: Option<centre::Centre>,
    review: u32,
    contests: Vec<Contest>,
    sightings: Vec<(u32, Contact)>,
    pub screens: Vec<(Point, u32)>,
    pub recovering: Vec<u32>,
    pub paused: Vec<u32>,
    pub releasing: Vec<u32>,
    pub groups: Vec<groups::Group>,
    pub reserve: Option<u32>,
    pub saving: Option<usize>,
}

impl BotMemory {
    pub fn report(&self, owner: usize) -> Option<&Report> {
        self.plans.get(owner).map(|p| &p.report)
    }
}

impl State {
    // Project at the current scoring rates up to the first possible victory
    // or the last scoring boundary. A contested or changing flag pays nothing.
    fn projection(&self) -> [u32; 2] {
        let rate = self.score_rates();
        let mut left = (self.duration() / SCORE_TICKS).saturating_sub(self.tick / SCORE_TICKS);
        for (team, &r) in rate.iter().enumerate() {
            if r > 0 {
                left = left.min(self.goal().saturating_sub(self.scores[team]).div_ceil(r));
            }
        }
        [0, 1].map(|t| self.scores[t] + rate[t] * left)
    }
}

impl Plan {
    pub fn rail_stations(&self, s: &State, owner: usize) -> Vec<usize> {
        if s.phase != Phase::Playing || s.train_for(owner).is_some_and(|t| !t.can_load()) {
            return Vec::new();
        }
        let team = s.side(owner);
        let line = freight_line(s.map_id, team).unwrap();
        // A captured flag doesn't make the platform safe. Avoid unloading
        // under direct fire, including a recently spotted ambush.
        (0..s.connected_stops(team))
            .filter(|&i| {
                let stop = &line.stops[i];
                !self.sightings.iter().any(|(when, c)| {
                    s.tick.saturating_sub(*when) < 30 * HZ
                        && [stop.platform, stop.exit].into_iter().any(|p| {
                            distance(c.pos, p) <= c.direct_range
                                && (c.airborne || s.clear_sight(c.pos, p))
                        })
                })
            })
            .collect()
    }

    pub fn defending(&self) -> bool {
        matches!(
            self.report.phase,
            PhasePlan::Defend | PhasePlan::Consolidate
        )
    }

    pub fn pressing(&self) -> bool {
        self.report.phase == PhasePlan::Press
    }

    fn stalled(&self, j: usize) -> bool {
        self.contests.get(j).is_some_and(|c| c.stalled)
    }

    // Keep other groups on task when supporting a neutral flag.
    // Only redirect them for a threatened holding or a late comeback.
    pub fn emergency(&self, s: &State, team: usize) -> bool {
        self.urgent()
            || s.zones.iter().enumerate().any(|(j, c)| {
                c.owner == Some(team)
                    && if c.contested {
                        self.focus == Some(j) && !self.stalled(j)
                    } else {
                        c.capturing == Some(1 - team)
                    }
            })
    }

    // A short-handed dispute or push gets first call on a new reinforcement
    // without pulling mobile groups away from their assigned flags.
    pub fn reinforcement_target(
        &self,
        s: &State,
        team: usize,
        flags: &[Objective],
    ) -> Option<usize> {
        self.focus.filter(|&j| {
            self.emergency(s, team)
                || ((s.zones[j].contested || self.pressing()) && flags[j].needs_reinforcements())
        })
    }

    fn track_contests(&mut self, s: &State, flags: &[Objective]) {
        self.contests.resize_with(flags.len(), Contest::default);
        for (j, (c, f)) in s.zones.iter().zip(flags).enumerate() {
            // Units on the way cannot sustain a contest. Reset when
            // the dispute ends or the existing force needs support.
            let contest = &mut self.contests[j];
            let was_stalled = contest.stalled;
            if c.contested && f.local >= f.support_needed() {
                let start = contest.since.get_or_insert(s.tick);
                contest.stalled = s.tick.saturating_sub(*start) >= 120 * HZ;
            } else {
                *contest = Contest::default();
            }
            if was_stalled != contest.stalled {
                self.report.stalemates += u32::from(contest.stalled);
                self.review = 0;
            }
        }
    }

    pub fn urgent(&self) -> bool {
        self.report.phase == PhasePlan::Urgent
    }

    pub fn risks(&mut self, tick: u32, seen: &[Contact]) -> Vec<Contact> {
        const MEMORY: u32 = 90 * HZ;
        self.sightings.retain(|(at, c)| {
            tick.saturating_sub(*at) < MEMORY && !seen.iter().any(|e| e.id == c.id)
        });
        let mut risks = seen.to_vec();
        for (at, c) in &self.sightings {
            let mut old = c.clone();
            old.confidence = 1. - tick.saturating_sub(*at) as f32 / MEMORY as f32;
            old.plane_range *= old.confidence;
            old.helicopter_range *= old.confidence;
            risks.push(old);
        }
        self.report.memory_decisions += u32::from(!self.sightings.is_empty());
        self.sightings
            .extend(seen.iter().cloned().map(|c| (tick, c)));
        risks
    }

    pub fn update(&mut self, s: &State, owner: usize, flags: &mut [Objective]) {
        use PhasePlan::*;
        let team = s.side(owner);
        let map = s.map();
        let remaining = s.duration().saturating_sub(s.tick);
        let projected = s.projection();
        let margin = projected[team] as i32 - projected[1 - team] as i32;
        let leading = s.scores[team] > s.scores[1 - team];
        for loss in &s.bot_memory.losses {
            if loss.owner == owner && s.tick.saturating_sub(loss.tick) < INCOME_TICKS {
                for (j, z) in map.zones.iter().enumerate() {
                    if inside(loss.pos, s.zone_position(z.pos), z.size) {
                        flags[j].losses += 1;
                    }
                }
            }
        }
        self.track_contests(s, flags);
        let losing =
            |c: &Control| !c.contested && c.owner == Some(team) && c.capturing == Some(1 - team);
        // A contested flag always has our commander on it, even if
        // neither team has owned it. Keep supporting that commitment
        // before consolidating a projected lead.
        let threatened = |j: usize| {
            let c = &s.zones[j];
            if c.contested {
                return !self.contests[j].stalled;
            }
            c.owner == Some(team) && (c.capturing.is_some() || flags[j].contacts > flags[j].guards)
        };
        let danger = (0..flags.len()).any(threatened);
        let losing_flag = s.zones.iter().any(losing);
        let phase = if remaining <= 5 * INCOME_TICKS && margin <= 0 {
            Urgent
        } else if s.tick < 2 * INCOME_TICKS {
            Opening
        } else if losing_flag {
            Defend
        } else if margin > 0 && leading && (remaining <= 5 * INCOME_TICKS || margin >= 60) {
            if danger || remaining <= 5 * INCOME_TICKS {
                Defend
            } else if s.holds_majority(team)
                && s.zones
                    .iter()
                    .any(|c| c.owner != Some(team) && !c.contested)
            {
                Press
            } else {
                Consolidate
            }
        } else if danger && margin > 0 {
            Defend
        } else if s.zones.iter().any(|c| c.owner.is_none() && !c.contested) {
            Expand
        } else if s.zones.iter().enumerate().any(|(j, c)| {
            c.owner == Some(1 - team) && flags[j].contacts == 0 && flags[j].risk < 0.5
        }) {
            Counterattack
        } else {
            Attack
        };
        let changed = phase != self.report.phase;
        self.report.phase = phase;
        self.report.projected = projected;
        self.report.decisions += 1;
        self.report.changes += u32::from(changed);
        self.report.defensive_decisions += u32::from(self.defending());

        let eligible = |j: usize| {
            let c = &s.zones[j];
            if losing_flag {
                return losing(c);
            }
            if c.contested {
                return !self.stalled(j);
            }
            if self.defending() {
                threatened(j)
                    || c.capturing == Some(team)
                    || (!danger && (c.owner == Some(team) || flags[j].commander))
            } else {
                c.owner != Some(team)
            }
        };
        if phase == Opening && !losing_flag {
            self.focus = None;
        } else if changed || s.tick >= self.review || self.focus.is_none_or(|j| !eligible(j)) {
            let value = |j: usize| {
                let (z, c, f) = (&map.zones[j], &s.zones[j], &flags[j]);
                let gate = s.nearest_entry(team, z.pos);
                let travel = 1. + distance(gate, z.pos) / map.size;
                if c.contested
                    || c.capturing == Some(team)
                    || (f.commander && c.owner != Some(team))
                {
                    let support = 1. + 0.6 * f.local as f32 + 0.15 * f.approaching as f32;
                    return 3. * (z.points as f32).sqrt() / (travel * support);
                }
                let risk = f.contacts as f32 + f.risk + f.losses.min(4) as f32;
                let bonus = match phase {
                    Expand if c.owner.is_none() => 1.8,
                    Counterattack if f.contacts == 0 && f.risk < 0.5 => 2.,
                    Defend if c.capturing == Some(1 - team) => 6.,
                    Urgent if c.owner == Some(1 - team) => 2.,
                    _ => 1.,
                };
                let resistance = if self.defending() || self.urgent() {
                    1.
                } else {
                    1. + 0.35 * risk
                };
                let commitment = if self.focus == Some(j) { 1.25 } else { 1. };
                commitment * bonus * z.points as f32
                    / (travel * resistance * (1. + 0.15 * f.incoming as f32))
            };
            // More escorts reduce demand for support, but should not start
            // a second push while the first commander is still on the way.
            let committed =
                (0..flags.len()).find(|&j| phase == Press && flags[j].commander && eligible(j));
            let next = committed.or_else(|| {
                (0..flags.len())
                    .filter(|&j| eligible(j))
                    .max_by(|&i, &j| value(i).total_cmp(&value(j)))
            });
            self.report.reassignments += u32::from(self.focus.is_some() && self.focus != next);
            if next != self.focus && next.is_some_and(|j| s.zones[j].contested) {
                self.report.disputed_focus_changes += 1;
            }
            self.focus = next;
            self.review = s.tick + 45 * HZ;
        }
        for (j, f) in flags.iter_mut().enumerate() {
            f.priority = if self.stalled(j) {
                0.25
            } else if self.focus == Some(j) {
                if self.urgent() {
                    3.
                } else if self.defending() {
                    2.
                } else {
                    1.45
                }
            } else if s.zones[j].contested || s.zones[j].capturing == Some(team) {
                1.
            } else if self.defending() && s.zones[j].owner != Some(team) {
                0.4
            } else if f.losses >= 3 && !self.urgent() && s.zones[j].owner != Some(team) {
                0.6
            } else {
                1.
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn push_supports_one_crossing_until_capture_or_a_counterattack() {
        let mut s = State {
            tick: 8 * INCOME_TICKS,
            scores: [100, 500],
            ..Default::default()
        };
        for j in [1, 3, 4, 5, 6] {
            s.zones[j].owner = Some(1);
        }
        let mut flags = s.objectives(1, &s.command_targets(1), &[]);
        let mut plan = Plan::default();
        flags[0].contacts = 2;
        plan.update(&s, 1, &mut flags);
        assert_eq!(plan.reinforcement_target(&s, 1, &flags), Some(2));

        // The commander and escort are committed to Plough. A clear
        // Coldwatch should not draw a second commander on the next review.
        s.tick += INCOME_TICKS;
        flags[0].contacts = 0;
        flags[2].commander = true;
        flags[2].local = 5;
        plan.update(&s, 1, &mut flags);
        assert_eq!(plan.focus, Some(2));
        assert_eq!(plan.reinforcement_target(&s, 1, &flags), None);

        s.zones[2].owner = Some(1);
        plan.update(&s, 1, &mut flags);
        assert_eq!(plan.focus, Some(0));
        s.zones[5].capturing = Some(0);
        plan.update(&s, 1, &mut flags);
        assert!(plan.defending());
        assert_eq!(plan.focus, Some(5));
    }

    #[test]
    fn a_two_commander_opening_can_finish_taking_the_middle() {
        let mut s = State {
            tick: 5 * INCOME_TICKS,
            scores: [0, 200],
            ..Default::default()
        };
        for j in [1, 3, 4, 6] {
            s.zones[j].owner = Some(1);
        }
        let mut flags = s.objectives(1, &s.command_targets(1), &[]);
        let mut plan = Plan::default();
        plan.update(&s, 1, &mut flags);
        assert!(plan.pressing());
        assert_eq!(plan.focus, Some(5));

        s.tick = s.duration() - INCOME_TICKS;
        plan.update(&s, 1, &mut flags);
        assert!(plan.defending());
    }

    #[test]
    fn defence_prefers_an_unsupported_neutral_contest_to_a_crowded_owned_one() {
        let mut s = State {
            tick: 4 * INCOME_TICKS,
            scores: [150, 50],
            ..Default::default()
        };
        s.zones[4].contested = true;
        s.zones[5].contested = true;
        s.zones[5].owner = Some(0);
        let kind = catalog()
            .units
            .iter()
            .position(|u| u.id == "sdf_trooper")
            .unwrap();
        for id in 1..=5 {
            s.units.push(Unit {
                id,
                kind,
                hp: 5.,
                ammo: vec![3],
                pos: s.map().zones[5].pos,
                ..Default::default()
            });
        }
        let mut flags = s.objectives(0, &vec![None; s.zones.len()], &[]);
        let mut plan = Plan::default();
        plan.update(&s, 0, &mut flags);
        assert!(plan.defending());
        assert_eq!(plan.focus, Some(4));
    }

    #[test]
    fn a_neutral_contest_can_receive_support_without_redirecting_every_group() {
        let mut s = State {
            tick: 4 * INCOME_TICKS,
            scores: [150, 50],
            ..Default::default()
        };
        s.zones[5].contested = true;
        let mut flags = s.objectives(0, &vec![None; s.zones.len()], &[]);
        let mut plan = Plan::default();
        plan.update(&s, 0, &mut flags);
        assert_eq!(plan.focus, Some(5));
        assert_eq!(plan.report.phase, PhasePlan::Defend);
        assert!(!plan.emergency(&s, 0));
        assert_eq!(plan.reinforcement_target(&s, 0, &flags), Some(5));
        flags[5].approaching = 3;
        assert_eq!(plan.reinforcement_target(&s, 0, &flags), None);
        s.zones[5].owner = Some(0);
        plan.update(&s, 0, &mut flags);
        assert!(plan.emergency(&s, 0));
    }

    #[test]
    fn prolonged_contest_frees_support_until_the_flag_needs_it_again() {
        let mut s = State {
            tick: 4 * INCOME_TICKS,
            scores: [150, 50],
            ..Default::default()
        };
        s.zones[5].owner = Some(0);
        s.zones[5].contested = true;
        let mut flags = s.objectives(0, &vec![None; s.zones.len()], &[]);
        flags[5].local = 4;
        flags[5].commander = true;
        let mut plan = Plan::default();
        plan.update(&s, 0, &mut flags);
        assert_eq!(plan.focus, Some(5));
        s.tick += 2 * INCOME_TICKS;
        flags[4].commander = true;
        plan.update(&s, 0, &mut flags);
        assert_eq!(plan.focus, Some(4));
        assert!(flags[5].priority < flags[4].priority);
        flags[5].local = 0;
        s.tick += 420;
        plan.update(&s, 0, &mut flags);
        assert_eq!(plan.focus, Some(5));
    }

    #[test]
    fn support_must_be_local_and_continuous_to_deprioritise_a_contest() {
        let mut s = State::default();
        s.zones[5].contested = true;
        let mut flags = s.objectives(0, &vec![None; s.zones.len()], &[]);
        let mut plan = Plan::default();
        flags[5].approaching = 6;
        plan.update(&s, 0, &mut flags);
        s.tick += 120 * HZ;
        flags[5].local = 3;
        plan.update(&s, 0, &mut flags);
        assert!(!plan.stalled(5));
        s.tick += 119 * HZ;
        flags[5].contacts = 4;
        plan.update(&s, 0, &mut flags);
        s.tick += HZ;
        flags[5].contacts = 2;
        plan.update(&s, 0, &mut flags);
        assert!(!plan.stalled(5));
        s.tick += 120 * HZ;
        plan.update(&s, 0, &mut flags);
        assert!(plan.stalled(5));
        assert!(!plan.emergency(&s, 0));
        s.zones[5].contested = false;
        s.tick += 7 * HZ;
        plan.update(&s, 0, &mut flags);
        assert!(!plan.stalled(5));
        assert_eq!(plan.report.stalemates, 1);
    }

    #[test]
    fn active_enemy_capture_preempts_a_dispute() {
        let mut s = State {
            tick: 3 * INCOME_TICKS,
            ..Default::default()
        };
        s.zones[5].contested = true;
        s.zones[5].owner = Some(0);
        s.zones[0].owner = Some(0);
        s.zones[0].capturing = Some(1);
        let mut flags = s.objectives(0, &vec![None; s.zones.len()], &[]);
        let mut plan = Plan::default();
        plan.update(&s, 0, &mut flags);
        assert_eq!(plan.focus, Some(0));
    }

    #[test]
    fn forecast_stops_at_goal_and_ignores_disputed_flags() {
        let mut s = State::default();
        s.zones[0].owner = Some(0);
        s.zones[1].owner = Some(1);
        s.zones[4].owner = Some(1);
        s.zones[4].capturing = Some(0);
        s.zones[5].owner = Some(1);
        s.zones[5].contested = true;
        s.scores = [s.goal() - 2, 100];
        assert_eq!(s.projection(), [s.goal(), 102]);
    }

    #[test]
    fn remembered_sightings_fade_and_expire_without_updating_from_hidden_units() {
        let mut p = Plan::default();
        let aa = Contact {
            id: 4,
            plane_range: 4000.,
            confidence: 1.,
            ..Default::default()
        };
        p.risks(0, &[aa]);
        let old = p.risks(45 * HZ, &[]);
        assert_eq!(old[0].plane_range, 2000.);
        assert_eq!(old[0].confidence, 0.5);
        assert!(p.risks(90 * HZ, &[]).is_empty());
    }
}

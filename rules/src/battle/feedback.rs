//! Record visibility at discharge, before the last observer or target can die.
//! Two independent streams avoid leaking hidden activity via gaps or eviction.
use super::*;

pub const COMBAT_WINDOW: u32 = HZ / 4;
pub const MAX_COMBAT_EVENTS: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CombatUnit {
    pub id: u32,
    pub owner: usize,
    pub kind: usize,
    pub pos: Point,
    pub airborne: bool,
}

impl From<&Unit> for CombatUnit {
    fn from(unit: &Unit) -> Self {
        Self {
            id: unit.id,
            owner: unit.owner,
            kind: unit.kind,
            pos: unit.pos,
            airborne: unit.airborne(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Launch {
    pub unit: CombatUnit,
    pub slot: usize,
}

/// Ordered by severity to summarise simultaneous rounds from one weapon.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Outcome {
    Unaffected,
    Miss,
    Glance,
    Penetration,
    StructureHit,
    Destroyed,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Impact {
    pub pos: Point,
    /// Absent for a strike on a structure.
    pub unit: Option<CombatUnit>,
    pub outcome: Outcome,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CombatEvent {
    /// Strictly increasing within a team's round, even for simultaneous shots.
    pub id: u32,
    pub tick: u32,
    pub source: Option<Launch>,
    pub impact: Option<Impact>,
}

impl CombatEvent {
    fn priority(&self) -> u8 {
        let Some(hit) = self.impact else { return 0 };
        let loss = hit.outcome == Outcome::Destroyed;
        let commander = hit.outcome >= Outcome::Glance
            && hit.unit.is_some_and(|u| catalog().units[u.kind].commander);
        2 * u8::from(commander) + u8::from(loss)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CombatHistory {
    pub(super) events: Vec<CombatEvent>,
    sequence: u32,
}

impl CombatHistory {
    pub(super) fn expire(&mut self, tick: u32) {
        let expired = self
            .events
            .partition_point(|e| tick.saturating_sub(e.tick) >= COMBAT_WINDOW);
        self.events.drain(..expired);
    }

    fn push(&mut self, mut report: CombatEvent) {
        if self.events.len() == MAX_COMBAT_EVENTS {
            let priority = report.priority();
            // Prefer replacing an earlier burst from the same gun. An older
            // lethal strike must not be evicted to make room for routine fire.
            let duplicate = self.events.iter().position(|old| {
                report.source.is_some_and(|gun| {
                    old.source
                        .is_some_and(|prev| prev.unit.id == gun.unit.id && prev.slot == gun.slot)
                }) && old.priority() == 0
            });
            let victim = duplicate.or_else(|| {
                self.events
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, old)| old.priority())
                    .filter(|(_, old)| old.priority() <= priority)
                    .map(|(i, _)| i)
            });
            let Some(index) = victim else { return };
            self.events.remove(index);
        }
        self.sequence += 1;
        report.id = self.sequence;
        self.events.push(report);
    }
}

impl State {
    /// Enable once for a local game or network room. Headless matches skip all
    /// event storage and extra line-of-sight checks.
    pub fn enable_combat_feedback(&mut self) {
        self.combat_history.get_or_insert_with(Default::default);
    }

    pub(super) fn observe_discharge(
        &self,
        i: usize,
        slot: usize,
        target: Option<usize>,
        pos: Point,
    ) -> [CombatEvent; 2] {
        let gunner = &self.units[i];
        let gun_visible = self.visible(gunner);
        let target = target.map(|j| &self.units[j]);
        let target_visible = target.is_some_and(|u| self.visible(u));
        [0, 1].map(|team| {
            let seen = match target {
                Some(u) => u.team == team || target_visible,
                None => self.units.iter().any(|u| {
                    u.team == team
                        && u.present()
                        && u.data()
                            .ground_sight()
                            .is_some_and(|range| distance(u.pos, pos) <= range)
                        && (u.airborne() || self.clear_sight(u.pos, pos))
                }),
            };
            CombatEvent {
                id: 0,
                tick: self.tick,
                source: (gunner.team == team || gun_visible).then(|| Launch {
                    unit: gunner.into(),
                    slot,
                }),
                impact: seen.then(|| Impact {
                    pos,
                    unit: target.map(CombatUnit::from),
                    outcome: Outcome::Unaffected,
                }),
            }
        })
    }

    pub(super) fn record_discharge(&mut self, reports: [CombatEvent; 2], outcome: Outcome) {
        if let Some(history) = &mut self.combat_history {
            for (stream, mut report) in Arc::make_mut(history).iter_mut().zip(reports) {
                if let Some(impact) = &mut report.impact {
                    impact.outcome = outcome;
                } else if report.source.is_none() {
                    continue;
                }
                stream.push(report);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unseen_traffic_does_not_evict_or_renumber_a_visible_commander_loss() {
        let mut s = State::default();
        s.enable_combat_feedback();
        let unit = CombatUnit {
            id: 1,
            kind: catalog().units.iter().position(|u| u.commander).unwrap(),
            owner: 0,
            pos: [0., 0.],
            airborne: false,
        };
        let hidden = CombatEvent {
            id: 0,
            tick: 1,
            source: None,
            impact: None,
        };
        let loss = CombatEvent {
            impact: Some(Impact {
                unit: Some(unit),
                pos: unit.pos,
                outcome: Outcome::Unaffected,
            }),
            ..hidden
        };
        let routine = CombatEvent {
            source: Some(Launch { unit, slot: 0 }),
            ..hidden
        };
        s.record_discharge([loss, loss], Outcome::Destroyed);
        for _ in 0..2 * MAX_COMBAT_EVENTS {
            s.record_discharge([routine, hidden], Outcome::Miss);
        }
        s.record_discharge([routine, routine], Outcome::Miss);
        let [zero, one] = &**s.combat_history.as_ref().unwrap();
        assert_eq!(zero.events.len(), MAX_COMBAT_EVENTS);
        assert_eq!(zero.events[0].id, 1);
        assert_eq!(zero.events[0].impact.unwrap().outcome, Outcome::Destroyed);
        assert_eq!(one.events.len(), 2);
        assert_eq!(one.events[1].id, 2);
        s.phase = Phase::Playing;
        s.tick = COMBAT_WINDOW - 1;
        s.step();
        assert_eq!(s.for_seat(1).combat.len(), 2);
        s.step();
        assert!(s.for_seat(0).combat.is_empty());
        assert!(s.for_seat(1).combat.is_empty());
    }
}

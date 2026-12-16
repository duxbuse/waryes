//! Each second retain just the public board and visible models. The original
//! host simulation and unpublished orders never enter a tactical replay.
use super::*;
use isle_rules::{Control, Relay};

pub(super) struct Frame {
    tick: u32,
    phase: Phase,
    scores: [u32; 2],
    kills: [u32; 2],
    winner: Option<usize>,
    zones: Vec<Control>,
    buildings: Vec<f32>,
    defenses: Vec<isle_rules::Defense>,
    relay: Option<Relay>,
    overtime: bool,
    models: Vec<Model>,
}

struct Model {
    id: u32,
    team: u8,
    owner: u8,
    kind: u16,
    pos: Point,
    heading: f32,
    hp: f32,
    building: Option<u16>,
    routing: bool,
    dug_in: bool,
}

impl Frame {
    fn record(s: &State) -> Self {
        let models = s
            .units
            .iter()
            .filter(|u| u.alive() && u.mounted.is_none())
            .map(|u| Model {
                id: u.id,
                team: u.team as u8,
                owner: u.owner as u8,
                kind: u.kind as u16,
                pos: u.pos,
                heading: u.heading,
                hp: u.hp,
                building: u.building.map(|i| i as u16),
                routing: u.routing,
                dug_in: u.dug_in,
            })
            .collect();
        Self {
            tick: s.tick,
            phase: s.phase,
            scores: s.scores,
            kills: s.kills,
            winner: s.winner,
            zones: s.zones.clone(),
            buildings: s.buildings.clone(),
            defenses: s.defenses.clone(),
            relay: s.relay.clone(),
            overtime: s.overtime,
            models,
        }
    }
    fn project(&self, s: &mut State) {
        s.tick = self.tick;
        s.phase = self.phase;
        s.scores = self.scores;
        s.kills = self.kills;
        s.winner = self.winner;
        s.zones.clone_from(&self.zones);
        s.buildings.clone_from(&self.buildings);
        s.defenses.clone_from(&self.defenses);
        s.relay.clone_from(&self.relay);
        s.overtime = self.overtime;
        s.units.clear();
        s.units.extend(self.models.iter().map(|m| Unit {
            id: m.id,
            team: m.team as usize,
            owner: m.owner as usize,
            kind: m.kind as usize,
            pos: m.pos,
            heading: m.heading,
            hp: m.hp,
            building: m.building.map(usize::from),
            routing: m.routing,
            dug_in: m.dug_in,
            ..Default::default()
        }));
    }
}

#[derive(Default)]
pub(super) struct History {
    pub frames: Vec<Frame>,
    pub cursor: Option<usize>,
    pub active: Option<State>,
    pub lead_changes: u32,
    pub first_contest: Option<u32>,
    pub first_order: Option<u32>,
    leader: Option<usize>,
    elapsed: f32,
    recorded: bool,
}

impl Game {
    pub(super) fn seek(&mut self, i: usize) {
        let h = &mut self.history;
        let i = i.min(h.frames.len() - 1);
        let active = h.active.get_or_insert_with(|| {
            let mut board = self.view.state.clone();
            board.deliveries.clear();
            board
        });
        h.frames[i].project(active);
        h.cursor = Some(i);
        h.elapsed = 0.;
    }

    pub(super) fn history(&mut self, dt: f32) {
        if !self.field_open() {
            return;
        }
        let team = self.team();
        let s = &self.view.state;
        let h = &mut self.history;
        if s.phase == Phase::Playing {
            if h.first_contest.is_none() && s.zones.iter().any(|z| z.contested) {
                h.first_contest = Some(s.tick / HZ);
            }
            if h.frames.last().is_none_or(|f| s.tick >= f.tick + HZ) {
                h.frames.push(Frame::record(s));
            }
        }
        if s.phase != Phase::Lobby && !h.recorded && s.scores[0] != s.scores[1] {
            let leader = usize::from(s.scores[1] > s.scores[0]);
            if h.leader.replace(leader).is_some_and(|prev| prev != leader) {
                h.lead_changes += 1;
            }
        }
        if s.phase == Phase::Finished && !h.recorded {
            self.options = false;
            self.confirm = false;
            self.paused = false;
            self.guide = None;
            self.wave = Wave::default();
            self.buying = None;
            self.pending_group.clear();
            h.recorded = true;
            if !cfg!(test)
                && !(cfg!(feature = "playtest") && std::env::var_os("ISLE_SCENE").is_some())
            {
                self.armoury
                    .record(&s.decks[team], s.winner.map(|winner| winner == team));
            }
            h.frames.push(Frame::record(s));
        }
        if let Some(i) = h.cursor
            && !self.paused
            && !self.confirm
            && self.guide.is_none()
        {
            h.elapsed += dt * self.speed as f32;
            if h.elapsed >= 1. {
                let steps = h.elapsed.floor() as usize;
                let remainder = h.elapsed.fract();
                self.paused = i + steps >= h.frames.len() - 1;
                self.seek(i + steps);
                self.history.elapsed = remainder;
            }
        }
    }
}

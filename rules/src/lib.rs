//! Stellar Siege. The renderer, local driver and authoritative peer all use the
//! same game types. Positions are [x,z] in metres relative to the map centre.
mod battle;
pub mod catalog;
pub mod maps;
#[cfg(test)]
mod tests;

use catalog::Deck;
use serde::{Deserialize, Serialize};

pub const HZ: u32 = 60;
/// All authored boards share one clock, independent of their physical width.
pub const REGULATION_MINUTES: u32 = 51;
/// Distance from the centre to the normal deployment line, in map widths.
pub const DEPLOYMENT_FRONT: f32 = 0.35;
pub const START_CREDITS: u32 = 1500;
pub const INCOME: u32 = 200;
pub const INCOME_TICKS: u32 = 60 * HZ;
pub const SCORE_TICKS: u32 = 4 * HZ;
pub type Point = [f32; 2];

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Action {
    Move(Point),
    Fast(Point),
    Reverse(Point),
    Attack(u32),
    AttackBuilding(usize),
    AttackMove(Point),
    Stop,
    Garrison(usize),
    Ungarrison,
    Mount(u32),
    Unload,
    DigIn,
    ReturnFire(bool),
    Sell,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Order {
    Ready,
    Forfeit,
    Rematch,
    Setup {
        map: usize,
        difficulty: usize,
    },
    Deck(Deck),
    ResetPlan,
    Starter,
    Group(usize),
    Buy {
        card: usize,
        pos: Point,
    },
    Wave(Vec<(usize, Point)>),
    Reinforce(Vec<Reinforcement>),
    Command {
        ids: Vec<u32>,
        action: Action,
        queue: bool,
    },
    /// Right-drag orders arrive together even for groups larger than the
    /// network command buffer. The host checks each slot before routing it.
    Formation {
        movement: Travel,
        slots: Vec<(u32, Point)>,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Phase {
    Lobby,
    Playing,
    Finished,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Unit {
    pub id: u32,
    pub team: usize,
    pub owner: usize,
    pub kind: usize,
    pub card: usize,
    pub pos: Point,
    /// Fraction of the last movement step lost to rounding. Host simulation only.
    #[serde(skip)]
    pub movement_residual: Point,
    pub hp: f32,
    pub morale: f32,
    pub suppression: f32,
    pub heading: f32,
    pub path: Vec<Point>,
    pub orders: Vec<Action>,
    pub mounted: Option<u32>,
    pub building: Option<usize>,
    pub return_fire: bool,
    pub dug_in: bool,
    pub returning: bool,
    pub shot: Option<(u32, Point)>,
    pub born: u32,
    pub ammo: Vec<u32>,
    pub veterancy: u32,
    pub kills: u32,
    pub routing: bool,
    pub supply: u32,
    pub elapsed: u32,
    pub target: Option<u32>,
    pub timers: Vec<f32>,
    pub retaliate: Option<u32>,
    pub scan: u32,
    pub aim: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Control {
    pub owner: Option<usize>,
    pub contested: bool,
    pub capturing: Option<usize>,
    pub progress: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Travel {
    #[default]
    Normal,
    Fast,
    Attack,
    Reverse,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Reinforcement {
    pub card: usize,
    pub pos: Point,
    pub gate: Option<usize>,
    pub movement: Travel,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Delivery {
    pub gate: usize,
    pub movement: Travel,
    pub team: usize,
    pub owner: usize,
    pub card: usize,
    pub pos: Point,
    pub tick: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Relay {
    pub pos: Point,
    pub opens: u32,
    pub until: u32,
    pub side: Option<usize>,
    pub held: u32,
    pub contested: bool,
    pub recovered: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cpu {
    pub team: usize,
    pub human: bool,
    pub ready: bool,
    pub difficulty: usize,
    pub deck: Deck,
    pub credits: u32,
    pub remaining: Vec<u32>,
}

/// Dynamic sites are appended to the authored building table for the round.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Defense {
    pub pos: Point,
    pub heading: f32,
    pub heavy: bool,
}

/// Unified building geometry and current integrity. Size is [width, depth].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Site {
    pub pos: Point,
    pub size: Point,
    pub heading: f32,
    pub capacity: usize,
    pub defensive: bool,
    pub heavy: bool,
    pub hp: f32,
    pub max_hp: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct State {
    pub round: u32,
    /// Present only on the normalized snapshot sent to an extra guest.
    pub view_team: Option<usize>,
    pub phase: Phase,
    pub tick: u32,
    pub ready: [bool; 2],
    pub scores: [u32; 2],
    pub credits: [u32; 2],
    pub kills: [u32; 2],
    pub map_id: usize,
    pub difficulty: usize,
    pub decks: [Deck; 2],
    pub remaining: [Vec<u32>; 2],
    pub units: Vec<Unit>,
    pub zones: Vec<Control>,
    pub buildings: Vec<f32>,
    pub defenses: Vec<Defense>,
    pub overtime: bool,
    pub winner: Option<usize>,
    pub deliveries: Vec<Delivery>,
    pub cpu: Vec<Cpu>,
    pub relay: Option<Relay>,
    pub next_id: u32,
    pub rng: u32,
}
impl State {
    pub fn team(&self, seat: usize) -> usize {
        if seat >= 2 {
            return self.cpu.get(seat - 2).map_or(0, |c| c.team);
        }
        if let Some(team) = self.view_team {
            return team ^ (1 - seat);
        }
        seat ^ ((self.round - 1) as usize % 2)
    }
    pub fn phase(&self) -> Phase {
        self.phase
    }
    pub fn map(&self) -> &'static maps::Map {
        maps::get(self.map_id)
    }
    pub fn regulation(&self) -> u32 {
        REGULATION_MINUTES * 60 * HZ
    }
    pub fn duration(&self) -> u32 {
        self.regulation() + if self.overtime { 30 * HZ } else { 0 }
    }
    pub fn goal(&self) -> u32 {
        let points: u32 = self.map().zones.iter().map(|z| z.points).sum();
        (self.regulation() * points + 3 * SCORE_TICKS / 2) / (3 * SCORE_TICKS)
    }
}

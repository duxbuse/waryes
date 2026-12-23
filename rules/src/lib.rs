//! Stellar Siege. The renderer, local driver and authoritative peer all use the
//! same game types. Positions are [x,z] in metres relative to the map centre.
mod battle;
pub use battle::PendingShell;
pub use battle::battery::{Battery, Emplacement};
pub use battle::bot::BotMemory;
pub use battle::feedback::{
    COMBAT_WINDOW, CombatEvent, CombatHistory, CombatUnit, Impact, Launch, MAX_COMBAT_EVENTS,
    Outcome, SHELL_METRES_PER_SECOND, ShellKind, ShellTrace,
};
pub use battle::smoke::{GRENADE_RANGE, SmokeCanister, SmokeScreen, smoke_blocks};
pub mod catalog;
pub mod maps;
#[cfg(test)]
mod tests;

use catalog::Deck;
use serde::{Deserialize, Serialize};

pub const AIRWING_LIMIT: usize = 9;
pub const HZ: u32 = 60;
pub const TRAIN_CAPACITY: usize = 5;
pub const TRAIN_COOLDOWN: u32 = 300 * HZ;
pub const TRAIN_UNLOAD: u32 = 12 * HZ;
pub use battle::rail::{RailOption, RailStop, freight_line};

/// A private manifest. Only the locomotive itself is an observable combat unit.
/// An empty manifest records the owner's remaining cooldown.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Train {
    pub owner: usize,
    pub team: usize,
    /// None while the player is loading. Only dispatch starts the cooldown.
    pub depart: Option<u32>,
    pub engine: Option<u32>,
    pub station: Option<usize>,
    pub metres: f32,
    pub unload_at: Option<u32>,
    pub cargo: Vec<Delivery>,
    pub wrecked_wagons: usize,
}

pub const RELAY_OPEN_TICKS: u32 = 5 * 60 * HZ;
pub const LANDING_TICKS: u32 = 2 * HZ;
/// Time a dismounted squad needs to complete a field defence.
pub const DIG_IN_TICKS: u32 = 30 * HZ;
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
    #[serde(alias = "AttackMove")]
    Move(Point),
    Fast(Point),
    Reverse(Point),
    Attack(u32),
    AttackGround(Point),
    SmokeShell(Point),
    SmokeGrenade(Point),
    HullSmoke,
    UnloadAt(Point),
    Reposition(Point),
    FaceDefense(f32),
    AttackBuilding(usize),
    Stop,
    Garrison(usize),
    Ungarrison,
    Mount(u32),
    Unload,
    DigIn,
    ReturnFire(bool),
    Sell,
    Evacuate,
    /// Carrier side of a boarding order. Created only by the simulation.
    Pickup(u32),
    CounterBattery(bool),
    Face(Facing),
    /// A queued ground target for the crew leaving this carrier. Only the
    /// simulation creates this marker, so cancelling the route cancels it too.
    FireAfterUnload(Point),
    /// Only the selected unit approaches. The other unit keeps its orders.
    Resupply(u32),
    /// Choose a friendly FOB and return to the post where this order starts.
    Refill,
    /// Active outbound leg. Only the simulation chooses the base and return point.
    Refilling {
        fob: u32,
        home: Point,
    },
    /// Automatically visit a stocked FOB when idle and empty.
    AutoRefill(bool),
}

/// Drag orders preserve a direction. A relocating battery covers the same
/// ground point even if a truck drops it short of its planned destination.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Facing {
    Heading(f32),
    Towards(Point),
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
    RefundPlane(u32),
    AddCpu {
        team: usize,
        deck: Deck,
        difficulty: usize,
    },
    Starter,
    Buy {
        card: usize,
        pos: Point,
    },
    Wave(Vec<(usize, Point)>),
    Reinforce(Vec<Reinforcement>),
    Rail(Vec<Reinforcement>),
    Relaunch {
        id: u32,
        pos: Point,
        gate: Option<usize>,
        movement: Travel,
    },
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
        #[serde(default)]
        queue: bool,
    },
    /// One receipt for a mixed selection of garrisons and transports.
    Disembark(Vec<u32>),
    /// Hold fire as a group, or release if all eligible units are holding.
    ToggleFire(Vec<u32>),
    /// The station index is relative to the ordering player's freight line.
    RailTo {
        station: usize,
        batch: Vec<Reinforcement>,
    },
    SendTrain,
    RefundTrain,
    /// One receipt and one queue-capacity check for both parts of a drag.
    MoveFacing {
        id: u32,
        movement: Travel,
        dest: Point,
        heading: f32,
        queue: bool,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Phase {
    Lobby,
    Playing,
    Finished,
}

/// One mount's private fire control. A ground or structure order can
/// accumulate aim without a unit ID. Timers in Unit::timers use the same slot.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WeaponState {
    pub target: Option<u32>,
    /// World-space turret azimuth in radians. Turrets start facing forward.
    #[serde(default)]
    pub bearing: Option<f32>,
    #[serde(default)]
    pub turning: bool,
    pub aim: u32,
    pub required: u32,
    pub left: u32,
    pub total: u32,
    pub held: bool,
    /// Continue a rear engagement until the hull faces the main gun's target.
    #[serde(skip)]
    pub pivoting: bool,
    #[serde(skip)]
    pub scan: u32,
}

/// Fractions increase clockwise from empty to full in the client.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WeaponPhase {
    Idle,
    Held,
    Turning,
    Aiming(f32),
    Firing { left: u32, total: u32 },
    Reloading(f32),
    Ready,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Unit {
    pub air_slot: Option<usize>,
    pub id: u32,
    pub team: usize,
    pub owner: usize,
    pub kind: usize,
    pub card: usize,
    pub pos: Point,
    /// Fraction of the last movement step lost to rounding. Host simulation only.
    #[serde(skip)]
    pub movement_residual: Point,
    /// The planned wall keeps its orientation when the crew turns to fight.
    #[serde(skip)]
    pub defense_heading: Option<f32>,
    pub hp: f32,
    pub morale: f32,
    pub heading: f32,
    pub path: Vec<Point>,
    pub orders: Vec<Action>,
    pub mounted: Option<u32>,
    /// Last vehicle to unhitch this gun. Only the host reserves pickups.
    #[serde(skip)]
    pub last_tow: Option<u32>,
    pub building: Option<usize>,
    pub return_fire: bool,
    #[serde(default)]
    pub battery: Battery,
    pub dug_in: bool,
    pub returning: bool,
    pub shot: Option<(u32, Point)>,
    /// Last anti-air launch against a plane (tick, aircraft ID). Host only.
    #[serde(skip)]
    pub plane_launch: Option<(u32, u32)>,
    pub born: u32,
    pub ammo: Vec<u32>,
    #[serde(default)]
    pub smoke_spent: bool,
    #[serde(skip)]
    pub smoke_service: u32,
    pub veterancy: u32,
    pub kills: u32,
    #[serde(default)]
    pub points_destroyed: u32,
    pub routing: bool,
    pub supply: u32,
    #[serde(default)]
    pub supply_points: u32,
    #[serde(default)]
    pub auto_refill: bool,
    #[serde(skip)]
    pub refill_ticks: u32,
    pub elapsed: u32,
    /// Command helicopter descent progress. Counts back down on takeoff.
    pub landing_ticks: u32,
    /// Primary contact for movement, facing and order feedback.
    pub target: Option<u32>,
    #[serde(default)]
    pub weapons: Vec<WeaponState>,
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
    #[serde(alias = "Attack")]
    Normal,
    Fast,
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
    pub crew: Option<Aircrew>,
    pub gate: usize,
    pub movement: Travel,
    pub team: usize,
    pub owner: usize,
    pub card: usize,
    pub pos: Point,
    pub tick: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Aircrew {
    pub slot: usize,
    pub kills: u32,
    #[serde(default)]
    pub points_destroyed: u32,
    pub veterancy: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Service {
    Refuel,
    Repair,
    Rearm,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Aircraft {
    /// Last sortie ID also prevents replaying a stale launch order.
    pub id: u32,
    pub owner: usize,
    pub card: usize,
    pub crew: Aircrew,
    pub service: Service,
    pub ready: u32,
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
    /// Starting side of the host. Rematches alternate from this side.
    #[serde(default)]
    pub host_on_ember: bool,
    /// Before deployment the two original primary seats can be team-mates.
    /// Only the public lobby roster carries this transient configuration.
    #[serde(skip)]
    pub lobby_allies: bool,
    /// Present only on the normalized snapshot sent to an extra guest.
    pub view_team: Option<usize>,
    pub phase: Phase,
    pub tick: u32,
    pub ready: [bool; 2],
    pub cpu_opponent: bool,
    pub scores: [u32; 2],
    pub credits: [u32; 2],
    pub kills: [u32; 2],
    pub map_id: usize,
    pub difficulty: usize,
    pub decks: [Deck; 2],
    pub remaining: [Vec<u32>; 2],
    pub units: Vec<Unit>,
    /// Recent launches and strikes authorised for this filtered player view.
    pub combat: Vec<CombatEvent>,
    /// Authoritative flights are private, including in headless matches.
    #[serde(skip)]
    pub pending_shells: Vec<PendingShell>,
    /// Current sightings with hidden endpoints removed.
    #[serde(default)]
    pub shells: Vec<ShellTrace>,
    #[serde(default)]
    pub smoke: Vec<SmokeScreen>,
    #[serde(default)]
    pub canisters: Vec<SmokeCanister>,
    /// Per-team event streams belong to the simulation, never a player view.
    #[serde(skip)]
    pub combat_history: Option<std::sync::Arc<[CombatHistory; 2]>>,
    pub zones: Vec<Control>,
    pub buildings: Vec<f32>,
    pub defenses: Vec<Defense>,
    pub overtime: bool,
    pub winner: Option<usize>,
    pub deliveries: Vec<Delivery>,
    #[serde(default)]
    pub trains: Vec<Train>,
    pub hangar: Vec<Aircraft>,
    pub cpu: Vec<Cpu>,
    pub relay: Option<Relay>,
    pub next_id: u32,
    pub rng: u32,
    /// Host-only decisions. Never include abandoned routes or losses in guest views.
    #[serde(skip)]
    pub bot_memory: BotMemory,
}
impl State {
    pub fn team(&self, seat: usize) -> usize {
        if seat >= 2 {
            return self.cpu.get(seat - 2).map_or(0, |c| c.team);
        }
        if let Some(team) = self.view_team {
            return team ^ (1 - seat);
        }
        let host = usize::from(self.host_on_ember) ^ ((self.round - 1) as usize % 2);
        if seat == 0 || self.lobby_allies {
            host
        } else {
            1 - host
        }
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

//! Stellar Siege. The renderer, local driver and authoritative peer all use the
//! same game types. Positions are [x,z] in metres relative to the map centre.
mod battle;
pub use battle::assault::{
    CHARGE_RUN_UP, CloseCombat, JUMP_COOLDOWN, JUMP_RANGE, JUMP_TICKS, PLANT_TICKS,
};
pub use battle::battery::{Battery, Emplacement};
pub use battle::bot::BotMemory;
pub use battle::feedback::{
    COMBAT_WINDOW, CombatEvent, CombatHistory, CombatUnit, FlareBurst, Impact, Launch,
    MAX_COMBAT_EVENTS, Outcome, Projectile, SHELL_METRES_PER_SECOND, ShellKind, ShellTrace,
    ShotStage,
};
pub use battle::smoke::{GRENADE_RANGE, SmokeCanister, SmokeScreen, smoke_blocks};
pub use battle::{
    AircraftFall, DrivePreview, PendingCrash, PendingShell, PendingShot, TrackedTurn, WheelRoute,
};
pub mod catalog;
pub mod maps;
#[cfg(test)]
mod tests;

use catalog::Deck;
use serde::{Deserialize, Serialize};

pub const DIFFICULTIES: [&str; 3] = ["Easy", "Medium", "Hard"];
pub const DEFAULT_DIFFICULTY: usize = 1;
pub const TEAM_LIMIT: usize = 5;
pub const PLAYER_LIMIT: usize = 2 * TEAM_LIMIT;
pub const AIRWING_LIMIT: usize = 9;
pub const HZ: u32 = 60;
pub const TRAIN_CAPACITY: usize = 5;
pub const TRAIN_COOLDOWN: u32 = 300 * HZ;
pub const TRAIN_UNLOAD: u32 = 12 * HZ;
pub use battle::rail::{RailOption, RailStop, freight_line};
pub use battle::shelter::{CoverKind, CoverPlan, SHELTER_RANGE, SoldierPose};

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

pub const MAX_ORDERS: usize = 32;
pub const DELIVERY_DELAY_TICKS: u32 = 3 * HZ;
pub const STICKY_FUSE_TICKS: u32 = 2 * HZ;
pub const CAPTURE_TICKS: u32 = 3 * HZ;
pub const RELAY_INTERVAL_TICKS: u32 = 10 * 60 * HZ;
pub const RELAY_WARNING_TICKS: u32 = 2 * 60 * HZ;
pub const RELAY_REMINDER_TICKS: u32 = 60 * HZ;
/// Side length of the square hold area, in metres.
pub const RELAY_SIZE: f32 = 440.;
pub const MAX_RELAY_SHIFTS: i8 = ((REGULATION_MINUTES * 60 * HZ - 1) / RELAY_INTERVAL_TICKS) as i8;
pub const RELAY_HOLD_TICKS: u32 = 15 * HZ;
pub const RELAY_SHIFT_METRES: u32 = 500;
pub const RELAY_SLIDE_TICKS: u32 = 30 * HZ;
pub const RELAY_RESULT_TICKS: u32 = 5 * HZ;
pub const RELAY_OPEN_TICKS: u32 = 5 * 60 * HZ;
pub const SUPPLY_SERVICE_TICKS: u32 = 4 * HZ;
pub const CANISTER_SMOKE_TICKS: u32 = 45 * HZ;
pub const SMOKE_CONTACT_RANGE: f32 = 8.;
pub const LANDING_TICKS: u32 = 2 * HZ;
/// Time a dismounted squad needs to complete a field defence.
pub const DIG_IN_TICKS: u32 = 30 * HZ;
/// All maps use the same time limit and victory target.
pub const REGULATION_MINUTES: u32 = 40;
pub const VICTORY_POINTS: u32 = 2_000;
/// Distance from the centre to the normal deployment line, in map widths.
pub const DEPLOYMENT_FRONT: f32 = 0.35;
pub const START_CREDITS: u32 = 1500;
pub const INCOME: u32 = 200;
pub const INCOME_TICKS: u32 = 60 * HZ;
pub const SCORE_TICKS: u32 = 4 * HZ;
pub type Point = [f32; 2];

pub const PING_TICKS: u32 = 6 * HZ;
pub const PING_COOLDOWN: u32 = HZ;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum PingKind {
    EnemySpotted,
    ArtilleryHere,
    Attack,
    WatchOut,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TeamPing {
    /// Battle account, normalized to the receiving player's view.
    pub owner: usize,
    /// Original player number (zero-based). The room restores lobby IDs.
    pub sender: usize,
    pub kind: PingKind,
    pub pos: Point,
    /// Measured in host steps because the battle clock stops during deployment.
    pub age: u32,
}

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
    /// Fire hull smoke and reverse when targeted by a guided missile.
    AutoSmoke(bool),
    /// Dodge guided missiles and release flares when available.
    AutoEvade(bool),
    /// Release the aircraft's flare burst without changing course.
    Flares,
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
    /// Buy a ready aircraft for the Airwing without assigning a destination.
    BuyPlane(usize),
    /// Dispatch one selection in order, with a single receipt.
    LaunchPlanes {
        ids: Vec<u32>,
        pos: Point,
        gate: Option<usize>,
        movement: Travel,
    },
    Ping {
        kind: PingKind,
        pos: Point,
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
    /// Live positions of dismounted troops taking nearby cover, in model order.
    #[serde(default)]
    pub shelter: Vec<SoldierPose>,
    /// Local routes and contacts stay on the host.
    #[serde(skip)]
    pub cover_plan: Option<Box<CoverPlan>>,
    #[serde(default)]
    pub close: CloseCombat,
    /// Visible fittings of a shared logistics model. The other side
    /// receives the model without access to its owner's division or deck.
    #[serde(default)]
    pub vanguard_supply: bool,
    pub air_slot: Option<usize>,
    pub id: u32,
    pub team: usize,
    pub owner: usize,
    pub kind: usize,
    pub card: usize,
    pub pos: Point,
    /// Current speed of a powered chassis, in metres per second.
    #[serde(default)]
    pub drive_speed: f32,
    /// Direction of momentum, retained while braking after a stop or redirect.
    #[serde(skip)]
    pub drive_bearing: f32,
    #[serde(skip)]
    pub braking: bool,
    /// Fraction of the last movement step lost to rounding. Host simulation only.
    #[serde(skip)]
    pub movement_residual: Point,
    /// Current curvature-constrained leg, private to the simulation.
    #[serde(skip)]
    pub wheel_route: Option<Box<WheelRoute>>,
    /// A tracked driver's decision to roll or pivot for this approach.
    #[serde(skip)]
    pub tracked_turn: Option<TrackedTurn>,
    /// Actual displacement last tick, for leading a moving contact.
    #[serde(skip)]
    pub last_step: Point,
    /// Idle helicopters return here after the last incoming missile passes.
    #[serde(skip)]
    pub hover_station: Option<Point>,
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
    /// Opt-out so new vehicles and older saved units react by default.
    #[serde(default)]
    pub auto_smoke_disabled: bool,
    /// Aircraft respond by default, even after spending their flares.
    #[serde(default)]
    pub auto_evade_disabled: bool,
    /// One automatic countermeasure burst per aircraft until rearmed.
    #[serde(default)]
    pub flares_spent: bool,
    #[serde(default)]
    pub smoke_service: u32,
    pub veterancy: u32,
    pub kills: u32,
    #[serde(default)]
    pub points_destroyed: u32,
    /// Credit toward the next rank, separate from lifetime kill value.
    #[serde(default)]
    pub promotion_points: u32,
    pub routing: bool,
    pub supply: u32,
    #[serde(default)]
    pub supply_points: u32,
    #[serde(default)]
    pub auto_refill: bool,
    #[serde(default)]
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
    #[serde(default)]
    pub auto_evade_disabled: bool,
    pub kills: u32,
    #[serde(default)]
    pub points_destroyed: u32,
    /// Credit toward the next rank, separate from lifetime kill value.
    #[serde(default)]
    pub promotion_points: u32,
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
    /// Completion ticks indexed by Service, including concurrent shorter jobs.
    #[serde(default)]
    pub service_until: [u32; 3],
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
    /// Trailing team at announcement. A tie lets either team pull the zones.
    pub beneficiary: Option<usize>,
    pub resolved: bool,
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

/// A destroyed ground vehicle. Only the stationary chassis survives the loss.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Wreck {
    pub id: u32,
    pub kind: usize,
    pub pos: Point,
    pub heading: f32,
    /// Turret bearing relative to the hull.
    pub turret: f32,
    pub vanguard: bool,
    pub tick: u32,
    pub hp: f32,
    /// Host-only memory of which teams have surveyed the wreck.
    #[serde(skip)]
    pub seen: [bool; 2],
}

impl Wreck {
    /// One of the four integrity tiers of the 256 HP Coldwatch Keep.
    pub const MAX_HP: f32 = 64.;

    pub fn from_unit(unit: &Unit, tick: u32) -> Self {
        Self {
            id: unit.id,
            kind: unit.kind,
            pos: unit.pos,
            heading: unit.heading,
            turret: unit
                .weapons
                .first()
                .and_then(|w| w.bearing)
                .unwrap_or(unit.heading)
                - unit.heading,
            vanguard: unit.vanguard_supply,
            tick,
            hp: Self::MAX_HP,
            seen: [0, 1].map(|team| team == unit.team),
        }
    }
}

impl Default for Wreck {
    fn default() -> Self {
        Self {
            id: 0,
            kind: 0,
            pos: [0.; 2],
            heading: 0.,
            turret: 0.,
            vanguard: false,
            tick: 0,
            hp: Self::MAX_HP,
            seen: [false; 2],
        }
    }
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
    #[serde(default)]
    pub wrecks: Vec<Wreck>,
    /// One transient marker per sender, filtered like friendly units.
    #[serde(default)]
    pub pings: Vec<TeamPing>,
    /// Recent launches and strikes authorised for this filtered player view.
    pub combat: Vec<CombatEvent>,
    /// Authoritative flights are private, including in headless matches.
    #[serde(skip)]
    pub pending_shells: Vec<PendingShell>,
    #[serde(skip)]
    pub pending_shots: Vec<PendingShot>,
    #[serde(skip)]
    pub pending_crashes: Vec<PendingCrash>,
    /// Only the trajectories of aircraft observed at the moment of loss.
    #[serde(default)]
    pub falls: Vec<AircraftFall>,
    /// Current sightings with hidden endpoints removed.
    #[serde(default)]
    pub shells: Vec<ShellTrace>,
    /// Visible missile corrections keyed by the seat's launch event ID.
    #[serde(default)]
    pub guidance: Vec<(u32, Point)>,
    /// Only bursts visible to this seat at release.
    #[serde(default)]
    pub flares: Vec<FlareBurst>,
    #[serde(default)]
    pub smoke: Vec<SmokeScreen>,
    #[serde(default)]
    pub canisters: Vec<SmokeCanister>,
    /// Per-team event streams belong to the simulation, never a player view.
    #[serde(skip)]
    pub combat_history: Option<std::sync::Arc<[CombatHistory; 2]>>,
    pub zones: Vec<Control>,
    pub buildings: Vec<f32>,
    /// Structural HP lost by authored building, ordered by face (+Z, +X, -Z, -X).
    #[serde(default)]
    pub building_damage: std::collections::BTreeMap<usize, [f32; 4]>,
    #[serde(default)]
    pub terrain: maps::Terrain,
    pub defenses: Vec<Defense>,
    pub winner: Option<usize>,
    pub deliveries: Vec<Delivery>,
    #[serde(default)]
    pub trains: Vec<Train>,
    pub hangar: Vec<Aircraft>,
    pub cpu: Vec<Cpu>,
    pub relay: Option<Relay>,
    /// Net pulls at the destination. West is negative, east is positive.
    #[serde(default)]
    pub zone_shift: i8,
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
    pub fn map(&self) -> &maps::Map {
        self.terrain.map_for(self.map_id, self.zone_shift)
    }
    /// Net displacement of the live capture boundaries, rounded to metres.
    pub fn zone_offset_metres(&self) -> i32 {
        (self.zone_shift as f32 * RELAY_SHIFT_METRES as f32 + self.zone_slide_offset()).round()
            as i32
    }
    pub fn regulation(&self) -> u32 {
        REGULATION_MINUTES * 60 * HZ
    }
    pub fn duration(&self) -> u32 {
        self.regulation()
    }
    pub fn goal(&self) -> u32 {
        VICTORY_POINTS
    }
}

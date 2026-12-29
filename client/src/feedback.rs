use crate::audio::{self, Sound};
use bevy::math::Vec2;
use isle_rules::{
    AircraftFall, CombatEvent, HZ, Outcome, Point, Projectile, ShellKind, ShotStage, State,
    TeamPing, catalog::catalog,
};

use std::collections::{HashMap, VecDeque};

pub(crate) const SMOKE_FADE: f32 = 0.42;
pub(crate) const TRACER_INTERVAL: f32 = 0.042;
const MAX_EFFECTS: usize = 96;
const MAX_BURNS: usize = 48;
const MAX_WARNINGS: usize = 8;
pub(super) const BURN_LIFETIME: f32 = 45.;
pub(super) const AIR_LOSS_DURATION: f32 = 1.5;
pub(super) const AIR_WRECK_LIFETIME: f32 = 25.;
pub(super) const GROUND_LOSS_DURATION: f32 = 0.88;

pub(super) const SCORCH_LIFETIME: f32 = 14.;
pub(super) const BLAST_SMOKE_SECONDS: f32 = 5.8;
#[derive(Clone, Copy)]
pub(super) enum Residue {
    Scorch,
    Blast { metres: f32 },
}

pub(super) struct Scorch {
    pub id: u32,
    pub pos: Point,
    pub age: f32,
    pub residue: Residue,
}

/// Only the previous filtered snapshot contributes a bearing. No position
/// or target survives a lost contact. The impact report supplies the site.
#[derive(Clone, Copy, Default)]
pub(super) struct HullPose {
    pub heading: f32,
    pub turret: f32,
    pub vanguard: bool,
}

#[derive(Clone, Copy, Default)]
pub(super) struct Burn {
    pub train_owner: Option<usize>,
    pub kind: usize,
    pub pose: HullPose,
    pub fall: Option<AircraftFall>,
    pub unit_id: u32,
    pub id: u32,
    pub pos: Point,
    pub age: f32,
}

impl Burn {
    fn lifetime(self) -> f32 {
        if let Some(fall) = self.fall {
            fall.duration() + AIR_WRECK_LIFETIME
        } else {
            BURN_LIFETIME
        }
    }

    // Keep the falling wreck on the host clock, smoothing up to one
    // snapshot. Only the actual landing tick can start the ground fire.
    fn advance(&mut self, dt: f32, live_tick: Option<u32>) {
        self.age += dt;
        if let (Some(fall), Some(tick)) = (self.fall, live_tick) {
            let elapsed = tick.saturating_sub(fall.start) as f32 / HZ as f32;
            if tick < fall.landing {
                let limit = (elapsed + 4. / HZ as f32).min(fall.duration() - 0.5 / HZ as f32);
                self.age = self.age.clamp(elapsed, limit);
            } else {
                self.age = self.age.max(elapsed);
            }
        }
    }
}

/// A single crew speaks per snapshot, with the most urgent call last.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum CombatVoice {
    Kill,
    Veteran,
    Elite,
    UnderFire,
}

/// The audio mixer consumes one batch. Visuals persist briefly after the
/// shot, even when the target has already left the filtered model list.
#[derive(Default)]
pub struct Feedback {
    pub new: Vec<CombatEvent>,
    pub active: Vec<Effect>,
    // Count rounds separately for each observed gun, never by the global event ID.
    tracer_phase: HashMap<(u32, usize), (u32, u32)>,
    last_tracer_cleanup: u32,
    pub burns: VecDeque<Burn>,
    hulls: HashMap<(u32, usize), HullPose>,
    pub scorches: VecDeque<Scorch>,
    /// Only the newly armed primary warning is sent to the mixer.
    pub alerts: Vec<Alert>,
    pub voice: Option<(usize, CombatVoice)>,
    voice_snapshot: Option<(u32, usize, u32)>,
    // Only surviving crews in this seat's previous view, keyed by ID and kind.
    voice_scores: HashMap<(u32, usize), (u32, u32)>,
    pub new_pings: Vec<Point>,
    previous_pings: Vec<TeamPing>,
    pub horn: bool,
    pub whistle: Option<Point>,
    last_train: Option<u32>,
    pub start_banner: f32,
    was_deploying: bool,
    pub banner: Option<Alert>,
    pub warnings: Vec<Alert>,
    pub flag: Option<FlagChange>,
    owners: Vec<Option<usize>>,
    // Only our own launcher IDs and the last time a lock was visible.
    // Keep no target positions or IDs when a contact disappears.
    recent_locks: HashMap<u32, u32>,
    last_damage: HashMap<u32, u32>,
    last_id: u32,
    disconnected: bool,
}

pub(crate) fn shot_seed(id: u32) -> f32 {
    (id as f32 * 0.618_034).fract()
}

/// Cosmetic follow-through from two contacts on the same filtered report.
/// No live unit lookup, even while turning back towards an aircraft.
#[derive(Clone, Copy)]
pub struct Flyby {
    pub target: isle_rules::CombatUnit,
    pub forward: Vec2,
    pub side: Vec2,
    pub pass: f32,
    pub crash: Point,
}

#[derive(Clone, Copy, Default)]
pub enum Flight {
    #[default]
    Instant,
    Burst {
        tracers: u32,
        seconds: f32,
    },
    Missile {
        seconds: f32,
        flyby: Option<Flyby>,
    },
    Shell {
        kind: ShellKind,
        seconds: f32,
    },
    Bomb,
}

#[derive(Clone, Copy)]
pub struct Effect {
    pub event: CombatEvent,
    pub age: f32,
    pub flight: Flight,
}

impl Flight {
    /// Heavy rounds use the same time of flight in the live effects and
    /// in the terrain history when a replay jumps over the launch.
    pub fn heavy(kind: Sound, event: CombatEvent) -> Option<Self> {
        let (launch, hit) = (event.source?, event.impact?);
        let delta = Vec2::from(hit.pos) - Vec2::from(launch.unit.pos);
        let metres = delta.length();
        let weapon = &catalog().units[launch.unit.kind].weapons[launch.slot];
        if let Some(kind) = ShellKind::from_weapon(&weapon.id) {
            return Some(Self::Shell {
                kind,
                seconds: kind.travel_seconds(metres),
            });
        }
        Some(match kind {
            Sound::Missile | Sound::Launcher => {
                let pass = Projectile::Missile.ticks(metres) as f32 / HZ as f32;
                if hit.outcome == Outcome::Miss
                    && let Some(target) = hit.unit.filter(|u| u.pos == hit.pos)
                {
                    let seed = shot_seed(event.id);
                    let forward = delta.try_normalize().unwrap_or(Vec2::X);
                    let side = forward.perp() * if seed < 0.5 { -1. } else { 1. };
                    let scatter = (seed * 7.).fract();
                    // A failed AA turn comes down on the far side of the flight line.
                    // A ground missile keeps travelling downrange past the hull.
                    let (extra, offset) = if target.airborne {
                        (
                            0.91,
                            -forward * (8. + 10. * scatter) - side * (15. + 8. * seed),
                        )
                    } else {
                        (
                            0.28,
                            forward * (38. + 20. * scatter) + side * (13. + 8. * seed),
                        )
                    };
                    let seconds = pass + extra;
                    Self::Missile {
                        seconds,
                        flyby: Some(Flyby {
                            forward,
                            side,
                            target,
                            pass: pass / seconds,
                            crash: (Vec2::from(hit.pos) + offset).into(),
                        }),
                    }
                } else {
                    Self::Missile {
                        seconds: pass,
                        flyby: None,
                    }
                }
            }
            Sound::Bomb => Self::Bomb,
            Sound::Energy if weapon.rate < 120. && !laser(launch) => Self::burst(1, metres),
            Sound::Cannon => Self::burst(1, metres),
            _ => return None,
        })
    }

    // A confirmed hit starts at contact. A missed missile can still
    // overshoot and crash after passing its target.
    pub fn contact_time(self) -> f32 {
        match self {
            Self::Missile {
                seconds,
                flyby: Some(pass),
            } => seconds * pass.pass,
            _ => self.travel(),
        }
    }

    pub fn landing(self, mut hit: isle_rules::Impact) -> isle_rules::Impact {
        if let Self::Missile {
            flyby: Some(pass), ..
        } = self
        {
            hit.pos = pass.crash;
            hit.unit = None;
        }
        hit
    }

    fn burst(tracers: u32, metres: f32) -> Self {
        Self::Burst {
            tracers,
            seconds: Projectile::Round.ticks(metres) as f32 / HZ as f32,
        }
    }

    /// Time to the first round. The same clock drives the tracer,
    /// impact audio, debris, hull reaction and scorch mark.
    pub fn travel(self) -> f32 {
        match self {
            Self::Missile { seconds, .. }
            | Self::Shell { seconds, .. }
            | Self::Burst { seconds, .. } => seconds,
            Self::Bomb => Projectile::Bomb.ticks(0.) as f32 / HZ as f32,
            Self::Instant => 0.,
        }
    }
}

pub(crate) fn laser(shot: isle_rules::Launch) -> bool {
    catalog().units[shot.unit.kind].weapons[shot.slot]
        .id
        .contains("_laser")
}

impl Effect {
    pub fn artillery_in_flight(&self) -> bool {
        matches!(self.flight, Flight::Shell { .. }) && self.impact_age() < 0.
    }

    fn destruction(&self) -> bool {
        self.event
            .impact
            .is_some_and(|hit| matches!(hit.outcome, Outcome::Destroyed | Outcome::Crash { .. }))
    }
    pub fn weapon(&self) -> Option<Sound> {
        let shot = self.event.source?;
        audio::family(&catalog().units[shot.unit.kind].weapons[shot.slot].id)
    }

    // The beam's endpoint, impact response and sound share one outcome.
    pub fn visual_impact(&self) -> Option<isle_rules::Impact> {
        if let Some(ShotStage::Flying { aim, target, .. }) = self.event.source.map(|s| s.stage) {
            return Some(isle_rules::Impact {
                pos: aim,
                unit: target,
                outcome: Outcome::Unaffected,
            });
        }
        Some(self.flight.landing(self.event.impact?))
    }

    pub fn impact_age(&self) -> f32 {
        self.age - self.flight.travel()
    }

    fn residue(&self, hit: isle_rules::Impact) -> Option<Residue> {
        match hit.outcome {
            Outcome::Detonation { radius, .. } | Outcome::Crash { radius } => {
                Some(Residue::Blast {
                    metres: (f32::from(radius) * 0.34).clamp(3.5, 26.),
                })
            }
            Outcome::Miss if hit.unit.is_none() => match self.weapon()? {
                Sound::Artillery | Sound::Bomb => Some(Residue::Blast { metres: 8.5 }),
                Sound::Missile | Sound::Launcher | Sound::Mortar => {
                    Some(Residue::Blast { metres: 6.5 })
                }
                _ => None,
            },
            Outcome::Penetration | Outcome::Destroyed if hit.unit.is_some_and(|u| !u.airborne) => {
                Some(Residue::Scorch)
            }
            _ => None,
        }
    }

    pub fn impact_duration(&self) -> f32 {
        match self.visual_impact().map(|hit| hit.outcome) {
            Some(Outcome::Detonation { .. } | Outcome::Crash { .. }) => 1.24,
            Some(Outcome::Destroyed) => {
                if self
                    .event
                    .impact
                    .is_some_and(|hit| hit.unit.is_some_and(|u| u.airborne))
                {
                    AIR_LOSS_DURATION
                } else {
                    GROUND_LOSS_DURATION
                }
            }
            Some(Outcome::Miss) => match self.weapon() {
                Some(
                    Sound::Artillery
                    | Sound::Mortar
                    | Sound::Bomb
                    | Sound::Missile
                    | Sound::Launcher,
                ) => 0.82,
                Some(Sound::Cannon | Sound::Lance | Sound::Flamer) => 0.52,
                _ => 0.26,
            },
            Some(Outcome::Glance) => 0.42,
            _ => 0.26,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Alert {
    pub pos: Point,
    pub lost: bool,
    pub commander: bool,
    unit: u32,
    remaining: f32,
    armed: u32,
}

#[derive(Clone, Copy)]
pub struct FlagChange {
    pub zone: usize,
    pub lost: bool,
    remaining: f32,
}

impl Feedback {
    pub fn lost_lock(&self, id: u32) -> bool {
        self.recent_locks.contains_key(&id)
    }

    pub fn disconnect(&mut self) {
        if !self.disconnected {
            *self = Self {
                disconnected: true,
                ..Default::default()
            };
        }
    }

    fn age_effects(&mut self, dt: f32, live_tick: Option<u32>) {
        self.active.retain_mut(|fx| {
            if let Some(ShotStage::Flying { landing, .. }) = fx.event.source.map(|s| s.stage) {
                // Advance along the last observed aim between packets, at
                // most one four-tick snapshot ahead. Only a battle tick can
                // cross first contact. Replay supplies its own playhead.
                if let Some(tick) = live_tick {
                    let elapsed = tick.saturating_sub(fx.event.tick) as f32 / HZ as f32;
                    let mut limit = elapsed + 4. / HZ as f32;
                    if tick < landing {
                        limit = limit.min(fx.flight.travel() - 0.5 / HZ as f32);
                    }
                    fx.age = (fx.age + dt).min(limit);
                }
                return true;
            }
            let flying = fx.impact_age() < 0.;
            // A long flight must keep up with fast-forward and the crater
            // clock. Between live snapshots, continue animating smoothly.
            if let Some(tick) = live_tick
                && fx.artillery_in_flight()
            {
                let elapsed = tick.saturating_sub(fx.event.tick) as f32 / HZ as f32;
                let catch_up = (elapsed - fx.age - dt).max(0.);
                fx.age += catch_up;
                if fx.destruction()
                    && let Some(burn) = self.burns.iter_mut().find(|b| b.id == fx.event.id)
                {
                    burn.age += catch_up;
                }
                if let Some(mark) = self.scorches.iter_mut().find(|b| b.id == fx.event.id) {
                    mark.age += catch_up;
                }
            }
            fx.age += dt;
            if flying && fx.impact_age() >= 0. {
                self.new.push(CombatEvent {
                    source: None,
                    impact: fx.event.impact.map(|hit| fx.flight.landing(hit)),
                    ..fx.event
                });
            }
            let trail = matches!(
                fx.flight,
                Flight::Missile { .. } | Flight::Shell { .. } | Flight::Bomb
            );
            fx.impact_age() < fx.impact_duration() || trail && fx.impact_age() < SMOKE_FADE
        });
        self.scorches.retain_mut(|mark| {
            mark.age += dt;
            mark.age
                < match mark.residue {
                    Residue::Scorch => SCORCH_LIFETIME,
                    Residue::Blast { .. } => BLAST_SMOKE_SECONDS,
                }
        });
        self.burns.retain_mut(|burn| {
            burn.advance(dt, live_tick);
            burn.age < burn.lifetime()
        });
    }

    pub(super) fn sync_shots(&mut self, state: &State) {
        self.active.retain_mut(|fx| {
            let Some(ShotStage::Flying { aim, landing, .. }) =
                fx.event.source.as_mut().map(|s| &mut s.stage)
            else {
                return true;
            };
            if let Some((_, point)) = state.guidance.iter().find(|(id, _)| *id == fx.event.id) {
                *aim = *point;
            }
            fx.age = fx
                .age
                .max(state.tick.saturating_sub(fx.event.tick) as f32 / HZ as f32);
            // The host resolves an entire volley at first contact. Staggered
            // tracers finish on the original path without a second impact.
            state.tick < *landing
                || matches!(fx.flight,
                Flight::Burst { tracers, seconds } if tracers > 1
                    && fx.age - seconds < (tracers - 1) as f32 * TRACER_INTERVAL)
        });
    }

    fn tracers(&mut self, shot: isle_rules::Launch, tick: u32, count: u32) -> u32 {
        if tick.saturating_sub(self.last_tracer_cleanup) >= 2 * HZ {
            self.last_tracer_cleanup = tick;
            self.tracer_phase
                .retain(|_, (last, _)| tick.saturating_sub(*last) <= 2 * HZ);
        }
        let (last, phase) = self
            .tracer_phase
            .entry((shot.unit.id, shot.slot))
            .or_insert((tick, 2));
        if tick.saturating_sub(*last) > 2 * HZ {
            *phase = 2;
        }
        *last = tick;
        // Lead each new burst with a tracer, then one per three rounds.
        // A squad can fire several weapons in one observed volley.
        let rounds = *phase + count;
        *phase = rounds % 3;
        rounds / 3
    }

    fn flight(&mut self, event: CombatEvent) -> Flight {
        let Some(shot) = event.source else {
            return Flight::Instant;
        };
        let weapon = &catalog().units[shot.unit.kind].weapons[shot.slot];
        let kind = audio::family(&weapon.id);
        let burst = matches!(kind, Some(Sound::Hull | Sound::Rifle))
            || kind == Some(Sound::Energy) && weapon.rate >= 120. && !laser(shot);
        // The host already chose the landing tick. Never recompute the
        // flight from the current position of a moving target.
        if let ShotStage::Flying { landing, .. } = shot.stage {
            let seconds = (landing - event.tick) as f32 / HZ as f32;
            return match Projectile::direct(&weapon.id) {
                Projectile::Missile | Projectile::Rocket => Flight::Missile {
                    seconds,
                    flyby: None,
                },
                Projectile::Bomb => Flight::Bomb,
                Projectile::Round => Flight::Burst {
                    tracers: if burst {
                        self.tracers(shot, event.tick, weapon.count)
                    } else {
                        1
                    },
                    seconds,
                },
                Projectile::Instant => Flight::Instant,
            };
        }
        let Some(hit) = event.impact else {
            return Flight::Instant;
        };
        if let Some(flight) = kind.and_then(|k| Flight::heavy(k, event)) {
            return flight;
        }
        if burst {
            let metres = Vec2::from(hit.pos).distance(shot.unit.pos.into());
            return Flight::burst(self.tracers(shot, event.tick, weapon.count), metres);
        }
        Flight::Instant
    }

    pub(super) fn loss(&self, event: CombatEvent, falls: &[AircraftFall]) -> Option<Burn> {
        let hit = event.impact.filter(|h| h.outcome == Outcome::Destroyed)?;
        let unit = hit.unit?;
        let data = &catalog().units[unit.kind];
        // Transportable IFVs carry passengers themselves. Dismounted troops
        // never leave a chassis. Airframes have a short, separate lifetime.
        if unit.airborne && !data.can_fly()
            || data.can_be_transported && data.capacity == 0 && !data.towed()
        {
            return None;
        }
        // Match the filtered loss, even when several aircraft fall on
        // the same tick. Never infer a flight from a missing contact.
        let fall = if unit.airborne {
            Some(
                *falls
                    .iter()
                    .find(|f| f.id == unit.id && f.start == event.tick)?,
            )
        } else {
            None
        };
        let pose = self
            .hulls
            .get(&(unit.id, unit.kind))
            .copied()
            .unwrap_or_else(|| {
                // On first sight use only motion disclosed by the fall.
                let velocity = fall.map_or(Vec2::ZERO, |f| Vec2::from(f.velocity));
                HullPose {
                    heading: if velocity.length_squared() > 1. {
                        velocity.to_angle()
                    } else {
                        shot_seed(event.id) * std::f32::consts::TAU
                    },
                    ..Default::default()
                }
            });
        Some(Burn {
            id: event.id,
            unit_id: unit.id,
            pos: hit.pos,
            kind: unit.kind,
            pose,
            fall,
            train_owner: (data.category == "RAIL").then_some(unit.owner),
            age: 0.,
        })
    }

    /// Reconstruct only observed losses, with no sound, alerts or target
    /// lookups. Crossing the same tick during a seek must not duplicate one.
    pub(super) fn restore_burns(&mut self, tape: &[(u32, Burn)], playhead: f64) {
        let end = tape.partition_point(|(tick, _)| f64::from(*tick) <= playhead);
        self.burns.clear();
        for &(tick, mut burn) in tape[..end].iter().rev() {
            burn.age = ((playhead - f64::from(tick)) / f64::from(HZ)) as f32;
            if burn.age >= BURN_LIFETIME || self.burns.len() == MAX_BURNS {
                break;
            }
            if burn.age < burn.lifetime() {
                self.burns.push_front(burn);
            }
        }
    }

    fn add_effect(&mut self, event: CombatEvent, audible: bool, live: Option<&State>) {
        // A silent replay jump shows the selected contact immediately.
        let landed = event.source.is_some_and(|s| s.stage == ShotStage::Landed);
        let flying = matches!(
            event.source.map(|s| s.stage),
            Some(ShotStage::Flying { .. })
        );
        let flight = if flying || audible && !landed {
            self.flight(event)
        } else {
            // A landed shot must never launch again or count another tracer.
            // Recover a missed missile's actual landing point on a jump.
            // Leave tracer counters and the original report untouched.
            event
                .source
                .and_then(|shot| {
                    audio::family(&catalog().units[shot.unit.kind].weapons[shot.slot].id)
                })
                .and_then(|kind| Flight::heavy(kind, event))
                .filter(|flight| {
                    matches!(flight, Flight::Missile { flyby: Some(_), .. })
                        || audible && matches!(flight, Flight::Missile { .. })
                })
                .unwrap_or_default()
        };
        let fx = Effect {
            event,
            age: if !audible && !flying {
                flight.travel()
            } else if landed {
                flight.contact_time()
            } else {
                0.
            },
            flight,
        };
        if audible {
            let source = event.source.filter(|_| !landed);
            let impact = event.impact.filter(|_| fx.impact_age() >= 0.);
            if source.is_some() || impact.is_some() {
                self.new.push(CombatEvent {
                    source,
                    impact,
                    ..event
                });
            }
        }
        if let Some(mut burn) = self.loss(event, live.map_or(&[], |s| s.falls.as_slice())) {
            if self.burns.len() == MAX_BURNS {
                self.burns.pop_front();
            }
            burn.age = fx.impact_age();
            burn.advance(0., live.map(|s| s.tick));
            self.burns.push_back(burn);
        } else if let Some(hit) = fx.visual_impact()
            && let Some(residue) = fx.residue(hit)
        {
            // Smoke can outlive the flash without keeping a shot or a unit
            // reference alive. A flyby uses its final ground contact here.
            if self.scorches.len() == MAX_EFFECTS {
                self.scorches.pop_front();
            }
            self.scorches.push_back(Scorch {
                id: event.id,
                pos: hit.pos,
                age: fx.impact_age(),
                residue,
            });
        }
        if self.active.len() == MAX_EFFECTS {
            // Routine bursts cannot evict a confirmed loss.
            if let Some(i) = self
                .active
                .iter()
                .position(|old| !old.destruction() && old.impact_age() >= 0.)
                .or_else(|| {
                    self.active
                        .iter()
                        .position(|old| !old.destruction() && !old.artillery_in_flight())
                })
            {
                self.active.swap_remove(i);
            } else if fx.destruction() {
                self.active.swap_remove(0);
            } else {
                return;
            }
        }
        self.active.push(fx);
    }

    /// Replay supplies exactly the recorded events crossed this frame.
    /// Fast playback may cross several live packet windows at once.
    pub(super) fn playback(&mut self, events: &[CombatEvent], dt: f32, audible: bool) {
        self.voice = None;
        self.new.clear();
        self.age_effects(dt, None);
        for &event in events {
            self.add_effect(event, audible, None);
        }
    }

    /// Only consume the seat's public reports. Snapshot delivery can skip
    /// frames, or repeat the same frame for several rendered updates.
    pub fn update(&mut self, s: &State, team: usize, dt: f32) {
        // The filtered view keeps one marker per player. A repeat at the
        // same spot resets its age even while the deployment clock is stopped.
        self.new_pings.clear();
        if !self.disconnected {
            for ping in &s.pings {
                if ping.age < HZ
                    && !self.previous_pings.iter().any(|prev| {
                        prev.owner == ping.owner
                            && prev.kind == ping.kind
                            && prev.pos == ping.pos
                            && prev.age <= ping.age
                    })
                {
                    self.new_pings.push(ping.pos);
                }
            }
        }
        self.previous_pings.clone_from(&s.pings);
        if self.disconnected {
            // A recovering connection starts at the live edge.
            self.last_id = s.combat.last().map_or(0, |e| e.id);
            self.disconnected = false;
        }
        self.new.clear();
        self.alerts.clear();
        self.whistle = None;
        if let Some(train) = s.train_for(team)
            && let Some(id) = train.engine
            && self.last_train != Some(id)
            && let Some(i) = train.station
            && let Some(line) = isle_rules::freight_line(s.map_id, team)
            && (line.stops[i].metres - train.metres).abs() < 250.
        {
            self.whistle = Some(line.stops[i].platform);
            self.last_train = Some(id);
        }
        self.horn = self.was_deploying && s.phase == isle_rules::Phase::Playing;
        self.was_deploying = s.phase == isle_rules::Phase::Lobby;
        self.start_banner = if self.horn {
            3.5
        } else {
            (self.start_banner - dt).max(0.)
        };
        self.age_effects(dt, Some(s.tick));
        self.track_flags(s, team, dt);
        self.recent_locks
            .retain(|_, tick| s.tick.saturating_sub(*tick) < 2 * HZ);
        for u in &s.units {
            if u.owner != team || catalog().units[u.kind].air_defence.is_none() {
                continue;
            }
            // Losing a partial lock is distinct from firing a missile or
            // destroying the target in the same snapshot.
            let acquiring = if let Some(mount) = u.weapons.first() {
                mount.target.is_some() && mount.aim > 0 && mount.aim < mount.required
            } else {
                u.target
                    .and_then(|id| s.units.binary_search_by_key(&id, |v| v.id).ok())
                    .and_then(|i| {
                        catalog().units[u.kind]
                            .weapons
                            .first()?
                            .lock_ticks(u, &s.units[i])
                    })
                    .is_some_and(|required| u.aim > 0 && u.aim < required)
            };
            if u.timers.first().is_some_and(|t| *t > 0.)
                || u.orders.first().is_some_and(|o| {
                    !matches!(
                        o,
                        isle_rules::Action::Attack(_) | isle_rules::Action::Move(_)
                    )
                })
            {
                self.recent_locks.remove(&u.id);
            } else if acquiring {
                self.recent_locks.insert(u.id, s.tick);
            } else if u.target.is_some() {
                self.recent_locks.remove(&u.id);
            }
        }
        self.warnings.retain_mut(|warning| {
            warning.remaining -= dt;
            warning.remaining > 0.
        });
        let previous_id = self.last_id;
        self.last_damage
            .retain(|_, tick| s.tick.saturating_sub(*tick) < 10 * HZ);
        for &event in &s.combat {
            if event.id <= self.last_id {
                continue;
            }
            self.last_id = event.id;
            if s.tick.saturating_sub(event.tick) >= isle_rules::COMBAT_WINDOW {
                continue;
            }
            self.warn(event, team);
            self.add_effect(event, true, Some(s));
        }
        self.sync_shots(s);
        self.hulls.clear();
        self.hulls.extend(
            s.units
                .iter()
                .filter(|u| u.alive() && (u.mounted.is_none() || u.hitched()))
                .map(|u| {
                    (
                        (u.id, u.kind),
                        HullPose {
                            heading: u.heading,
                            turret: u
                                .weapons
                                .first()
                                .and_then(|w| w.bearing)
                                .unwrap_or(u.heading)
                                - u.heading,
                            vanguard: u.vanguard_supply,
                        },
                    )
                }),
        );
        // Resolve once per packet. The banner, map and mixer agree even if a
        // later hit on another commander follows a loss in the same batch.
        self.warnings
            .sort_unstable_by_key(|a| (a.commander, a.lost, a.armed, a.unit));
        if self.warnings.len() > MAX_WARNINGS {
            self.warnings.drain(..self.warnings.len() - MAX_WARNINGS);
        }
        self.banner = self.warnings.last().copied();
        if let Some(alert) = self.banner
            && alert.armed > previous_id
        {
            self.alerts.push(alert);
        }
        self.track_voice(s, team);
    }

    fn track_voice(&mut self, s: &State, team: usize) {
        self.voice = None;
        if s.phase != isle_rules::Phase::Playing {
            self.voice_snapshot = None;
            self.voice_scores.clear();
            return;
        }
        let snapshot = (s.round, team, s.tick);
        if self.voice_snapshot == Some(snapshot) {
            return;
        }
        if let Some((round, owner, tick)) = self.voice_snapshot.replace(snapshot)
            && (round != s.round || owner != team || tick > s.tick)
        {
            self.voice_scores.clear();
        }

        let under_fire = self.alerts.first().filter(|a| !a.lost).map(|a| a.unit);
        let crews = s.units.iter().filter(|u| u.owner == team && u.alive());
        self.voice = crews
            .clone()
            .filter_map(|u| {
                let &(kills, rank) = self.voice_scores.get(&(u.id, u.kind))?;
                let call = if under_fire == Some(u.id) {
                    CombatVoice::UnderFire
                } else if u.veterancy > rank {
                    if u.veterancy == isle_rules::catalog::MAX_VETERANCY {
                        CombatVoice::Elite
                    } else {
                        CombatVoice::Veteran
                    }
                } else if u.kills > kills {
                    CombatVoice::Kill
                } else {
                    return None;
                };
                Some((u.kind, call))
            })
            .max_by_key(|&(_, call)| call);
        self.voice_scores.clear();
        self.voice_scores
            .extend(crews.map(|u| ((u.id, u.kind), (u.kills, u.veterancy))));
    }

    fn track_flags(&mut self, s: &State, team: usize, dt: f32) {
        // Start with a baseline. A reconnect must not announce every flag
        // that was already held before the first visible snapshot.
        if self.owners.len() != s.zones.len() {
            self.owners.clear();
            self.owners.extend(s.zones.iter().map(|zone| zone.owner));
            self.flag = None;
            return;
        }
        if let Some(change) = &mut self.flag {
            change.remaining -= dt;
            if change.remaining <= 0. {
                self.flag = None;
            }
        }
        for (zone, (old, control)) in self.owners.iter_mut().zip(&s.zones).enumerate() {
            let owned = *old == Some(team);
            *old = control.owner;
            if owned == (control.owner == Some(team)) {
                continue;
            }
            // A loss outranks a gain. Prefer the higher-value point on a tie,
            // but never leave a recaptured flag marked as lost.
            if self.flag.is_none_or(|prior| {
                prior.zone == zone
                    || (owned, s.map().zones[zone].points)
                        > (prior.lost, s.map().zones[prior.zone].points)
            }) {
                self.flag = Some(FlagChange {
                    zone,
                    lost: owned,
                    remaining: 3.5,
                });
            }
        }
    }

    fn warn(&mut self, event: CombatEvent, team: usize) {
        let Some(hit) = event.impact else { return };
        let Some(unit) = hit.unit else { return };
        let commander = catalog().units[unit.kind].commander;
        if unit.owner != team
            || hit.outcome == Outcome::Unaffected
            || commander && hit.outcome == Outcome::Miss
        {
            return;
        }
        let lost = hit.outcome == Outcome::Destroyed;
        let armed = if lost {
            self.last_damage.remove(&unit.id);
            true
        } else {
            self.last_damage.insert(unit.id, event.tick).is_none()
        };
        let alert = Alert {
            commander,
            pos: hit.pos,
            lost,
            unit: unit.id,
            remaining: if lost { 6. } else { 4. },
            armed: if armed { event.id } else { 0 },
        };
        if let Some(active) = self.warnings.iter_mut().find(|w| w.unit == unit.id) {
            if !active.lost {
                // Track the latest reported impact while holding the original
                // priority during sustained fire, so the focus button is stable.
                *active = Alert {
                    armed: alert.armed.max(active.armed),
                    ..alert
                };
            }
        } else {
            self.warnings.push(alert);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use isle_rules::{CombatUnit, Impact};

    fn strike(id: u32, tick: u32, outcome: Outcome) -> CombatEvent {
        let unit = CombatUnit {
            id: 6,
            kind: catalog().units.iter().position(|u| u.commander).unwrap(),
            pos: [50., 80.],
            owner: 0,
            airborne: false,
        };
        CombatEvent {
            id,
            tick,
            source: None,
            impact: Some(Impact {
                unit: Some(unit),
                pos: unit.pos,
                outcome,
            }),
        }
    }

    fn armed(profile: &str, slot: usize, id: u32) -> CombatEvent {
        let mut event = strike(id, id, Outcome::Penetration);
        event.source = Some(isle_rules::Launch {
            stage: Default::default(),
            unit: CombatUnit {
                id: 27,
                owner: 1,
                pos: [-510., 80.],
                airborne: false,
                kind: catalog()
                    .units
                    .iter()
                    .position(|u| u.id == profile)
                    .unwrap(),
            },
            slot,
        });
        event
    }

    fn battle_with_crew() -> State {
        State {
            phase: isle_rules::Phase::Playing,
            units: vec![isle_rules::Unit {
                id: 1,
                hp: 10.,
                kills: 3,
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    #[test]
    fn combat_voice_announces_only_new_kills_and_prefers_the_earned_rank() {
        let mut f = Feedback::default();
        let mut s = battle_with_crew();
        f.update(&s, 0, 0.);
        assert_eq!(f.voice, None);
        for (rank, voice) in [
            (0, CombatVoice::Kill),
            (1, CombatVoice::Veteran),
            (2, CombatVoice::Elite),
        ] {
            s.tick += 4;
            s.units[0].kills += 1;
            s.units[0].veterancy = rank;
            f.update(&s, 0, 0.);
            assert_eq!(f.voice, Some((0, voice)));
            f.update(&s, 0, 0.);
            assert_eq!(f.voice, None);
        }
    }

    #[test]
    fn combat_voice_follows_the_primary_warning_once_and_never_speaks_after_loss() {
        let mut f = Feedback::default();
        let mut s = battle_with_crew();
        let hit = strike(1, 4, Outcome::Penetration);
        let target = hit.impact.unwrap().unit.unwrap();
        s.units.push(isle_rules::Unit {
            id: target.id,
            kind: target.kind,
            hp: 10.,
            ..Default::default()
        });
        f.update(&s, 0, 0.);
        s.tick = 4;
        s.combat.push(hit);
        s.units[0].kills += 1;
        s.units[0].veterancy = 1;
        f.update(&s, 0, 0.);
        assert_eq!(f.voice, Some((target.kind, CombatVoice::UnderFire)));

        s.tick += 4;
        s.combat.push(strike(2, s.tick, Outcome::Glance));
        f.update(&s, 0, 0.);
        assert_eq!(f.voice, None);
        s.tick += 4;
        s.combat.push(strike(3, s.tick, Outcome::Destroyed));
        s.units[1].kills += 1;
        s.units[1].hp = 0.;
        f.update(&s, 0, 0.);
        assert_eq!(f.voice, None);
    }

    #[test]
    fn combat_voice_ignores_allies_returning_crews_and_reconnected_scores() {
        let mut f = Feedback::default();
        let mut s = battle_with_crew();
        s.units.push(isle_rules::Unit {
            id: 2,
            owner: 2,
            hp: 10.,
            ..Default::default()
        });
        f.update(&s, 0, 0.);
        s.tick += 4;
        s.units[1].kills += 1;
        let mut crew = s.units.remove(0);
        f.update(&s, 0, 0.);
        assert_eq!(f.voice, None);
        s.tick += 4;
        crew.kills += 1;
        crew.veterancy = 1;
        s.units.insert(0, crew);
        f.update(&s, 0, 0.);
        assert_eq!(f.voice, None);
        f.disconnect();
        s.tick += 4;
        s.units[0].kills += 1;
        f.update(&s, 0, 0.);
        assert_eq!(f.voice, None);
        s.round += 1;
        s.tick = 0;
        s.units[0].kills += 1;
        f.update(&s, 0, 0.);
        assert_eq!(f.voice, None);
    }

    #[test]
    fn only_an_observed_missile_correction_changes_a_flights_aim() {
        let mut shot = armed("sdf_horizon", 0, 1);
        let hit = shot.impact.take().unwrap();
        let aim = [50., 80.];
        shot.source.as_mut().unwrap().stage = ShotStage::Flying {
            aim,
            target: hit.unit,
            landing: shot.tick + 54,
        };
        let mut s = State {
            tick: shot.tick,
            combat: vec![shot],
            ..Default::default()
        };
        let mut f = Feedback::default();
        f.update(&s, 0, 0.);
        assert_eq!(f.active[0].visual_impact().unwrap().pos, aim);
        s.combat.clear();
        s.tick += 20;
        let corrected = [60., 84.];
        s.guidance.push((shot.id, corrected));
        f.update(&s, 0, 0.);
        assert_eq!(f.active[0].visual_impact().unwrap().pos, corrected);
        s.guidance.clear();
        s.tick += 5;
        f.update(&s, 0, 0.);
        assert_eq!(f.active[0].visual_impact().unwrap().pos, corrected);
    }

    #[test]
    fn direct_flight_smooths_repeated_snapshots_without_anticipating_contact() {
        let mut shot = armed("sdf_bastion_mbt", 0, 1);
        let hit = shot.impact.take().unwrap();
        shot.source.as_mut().unwrap().stage = ShotStage::Flying {
            aim: hit.pos,
            target: hit.unit,
            landing: shot.tick + 8,
        };
        let mut s = State {
            tick: shot.tick,
            combat: vec![shot],
            ..Default::default()
        };
        let mut f = Feedback::default();
        f.update(&s, 0, 0.);
        let tick = 1. / HZ as f32;
        for i in 1..4 {
            f.update(&s, 0, tick);
            assert!((f.active[0].age - i as f32 * tick).abs() < 1e-5);
            assert!(f.new.is_empty());
        }
        f.update(&s, 0, 0.);
        assert!((f.active[0].age - 3. * tick).abs() < 1e-5);
        f.update(&s, 0, 1.);
        assert!(f.active[0].age <= 4. * tick);
        s.tick += 4;
        f.update(&s, 0, 1.);
        assert!(f.active[0].impact_age() < 0.);
        assert!(f.new.is_empty());
    }

    #[test]
    fn direct_projectiles_follow_game_ticks_and_do_not_relaunch_on_a_kill() {
        for profile in [
            "sdf_horizon",
            "sdf_bastion_mbt",
            "vanguard_command_squad",
            "vanguard_titan_bomber",
        ] {
            let mut shot = armed(profile, 0, 1);
            let mut hit = shot.impact.take().unwrap();
            let gun = shot.source.as_mut().unwrap();
            let weapon = &catalog().units[gun.unit.kind].weapons[gun.slot];
            let ticks = Projectile::direct(&weapon.id).ticks(560.);
            let landing = shot.tick + ticks;
            gun.stage = ShotStage::Flying {
                aim: hit.pos,
                target: hit.unit,
                landing,
            };
            let mut s = State {
                tick: shot.tick + 2,
                combat: vec![shot],
                ..Default::default()
            };
            let mut f = Feedback::default();
            f.update(&s, 0, 0.);
            assert_eq!(f.new, [shot]);
            assert!(f.alerts.is_empty() && f.burns.is_empty());
            assert_eq!(f.active[0].age, 2. / HZ as f32);
            assert_eq!(f.active[0].flight.travel(), ticks as f32 / HZ as f32);
            s.combat.clear();
            s.tick = landing - 1;
            f.update(&s, 0, 2.);
            assert!(f.active[0].impact_age() < 0.);
            assert!(f.new.is_empty());
            hit.outcome = Outcome::Destroyed;
            s.tick = landing;
            shot.tick = landing;
            shot.id += 1;
            shot.impact = Some(hit);
            shot.source.as_mut().unwrap().stage = ShotStage::Landed;
            s.combat.push(shot);
            f.update(&s, 0, 0.);
            let mut impacts = f.active.iter().filter(|fx| fx.event.impact.is_some());
            assert_eq!(impacts.next().unwrap().impact_age(), 0.);
            assert!(impacts.next().is_none());
            assert_eq!(
                f.new,
                [CombatEvent {
                    source: None,
                    ..shot
                }]
            );
            assert!(f.alerts[0].lost);
            f.update(&s, 0, 0.1);
            assert!(f.new.is_empty());
        }
    }

    #[test]
    fn a_high_mortar_arc_takes_longer_than_a_flat_howitzer_shot_at_equal_range() {
        let travel = |profile| {
            let mut shot = armed(profile, 0, 1);
            shot.source.as_mut().unwrap().unit.pos = [-3950., 80.];
            Feedback::default().flight(shot).travel()
        };
        let howitzer = travel("sdf_tremor_cannon");
        let mortar = travel("sdf_mortar_team");
        assert!(mortar > howitzer, "mortar {mortar}s, howitzer {howitzer}s");
        assert_eq!(travel("vanguard_plasma_mortar"), mortar);
        assert!(travel("sdf_barrage_launcher") < howitzer);
    }

    #[test]
    fn impacts_follow_the_full_arc_at_a_kilometre_per_second() {
        for profile in [
            "sdf_tremor_cannon",
            "sdf_mortar_team",
            "vanguard_plasma_mortar",
            "sdf_barrage_launcher",
            "sdf_vortex_missile",
            "vanguard_ion_battery",
        ] {
            let mut shot = armed(profile, 0, 1);
            shot.source.as_mut().unwrap().unit.pos = [-3950., 80.];
            let mut feedback = Feedback::default();
            feedback.playback(&[shot], 0., true);
            let Flight::Shell { kind, seconds } = feedback.active[0].flight else {
                panic!("{profile}")
            };
            // Independently measure the path using short straight segments.
            let height = |x: f32| kind.lift(4000.) * 4. * x * (1. - x);
            let metres: f32 = (0..100)
                .map(|i| {
                    let x = i as f32 / 100.;
                    40_f32.hypot(height(x + 0.01) - height(x))
                })
                .sum();
            assert!((seconds * 1000. - metres).abs() < 0.5);
            feedback.playback(&[], seconds - 0.01, true);
            assert!(feedback.new.is_empty());
            feedback.playback(&[], 0.02, true);
            assert_eq!(feedback.new[0].impact, shot.impact);
        }
    }

    #[test]
    fn a_long_shell_survives_routine_bursts_and_tracks_the_fast_forward_clock() {
        let mut f = Feedback::default();
        let mut shot = armed("sdf_tremor_cannon", 0, 1);
        shot.source.as_mut().unwrap().unit.pos = [-3950., 80.];
        let mut s = State {
            tick: 1,
            combat: vec![shot],
            ..Default::default()
        };
        for id in 2..=MAX_EFFECTS as u32 + 1 {
            let mut round = armed("sdf_bastion_mbt", 0, id);
            round.tick = 1;
            s.combat.push(round);
        }
        f.update(&s, 0, 0.);
        assert!(f.active.iter().any(Effect::artillery_in_flight));
        s.combat.clear();
        s.tick += HZ * 2;
        f.update(&s, 0, 0.5);
        assert_eq!(f.active.len(), 1);
        assert_eq!(f.active[0].age, 2.);
        s.tick += HZ * 2;
        f.update(&s, 0, 0.5);
        assert!(f.new.is_empty());
        s.tick += HZ / 4;
        f.update(&s, 0, 0.05);
        assert_eq!(f.new[0].impact, shot.impact);
    }

    #[test]
    fn a_rapid_laser_has_an_incoming_beam_on_every_miss() {
        let mut f = Feedback::default();
        for id in 1..=3 {
            let mut shot = armed("sdf_scout_walker", 0, id);
            shot.impact.as_mut().unwrap().outcome = Outcome::Miss;
            assert!(laser(shot.source.unwrap()));
            assert!(matches!(f.flight(shot), Flight::Instant));
        }
    }

    #[test]
    fn laser_misses_keep_the_reported_outcome() {
        for gun in [
            "sdf_trooper_mech",
            "vanguard_hunter_tank_laser",
            "sdf_centurion_mk3",
            "sdf_bastion_mbt",
        ] {
            let mut fx = Effect {
                event: armed(gun, 0, 1),
                age: 0.,
                flight: Flight::Instant,
            };
            assert_eq!(fx.visual_impact(), fx.event.impact);
            fx.event.impact.as_mut().unwrap().outcome = Outcome::Miss;
            assert_eq!(fx.visual_impact().unwrap().outcome, Outcome::Miss);
            assert_eq!(fx.event.impact.unwrap().outcome, Outcome::Miss);
            fx.event.impact.as_mut().unwrap().unit = None;
            assert_eq!(fx.visual_impact(), fx.event.impact);
        }
    }

    #[test]
    fn a_visible_round_reaches_its_miss_or_glance_before_the_impact_plays() {
        for profile in ["sdf_bastion_mbt", "sdf_mortar_team"] {
            for outcome in [Outcome::Miss, Outcome::Glance] {
                let mut f = Feedback::default();
                let mut event = armed(profile, 0, 1);
                event.impact.as_mut().unwrap().outcome = outcome;
                f.playback(&[event], 0., true);
                let travel = -f.active[0].impact_age();
                assert!(travel > 0.1, "{profile} {outcome:?} impacted at launch");
                assert!(f.new[0].impact.is_none());
                f.playback(&[], travel, true);
                assert_eq!(f.new.len(), 1);
                assert_eq!(f.new[0].impact, event.impact);
                assert!(f.new[0].source.is_none());
            }
        }
    }

    #[test]
    fn volley_tracers_finish_after_first_contact_without_repeating_the_hit() {
        let mut shot = armed("vanguard_command_squad", 0, 1);
        let hit = shot.impact.take().unwrap();
        let landing = shot.tick + Projectile::Round.ticks(560.);
        shot.source.as_mut().unwrap().stage = ShotStage::Flying {
            aim: hit.pos,
            target: hit.unit,
            landing,
        };
        let mut f = Feedback::default();
        let mut s = State {
            tick: shot.tick,
            combat: vec![shot],
            ..Default::default()
        };
        f.update(&s, 0, 0.);
        s.tick = landing;
        shot.tick = landing;
        shot.id += 1;
        shot.source.as_mut().unwrap().stage = ShotStage::Landed;
        shot.impact = Some(hit);
        s.combat = vec![shot];
        f.update(&s, 0, 0.);
        assert_eq!(f.new.len(), 1);
        assert_eq!(f.new[0].impact, Some(hit));
        assert!(
            f.active
                .iter()
                .any(|fx| matches!(fx.flight, Flight::Burst { tracers: 2, .. }))
        );
        s.tick += 3;
        f.update(&s, 0, 0.05);
        assert!(f.new.is_empty());
        assert_eq!(f.active.len(), 1);
        assert_eq!(f.active[0].event, shot);
    }

    #[test]
    fn unlit_rounds_cannot_overtake_the_leading_tracer() {
        let mut f = Feedback::default();
        f.playback(&[armed("sdf_centurion_mk3", 1, 1)], 0., true);
        f.playback(&[armed("sdf_centurion_mk3", 1, 2)], 0.05, true);
        assert!(f.new[0].impact.is_none());
        assert_eq!(f.active[0].flight.travel(), f.active[1].flight.travel());
        f.playback(&[], f.active[0].flight.travel() - 0.04, true);
        assert_eq!(f.new.len(), 1);
        assert_eq!(f.new[0].id, 1);
    }

    #[test]
    fn tracers_count_rounds_per_gun_across_interleaved_reports() {
        let mut f = Feedback::default();
        for id in 1..=7 {
            let gun = armed("sdf_centurion_mk3", 1, id);
            let other = armed("sdf_centurion_mk3", 0, id);
            let mut neighbour = gun;
            neighbour.source.as_mut().unwrap().unit.id += 1;
            f.flight(other);
            f.flight(neighbour);
            let Flight::Burst { tracers: n, .. } = f.flight(gun) else {
                panic!()
            };
            assert_eq!(n, u32::from([1, 4, 7].contains(&id)));
        }
        assert!(matches!(
            f.flight(armed("sdf_centurion_mk3", 1, 3 * HZ)),
            Flight::Burst { tracers: 1, .. }
        ));
        // Three reports from a four-rifle squad represent twelve rounds.
        for (id, expected) in [(1, 2), (2, 1), (3, 1)] {
            let mut event = armed("vanguard_command_squad", 0, id);
            event.source.as_mut().unwrap().unit.id = 36;
            assert!(matches!(f.flight(event), Flight::Burst {tracers, ..} if tracers == expected));
        }
    }

    #[test]
    fn missed_missiles_stay_in_flight_until_the_crash_and_only_sound_there() {
        for (gun, airborne) in [("vanguard_missile_tank", false), ("sdf_cloudguard", true)] {
            let mut f = Feedback::default();
            let mut event = armed(gun, 0, 2);
            let mut hit = event.impact.unwrap();
            hit.unit.as_mut().unwrap().airborne = airborne;
            hit.outcome = Outcome::Miss;
            let pass = f.flight(event).travel();
            event.impact = Some(hit);
            f.playback(&[event], 0., true);
            assert_eq!(f.active[0].event, event);
            f.playback(&[], pass + 0.10, true);
            assert!(f.new.is_empty(), "miss detonated at the target");
            let remaining = -f.active[0].impact_age();
            assert!(remaining > if airborne { 0.5 } else { 0.08 });
            f.playback(&[], remaining + 0.001, true);
            assert_eq!(f.new.len(), 1);
            let crash = f.new[0].impact.unwrap();
            assert!(crash.unit.is_none());
            assert_eq!(crash.outcome, Outcome::Miss);
            assert!((crash.pos[1] - hit.pos[1]).abs() > 8.);
            if !airborne {
                assert!(crash.pos[0] > hit.pos[0] + 25.);
            }
            f.playback(&[], 0.2, true);
            assert!(f.new.is_empty());
            event.impact.as_mut().unwrap().unit = None;
            assert_eq!(f.flight(event).travel(), pass, "ground order overshot");
        }
    }

    #[test]
    fn missile_audio_splits_once_and_commander_warnings_stay_immediate() {
        for (profile, slot) in [("sdf_centurion_mk3", 2), ("sdf_cloudguard", 0)] {
            let mut f = Feedback::default();
            let shot = armed(profile, slot, 1);
            let s = State {
                tick: 1,
                combat: vec![shot],
                ..State::default()
            };
            f.update(&s, 0, 0.);
            assert!(f.banner.is_some());
            assert_eq!(
                f.new,
                [CombatEvent {
                    impact: None,
                    ..shot
                }]
            );
            f.update(&s, 0, 0.2);
            assert!(f.new.is_empty());
            f.update(&s, 0, 0.4);
            assert_eq!(
                f.new,
                [CombatEvent {
                    source: None,
                    ..shot
                }]
            );
            f.update(&s, 0, 0.1);
            assert!(f.new.is_empty());
        }
    }

    #[test]
    fn missile_seeks_and_partial_contacts_never_queue_an_unobserved_impact() {
        let mut f = Feedback::default();
        let shot = armed("sdf_centurion_mk3", 2, 1);
        f.playback(&[shot], 0., false);
        assert_eq!(f.active[0].impact_age(), 0.);
        assert!(f.new.is_empty());
        let muzzle = CombatEvent {
            impact: None,
            ..shot
        };
        let hit = CombatEvent {
            source: None,
            ..shot
        };
        f.playback(&[muzzle, hit], 0., true);
        assert_eq!(f.new, [muzzle, hit]);
        assert!(
            f.active
                .iter()
                .all(|fx| matches!(fx.flight, Flight::Instant))
        );
        f.playback(&[], 1., true);
        assert!(f.new.is_empty() && f.active.is_empty());
    }

    #[test]
    fn the_explosion_cools_to_a_single_silent_smoke_column() {
        let mut report = strike(
            5,
            60,
            Outcome::Detonation {
                kind: ShellKind::Howitzer,
                radius: 32,
            },
        );
        report.source = None;
        report.impact.as_mut().unwrap().unit = None;
        let mut f = Feedback::default();
        f.playback(&[report], 0., true);
        f.playback(&[], 3., true);
        assert!(f.active.is_empty() && f.new.is_empty());
        assert_eq!(f.scorches.len(), 1);
        assert_eq!(f.scorches[0].pos, report.impact.unwrap().pos);
        assert_eq!(f.scorches[0].age, 3.);
        f.playback(&[], 5., true);
        assert!(f.scorches.is_empty());
    }

    #[test]
    fn only_a_confirmed_ground_vehicle_loss_leaves_one_fading_mark() {
        let mut f = Feedback::default();
        let mut s = State {
            tick: 60,
            ..State::default()
        };
        let vehicle = catalog()
            .units
            .iter()
            .position(|u| u.id == "sdf_bastion_mbt")
            .unwrap();
        let infantry = catalog()
            .units
            .iter()
            .position(|u| u.id == "sdf_trooper")
            .unwrap();
        for (id, outcome, kind, airborne) in [
            (1, Outcome::Miss, vehicle, false),
            (2, Outcome::Penetration, vehicle, false),
            (3, Outcome::Destroyed, infantry, false),
            (4, Outcome::Destroyed, vehicle, true),
            (5, Outcome::Destroyed, vehicle, false),
        ] {
            let mut report = strike(id, 60, outcome);
            let unit = report.impact.as_mut().unwrap().unit.as_mut().unwrap();
            unit.kind = kind;
            unit.airborne = airborne;
            s.combat.push(report);
        }
        f.update(&s, 0, 0.01);
        f.update(&s, 0, 0.);
        assert_eq!(f.burns.len(), 1);
        assert_eq!(f.burns[0].id, 5);
        assert_eq!(f.burns[0].age, 0.);
        s.combat.clear();
        f.update(&s, 0, 2.);
        assert!(f.active.is_empty());
        assert_eq!(f.burns[0].age, 2.);
        assert_eq!(f.scorches.iter().map(|s| s.id).collect::<Vec<_>>(), [2, 3]);
        f.update(&s, 0, 60.);
        assert!(f.burns.is_empty());
    }

    #[test]
    fn a_bearing_never_crosses_lost_contact_or_an_unconfirmed_loss() {
        let report = strike(4, 20, Outcome::Destroyed);
        let seen = report.impact.unwrap().unit.unwrap();
        let mut f = Feedback::default();
        let mut state = State {
            units: vec![isle_rules::Unit {
                id: seen.id,
                kind: seen.kind,
                heading: -1.87,
                hp: 8.,
                ..Default::default()
            }],
            ..Default::default()
        };
        f.update(&state, 0, 0.);
        assert_eq!(f.loss(report, &[]).unwrap().pose.heading, -1.87);
        state.units.clear();
        f.update(&state, 0, 0.);
        assert!(f.burns.is_empty());
        assert_eq!(
            f.loss(report, &[]).unwrap().pose.heading,
            Feedback::default().loss(report, &[]).unwrap().pose.heading
        );
    }

    #[test]
    fn only_confirmed_carrier_losses_leave_a_hull_at_the_reported_position() {
        for id in [
            "sdf_centurion_apc",
            "sdf_wheeled_apc_mk2",
            "vanguard_heavy_ifv_mk2",
        ] {
            let mut f = Feedback::default();
            let mut state = State {
                tick: 17646,
                ..State::default()
            };
            let kind = catalog().units.iter().position(|u| u.id == id).unwrap();
            let mut report = strike(1, state.tick, Outcome::Penetration);
            let hit = report.impact.as_mut().unwrap();
            hit.pos = [-3506., 3911.];
            hit.unit.as_mut().unwrap().kind = kind;
            state.combat.push(report);
            f.update(&state, 0, 0.);
            assert!(f.burns.is_empty());
            report.id = 2;
            report.impact.as_mut().unwrap().outcome = Outcome::Destroyed;
            let mut unknown = report;
            unknown.impact.as_mut().unwrap().unit = None;
            state.combat.push(unknown);
            f.update(&state, 0, 0.);
            assert!(f.burns.is_empty());
            report.id = 3;
            state.combat.push(report);
            f.update(&state, 0, 0.);
            state.combat.clear();
            f.update(&state, 0, 5.);
            assert_eq!(f.burns.len(), 1, "{id}");
            assert_eq!(f.burns[0].pos, [-3506., 3911.]);
            assert_eq!(f.burns[0].age, 5.);
        }
    }

    #[test]
    fn scorch_marks_are_bounded_and_clear_on_disconnect() {
        let mut f = Feedback::default();
        let mut s = State::default();
        let vehicle = catalog()
            .units
            .iter()
            .position(|u| u.id == "sdf_bastion_mbt")
            .unwrap();
        for id in 1..=100 {
            let mut event = strike(id, 0, Outcome::Destroyed);
            event.impact.as_mut().unwrap().unit.as_mut().unwrap().kind = vehicle;
            s.combat.push(event);
        }
        f.update(&s, 0, 0.1);
        assert_eq!(f.burns.len(), MAX_BURNS);
        assert_eq!(f.burns.back().unwrap().id, 100);
        assert_eq!(f.burns.back().unwrap().pos, [50., 80.]);
        f.disconnect();
        f.update(&s, 0, 0.1);
        assert!(f.burns.is_empty());
    }

    #[test]
    fn both_hits_render_once_with_one_warning_and_loss_replaces_it() {
        let mut f = Feedback::default();
        let mut s = State {
            tick: 60,
            combat: vec![
                strike(3, 58, Outcome::Glance),
                strike(4, 58, Outcome::Penetration),
            ],
            ..Default::default()
        };
        f.update(&s, 0, 0.01);
        assert_eq!(f.new.len(), 2);
        assert_eq!(f.alerts.len(), 1);
        assert!(!f.banner.unwrap().lost);
        f.update(&s, 0, 0.01);
        assert!(f.new.is_empty() && f.alerts.is_empty());
        s.combat.push(strike(7, 60, Outcome::Destroyed));
        f.update(&s, 0, 0.01);
        assert_eq!(f.new.len(), 1);
        assert!(f.banner.unwrap().lost);
        assert_eq!(f.active.len(), 3);
        f.update(&s, 0, 1.);
        assert!(f.active.is_empty());
    }

    #[test]
    fn commander_alarm_rearms_after_quiet_time_and_ignores_other_owners() {
        let mut f = Feedback::default();
        let mut s = State::default();
        for (i, second) in [1, 9, 12, 22].into_iter().enumerate() {
            s.tick = second * HZ;
            s.combat = vec![strike(i as u32 + 1, s.tick, Outcome::Penetration)];
            f.update(&s, 0, 1.);
            assert_eq!(f.alerts.len(), usize::from(i == 0 || i == 3));
        }
        s.combat = vec![strike(5, s.tick, Outcome::Destroyed)];
        f.update(&s, 1, 1.);
        assert!(f.alerts.is_empty());
        f.disconnect();
        f.update(&s, 0, 0.);
        assert!(f.new.is_empty() && f.active.is_empty() && f.banner.is_none());
    }

    #[test]
    fn sustained_fire_refreshes_position_and_lifetime_without_repeating_audio() {
        let mut f = Feedback::default();
        let mut s = State::default();
        for second in [1, 4, 7, 10, 13] {
            s.tick = second * HZ;
            let mut report = strike(second, s.tick, Outcome::Glance);
            let pos = [second as f32, 100.];
            report.impact.as_mut().unwrap().pos = pos;
            s.combat = vec![report];
            f.update(&s, 0, 3.);
            assert_eq!(f.alerts.len(), usize::from(second == 1));
            assert_eq!(f.banner.unwrap().pos, pos);
        }
        f.update(&s, 0, 4.);
        assert!(f.banner.is_none());
    }

    #[test]
    fn simultaneous_hits_and_loss_choose_one_identical_hud_and_audio_priority() {
        let mut f = Feedback::default();
        let mut s = State::default();
        for (id, outcome) in [
            (1, Outcome::Penetration),
            (2, Outcome::Destroyed),
            (3, Outcome::Glance),
        ] {
            let mut event = strike(id, 0, outcome);
            event.impact.as_mut().unwrap().unit.as_mut().unwrap().id = id;
            s.combat.push(event);
        }
        f.update(&s, 0, 0.);
        assert_eq!(f.banner.unwrap().unit, 2);
        assert_eq!(f.alerts.len(), 1);
        assert_eq!(f.alerts[0].unit, 2);
        f.update(&s, 0, 0.);
        assert!(f.alerts.is_empty());
    }

    #[test]
    fn lost_commander_survives_burst_limit_and_supersedes_damage() {
        let mut f = Feedback::default();
        let mut s = State {
            tick: 60,
            ..Default::default()
        };
        s.combat.push(strike(1, 1, Outcome::Destroyed));
        s.combat.push(strike(2, 59, Outcome::Glance));
        s.combat.push(strike(3, 60, Outcome::Destroyed));
        for id in 4..128 {
            s.combat.push(strike(id, 60, Outcome::Miss));
        }
        f.update(&s, 0, 0.);
        assert_eq!(f.alerts.len(), 1);
        assert!(f.alerts[0].lost);
        assert_eq!(f.active.len(), MAX_EFFECTS);
        assert_eq!(f.active.iter().filter(|e| e.destruction()).count(), 1);
        assert!(f.active.iter().all(|e| e.event.id != 1));
    }
}

#[test]
fn opening_horn_fires_once_and_non_commanders_get_attack_and_loss_alerts() {
    use isle_rules::{CombatUnit, Impact, Phase, State};
    let mut feedback = Feedback::default();
    let mut s = State::default();
    feedback.update(&s, 0, 0.);
    s.phase = Phase::Playing;
    feedback.update(&s, 0, 0.);
    assert!(feedback.horn && feedback.start_banner > 0.);
    feedback.update(&s, 0, 4.);
    assert!(!feedback.horn && feedback.start_banner == 0.);
    let kind = catalog()
        .units
        .iter()
        .position(|u| u.id == "sdf_trooper")
        .unwrap();
    for (id, outcome) in [(1, Outcome::Penetration), (2, Outcome::Destroyed)] {
        s.combat.push(CombatEvent {
            id,
            tick: 0,
            source: None,
            impact: Some(Impact {
                unit: Some(CombatUnit {
                    id: 1,
                    owner: 0,
                    pos: [0.; 2],
                    kind,
                    airborne: false,
                }),
                pos: [0.; 2],
                outcome,
            }),
        });
        feedback.update(&s, 0, 0.);
        let alert = feedback.banner.unwrap();
        assert!(!alert.commander);
        assert_eq!(alert.lost, id == 2);
    }
}

//! Sample the public board and visible models each second and on captures or
//! losses. Preserve the seat's filtered combat reports at their original ticks.
use super::*;
use isle_rules::{CombatEvent, Control, Outcome, Relay, SoldierPose};

pub(crate) const SEEK_SECONDS: i32 = 10;

pub(super) struct Frame {
    tick: u32,
    phase: Phase,
    scores: [u32; 2],
    kills: [u32; 2],
    winner: Option<usize>,
    zones: Vec<Control>,
    buildings: Vec<f32>,
    building_damage: std::collections::BTreeMap<usize, [f32; 4]>,
    terrain: maps::Terrain,
    wrecks: Vec<isle_rules::Wreck>,
    defenses: Vec<isle_rules::Defense>,
    smoke: Vec<isle_rules::SmokeScreen>,
    canisters: Vec<isle_rules::SmokeCanister>,
    relay: Option<Relay>,
    zone_shift: i8,
    models: Vec<Model>,
    // Only squads in cover need extra positions. Keep the common model small.
    shelter: std::collections::BTreeMap<u32, Box<[SoldierPose]>>,
    command_carriers: Vec<u32>,
    interrupted: bool,
}

struct Model {
    id: u32,
    team: u8,
    owner: u8,
    kind: u16,
    vanguard_supply: bool,
    pos: Point,
    heading: f32,
    turret: Option<f32>,
    hp: f32,
    kills: u32,
    points_destroyed: u32,
    promotion_points: u32,
    veterancy: u32,
    morale: f32,
    building: Option<u16>,
    tow: Option<u32>,
    routing: bool,
    dug_in: bool,
    landing: u32,
    flares_spent: bool,
    visible_until: u32,
    drive: field::Drive,
}

// Share the live badge rule with replay. Keep only the visible carrier IDs,
// never a second model or a passenger manifest.
fn command_carriers(s: &State) -> Vec<u32> {
    s.units
        .iter()
        .filter_map(|u| {
            let carrier = u.mounted?;
            (u.alive() && catalog().units[u.kind].commander).then_some(carrier)
        })
        .collect()
}

impl Frame {
    fn record(s: &State, owner: usize) -> Self {
        let models = s
            .units
            .iter()
            .filter(|u| u.alive() && (u.mounted.is_none() || u.hitched()))
            .map(|u| Model {
                id: u.id,
                team: u.team as u8,
                owner: u.owner as u8,
                kind: u.kind as u16,
                vanguard_supply: u.vanguard_supply,
                pos: u.pos,
                heading: u.heading,
                turret: u
                    .weapons
                    .first()
                    .filter(|_| {
                        catalog().units[u.kind]
                            .weapons
                            .first()
                            .is_some_and(|w| w.turret)
                    })
                    .map(|w| w.bearing.unwrap_or(u.heading)),
                hp: u.hp,
                kills: u.kills,
                points_destroyed: u.points_destroyed,
                promotion_points: u.promotion_points,
                veterancy: u.veterancy,
                morale: if u.owner == owner {
                    u.morale
                } else {
                    Unit::MAX_MORALE
                },
                building: u.building.map(|i| i as u16),
                tow: u.mounted,
                routing: u.routing,
                dug_in: u.dug_in,
                landing: u.landing_ticks,
                flares_spent: u.flares_spent,
                visible_until: u32::MAX,
                drive: default(),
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
            building_damage: s.building_damage.clone(),
            terrain: s.terrain.clone(),
            wrecks: s.wrecks.clone(),
            defenses: s.defenses.clone(),
            smoke: s.smoke.clone(),
            canisters: s.canisters.clone(),
            relay: s.relay.clone(),
            zone_shift: s.zone_shift,
            models,
            shelter: s
                .units
                .iter()
                .filter(|u| u.present() && !u.shelter.is_empty())
                .map(|u| (u.id, Box::from(u.shelter.as_slice())))
                .collect(),
            command_carriers: command_carriers(s),
            interrupted: false,
        }
    }
    // Contact can disappear and return inside a one-second sample interval.
    // Remember the first loss, never a position after it disappeared.
    fn observe(&mut self, s: &State) {
        let mut units = s.units.iter().peekable();
        for model in &mut self.models {
            if model.visible_until != u32::MAX {
                continue;
            }
            while units.next_if(|u| u.id < model.id).is_some() {}
            if !units
                .peek()
                .is_some_and(|u| u.id == model.id && (u.present() || u.hitched()))
            {
                model.visible_until = s.tick;
            }
        }
    }

    fn project_board(&self, s: &mut State) {
        s.phase = self.phase;
        s.scores = self.scores;
        s.kills = self.kills;
        s.winner = self.winner;
        s.zones.clone_from(&self.zones);
        s.buildings.clone_from(&self.buildings);
        s.building_damage.clone_from(&self.building_damage);
        s.terrain.clone_from(&self.terrain);
        s.wrecks.clone_from(&self.wrecks);
        s.defenses.clone_from(&self.defenses);
        s.smoke.clone_from(&self.smoke);
        s.canisters.clone_from(&self.canisters);
        s.relay.clone_from(&self.relay);
        s.zone_shift = self.zone_shift;
    }

    fn poses(&self, id: u32) -> &[SoldierPose] {
        self.shelter.get(&id).map_or(&[], Box::as_ref)
    }

    // Network samples allow a little jitter, never a long gap.
    fn motion(&self, next: Option<&Frame>, state: &State, out: &mut Vec<Motion>) {
        out.clear();
        let Some(next) = next else { return };
        let span = next.tick.saturating_sub(self.tick);
        if self.interrupted || !(1..=HZ + HZ / 4).contains(&span) {
            return;
        }
        let map = state.map();
        let mut right = next.models.iter().enumerate().peekable();
        for a in &self.models {
            while right.next_if(|(_, m)| m.id < a.id).is_some() {}
            let Some(&(index, b)) = right.peek().filter(|(_, m)| {
                m.id == a.id
                    && m.kind == a.kind
                    && m.owner == a.owner
                    && m.team == a.team
                    && m.building == a.building
                    && m.tow == a.tow
                    && a.visible_until == u32::MAX
            }) else {
                out.push(Motion::default());
                continue;
            };
            let mover = a
                .tow
                .and_then(|id| self.models.binary_search_by_key(&id, |m| m.id).ok())
                .map_or(a, |i| &self.models[i]);
            let kind = &catalog().units[mover.kind as usize];
            let delta = Vec2::from(b.pos) - Vec2::from(a.pos);
            let limit = kind.field_mps().max(kind.road_mps()) * span as f32 / HZ as f32 * 1.5 + 2.;
            if delta.length_squared() > limit * limit
                || (a.pos != b.pos && !kind.can_fly() && !map.segment_open(a.pos, b.pos))
            {
                out.push(Motion::default());
                continue;
            }
            use std::f32::consts::{PI, TAU};
            let turn = (b.heading - a.heading + PI).rem_euclid(TAU) - PI;
            out.push(Motion {
                next: Some(index),
                delta,
                travel: delta.dot(Vec2::from_angle(a.heading + turn * 0.5)),
                turn,
                turret_turn: (b.turret.unwrap_or(b.heading) - a.turret.unwrap_or(a.heading) + PI)
                    .rem_euclid(TAU)
                    - PI,
                landing: b.landing as f32 - a.landing as f32,
                shelter: self
                    .poses(a.id)
                    .iter()
                    .zip(next.poses(b.id))
                    .map(|(from, to)| {
                        let delta = Vec2::from(to.pos) - Vec2::from(from.pos);
                        if delta.length_squared() <= limit * limit
                            && map.segment_open(from.pos, to.pos)
                        {
                            delta
                        } else {
                            Vec2::ZERO
                        }
                    })
                    .collect(),
            });
        }
    }

    fn project_models(&self, s: &mut State, motion: &[Motion], fraction: f32) {
        s.units.clear();
        let still = Motion::default();
        for (i, m) in self.models.iter().enumerate() {
            if m.visible_until <= s.tick {
                continue;
            }
            let step = motion.get(i).unwrap_or(&still);
            // Move feet between samples. Posture and protection change only
            // when they were actually recorded, just like health and morale.
            let mut shelter = self.poses(m.id).to_vec();
            for (pose, delta) in shelter.iter_mut().zip(&step.shelter) {
                pose.pos = (Vec2::from(pose.pos) + *delta * fraction).into();
            }
            // Only the displayed bearing is recorded, never a lock or target ID.
            let weapons = m
                .turret
                .map(|angle| isle_rules::WeaponState {
                    bearing: Some(angle + step.turret_turn * fraction),
                    ..default()
                })
                .into_iter()
                .collect();
            s.units.push(Unit {
                id: m.id,
                team: m.team as usize,
                owner: m.owner as usize,
                kind: m.kind as usize,
                vanguard_supply: m.vanguard_supply,
                pos: (Vec2::from(m.pos) + step.delta * fraction).into(),
                shelter,
                heading: m.heading + step.turn * fraction,
                weapons,
                landing_ticks: (m.landing as f32 + step.landing * fraction).round() as u32,
                flares_spent: m.flares_spent,
                hp: m.hp,
                kills: m.kills,
                points_destroyed: m.points_destroyed,
                promotion_points: m.promotion_points,
                veterancy: m.veterancy,
                morale: m.morale,
                building: m.building.map(usize::from),
                mounted: m.tow,
                routing: m.routing,
                dug_in: m.dug_in,
                ..Default::default()
            });
        }
    }
}

#[derive(Default)]
struct Motion {
    next: Option<usize>,
    shelter: Box<[Vec2]>,
    delta: Vec2,
    travel: f32,
    turn: f32,
    turret_turn: f32,
    landing: f32,
}

impl Motion {
    fn drive(&self, from: &Model, seconds: f32, fraction: f32) -> field::Drive {
        from.drive.recorded(
            from.kind as usize,
            self.delta * fraction,
            self.travel * fraction,
            self.turn * fraction,
            seconds * fraction,
            from.heading + self.turn * fraction,
        )
    }
}

#[derive(Clone, Copy)]
pub(super) struct Moment {
    pub tick: u32,
    pos: Point,
}

fn observed_position(event: &CombatEvent) -> Option<Point> {
    event
        .impact
        .map(|hit| hit.pos)
        .or_else(|| event.source.map(|shot| shot.unit.pos))
}

pub(super) fn track(size: Vec2) -> Rect {
    Rect::from_center_size(vec2(size.x * 0.5, size.y - 90.), vec2(666., 24.))
}

struct FlightSample {
    tick: u32,
    flares: Vec<isle_rules::FlareBurst>,
    shells: Vec<isle_rules::ShellTrace>,
    guidance: Vec<(u32, Point)>,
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
    playhead: f64,
    observed_tick: Option<u32>,
    motion: Vec<Motion>,
    reports: Vec<CombatEvent>,
    losses: Vec<(u32, feedback::Burn)>,
    // Only store intervals with sightings and the first clear sample after each.
    flight_samples: Vec<FlightSample>,
    pub craters: field::Craters,
    last_report: u32,
    pub flags: Vec<Moment>,
    pub fights: Vec<Moment>,
    pub kills: Vec<Moment>,
    last_jump: Option<(Action, usize)>,
    pub seek_id: u32,
    recorded: bool,
}

impl History {
    fn observe_reports(&mut self, s: &State, resumed: bool, previous: &feedback::Feedback) {
        // Snapshots overlap. Rejoining starts at the live edge and cannot
        // reconstruct the missing portion of a disconnected guest's tape.
        if !s.shells.is_empty()
            || !s.flares.is_empty()
            || !s.guidance.is_empty()
            || self.flight_samples.last().is_some_and(|sample| {
                !sample.shells.is_empty()
                    || !sample.guidance.is_empty()
                    || !sample.flares.is_empty()
            })
        {
            self.flight_samples.push(FlightSample {
                tick: s.tick,
                flares: s.flares.clone(),
                shells: s.shells.clone(),
                guidance: s.guidance.clone(),
            });
        }
        let start = self.frames.first().map_or(s.tick, |f| f.tick);
        for &report in &s.combat {
            if report.id <= self.last_report || report.tick > s.tick {
                continue;
            }
            self.last_report = report.id;
            if resumed || report.tick < start {
                continue;
            }
            let Some(pos) = observed_position(&report) else {
                continue;
            };
            let moment = Moment {
                tick: report.tick,
                pos,
            };
            // A new exchange starts after a lull or on a different front.
            if !self
                .reports
                .iter()
                .rev()
                .take_while(|e| report.tick.saturating_sub(e.tick) < 8 * HZ)
                .filter_map(observed_position)
                .any(|p| Vec2::from(p).distance_squared(pos.into()) < 2500. * 2500.)
            {
                self.fights.push(moment);
            }
            if report
                .impact
                .is_some_and(|hit| hit.unit.is_some() && hit.outcome == Outcome::Destroyed)
            {
                self.kills.push(moment);
            }
            self.craters.observe(s, report);
            if let Some(burn) = previous.loss(report, &s.falls) {
                self.losses.push((report.tick, burn));
            }
            self.reports.push(report);
        }
    }

    fn push(&mut self, state: &State, owner: usize) {
        if let Some(last) = self.frames.last() {
            for (zone, (old, new)) in last.zones.iter().zip(&state.zones).enumerate() {
                if old.owner != new.owner {
                    self.flags.push(Moment {
                        tick: state.tick,
                        pos: state.map().zones[zone].pos,
                    });
                }
            }
        }
        let mut frame = Frame::record(state, owner);
        if let Some(last) = self.frames.last() {
            // Carry the pose through valid stops, never across a lost contact.
            last.motion(Some(&frame), state, &mut self.motion);
            let span = frame.tick.saturating_sub(last.tick) as f32 / HZ as f32;
            for (model, step) in last.models.iter().zip(&self.motion) {
                if let Some(i) = step.next {
                    frame.models[i].drive = step.drive(model, span, 1.);
                }
            }
        }
        self.frames.push(frame);
    }

    fn start_tick(&self) -> u32 {
        self.frames.first().map_or(0, |f| f.tick)
    }
    fn last_tick(&self) -> u32 {
        self.frames.last().map_or(0, |f| f.tick)
    }
    pub(super) fn duration_ticks(&self) -> u32 {
        self.last_tick().saturating_sub(self.start_tick())
    }
    pub(super) fn elapsed_ticks(&self) -> u32 {
        (self.playhead as u32).saturating_sub(self.start_tick())
    }
    pub(super) fn seconds(&self) -> f32 {
        ((self.playhead - self.start_tick() as f64) / HZ as f64) as f32
    }
    pub(super) fn travel(&self, id: u32) -> Option<Vec2> {
        let frame = &self.frames[self.cursor?];
        let index = frame.models.binary_search_by_key(&id, |m| m.id).ok()?;
        Some(self.motion.get(index)?.delta)
    }
    /// The same visible, traversable segment used for the displayed model.
    /// Returns the drive pose, speed fraction and yaw in radians per second.
    pub(super) fn model_motion(&self, id: u32) -> Option<(field::Drive, f32, f32)> {
        let i = self.cursor?;
        let frame = &self.frames[i];
        let j = frame.models.binary_search_by_key(&id, |m| m.id).ok()?;
        let model = &frame.models[j];
        let Some(step) = self.motion.get(j) else {
            return Some((model.drive, 0., 0.));
        };
        let ticks = self.frames[i + 1].tick - frame.tick;
        let fraction = ((self.playhead - frame.tick as f64) / ticks as f64) as f32;
        let seconds = ticks as f32 / HZ as f32;
        let speed = step.delta.length().copysign(step.travel) / seconds;
        Some((
            step.drive(model, seconds, fraction),
            speed / catalog().units[model.kind as usize].field_mps().max(1.),
            step.turn / seconds,
        ))
    }
    pub(super) fn fraction(&self, tick: u32) -> f32 {
        tick.saturating_sub(self.start_tick()) as f32 / self.duration_ticks().max(1) as f32
    }
    pub(super) fn scrub_offset(&self, bar: Rect, x: f32) -> u32 {
        let fraction = ((x - bar.min.x) / bar.width()).clamp(0., 1.) as f64;
        (fraction * self.duration_ticks() as f64).round() as u32
    }
    pub(super) fn next_event(&self, action: Action) -> Option<(usize, Moment)> {
        let moments = match action {
            Action::NextFight => &self.fights,
            Action::NextKill => &self.kills,
            Action::NextFlag => &self.flags,
            _ => return None,
        };
        let index = if let Some((last, i)) = self.last_jump
            && last == action
            && self.playhead == moments[i].tick as f64
        {
            // While paused, allow stepping through simultaneous changes.
            i + 1
        } else {
            moments.partition_point(|e| e.tick as f64 <= self.playhead)
        };
        moments
            .get(index)
            .copied()
            .filter(|e| e.tick <= self.last_tick())
            .map(|e| (index, e))
    }
    pub(super) fn at_end(&self) -> bool {
        self.cursor.is_some_and(|i| i + 1 == self.frames.len())
    }

    fn show(&mut self, state: &State, target: f64, restart: bool) {
        if self.frames.is_empty() {
            return;
        }
        self.playhead = target.clamp(self.start_tick() as f64, self.last_tick() as f64);
        // f32 frame deltas can leave an exact sample a few nanoseconds
        // short at 50 Hz, delaying every discrete change by a full frame.
        if (self.playhead - self.playhead.round()).abs() < 0.00001 {
            self.playhead = self.playhead.round();
        }
        // The final result can share a tick with the last live sample.
        // Keep the opening board available even for an immediate forfeit.
        let i = if restart {
            0
        } else {
            self.frames
                .partition_point(|f| f.tick as f64 <= self.playhead)
                .saturating_sub(1)
        };
        let active = self.active.get_or_insert_with(|| State {
            map_id: state.map_id,
            round: state.round,
            view_team: state.view_team,
            credits: [0; 2],
            remaining: Default::default(),
            ..Default::default()
        });
        let frame = &self.frames[i];
        let next = self.frames.get(i + 1);
        if self.cursor != Some(i) {
            frame.project_board(active);
            frame.motion(next, state, &mut self.motion);
            self.cursor = Some(i);
        }
        active.tick = self.playhead as u32;
        active.combat.clear();
        active.shells.clear();
        active.flares.clear();
        active.guidance.clear();
        // Never interpolate through fog or across a lost connection.
        let end = self
            .flight_samples
            .partition_point(|sample| sample.tick <= active.tick);
        if let Some(sample) = self.flight_samples[..end].last()
            && active.tick - sample.tick < isle_rules::COMBAT_WINDOW
        {
            active.shells.extend_from_slice(&sample.shells);
            active.flares.extend_from_slice(&sample.flares);
            active.guidance.extend_from_slice(&sample.guidance);
        }
        let fraction = next.map_or(0., |f| {
            ((self.playhead - frame.tick as f64) / f.tick.saturating_sub(frame.tick).max(1) as f64)
                as f32
        });
        frame.project_models(active, &self.motion, fraction);
    }
}

impl Game {
    pub(super) fn command_carriers(&self) -> std::borrow::Cow<'_, [u32]> {
        if let Some(frame) = self.history.cursor.and_then(|i| self.history.frames.get(i)) {
            std::borrow::Cow::Borrowed(&frame.command_carriers)
        } else {
            std::borrow::Cow::Owned(command_carriers(self.state()))
        }
    }

    fn jump_replay(&mut self, tick: f64, restart: bool) {
        self.history.show(&self.view.state, tick, restart);
        self.history.last_jump = None;
        self.history.seek_id = self.history.seek_id.wrapping_add(1);
        self.displayed.clear();
        self.travel.clear();
        self.feedback = Default::default();
        self.feedback
            .restore_burns(&self.history.losses, self.history.playhead);
        self.sight = None;
        if self.history.at_end() {
            self.paused = true;
        }
    }

    pub(super) fn restart_replay(&mut self) {
        self.paused = false;
        self.jump_replay(self.history.start_tick() as f64, true);
    }

    pub(super) fn skip_replay(&mut self, seconds: i32) {
        if self.history.cursor.is_some() {
            self.jump_replay(self.history.playhead + seconds as f64 * HZ as f64, false);
        }
    }

    pub(super) fn scrub_replay(&mut self, x: f32) {
        let offset = self.history.scrub_offset(track(self.size), x);
        let tick = (self.history.start_tick() + offset) as f64;
        let paused = self.paused;
        if self.history.cursor.is_some() && self.history.playhead != tick {
            self.jump_replay(tick, false);
        }
        // While dragging, reaching the last frame is a preview. Only
        // commit the end pause on release, even without further motion.
        self.paused = paused || (!self.scrubbing() && self.history.at_end());
    }

    fn scrubbing(&self) -> bool {
        self.gestures
            .ui_press
            .is_some_and(|t| t.action == Action::Scrub)
    }

    pub(super) fn next_replay_event(&mut self, action: Action) {
        if self.history.cursor.is_some()
            && let Some((i, event)) = self.history.next_event(action)
        {
            // Show the selected moment silently, never the shots leading
            // up to it. Ordinary playback resumes after this tick.
            self.jump_replay(event.tick as f64, false);
            self.history.last_jump = Some((action, i));
            let reports = &self.history.reports;
            let start = reports.partition_point(|e| e.tick < event.tick);
            let end = reports.partition_point(|e| e.tick <= event.tick);
            self.feedback.playback(&reports[start..end], 0., false);
            self.feedback
                .restore_burns(&self.history.losses, self.history.playhead);
            self.perform(Action::Focus(event.pos));
        }
    }

    pub(super) fn history(&mut self, dt: f32) {
        if !self.field_open() {
            return;
        }
        if self.history.cursor.is_some() {
            if self.view.connected && self.view.state.phase == Phase::Playing {
                // A disconnected guest rejoined a live game.
                self.perform(Action::EndReplay);
                if let Some(frame) = self.history.frames.last_mut() {
                    frame.interrupted = true;
                }
            } else {
                self.feedback.new.clear();
                if !self.paused
                    && !self.confirm
                    && !self.options
                    && self.guide.is_none()
                    && !self.scrubbing()
                {
                    let previous = self.history.playhead;
                    let target = previous + dt as f64 * self.speed as f64 * HZ as f64;
                    self.history.show(&self.view.state, target, false);
                    let h = &mut self.history;
                    if let Some(active) = &mut h.active {
                        let start = h.reports.partition_point(|e| e.tick as f64 <= previous);
                        let end = h.reports.partition_point(|e| e.tick <= active.tick);
                        active.combat.extend_from_slice(&h.reports[start..end]);
                        let elapsed = (h.playhead - previous) as f32 / HZ as f32;
                        self.feedback.playback(&active.combat, elapsed, true);
                        if active
                            .combat
                            .iter()
                            .any(|e| e.impact.is_some_and(|h| h.outcome == Outcome::Destroyed))
                        {
                            self.feedback.restore_burns(&h.losses, h.playhead);
                        }
                        self.feedback.sync_shots(active);
                    }
                    self.paused = self.history.at_end();
                }
                return;
            }
        }
        let team = self.team();
        let s = &self.view.state;
        let h = &mut self.history;
        let resumed = self.view.connected && h.frames.last().is_some_and(|frame| frame.interrupted);
        if (resumed || h.observed_tick != Some(s.tick)) && !h.recorded {
            if s.phase != Phase::Lobby && self.view.connected {
                h.observe_reports(s, resumed, &self.feedback);
            }
            if let Some(frame) = h.frames.last_mut() {
                frame.observe(s);
            }
            h.observed_tick = Some(s.tick);
        }
        if !self.view.connected
            && let Some(frame) = h.frames.last_mut()
        {
            frame.interrupted = true;
        }
        if s.phase == Phase::Playing {
            if h.first_contest.is_none() && s.zones.iter().any(|z| z.contested) {
                h.first_contest = Some(s.tick / HZ);
            }
            if resumed
                || h.frames.last().is_none_or(|f| {
                    s.tick.saturating_sub(f.tick) >= HZ
                        || f.kills != s.kills
                        || f.zone_shift != s.zone_shift
                        || f.terrain != s.terrain
                        || f.wrecks != s.wrecks
                        || f.zones
                            .iter()
                            .zip(&s.zones)
                            .any(|(a, b)| a.owner != b.owner)
                })
            {
                h.push(s, team);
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
            self.airwing = false;
            self.selected_planes.clear();

            self.buying = None;
            h.recorded = true;
            if !cfg!(test)
                && !(cfg!(feature = "playtest") && std::env::var_os("ISLE_SCENE").is_some())
            {
                self.armoury
                    .record(&s.decks[team], s.winner.map(|winner| winner == team));
            }
            h.push(s, team);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    fn tape(ticks: &[u32]) -> Game {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        for &tick in ticks {
            g.view.state.tick = tick;
            g.history(0.);
        }
        g.view.connected = false;
        g.perform(Action::Replay);
        g
    }

    #[test]
    fn replay_seeks_restore_only_the_walls_hit_so_far() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        g.history(0.);
        for (tick, side) in [(HZ, 1), (2 * HZ, 3)] {
            g.view.state.tick = tick;
            g.view.state.buildings[0] -= 64.;
            g.view.state.building_damage.entry(0).or_default()[side] = 64.;
            g.history(0.);
        }
        g.view.connected = false;
        g.perform(Action::Replay);
        for (tick, walls) in [
            (2 * HZ, Some([0., 64., 0., 64.])),
            (HZ, Some([0., 64., 0., 0.])),
            (0, None),
            (2 * HZ, Some([0., 64., 0., 64.])),
        ] {
            g.jump_replay(tick.into(), false);
            assert_eq!(g.state().building_damage.get(&0).copied(), walls);
        }
    }

    #[test]
    fn terrain_destruction_is_recorded_on_the_impact_frame() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        let p = [-8600., -200.];
        g.history(0.);
        for (tick, radius) in [(3, 8.), (7, 12.)] {
            g.view.state.tick = tick;
            g.view.state.terrain = vec![maps::Crater { pos: p, radius }].into();
            g.history(0.);
        }
        g.view.connected = false;
        g.perform(Action::Replay);
        for (tick, radius) in [(7., 12.), (5., 8.), (0., 0.)] {
            g.jump_replay(tick, false);
            assert_eq!(
                g.state().terrain.craters().first().map_or(0., |c| c.radius),
                radius
            );
        }
    }

    #[test]
    fn replay_tracks_every_simultaneous_flag_and_transient_recapture() {
        let mut g = crossing();
        let capture = g.view.state.tick + 5;
        g.view.state.tick = capture;
        g.view.state.zones[0].owner = Some(0);
        g.view.state.zones[1].owner = Some(1);
        g.history(0.);
        g.view.state.tick += 10;
        g.view.state.zones[0].owner = Some(1);
        g.history(0.);
        last_sample(&mut g, 2 * HZ, -8040.);
        assert_eq!(g.history.flags.len(), 3);
        g.paused = true;
        for (zone, tick) in [(0, capture), (1, capture), (0, capture + 10)] {
            g.perform(Action::NextFlag);
            assert_eq!(g.state().tick, tick);
            assert!(
                g.project(g.map().zones[zone].pos)
                    .distance(g.field_rect().center())
                    < 2.
            );
        }
        assert!(g.history.next_event(Action::NextFlag).is_none());
    }

    #[test]
    fn replay_only_shows_the_recorded_interval_of_a_passing_shell() {
        let mut g = crossing();
        let sighting = isle_rules::ShellTrace {
            kind: isle_rules::ShellKind::Rocket,
            position: [0., 180., 0.],
            direction: [1., 0., 0.],
        };
        g.view.state.tick += HZ / 4;
        g.view.state.shells.push(sighting);
        let burst = isle_rules::FlareBurst {
            tick: g.view.state.tick,
            origin: [0., 0.],
            heading: 0.,
            kind: catalog().units.iter().position(|u| u.can_fly()).unwrap(),
        };
        g.view.state.flares.push(burst);
        g.view.state.guidance.push((7, [25., 100.]));
        g.history(0.);
        g.view.state.tick += 3;
        g.view.state.shells.clear();
        g.view.state.flares.clear();
        g.view.state.guidance.clear();
        g.history(0.);
        last_sample(&mut g, 2 * HZ, -8040.);
        assert!(g.state().shells.is_empty());
        g.history(0.25);
        assert_eq!(g.state().shells, [sighting]);
        assert_eq!(g.state().flares, [burst]);
        assert_eq!(g.state().guidance, [(7, [25., 100.])]);
        g.history(0.05);
        assert!(g.state().shells.is_empty());
        assert!(g.state().guidance.is_empty());
        assert!(g.state().flares.is_empty());
        assert!(g.feedback.new.is_empty());
    }

    #[test]
    fn an_observed_shootdown_keeps_its_flight_path_through_a_replay_seek() {
        use isle_rules::{AircraftFall, CombatUnit, Impact};
        let mut g = crossing();
        let s = &mut g.view.state;
        s.tick += HZ / 2;
        let fall = AircraftFall::new(23, s.tick, [-8037., 0.], [76., 12.], 42.);
        s.falls.push(fall);
        s.combat.push(CombatEvent {
            id: 31,
            tick: s.tick,
            source: None,
            impact: Some(Impact {
                pos: fall.origin,
                unit: Some(CombatUnit {
                    id: fall.id,
                    kind: catalog().units.iter().position(|u| u.helicopter).unwrap(),
                    owner: 1,
                    pos: fall.origin,
                    airborne: true,
                }),
                outcome: Outcome::Destroyed,
            }),
        });
        g.history(0.);
        g.view.state.falls.clear();
        g.view.state.combat.clear();
        g.view.state.tick = fall.landing + 30 * HZ;
        g.history(0.);
        g.view.connected = false;
        g.perform(Action::Replay);
        for tick in [fall.landing + 12 * HZ, fall.start + HZ / 2, fall.landing] {
            g.jump_replay(tick.into(), false);
            assert!(g.feedback.new.is_empty());
            assert_eq!(g.feedback.burns.len(), 1);
            let burn = g.feedback.burns[0];
            assert_eq!(burn.fall, Some(fall));
            assert_eq!(burn.age, (tick - fall.start) as f32 / HZ as f32);
        }
    }

    #[test]
    fn a_scouted_wreck_appears_on_discovery_and_survives_replay_seeks() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        g.history(0.);
        let wreck = isle_rules::Wreck {
            id: 17,
            pos: [-8600., -200.],
            tick: 1,
            ..default()
        };
        g.view.state.tick = 60 * HZ;
        g.history(0.);
        let discovery = g.view.state.tick + 3;
        g.view.state.tick = discovery;
        g.view.state.wrecks.push(wreck);
        g.history(0.);
        let damaged = isle_rules::Wreck { hp: 12., ..wreck };
        g.view.state.tick += 4;
        g.view.state.wrecks[0] = damaged;
        g.history(0.);
        let replacement = isle_rules::Wreck { id: 18, ..wreck };
        g.view.state.tick += 4;
        g.view.state.wrecks[0] = replacement;
        g.history(0.);
        g.view.state.tick += 120 * HZ;
        g.history(0.);
        g.view.connected = false;
        g.perform(Action::Replay);
        for (tick, expected) in [
            (discovery + 100 * HZ, Some(&replacement)),
            (discovery - 1, None),
            (discovery, Some(&wreck)),
            (discovery + 4, Some(&damaged)),
            (discovery + 8, Some(&replacement)),
        ] {
            g.jump_replay(tick.into(), false);
            assert_eq!(g.state().wrecks.first(), expected);
            assert!(g.feedback.burns.is_empty() && g.feedback.new.is_empty());
        }
    }

    #[test]
    fn replay_wrecks_recover_only_the_observed_pose_and_never_sound_on_seek() {
        use isle_rules::{CombatUnit, Impact};
        let mut g = crossing();
        g.feedback.update(&g.view.state, 0, 0.);
        let s = &mut g.view.state;
        let unit = s.units.pop().unwrap();
        s.tick += HZ / 2;
        let tick = s.tick;
        s.combat.push(CombatEvent {
            id: 31,
            tick,
            source: None,
            impact: Some(Impact {
                pos: [-8037., 0.],
                unit: Some(CombatUnit::from(&unit)),
                outcome: Outcome::Destroyed,
            }),
        });
        g.history(0.);
        g.view.state.combat.clear();
        g.view.state.tick += 48 * HZ;
        g.history(0.);
        g.view.connected = false;
        g.perform(Action::Replay);
        for seconds in [5., 0., 45., -0.25, 7.] {
            g.jump_replay(f64::from(tick) + seconds * f64::from(HZ), false);
            assert!(g.feedback.new.is_empty() && g.feedback.alerts.is_empty());
            if (0.0..45.).contains(&seconds) {
                assert_eq!(g.feedback.burns.len(), 1);
                let wreck = g.feedback.burns[0];
                assert_eq!(wreck.pos, [-8037., 0.]);
                assert_eq!(wreck.pose.heading, unit.heading);
                assert_eq!(wreck.age, seconds as f32);
            } else {
                assert!(g.feedback.burns.is_empty());
            }
        }
    }

    #[test]
    fn replay_presents_filtered_hits_once_and_seeks_silently() {
        use isle_rules::{CombatEvent, CombatUnit, Impact, Outcome};
        let mut g = crossing();
        g.view.state.units[0].pos = [-3200., 0.];
        let seen = CombatEvent {
            id: 7,
            tick: g.view.state.tick + HZ / 4,
            source: None,
            impact: Some(Impact {
                pos: g.view.state.units[0].pos,
                unit: Some(CombatUnit::from(&g.view.state.units[0])),
                outcome: Outcome::Destroyed,
            }),
        };
        g.view.state.tick = seen.tick;
        g.view.state.combat.push(seen);
        g.history(0.);
        g.view.state.tick += 1;
        g.history(0.);
        g.view.state.combat.clear();
        last_sample(&mut g, 2 * HZ, -8040.);
        g.history(0.2);
        assert!(g.feedback.active.is_empty());
        g.history(0.05);
        assert_eq!(g.feedback.new, [seen]);
        assert_eq!(g.feedback.active.len(), 1);
        assert!(g.feedback.active[0].event.source.is_none());
        g.history(0.05);
        assert!(g.feedback.new.is_empty());
        assert_eq!(g.feedback.active.len(), 1);
        g.perform(Action::Seek(-10));
        assert!(g.feedback.new.is_empty() && g.feedback.active.is_empty());
        g.perform(Action::Seek(10));
        assert!(g.feedback.new.is_empty() && g.feedback.active.is_empty());
        g.perform(Action::Pause);
        g.speed = 8;
        g.history(1. / 15.);
        assert_eq!(
            g.feedback.new,
            [seen],
            "fast playback can cross a live packet's expiry window"
        );
        g.perform(Action::Seek(-10));
        for action in [Action::NextFight, Action::NextKill] {
            g.perform(action);
            assert_eq!(g.state().tick, seen.tick);
            assert!(g.history.next_event(action).is_none());
            assert!(g.feedback.new.is_empty() && g.feedback.active.len() == 1);
            assert!(
                g.project(seen.impact.unwrap().pos)
                    .distance(g.field_rect().center())
                    < 2.
            );
            g.history(1. / 60.);
            assert!(g.feedback.new.is_empty() && g.feedback.active.len() == 1);
            g.perform(Action::Seek(-10));
        }
    }

    #[test]
    fn replay_seeks_and_scrubs_by_elapsed_ticks_not_sample_count() {
        let mut g = tape(&[0, HZ, 25 * HZ, 60 * HZ]);
        g.perform(Action::Seek(10));
        assert_eq!(g.state().tick, 10 * HZ);
        g.cursor = Some(g.size * 0.5);
        g.perform(Action::Scrub);
        assert_eq!(g.state().tick, 30 * HZ);
        g.perform(Action::Seek(-10));
        assert_eq!(g.state().tick, 20 * HZ);
        g.history(0.25);
        assert_eq!(g.state().tick, 21 * HZ);
    }

    fn crossing() -> Game {
        let mut g = Game::default();
        g.launch(Room::Practice);
        let s = &mut g.view.state;
        s.phase = Phase::Playing;
        s.tick = 2 * HZ;
        s.units = vec![Unit {
            id: 9,
            kind: catalog()
                .units
                .iter()
                .position(|k| k.id == "sdf_bastion_mbt")
                .unwrap(),
            owner: 1,
            team: 1,
            hp: 10.,
            pos: [-8040., 0.],
            heading: PI - 0.1,
            orders: vec![Command::Move([-8200., 0.])],
            ..default()
        }];
        g.history(0.);
        g
    }

    fn last_sample(g: &mut Game, span: u32, x: f32) {
        let s = &mut g.view.state;
        s.tick = 2 * HZ + span;
        s.units[0].pos[0] = x;
        s.units[0].hp = 5.;
        s.units[0].heading = -PI + 0.1;
        s.zones[0].owner = Some(1);
        s.kills = [1, 2];
        s.units[0].kills = 2;
        s.units[0].points_destroyed = 290;
        s.units[0].promotion_points = 12;
        s.units[0].veterancy = 1;
        g.history(0.);
        g.view.connected = false;
        g.perform(Action::Replay);
        g.speed = 1;
    }

    #[test]
    fn replay_interpolates_shelter_positions_and_steps_cover_on_the_sample() {
        use isle_rules::CoverKind;
        let mut s = State::default();
        let mut squad = Unit {
            id: 7,
            kind: catalog()
                .units
                .iter()
                .position(|u| u.id == "sdf_trooper")
                .unwrap(),
            hp: 10.,
            pos: [-8600., -200.],
            ..default()
        };
        let start = SoldierPose {
            pos: [-8601., -201.],
            cover: None,
            low: false,
        };
        squad.shelter = vec![start; squad.soldier_count()];
        s.units.push(squad);
        let mut h = History::default();
        h.push(&s, 0);
        s.tick = HZ;
        let end = SoldierPose {
            pos: [-8599., -201.],
            cover: Some(CoverKind::Wall),
            low: true,
        };
        s.units[0].shelter[0] = end;
        h.push(&s, 0);
        s.tick = 2 * HZ;
        s.units[0].shelter.clear();
        h.push(&s, 0);
        for (tick, expected) in [
            (HZ, Some(end)),
            (
                HZ / 2,
                Some(SoldierPose {
                    pos: [-8600., -201.],
                    ..start
                }),
            ),
            (2 * HZ, None),
            (0, Some(start)),
        ] {
            h.show(&s, tick.into(), false);
            assert_eq!(
                h.active.as_ref().unwrap().units[0].shelter.first(),
                expected.as_ref()
            );
        }
    }

    #[test]
    fn replay_preserves_both_supply_fittings_on_one_team() {
        let mut s = State::default();
        let kind = catalog()
            .units
            .iter()
            .position(|u| u.id == "support_truck")
            .unwrap();
        for id in 1..=2 {
            s.units.push(Unit {
                id,
                kind,
                hp: 8.,
                vanguard_supply: id == 2,
                ..default()
            });
        }
        Frame::record(&s, 0).project_models(&mut s, &[], 0.);
        assert_eq!(s.units.len(), 2);
        assert!(!s.units[0].vanguard_supply);
        assert!(s.units[1].vanguard_supply);
    }

    #[test]
    fn replay_keeps_the_trailing_gun_and_hides_passengers() {
        let mut s = State::default();
        let kind = |name| catalog().units.iter().position(|u| u.id == name).unwrap();
        s.units = vec![
            Unit {
                id: 1,
                kind: kind("sdf_transport_truck"),
                hp: 8.,
                pos: [-2200., 0.],
                ..default()
            },
            Unit {
                id: 2,
                kind: kind("sdf_field_gun_bombast"),
                hp: 5.,
                pos: [-2210.5, 0.],
                mounted: Some(1),
                ..default()
            },
            Unit {
                id: 3,
                kind: kind("sdf_trooper"),
                hp: 5.,
                pos: [-2200., 0.],
                mounted: Some(1),
                ..default()
            },
        ];
        let mut start = Frame::record(&s, 0);
        s.tick += HZ;
        for u in &mut s.units {
            u.pos[0] += 25.;
        }
        start.observe(&s);
        let end = Frame::record(&s, 0);
        let mut moves = Vec::new();
        start.motion(Some(&end), &s, &mut moves);
        start.project_models(&mut s, &moves, 0.5);
        assert_eq!(s.units.len(), 2);
        assert!(s.units[1].hitched());
        assert_eq!(s.units[1].pos, [-2198., 0.]);
    }

    #[test]
    fn replay_badges_keep_only_the_recording_seats_known_status() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        let unit = |id, team, name: &str, mounted| Unit {
            id,
            team,
            owner: team,
            kind: catalog().units.iter().position(|k| k.id == name).unwrap(),
            hp: 8.,
            pos: [-8040. + 4. * id as f32, 0.],
            morale: 10.,
            orders: vec![Command::Move([-9000., 0.])],
            mounted,
            ..default()
        };
        let s = &mut g.view.state;
        s.phase = Phase::Playing;
        s.units = vec![
            unit(1, 0, "sdf_centurion_apc", None),
            unit(2, 0, "sdf_command_squad", Some(1)),
            unit(3, 1, "sdf_centurion_apc", None),
            unit(4, 1, "sdf_command_squad", Some(3)),
        ];
        for seat in 0..2 {
            let owned = 1 + 2 * seat as u32;
            let mut view = s.for_seat(seat);
            assert_eq!(view.units.len(), 3, "two vehicles and one known passenger");
            let frame = Frame::record(&view, seat);
            assert_eq!(frame.command_carriers, [owned]);
            frame.project_models(&mut view, &[], 0.);
            assert_eq!(view.units.len(), 2);
            for u in &view.units {
                assert!(u.mounted.is_none() && u.orders.is_empty());
                assert_eq!(u.suppressed(), u.id == owned);
            }
        }
    }

    #[test]
    fn replay_uses_metres_per_second_for_motion_and_corrections() {
        let mut g = crossing();
        let unit = &g.view.state.units[0];
        let speed = catalog().units[unit.kind].speed / 3.6;
        last_sample(&mut g, HZ, -8040. - speed * 0.5);
        let (_, fraction, _) = g.history.model_motion(9).unwrap();
        assert!((fraction - 0.5).abs() < 0.001, "{fraction}");

        let mut g = crossing();
        last_sample(&mut g, HZ, -8110.);
        g.history(0.5);
        assert_eq!(g.state().units[0].pos, [-8040., 0.]);
    }

    #[test]
    fn replay_sample_boundaries_agree_across_frame_rates() {
        for fps in [30, 50, 120, 144] {
            let mut g = crossing();
            last_sample(&mut g, HZ, -8060.);
            for _ in 0..fps / 2 {
                g.history(1. / fps as f32);
            }
            assert_eq!(g.history.elapsed_ticks(), HZ / 2, "{fps} Hz");
            assert_eq!(g.state().units[0].pos, [-8050., 0.]);
            assert_eq!(g.state().units[0].hp, 10.);
            for _ in 0..fps / 2 {
                g.history(1. / fps as f32);
            }
            assert!(g.history.at_end() && g.paused, "{fps} Hz");
            assert_eq!(g.state().units[0].hp, 5.);
        }
    }

    #[test]
    fn replay_blends_motion_across_the_angle_seam_without_early_damage_or_flag_changes() {
        let mut g = crossing();
        g.view.state.zone_shift = -1;
        last_sample(&mut g, HZ, -8060.);
        assert_eq!(g.history.duration_ticks(), HZ);
        g.history(0.5);
        let unit = &g.state().units[0];
        assert!((unit.pos[0] + 8050.).abs() < 0.01);
        assert!((unit.heading - PI).abs() < 0.001);
        assert_eq!(unit.hp, 10.);
        assert!(unit.orders.is_empty() && unit.path.is_empty());
        assert!(g.state().zones[0].owner.is_none());
        assert_eq!(g.state().kills, [0; 2]);
        assert_eq!(g.state().zone_shift, 0);
        assert_eq!((unit.kills, unit.points_destroyed), (0, 0));
        assert_eq!(g.history.elapsed_ticks(), HZ / 2);
        g.history(0.5);
        assert_eq!(g.state().zones[0].owner, Some(1));
        assert_eq!(g.state().units[0].hp, 5.);
        assert!(g.paused && g.history.at_end());
        let unit = &g.state().units[0];
        assert_eq!((unit.kills, unit.points_destroyed), (2, 290));
        assert_eq!(g.state().zone_shift, -1);
        assert_eq!(g.map().zones[5].pos[0], -500.);
        assert_eq!((unit.veterancy, unit.promotion_points), (1, 12));
        g.perform(Action::Pause);
        assert_eq!(g.state().tick, 2 * HZ);
        assert!(!g.paused);
    }

    #[test]
    fn replay_cannot_bridge_a_lost_contact_even_inside_one_sample_interval() {
        let mut g = crossing();
        let mut other = g.view.state.units.pop().unwrap();
        g.view.state.tick += HZ / 2;
        g.history(0.);
        other.pos = [-8058., 0.];
        g.view.state.units.push(other);
        last_sample(&mut g, HZ, -8060.);
        g.history(0.25);
        assert_eq!(g.state().units[0].pos, [-8040., 0.]);
        g.history(0.25);
        assert!(g.state().units.is_empty());
        g.history(0.5);
        assert_eq!(g.state().units[0].pos, [-8060., 0.]);
        g.displayed.insert(9, vec2(-8060., 0.));
        g.cursor = Some(g.size * 0.5);
        g.perform(Action::Scrub);
        assert!(g.state().units.is_empty() && g.displayed.is_empty());
        g.perform(Action::Seek(-10));
        assert_eq!(g.state().units[0].pos, [-8040., 0.]);
        assert_eq!(g.state().units[0].hp, 10.);
    }

    #[test]
    fn replay_refuses_teleports_replacements_and_missing_snapshots() {
        for (span, x, replacement) in [
            (HZ, -9400., false),
            (3 * HZ, -8060., false),
            (HZ, -8060., true),
        ] {
            let mut g = crossing();
            if replacement {
                g.view.state.units[0].id += 1;
            }
            last_sample(&mut g, span, x);
            g.history(0.5);
            let unit = &g.state().units[0];
            assert_eq!((unit.id, unit.pos), (9, [-8040., 0.]));
            assert_eq!(unit.heading, PI - 0.1);
        }
    }

    #[test]
    fn replay_handles_a_partial_terminal_interval_and_reconnects_cleanly() {
        let mut g = crossing();
        g.view.state.phase = Phase::Finished;
        g.view.state.tick += HZ / 4;
        g.history(0.);
        g.perform(Action::Replay);
        g.history(0.0625);
        assert!(g.paused && g.history.at_end());
        assert_eq!(g.state().phase, Phase::Finished);
        let mut g = tape(&[0, HZ, 2 * HZ]);
        g.displayed.insert(9, Vec2::ONE);
        g.view.connected = true;
        g.history(0.01);
        assert!(g.history.cursor.is_none() && g.history.active.is_none());
        assert!(g.displayed.is_empty());
        assert_eq!(g.speed, 1);
    }

    #[test]
    fn replay_objective_markers_focus_without_issuing_orders() {
        let mut g = crossing();
        let flag = g.map().zones[0].pos;
        let relay = g.map().zones[1].pos;
        g.view.state.relay = Some(Relay {
            pos: relay,
            ..default()
        });
        last_sample(&mut g, HZ, -8060.);
        g.perform(Action::Seek(10));
        for pos in [flag, relay] {
            g.perform(Action::ResetView);
            let items = hud::layout(&g);
            let marker = items
                .iter()
                .find(|i| i.action == Some(Action::Focus(pos)))
                .unwrap();
            let action = hud::hit(&g, marker.rect.center()).unwrap();
            assert!(action == Action::Focus(pos));
            g.perform(action);
            assert!(!g.can_order() && g.order_feedback.new.is_none());
            assert!(g.project(pos).distance(g.field_rect().center()) < 2.);
        }
    }

    #[test]
    fn replay_after_disconnect_dismisses_the_airwing() {
        let mut g = crossing();
        g.perform(Action::Airwing);
        assert!(g.airwing);
        g.view.connected = false;
        g.perform(Action::Replay);
        assert!(!g.airwing);
        assert!(
            hud::layout(&g)
                .iter()
                .any(|i| i.action == Some(Action::EndReplay))
        );
    }

    #[test]
    fn replay_reconnect_suppresses_the_snapshot_and_presents_the_next_hit_once() {
        use isle_rules::{CombatEvent, CombatUnit, Impact, Outcome};
        let mut g = tape(&[0, HZ]);
        g.room = Room::Guest;
        let team = g.team();
        let commander = CombatUnit {
            id: 3,
            owner: team,
            kind: catalog().units.iter().position(|k| k.commander).unwrap(),
            pos: [-8040., 0.],
            airborne: false,
        };
        let strike = |id, tick| CombatEvent {
            id,
            tick,
            source: None,
            impact: Some(Impact {
                pos: commander.pos,
                outcome: Outcome::Penetration,
                unit: Some(commander),
            }),
        };
        g.view.connected = true;
        g.view.state.combat = vec![strike(9, HZ - 1)];
        g.history(1. / 60.);
        assert!(g.history.cursor.is_none());
        g.feedback.update(&g.view.state, team, 0.);
        assert!(g.feedback.new.is_empty() && g.feedback.alerts.is_empty());
        g.view.state.tick += 1;
        g.view.state.combat.push(strike(10, HZ + 1));
        g.history(1. / 60.);
        assert_eq!(g.history.reports, [strike(10, HZ + 1)]);
        g.feedback.update(&g.view.state, team, 0.);
        assert_eq!(g.feedback.new.len(), 1);
        assert_eq!(g.feedback.new[0].id, 10);
        assert_eq!(g.feedback.alerts.len(), 1);
        g.feedback.update(&g.view.state, team, 0.);
        assert!(g.feedback.new.is_empty() && g.feedback.alerts.is_empty());
    }

    #[test]
    fn replay_flag_jump_and_bar_fit_both_window_shapes() {
        let mut g = crossing();
        last_sample(&mut g, 2 * HZ, -8060.);
        let mark = Moment {
            tick: 3 * HZ,
            pos: [-8050., 0.],
        };
        g.history.fights.push(mark);
        g.history.kills.push(mark);
        g.paused = true;
        for size in [vec2(1280., 720.), vec2(1265., 1545.)] {
            g.size = size;
            let items = hud::layout(&g);
            let buttons = [
                Action::Speed,
                Action::Seek(-10),
                Action::Pause,
                Action::Seek(10),
                Action::NextFight,
                Action::NextKill,
                Action::NextFlag,
                Action::EndReplay,
            ];
            let rects = buttons.map(|action| {
                items
                    .iter()
                    .find(|i| i.action == Some(action))
                    .unwrap()
                    .rect
            });
            assert!(rects.windows(2).all(|pair| pair[0].max.x < pair[1].min.x));
            assert!(rects.last().unwrap().max.x < hud::mini(&g).min.x);
            assert!(
                rects
                    .iter()
                    .all(|rect| rect.min.y > track(size).max.y && rect.max.y < size.y)
            );
        }
        g.perform(Action::NextFlag);
        assert!(g.history.at_end() && g.history.next_event(Action::NextFlag).is_none());
        assert_eq!(g.state().zones[0].owner, Some(1));
        assert!(
            g.project(g.map().zones[0].pos)
                .distance(g.field_rect().center())
                < 2.
        );
    }
}

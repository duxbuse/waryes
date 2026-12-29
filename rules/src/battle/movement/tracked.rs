//! A tracked vehicle can use part of a pivot to accelerate, and the
//! time-reversed manoeuvre to brake into its requested final facing.
use super::*;
use glam::Vec2;
use wheels::{Dynamics, Path, Segment};

fn gap(from: f32, to: f32) -> f32 {
    (to - from + PI).rem_euclid(2. * PI) - PI
}

/// Measured from the stationary end, even for a braking turn.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
struct Roll {
    ticks: u32,
    rate: f32,
    acceleration: f32,
    cap: f32,
}

impl Roll {
    fn new(angle: f32, rate: f32, acceleration: f32, cap: f32) -> Self {
        let ticks = (angle.abs() / (rate * STEP)).round() as u32;
        if ticks == 0 {
            return Self::default();
        }
        Self {
            ticks,
            rate: rate.copysign(angle),
            acceleration,
            cap,
        }
    }

    // An already moving tank enters the tangent at its current speed.
    // Spread the exact change of bearing over a whole number of ticks.
    fn coast(angle: f32, rate: f32, speed: f32) -> Self {
        let ticks = (angle.abs() / (rate * STEP)).ceil() as u32;
        Self {
            ticks,
            rate: angle / (ticks.max(1) as f32 * STEP),
            acceleration: 0.,
            cap: speed,
        }
    }

    fn turn(self) -> f32 {
        self.rate * self.time()
    }
    fn time(self) -> f32 {
        self.ticks as f32 * STEP
    }
    fn speed_at(self, seconds: f32) -> f32 {
        if self.acceleration == 0. {
            self.cap
        } else {
            self.cap.min(self.acceleration * seconds)
        }
    }
    fn speed(self) -> f32 {
        self.speed_at(self.time())
    }

    // Integrate a*t along the rotating hull. Evaluate from the same anchor
    // every tick so sub-millimetre steps accumulate even at the map edge.
    fn offset(self, tick: u32, tangent: f32) -> Vec2 {
        if tick == 0 {
            return Vec2::ZERO;
        }
        let angle = f64::from(self.rate * STEP) * f64::from(tick);
        if self.acceleration == 0. {
            let half = angle as f32 * 0.5;
            let chord = 2. * self.cap * half.sin() / self.rate;
            return Vec2::from_angle(tangent - self.turn() + half) * chord;
        }
        // Integrate maximum acceleration up to cruise, then a circular
        // arc at constant speed. Both contributions use the same axis.
        let ramp = f64::from(self.rate * self.cap / self.acceleration);
        let end = if angle.abs() < ramp.abs() {
            angle
        } else {
            ramp
        };
        let (s, c) = end.sin_cos();
        let (sa, ca) = angle.sin_cos();
        let scale = f64::from(self.acceleration) / f64::from(self.rate).powi(2);
        Vec2::from_angle(tangent - self.turn()).rotate(Vec2::new(
            ((c + end * sa - 1.) * scale) as f32,
            ((s - end * ca) * scale) as f32,
        ))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrackedTurn {
    start: Point,
    goal: Point,
    reverse: bool,
    finish: Option<f32>,
    enter: Roll,
    leave: Roll,
    tangent: f32,
    tick: u32,
}

impl TrackedTurn {
    fn plan(
        u: &Unit,
        map: &maps::Map,
        traffic: &Traffic,
        goal: Point,
        reverse: bool,
        finish: Option<f32>,
        cap: f32,
    ) -> Self {
        let data = u.data();
        let rate = data.turn_rate(u.veterancy);
        let acceleration = data.acceleration(u.veterancy);
        let braking = data.braking(u.veterancy);
        let rear = if reverse { PI } else { 0. };
        let from = u.heading + rear;
        let delta = Vec2::from(goal) - Vec2::from(u.pos);
        let bearing = delta.to_angle();
        let length = delta.length();
        let target = finish.map(|h| h + rear);
        let mut plan = Self {
            start: u.pos,
            goal,
            reverse,
            finish,
            enter: Roll::default(),
            leave: Roll::default(),
            tangent: bearing,
            tick: 0,
        };
        let straight = plan;
        if length < 1. {
            return straight;
        }
        let field =
            data.field_mps() * data.speed_factor(u.veterancy) * if reverse { 0.5 } else { 1. };
        let cruise = if map.paved(goal) { cap } else { field };
        let mut best = f32::INFINITY;
        let mut alternatives = Vec::new();
        // Compare full pivots with progressively earlier starts. Always
        // include the exact angle for small turns and the straight fallback.
        let turns = |angle: f32| {
            let mut last = -1.;
            (0..=10).filter_map(move |i| {
                let deg = i as f32 * 7.5;
                let a = deg.to_radians().min(angle.abs());
                if a == last {
                    return None;
                }
                last = a;
                Some(a.copysign(angle))
            })
        };
        let moving = u.drive_speed > 0.;
        for a in turns(if moving { 0. } else { gap(from, bearing) }) {
            for b in turns(target.map_or(0., |h| gap(h, bearing))) {
                let leave = Roll::new(b, rate, braking, field);
                // In the frame of the straight tangent, both curves
                // contribute their signed lateral and forward distances.
                let exit = leave.offset(leave.ticks, 0.);
                let mut enter = Roll::new(a, rate, acceleration, field);
                if moving {
                    // The exit bends the straight section away from our
                    // current heading. Refine the short connecting arc.
                    let mut tangent = bearing;
                    for _ in 0..6 {
                        enter = Roll::coast(gap(from, tangent), rate, u.drive_speed);
                        let lateral = enter.offset(enter.ticks, 0.).y + exit.y;
                        tangent = bearing - (lateral / length).clamp(-1., 1.).asin();
                    }
                    if gap(from, tangent - enter.turn()).abs() > 1e-5 {
                        continue;
                    }
                }
                let offset = enter.offset(enter.ticks, 0.) + exit;
                let line = (length * length - offset.y * offset.y).max(0.).sqrt() - offset.x;
                if line < 0.1 {
                    continue;
                }
                let tangent = bearing - (offset.y / length).asin();
                let speed_change = leave.speed().powi(2) - enter.speed().powi(2);
                if speed_change > 2. * acceleration * line || -speed_change > 2. * braking * line {
                    continue;
                }
                let drive = Dynamics {
                    start: enter.speed(),
                    end: leave.speed(),
                    cruise,
                    corner: cruise,
                    acceleration,
                    braking,
                };
                let segment = Segment {
                    turn: 0.,
                    length: line,
                };
                let travel = drive.seconds(Path {
                    segments: [segment, Segment::default(), Segment::default()],
                });
                let pivots = gap(from, tangent - enter.turn()).abs()
                    + target.map_or(0., |h| gap(tangent - leave.turn(), h).abs());
                let time = travel + enter.time() + leave.time() + pivots / rate;
                if finish.is_some() {
                    alternatives.push((
                        time,
                        Self {
                            tangent,
                            enter,
                            leave,
                            ..straight
                        },
                    ));
                } else if time < best {
                    best = time;
                    plan = Self {
                        tangent,
                        enter,
                        leave,
                        ..straight
                    };
                }
            }
        }
        if finish.is_some() {
            alternatives.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
            return alternatives
                .into_iter()
                .map(|(_, candidate)| candidate)
                .find(|candidate| !candidate.rolling() || candidate.clear(u, map, traffic))
                .unwrap_or(straight);
        }
        if plan.rolling() && !plan.clear(u, map, traffic) {
            return straight;
        }
        plan
    }

    pub(in crate::battle) fn straight_exit(self) -> Option<(Point, f32)> {
        (self.tick == self.enter.ticks && self.leave.ticks > 0)
            .then(|| (self.exit(self.leave.ticks), self.leave.speed()))
    }

    fn rolling(&self) -> bool {
        self.enter.ticks > 0 || self.leave.ticks > 0
    }

    fn entry(&self, tick: u32) -> Point {
        (Vec2::from(self.start) + self.enter.offset(tick, self.tangent)).into()
    }

    fn exit(&self, remaining: u32) -> Point {
        (Vec2::from(self.goal) - self.leave.offset(remaining, self.tangent)).into()
    }

    fn clear(&self, u: &Unit, map: &maps::Map, traffic: &Traffic) -> bool {
        let mut prior = self.start;
        (1..=self.enter.ticks)
            .map(|i| self.entry(i))
            .chain((0..=self.leave.ticks).rev().map(|i| self.exit(i)))
            .all(|point| {
                let ok = map.segment_open(prior, point) && traffic.clear_segment(u, prior, point);
                prior = point;
                ok
            })
    }
}

impl Unit {
    pub(super) fn follow_turn(
        &mut self,
        map: &maps::Map,
        traffic: &Traffic,
        goal: Point,
        reverse: bool,
        finish: Option<f32>,
        cap: f32,
    ) -> bool {
        if self.pos == goal
            || !(reverse || finish.is_some() || matches!(self.orders.first(), Some(Fast(_))))
        {
            return false;
        }
        let rear = if reverse { PI } else { 0. };
        if self
            .tracked_turn
            .is_none_or(|t| t.goal != goal || t.reverse != reverse || t.finish != finish)
        {
            if self.drive_speed > 0. && finish.is_none() {
                return false;
            }
            let bearing = (Vec2::from(goal) - Vec2::from(self.pos)).to_angle();
            if finish.is_none() && gap(self.heading + rear, bearing).abs() < 0.01 {
                return false;
            }
            self.tracked_turn = Some(TrackedTurn::plan(
                self, map, traffic, goal, reverse, finish, cap,
            ));
        }
        let mut t = self.tracked_turn.unwrap();
        if !t.rolling() {
            return false;
        }
        let data = self.data();
        if t.tick == 0 {
            let turn = gap(self.heading + rear, t.tangent - t.enter.turn());
            if turn.abs() > 1e-5 {
                self.turn_hull(self.heading, turn);
                return true;
            }
        }
        let line_end = t.exit(t.leave.ticks);
        let (point, bearing, speed) = if t.tick < t.enter.ticks {
            t.tick += 1;
            let dt = t.tick as f32 * STEP;
            (
                t.entry(t.tick),
                t.tangent - t.enter.turn() + dt * t.enter.rate,
                t.enter.speed_at(dt),
            )
        } else if t.tick == t.enter.ticks && self.pos != line_end {
            let d = distance(self.pos, line_end);
            let target = if t.leave.ticks == 0 {
                self.through_speed(goal, cap)
            } else {
                t.leave.speed()
            };
            let (length, speed) = drive_step(
                self.drive_speed,
                cap,
                data.acceleration(self.veterancy),
                data.braking(self.veterancy),
                d,
                target,
            );
            let origin = Vec2::from(self.pos);
            let point = if length >= d {
                self.movement_residual = [0.; 2];
                line_end
            } else {
                let delta =
                    Vec2::from_angle(t.tangent) * length + Vec2::from(self.movement_residual);
                let next = origin + delta;
                self.movement_residual = (delta - (next - origin)).into();
                next.into()
            };
            (point, t.tangent, speed)
        } else {
            t.tick += 1;
            let left = t.leave.ticks + t.enter.ticks - t.tick;
            let dt = left as f32 * STEP;
            (
                t.exit(left),
                t.tangent - t.leave.turn() + dt * t.leave.rate,
                t.leave.speed_at(dt),
            )
        };
        if !map.segment_open(self.pos, point) || !traffic.clear_step(self, point) {
            self.tracked_turn = None;
            self.movement_residual = [0.; 2];
            self.drive_speed = 0.;
            return false;
        }
        self.turn_hull(self.heading, gap(self.heading + rear, bearing));
        if point != self.pos {
            self.after_move();
        }
        self.pos = point;
        self.drive_bearing = bearing;
        self.drive_speed = speed;
        if self.pos == goal && t.tick >= t.enter.ticks + t.leave.ticks {
            self.tracked_turn = None;
            self.path.remove(0);
            self.movement_residual = [0.; 2];
        } else {
            self.tracked_turn = Some(t);
        }
        true
    }
}

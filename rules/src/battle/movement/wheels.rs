//! Forward travel at a fixed minimum steering radius. For a reversing vehicle
//! the travel bearings are the rear of its hull, at both ends of the route.
use super::{Point, UnitType, distance, maps};
use glam::{DVec2, Vec2};
use std::f64::consts::{FRAC_PI_2, TAU};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::battle) struct Segment {
    /// Signed change in travel bearing, in radians. Zero for a straight.
    pub(in crate::battle) turn: f32,
    pub(in crate::battle) length: f32,
}

impl Segment {
    fn arc(from: f64, to: f64, side: f64, radius: f64) -> Self {
        let mut angle = ((to - from) * side).rem_euclid(TAU);
        // A tangent can cross the branch cut by a fraction of a microradian.
        if TAU - angle < 1e-7 {
            angle = 0.;
        }
        Self {
            turn: (side * angle) as f32,
            length: (angle * radius) as f32,
        }
    }

    pub(in crate::battle) fn advance(
        self,
        from: Point,
        heading: f32,
        distance: f32,
    ) -> (Point, f32) {
        let distance = distance.min(self.length);
        if distance <= 0. {
            return (from, heading);
        }
        let angle = self.turn * (distance / self.length);
        // The chord points along the tangent halfway through the arc.
        let half = angle * 0.5;
        let chord = if half == 0. {
            distance
        } else {
            distance * (half.sin() / half)
        };
        let to = Vec2::from(from) + Vec2::from_angle(heading + half) * chord;
        (to.into(), heading + angle)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::battle) struct Path {
    pub(in crate::battle) segments: [Segment; 3],
}

#[derive(Clone, Copy)]
pub(in crate::battle) struct Dynamics {
    pub start: f32,
    pub cruise: f32,
    pub corner: f32,
    pub acceleration: f32,
    pub braking: f32,
    pub end: f32,
}

impl Dynamics {
    pub(in crate::battle) fn wheeled(
        data: &UnitType,
        rank: u32,
        start: f32,
        cruise: f32,
        goal: Point,
        next: Option<Point>,
    ) -> Self {
        let corner = data.min_turn_radius_m() * data.turn_rate(rank);
        let braking = data.braking(rank);
        Self {
            start,
            cruise,
            corner,
            acceleration: data.acceleration(rank),
            braking,
            end: next.map_or(0., |to| {
                corner.min((2. * braking * distance(goal, to)).sqrt())
            }),
        }
    }

    pub(super) fn cap(self, segment: Segment) -> f32 {
        if segment.turn == 0. {
            self.cruise
        } else {
            self.corner.min(self.cruise)
        }
    }

    // Work backwards from the stop. A short final turn can require
    // braking on the straight even below the normal corner speed.
    pub(in crate::battle) fn exit_speed(self, path: Path, index: usize) -> f32 {
        let mut speed = self.end;
        for &s in path.segments[index + 1..].iter().rev() {
            if s.length >= 1e-5 {
                speed = (speed * speed + 2. * self.braking * s.length)
                    .sqrt()
                    .min(self.cap(s));
            }
        }
        speed.min(self.cap(path.segments[index]))
    }

    // Integrate each accelerate/cruise/brake profile without simulating
    // ticks. This ranks the candidates on the current surface.
    pub(in crate::battle) fn seconds(self, path: Path) -> f32 {
        let (a, b) = (self.acceleration, self.braking);
        let mut speed = self.start;
        let mut seconds = 0.;
        for (i, segment) in path.segments.into_iter().enumerate() {
            let d = segment.length;
            if d < 1e-5 {
                continue;
            }
            let cap = self.cap(segment);
            let exit = self
                .exit_speed(path, i)
                .min((speed * speed + 2. * a * d).sqrt());
            let start = speed.min(cap).min((exit * exit + 2. * b * d).sqrt());
            let peak_sq = (2. * a * b * d + b * start * start + a * exit * exit) / (a + b);
            let peak = peak_sq.sqrt().min(cap);
            let up = (peak - start) / a;
            let down = (peak - exit) / b;
            let cruise = d - 0.5 * (up * (peak + start) + down * (peak + exit));
            seconds += up + down + cruise.max(0.) / peak;
            speed = exit;
        }
        seconds
    }
}

impl Path {
    pub(in crate::battle) fn length(self) -> f32 {
        self.segments.iter().map(|s| s.length).sum()
    }

    fn open(self, map: &maps::Map, from: Point, mut heading: f32, to: Point) -> bool {
        let mut point = from;
        for segment in self.segments {
            if segment.length == 0. {
                continue;
            }
            // Sweep the straight once. On an arc, keep the maximum deviation
            // from a chord below 4 cm (r * angle² / 8 per subdivision).
            let count = ((segment.length * segment.turn.abs() / 0.32).sqrt().ceil() as u32).max(1);
            let start = point;
            let mut sweep = |fraction| {
                let (next, _) = segment.advance(start, heading, segment.length * fraction);
                let open = map.segment_open(point, next);
                point = next;
                open
            };
            // A chord stays inside the arc. Split at every x/z extremum so
            // a loop just touching a deck edge cannot slip between samples.
            let quadrant = std::f32::consts::FRAC_PI_2;
            let mut extreme = quadrant - (heading * segment.turn.signum()).rem_euclid(quadrant);
            for i in 1..=count {
                let fraction = i as f32 / count as f32;
                while extreme < segment.turn.abs() * fraction {
                    if !sweep(extreme / segment.turn.abs()) {
                        return false;
                    }
                    extreme += quadrant;
                }
                if !sweep(fraction) {
                    return false;
                }
            }
            heading += segment.turn;
        }
        point == to || map.segment_open(point, to)
    }
}

pub(in crate::battle) fn plan(
    map: &maps::Map,
    from: Point,
    heading: f32,
    to: Point,
    final_heading: Option<f32>,
    radius: f32,
) -> Option<Path> {
    best(map, from, heading, to, final_heading, radius, Path::length)
}

pub(in crate::battle) fn fastest(
    map: &maps::Map,
    from: Point,
    heading: f32,
    to: Point,
    final_heading: f32,
    radius: f32,
    motion: Dynamics,
) -> Option<Path> {
    best(
        map,
        from,
        heading,
        to,
        Some(final_heading),
        radius,
        |path| motion.seconds(path),
    )
}

fn best(
    map: &maps::Map,
    from: Point,
    heading: f32,
    to: Point,
    final_heading: Option<f32>,
    radius: f32,
    cost: impl Fn(Path) -> f32,
) -> Option<Path> {
    if !radius.is_finite() || radius <= 0. {
        return None;
    }
    let start = f64::from(heading);
    let finish = final_heading.map(f64::from);
    let r = f64::from(radius);
    let dest = Vec2::from(to).as_dvec2() - Vec2::from(from).as_dvec2();
    let normal = DVec2::from_angle(start).perp() * r;
    let end_normal = finish.map_or(DVec2::ZERO, |angle| DVec2::from_angle(angle).perp() * r);
    let mut paths = [(0., Path::default()); 8];
    let mut count = 0;
    let mut add = |segments| {
        let path = Path { segments };
        paths[count] = (cost(path), path);
        count += 1;
    };
    for side in [1., -1.] {
        let first = normal * side;
        // One external and one internal tangent per starting circle.
        // A free exit bearing collapses the end circle to a point.
        let endings: &[f64] = if finish.is_some() { &[1., -1.] } else { &[0.] };
        for &end_side in endings {
            let offset = dest + end_normal * end_side - first;
            let across = (end_side - side) * r;
            let length_sq = offset.length_squared() - across * across;
            if length_sq < -1e-6 * r * r {
                continue;
            }
            let length = length_sq.max(0.).sqrt();
            let tangent = if offset.length_squared() < 1e-12 * r * r {
                start
            } else {
                offset.to_angle() - across.atan2(length)
            };
            add([
                Segment::arc(start, tangent, side, r),
                Segment {
                    turn: 0.,
                    length: length as f32,
                },
                Segment::arc(tangent, finish.unwrap_or(tangent), end_side, r),
            ]);
        }
        // The centre of the opposite arc lies two radii from the first
        // centre and either two radii from the last or one from a free goal.
        let last = dest + end_normal * side;
        let delta = last - first;
        let d = delta.length();
        let reach = if finish.is_some() { 2. * r } else { r };
        if d > 0. && d <= 2. * r + reach && d >= 2. * r - reach {
            let along = (4. * r * r - reach * reach + d * d) / (2. * d);
            let across = (4. * r * r - along * along).max(0.).sqrt();
            let axis = delta / d;
            for offset in [across, -across] {
                let middle = first + axis * along + axis.perp() * offset;
                let a = (middle - first).to_angle() + side * FRAC_PI_2;
                let b = (last - middle).to_angle() - side * FRAC_PI_2;
                add([
                    Segment::arc(start, a, side, r),
                    Segment::arc(a, b, -side, r),
                    Segment::arc(b, finish.unwrap_or(b), side, r),
                ]);
            }
        }
    }
    paths[..count].sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    paths[..count]
        .iter()
        .map(|&(_, path)| path)
        .find(|path| path.open(map, from, heading, to))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    #[test]
    fn a_longer_tangent_can_arrive_sooner_than_three_tight_turns() {
        let map = maps::get(0);
        let from = [-4900., 0.];
        let to = [-4905., -15.];
        let motion = Dynamics {
            start: 0.,
            cruise: 25.,
            corner: 4.,
            acceleration: 3.,
            braking: 5.,
            end: 0.,
        };
        let short = plan(map, from, 0., to, Some(0.), 5.).unwrap();
        let fast = fastest(map, from, 0., to, 0., 5., motion).unwrap();
        assert!(fast.length() > short.length());
        assert!(motion.seconds(fast) + 0.5 < motion.seconds(short));
        assert_eq!(fast.segments[1].turn, 0.);
        assert_eq!(motion.exit_speed(fast, 1), motion.corner);
        assert_eq!(motion.exit_speed(fast, 2), 0.);
    }

    #[test]
    fn a_loop_must_clear_the_bridge_at_its_widest_point() {
        let map = maps::get(0);
        let at = |z, r| plan(map, [-2200., z], 0., [-2260., z], None, r);
        assert!(at(0., 7.).is_none());
        assert!(at(0., 6.99).is_some());
        assert!(at(0.1, 7.).unwrap().segments[0].turn < 0.);
        assert!(at(-0.1, 7.).unwrap().segments[0].turn > 0.);
    }

    #[test]
    fn a_rear_destination_loops_on_the_open_side_of_the_road() {
        let map = maps::get(0);
        let z = map.size * 0.5 - 1.;
        let from = [-6000., z];
        let to = [-6050., z];
        let path = plan(map, from, 0., to, None, 5.).unwrap();
        assert!(path.segments[0].turn < -PI);
        assert!(plan(map, from, PI / 2., to, None, 5.).is_none());
    }

    #[test]
    fn a_free_destination_needs_only_the_first_tangent() {
        let from = [-4900., 0.];
        let to = [-4895., -25.];
        let path = plan(maps::get(0), from, 0., to, None, 5.).unwrap();
        let [arc, line, end] = path.segments;
        assert!((arc.turn + PI / 2.).abs() < 1e-5);
        assert!((line.length - 20.).abs() < 1e-5);
        assert_eq!(line.turn, 0.);
        assert_eq!(end.length, 0.);
        let (tangent, heading) = arc.advance(from, 0., arc.length);
        assert!(Vec2::from(tangent).distance(Vec2::new(-4895., -5.)) < 0.001);
        let (pos, _) = line.advance(tangent, heading, line.length);
        assert!(Vec2::from(pos).distance(to.into()) < 0.001);
    }

    #[test]
    fn a_requested_exit_bearing_can_require_an_internal_tangent() {
        let from = [-4900., 0.];
        let to = [-4890., 30.];
        let path = plan(maps::get(0), from, 0., to, Some(0.), 5.).unwrap();
        let [left, line, right] = path.segments;
        assert!((left.turn - PI / 2.).abs() < 1e-5);
        assert!((line.length - 20.).abs() < 1e-5);
        assert!((right.turn + PI / 2.).abs() < 1e-5);
    }

    #[test]
    fn turning_back_to_the_same_spot_requires_a_three_arc_loop() {
        let start = [-4900., 0.];
        let path = plan(maps::get(0), start, 0., start, Some(PI), 5.).unwrap();
        assert!((path.length() - 5. * 7. * PI / 3.).abs() < 1e-4);
        let mut pos = start;
        let mut heading = 0.;
        for segment in path.segments {
            assert!((segment.turn.abs() * 5. - segment.length).abs() < 1e-5);
            (pos, heading) = segment.advance(pos, heading, segment.length);
        }
        assert!((pos[0] - start[0]).hypot(pos[1] - start[1]) < 0.001);
        assert!((heading.cos() + 1.).abs() < 1e-5);
    }
}

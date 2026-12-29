//! Plan once per edit. The yard supplies the gate, the turn into the bay
//! and the requested parking heading. The battle driver supplies every tick.
use super::*;
use isle_rules::{DrivePreview, HZ, LANDING_TICKS};

mod traffic;

// One common ground scale, independent of the size of the showroom mesh.
// A four-unit bay is 32 m wide, leaving room for a truck's 12 m radius.
const METRES: f32 = 8.;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Sample {
    pos: Vec2,
    heading: f32,
    speed: f32,
    bearing: f32,
    odometer: f32,
    height: f32,
    via: bool,
}

impl Sample {
    fn read(driver: &DrivePreview, height: f32) -> Self {
        let u = driver.unit();
        Self {
            pos: u.pos.into(),
            heading: u.heading,
            speed: u.drive_speed,
            bearing: u.drive_bearing,
            odometer: 0.,
            height,
            via: u.path.len() > 1,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct YardDrive {
    samples: Vec<Sample>,
    // A new edit only needs the remaining orders, including any pending
    // gear change. Save the driver at each waypoint, not at every tick.
    legs: Vec<(usize, DrivePreview)>,
    parked: Vec2,
    facing: f32,
}

impl YardDrive {
    #[cfg(test)]
    pub(crate) fn position(&self, seconds: f32) -> Vec2 {
        self.at(seconds).pos
    }

    #[cfg(test)]
    pub(crate) fn check_continuity(&self, prior: &Self, seconds: f32) {
        let a = prior.at(seconds);
        let b = self.at(seconds);
        assert_eq!(a.pos, b.pos);
        assert_eq!(a.heading, b.heading);
        assert_eq!(a.speed, b.speed);
        assert_eq!(a.bearing, b.bearing);
        assert_eq!(a.height, b.height);
    }

    pub(crate) fn radius(&self) -> f32 {
        self.legs[0].1.radius()
    }

    pub(crate) fn duration(&self) -> f32 {
        (self.samples.len() - 1) as f32 / HZ as f32
    }

    fn hold(&mut self, seconds: f32) {
        let ticks = (seconds * HZ as f32).ceil() as usize;
        let start = self.samples[0];
        self.samples.splice(..0, std::iter::repeat_n(start, ticks));
        for (i, _) in &mut self.legs {
            *i += ticks;
        }
    }

    fn at(&self, seconds: f32) -> Sample {
        let tick = seconds.max(0.) * HZ as f32;
        let index = tick as usize;
        let Some(&b) = self.samples.get(index + 1) else {
            return *self.samples.last().unwrap();
        };
        let a = self.samples[index];
        let f = tick.fract();
        Sample {
            pos: a.pos.lerp(b.pos, f),
            heading: a.heading + motion::gap(a.heading, b.heading) * f,
            speed: a.speed.lerp(b.speed, f),
            bearing: a.bearing + motion::gap(a.bearing, b.bearing) * f,
            odometer: a.odometer.lerp(b.odometer, f),
            height: a.height.lerp(b.height, f),
            via: a.via,
        }
    }

    fn leg(&mut self, driver: &mut DrivePreview, goal: Vec2, reverse: bool, heading: Option<f32>) {
        driver.drive_to(goal.to_array(), reverse, heading);
        self.record(driver);
    }

    fn push(&mut self, driver: &DrivePreview) {
        let last = *self.samples.last().unwrap();
        let mut tick = Sample::read(driver, last.height);
        let turn = motion::gap(last.heading, tick.heading);
        let forward = Vec2::from_angle(last.heading + turn * 0.5);
        let delta = tick.pos - last.pos;
        let marching = models::classify(&catalog().units[driver.unit().kind]).squad();
        tick.odometer = last.odometer
            + if marching {
                delta.length()
            } else {
                delta.dot(forward)
            };
        self.samples.push(tick);
    }

    fn record(&mut self, driver: &mut DrivePreview) {
        self.legs.push((self.samples.len() - 1, driver.clone()));
        // Bound work in the editor even for an invalid custom unit. The
        // slowest field gun takes just under two minutes to cross a lane.
        for _ in 0..180 * HZ {
            let done = driver.step();
            self.push(driver);
            if done {
                return;
            }
        }
        debug_assert!(
            false,
            "Muster route did not finish for {}",
            catalog().units[driver.unit().kind].id
        );
    }

    fn lift(&mut self, height: f32) {
        let start = *self.samples.last().unwrap();
        let ticks = (LANDING_TICKS as f32 * (height - start.height).abs()).round() as u32;
        for tick in 1..=ticks {
            self.samples.push(Sample {
                height: start.height.lerp(height, tick as f32 / ticks as f32),
                ..start
            });
        }
    }

    pub(in crate::field::muster) fn plan(
        bay: &Formation,
        pose: Transform,
        radius: f32,
        outbound: bool,
    ) -> Self {
        let id = bay.card.transport.unwrap_or(bay.card.unit);
        let rank = bay.card.veterancy;
        let data = &catalog().units[id];
        let parked = pose.translation.xz() * METRES;
        let nose = (pose.rotation * Vec3::X).xz();
        let facing = nose.to_angle();
        let lane = bay.lane() * METRES;
        let side = bay.center.x.signum();
        let on_foot = data.can_be_transported && data.capacity == 0;
        let south = on_foot && bay.lane() > 15. && bay.center.x.abs() < 3.;
        let plane = data.category == "AIR";
        let flight_step = data.road_mps() / HZ as f32 * if outbound { 1. } else { 0.5 };
        let edge = if outbound { 33. } else { -26. } * METRES;
        let gate = if plane {
            // Fixed-wing aircraft cross their waypoint at flight speed.
            // Put the threshold a whole number of flight ticks from the bay.
            let ticks = ((edge - parked.y) / (flight_step * nose.y)).abs().ceil();
            parked + nose * flight_step * ticks * if outbound { 1. } else { -1. }
        } else if data.helicopter {
            vec2(parked.x, edge)
        } else if south {
            vec2(side * 0.82, 23.) * METRES
        } else {
            vec2(side * (WIDTH * 0.5 + 3.) * METRES, lane)
        };
        let road = Vec2::X * if outbound { side } else { -side };
        let heading = if data.can_fly() {
            facing
        } else if south {
            (parked - gate).to_angle()
        } else {
            road.to_angle()
        };
        let interrupted = bay.interrupted_drive().filter(|_| outbound);
        let (start, angle) = if outbound {
            (parked, facing)
        } else {
            (gate, heading)
        };
        let mut driver = DrivePreview::new(id, rank, start.to_array(), angle);
        let initial = if let Some((drive, seconds)) = interrupted {
            let sample = drive.at(seconds);
            driver = DrivePreview::new(id, rank, sample.pos.to_array(), sample.heading)
                .with_motion(sample.speed, sample.bearing);
            sample
        } else {
            Sample::read(&driver, f32::from(data.can_fly() && !outbound))
        };
        driver = driver.with_radius(radius * METRES);
        let mut trip = Self {
            samples: vec![initial],
            legs: vec![],
            parked,
            facing,
        };
        if interrupted.is_some() && initial.speed > 0. {
            driver.stop();
            trip.record(&mut driver);
        }

        if plane {
            // Use the battlefield's half-speed approach and full-speed exit.
            // Fly over the marker on the last tick instead of overshooting it.
            let end = if outbound { gate } else { parked };
            trip.leg(
                &mut driver,
                end - nose * (flight_step * 0.5),
                !outbound,
                None,
            );
            let ticks = (trip.samples.len() - 1) as f32;
            for (i, sample) in trip.samples.iter_mut().enumerate() {
                sample.height = initial
                    .height
                    .lerp(f32::from(outbound), ease(i as f32 / ticks));
            }
        } else if data.helicopter {
            if outbound {
                trip.lift(1.);
                trip.leg(&mut driver, gate, false, Some(facing));
            } else {
                trip.leg(&mut driver, parked, false, Some(facing));
                trip.lift(0.);
            }
        } else if on_foot {
            let corner = vec2(parked.x, lane);
            if south {
                let end = if outbound { gate } else { parked };
                trip.leg(&mut driver, end, false, (!outbound).then_some(facing));
            } else if outbound {
                if (initial.pos.y - lane).abs() > 0.001 {
                    trip.leg(&mut driver, corner, false, None);
                }
                trip.leg(&mut driver, gate, false, None);
            } else {
                driver.drive_via(corner.into(), parked.into(), facing);
                trip.record(&mut driver);
            }
        } else if interrupted.is_some() {
            trip.return_to_lane(&mut driver, gate, road);
        } else {
            trip.follow_lane(&mut driver, gate, road, nose, outbound);
        }
        if !outbound {
            let total = trip.samples.last().unwrap().odometer;
            for tick in &mut trip.samples {
                tick.odometer -= total;
            }
        }
        trip
    }

    fn return_to_lane(&mut self, driver: &mut DrivePreview, gate: Vec2, road: Vec2) {
        let parked = self.parked;
        let heading = road.to_angle();
        let lane = gate.y;
        // A vehicle still on the access road can back out of its gate
        // without a U-turn. Once in the bay, leave via the lane.
        let here = Vec2::from(driver.unit().pos);
        let rejoin = vec2(parked.x + road.x * 3. * METRES, lane);
        let turning = (here.y - lane).abs() > 0.001;
        let next = if turning { rejoin } else { gate };
        let back = (next - here).dot(Vec2::from_angle(driver.unit().heading)) < 0.;
        let exit = if back { (-road).to_angle() } else { heading };
        if turning {
            self.leg(driver, rejoin, back, Some(exit));
        }
        self.leg(driver, gate, back, Some(exit));
    }

    fn follow_lane(
        &mut self,
        driver: &mut DrivePreview,
        gate: Vec2,
        road: Vec2,
        nose: Vec2,
        outbound: bool,
    ) {
        let data = &catalog().units[driver.unit().kind];
        let (parked, facing) = (self.parked, self.facing);
        let lane = gate.y;
        let heading = road.to_angle();
        // Intersect the parking axis with the access lane. Keep the
        // approach on the lane until there is room to swing into the bay.
        let depth = (parked.y - lane) / nose.y;
        let junction = parked - nose * depth;
        let reverse = (depth < 0.) ^ outbound;
        let radius = data.min_turn_radius_m();
        let turn = motion::gap(facing, heading).abs();
        let tangent = radius * (turn * 0.5).tan();
        let cut = if data.wheeled() {
            tangent + 0.1
        } else {
            depth.abs().min(1.5 * METRES)
        };
        let turn_at = junction - road * depth.signum() * cut;
        if data.wheeled() && !reverse {
            // Reach the entry tangent in a straight line. On departure
            // that tangent is still in the bay, along the vehicle's nose.
            let entry = if outbound {
                junction - nose * (tangent + 0.002)
            } else {
                turn_at
            };
            let (goal, facing) = if outbound {
                (gate, heading)
            } else {
                (parked, facing)
            };
            driver.drive_via(entry.into(), goal.into(), facing);
            self.record(driver);
        } else if outbound {
            self.leg(driver, turn_at, reverse, Some(heading));
            self.leg(driver, gate, false, Some(heading));
        } else {
            self.leg(driver, turn_at, false, None);
            self.leg(driver, parked, reverse, Some(facing));
        }
    }

    pub(super) fn motion(&self, pose: Transform, center: Vec3, seconds: f32) -> Motion {
        let tick = self.at(seconds);
        let yaw = motion::gap(self.facing, tick.heading);
        let rotation = Quat::from_rotation_y(-yaw);
        // Rotate about the actual chassis, not the bounds of the gun barrel.
        let offset = pose.rotation * (center * pose.scale);
        let delta = (tick.pos - self.parked) / METRES;
        let mut moving = pose;
        moving.translation +=
            vec3(delta.x, 4.5 * tick.height, delta.y) + offset - rotation * offset;
        moving.rotation = rotation * pose.rotation;
        Motion {
            pose: moving,
            remaining: -tick.odometer / METRES,
            yaw,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::armoury::muster::ROWS;
    use isle_rules::catalog::Card;

    fn bay(unit: usize, center: Vec2, rank: u32) -> Formation {
        Formation {
            card: Card {
                unit,
                transport: None,
                quantity: 1,
                veterancy: rank,
            },
            arrival: None,
            center,
            size: vec2(4., 5.),
        }
    }

    #[test]
    fn arrivals_and_departures_respect_each_chassis_and_crew() {
        let mut layouts = [YardLayout::new(0), YardLayout::new(1)];
        for (id, data) in catalog().units.iter().enumerate() {
            if data.acceleration_mps2 == 0. {
                continue;
            }
            let layout = &mut layouts[usize::from(data.id.starts_with("vanguard_"))];
            for (x, row, rank) in [(-18., 0, 0), (2., 1, 2), (18., 4, 1), (-2., 3, 1)] {
                let bay = bay(id, vec2(x, ROWS[row].0), rank);
                for out in [false, true] {
                    let trip = layout.drive(&bay, out).unwrap();
                    let label = format!("{} row {row} side {x} outbound {out}", data.id);
                    let start = trip.samples[0];
                    let end = *trip.samples.last().unwrap();
                    let (gate, parked) = if out { (end, start) } else { (start, end) };
                    assert_eq!(parked.pos, trip.parked, "{label}");
                    assert_eq!(parked.height, 0.);
                    assert!(
                        motion::gap(parked.heading, trip.facing).abs() < 1e-4,
                        "{label}"
                    );
                    assert_eq!(parked.speed, 0.);
                    assert_eq!(gate.speed, 0.);
                    if data.helicopter {
                        assert_eq!(gate.height, 1.);
                        let lift = LANDING_TICKS as usize;
                        let air = if out {
                            lift
                        } else {
                            trip.samples.len() - 1 - lift
                        };
                        assert_eq!(trip.samples[air].height, 1.);
                        assert_eq!(trip.samples[air].pos, parked.pos);
                        assert_eq!(trip.samples[air].speed, 0.);
                    } else {
                        assert!(gate.pos.x.abs() > METRES * WIDTH / 2.);
                        assert_eq!(gate.pos.y, bay.lane() * METRES);
                    }
                    for pair in trip.samples.windows(2) {
                        let [a, b] = [pair[0], pair[1]];
                        let change = (b.speed - a.speed) * HZ as f32;
                        let turn = motion::gap(a.heading, b.heading);
                        let delta = b.pos - a.pos;
                        let axis = Vec2::from_angle(a.heading + turn * 0.5);
                        assert!(
                            change <= data.acceleration(rank) + 0.02
                                && change >= -data.braking(rank) - 0.02,
                            "{label} acceleration {change}, {a:?} to {b:?}"
                        );
                        assert!(
                            turn.abs() * HZ as f32 <= data.turn_rate(rank) + 0.002,
                            "{label} turn {turn}, {a:?} to {b:?}"
                        );
                        if data.tracked() || data.wheeled() {
                            assert!(
                                axis.perp_dot(delta).abs() < 0.001,
                                "{label} slide {a:?} to {b:?}"
                            );
                            assert!((b.odometer - a.odometer - delta.dot(axis)).abs() < 0.0001);
                            assert!(
                                delta.length() + 0.0002 >= turn.abs() * data.min_turn_radius_m(),
                                "{label} pivot {a:?} to {b:?}"
                            );
                            if (b.pos.x - trip.parked.x).abs() > 4. * METRES {
                                assert!(
                                    (b.pos.y - gate.pos.y).abs() < 0.01,
                                    "{label} left the access lane at {b:?}"
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn foot_teams_guns_and_fixed_wing_use_their_own_travel_speeds() {
        let mut layouts = [YardLayout::new(0), YardLayout::new(1)];
        for (id, data) in catalog().units.iter().enumerate() {
            if data.acceleration_mps2 > 0. || data.road == 0. || data.turn_deg_per_sec == 0 {
                continue;
            }
            let layout = &mut layouts[usize::from(data.id.starts_with("vanguard_"))];
            let bay = bay(id, vec2(6., ROWS[2].0), 0);
            for out in [false, true] {
                let trip = layout.drive(&bay, out).expect("missing battlefield route");
                let start = trip.samples[0];
                let end = *trip.samples.last().unwrap();
                let (gate, parked) = if out { (end, start) } else { (start, end) };
                assert!(
                    parked.pos.distance(trip.parked) < 0.001,
                    "{} {parked:?}",
                    data.id
                );
                assert!(motion::gap(parked.heading, trip.facing).abs() < 0.001);
                assert_eq!(parked.height, 0.);
                assert_eq!(gate.height, f32::from(data.can_fly()));
                let speed = data.road_mps() * if data.can_fly() && !out { 0.5 } else { 1. };
                let peak = trip
                    .samples
                    .windows(2)
                    .map(|s| s[0].pos.distance(s[1].pos) * HZ as f32)
                    .fold(0., f32::max);
                assert!(
                    (peak - speed).abs() < 0.003,
                    "{} {out} {peak} vs {speed}",
                    data.id
                );
            }
        }
    }

    #[test]
    fn a_truck_carries_speed_through_a_forward_approach() {
        let id = catalog()
            .units
            .iter()
            .position(|u| u.id == "support_truck_heavy")
            .unwrap();
        for (out, row) in [(false, 1), (true, 0)] {
            let bay = bay(id, vec2(-6., ROWS[row].0), 0);
            let drive = YardLayout::new(0).drive(&bay, out).unwrap();
            let moving = &drive.samples[1..];
            let end = moving.iter().rposition(|sample| sample.speed > 0.).unwrap();
            assert!(
                moving[..end].iter().all(|sample| sample.speed > 0.),
                "stopped between gate and bay, outbound {out}"
            );
        }
    }

    #[test]
    fn a_cancelled_turn_rejoins_the_lane_before_crossing_other_bays() {
        use crate::hud::armoury::muster::Arrival;
        use std::sync::Arc;
        let mut layout = YardLayout::new(0);
        for name in [
            "sdf_bastion_mbt",
            "support_truck_heavy",
            "sdf_scout_carrier",
        ] {
            let kind = catalog().units.iter().position(|d| d.id == name).unwrap();
            for x in [-6., 6.] {
                for row in [0, 1] {
                    let mut bay = bay(kind, vec2(x, ROWS[row].0), 0);
                    let incoming = Arc::new(layout.drive(&bay, false).unwrap());
                    let lane = bay.lane() * METRES;
                    for depth in [1., 8., 20.] {
                        let index = incoming
                            .samples
                            .iter()
                            .position(|s| (s.pos.y - lane).abs() >= depth)
                            .unwrap();
                        let seconds = index as f32 / HZ as f32;
                        bay.arrival = Some(Arrival {
                            seconds,
                            carrier_only: false,
                            drive: incoming.clone(),
                        });
                        let trip = layout.drive(&bay, true).unwrap();
                        assert_eq!(trip.samples[0], incoming.at(seconds));
                        for s in &trip.samples {
                            assert!(
                                (s.pos.x - trip.parked.x).abs() <= 4. * METRES
                                    || (s.pos.y - lane).abs() < 0.01,
                                "{name} x {x} row {row} depth {depth} cut across the yard at {s:?}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn removal_brakes_from_the_reached_pose_instead_of_rewinding() {
        use crate::hud::armoury::muster::Muster;
        for name in ["sdf_bastion_mbt", "support_truck", "sdf_grav_lander"] {
            let mut deck = catalog().starters[0].clone();
            let kind = catalog().units.iter().position(|d| d.id == name).unwrap();
            deck.cards = vec![bay(kind, Vec2::ZERO, 0).card];
            let mut yard = Muster::new(&deck);
            yard.arrive(0, false);
            yard.advance(1.25);
            let (drive, seconds) = yard.formations()[0].interrupted_drive().unwrap();
            let sample = drive.at(seconds);
            assert!(sample.speed > 0.);
            yard.depart(0);
            let trip = &yard.departures()[0].drive;
            assert_eq!(trip.samples[0], sample);
            assert!(trip.samples[1].speed < sample.speed);
            assert!((trip.samples[1].pos - sample.pos).dot(Vec2::from_angle(sample.bearing)) > 0.);
            assert_eq!(trip.samples.last().unwrap().speed, 0.);
        }
    }
}

//! Replan the unplayed part of a shared lane when a card changes.
//! Every driver sees the same start positions and swept moves for each tick.
use super::*;
use crate::hud::armoury::muster::Departure;
use std::sync::Arc;

struct Trip<'a> {
    drive: &'a mut YardDrive,
    seconds: f32,
    leaving: bool,
}

impl Trip<'_> {
    fn start(&self) -> usize {
        ((self.seconds.max(0.) * HZ as f32).ceil() as usize).min(self.drive.samples.len() - 1)
    }

    fn remaining(&self) -> f32 {
        self.drive.duration() - self.seconds
    }

    fn crosses_bay(&self, other: &Trip) -> bool {
        let parked = other.drive.samples[0].pos;
        let gap = self.drive.radius() + other.drive.radius();
        self.drive.samples[self.start()..]
            .iter()
            .any(|s| s.pos.distance_squared(parked) < gap * gap)
    }

    // Only change trips whose projected footprints will meet. This also
    // avoids refitting a driver's current arc on edits at the other gate.
    fn meets(&self, other: &Trip) -> bool {
        let start = |trip: &Trip| {
            if trip.leaving {
                0.
            } else {
                (-trip.seconds).max(0.)
            }
        };
        let first = start(self).max(start(other));
        let end = self.remaining().min(other.remaining());
        if first > end {
            return false;
        }
        let gap = self.drive.radius() + other.drive.radius() + 1.;
        (0..=((end - first) * HZ as f32).ceil() as usize).any(|i| {
            let t = first + i as f32 / HZ as f32;
            let a = self.drive.at(t + self.seconds);
            let b = other.drive.at(t + other.seconds);
            a.pos.distance_squared(b.pos) < gap * gap
        })
    }
}

// Keep the recorded frames up to the current view. A following leg starts
// only once the driver finishes the preceding manoeuvre in traffic.
struct Plan {
    route: YardDrive,
    pending: Vec<DrivePreview>,
    wait: usize,
    yield_ticks: u32,
    clearance: f32,
    finished: bool,
    leaving: bool,
}

impl Plan {
    fn new(trip: &Trip) -> (Self, DrivePreview) {
        let mut route = trip.drive.clone();
        let tick = trip.start().max(route.legs[0].0);
        let leg = route.legs.partition_point(|(i, _)| *i <= tick) - 1;
        let pending = route
            .legs
            .drain(leg + 1..)
            .rev()
            .map(|(_, driver)| driver)
            .collect();
        route.samples.truncate(tick + 1);
        let mut driver = route.legs[leg].1.clone();
        let s = route.samples[tick];
        if tick > route.legs[leg].0 {
            driver.resume_at(s.pos.into(), s.heading, s.speed, s.bearing);
            if !s.via {
                driver.skip_via();
            }
        }
        let wait = (route.legs[0].0 as f32 - trip.seconds * HZ as f32)
            .max(0.)
            .ceil() as usize;
        // Edits can land between ticks. Allow for the distance the rendered
        // vehicle can travel between its own sample clock and the group tick.
        let offset = (tick as f32 - trip.seconds * HZ as f32 - wait as f32).abs();
        let u = driver.unit();
        let data = &catalog().units[u.kind];
        let clearance =
            driver.radius() + offset * data.road_mps() * data.speed_factor(u.veterancy) / HZ as f32;
        (
            Self {
                route,
                pending,
                wait,
                yield_ticks: 0,
                clearance,
                finished: false,
                leaving: trip.leaving,
            },
            driver,
        )
    }

    fn give_way(&mut self, driver: &mut DrivePreview, ticks: u32) {
        // Brake before pausing, then resume the interrupted order.
        self.pending.push(driver.clone());
        driver.stop();
        self.route
            .legs
            .push((self.route.samples.len() - 1, driver.clone()));
        self.yield_ticks = ticks;
    }

    fn advance(&mut self, driver: &mut DrivePreview) -> bool {
        self.route.push(driver);
        self.yield_ticks = self.yield_ticks.saturating_sub(1);
        if !driver.done() || self.yield_ticks > 0 {
            return true;
        }
        if let Some(mut next) = self.pending.pop() {
            let u = driver.unit();
            next.resume_at(u.pos, u.heading, u.drive_speed, u.drive_bearing);
            self.route
                .legs
                .push((self.route.samples.len() - 1, next.clone()));
            *driver = next.with_radius(self.clearance);
        } else {
            self.finished = true;
            let final_pose = self.route.samples.last().unwrap();
            if !self.leaving {
                if final_pose.pos.distance(self.route.parked) > 0.01
                    || motion::gap(final_pose.heading, self.route.facing).abs() > 0.001
                {
                    return false;
                }
                let total = final_pose.odometer;
                for s in &mut self.route.samples {
                    s.odometer -= total;
                }
            } else if final_pose.pos.x.abs() < WIDTH * METRES / 2. {
                return false;
            }
        }
        true
    }
}

fn simulate(trips: &[Trip], parked: &[DrivePreview], yield_ticks: u32) -> Option<Vec<Plan>> {
    let (mut plans, mut drivers): (Vec<_>, Vec<_>) = trips.iter().map(Plan::new).unzip();
    // Queue the latest arrival outside the gate rather than spawning it
    // in the rear of a vehicle that is still accelerating.
    let last = plans.len() - 1;
    if !plans[last].leaving {
        let first = &mut plans[last].route.samples[0];
        let side = first.pos.x.signum();
        for leader in &drivers[..last] {
            let p = Vec2::from(leader.unit().pos);
            if (p.y - first.pos.y).abs() < drivers[last].radius() + leader.radius() {
                let back = side * p.x + drivers[last].radius() + leader.radius() + 1.;
                first.pos.x = side * (side * first.pos.x).max(back);
            }
        }
        drivers[last].resume_at(first.pos.into(), first.heading, 0., first.bearing);
        plans[last].route.legs[0].1 = drivers[last].clone();
    }
    let mut visible = parked.to_vec();
    let mut slots: Vec<_> = drivers
        .into_iter()
        .enumerate()
        .map(|(i, mut driver)| {
            if yield_ticks > 0 && i != last && trips[i].crosses_bay(&trips[last]) {
                plans[i].give_way(&mut driver, yield_ticks);
            }
            Some(driver.with_radius(plans[i].clearance))
        })
        .collect();
    let mut active = Vec::with_capacity(slots.len());
    // A timed-out or blocked plan is discarded before it can be shown.
    let limit = trips.iter().map(Trip::remaining).fold(0., f32::max) + 30.;
    for tick in 0..(limit * HZ as f32).ceil() as usize {
        visible.truncate(parked.len());
        active.clear();
        for (i, plan) in plans.iter().enumerate() {
            if plan.finished && plan.leaving {
                continue;
            }
            if tick < plan.wait {
                if plan.leaving {
                    active.push(None);
                    visible.push(slots[i].as_ref().unwrap().stationary());
                }
            } else {
                active.push(Some(i));
                visible.push(slots[i].take().unwrap());
            }
        }
        DrivePreview::step_together(&mut visible);
        for (&index, driver) in active.iter().zip(visible.drain(parked.len()..)) {
            let Some(i) = index else { continue };
            let driver = slots[i].insert(driver);
            if !plans[i].finished && !plans[i].advance(driver) {
                return None;
            }
        }
        if plans.iter().all(|p| p.finished) {
            return Some(plans);
        }
    }
    None
}

impl YardLayout {
    pub(crate) fn traffic(
        &mut self,
        formations: &mut [Formation],
        departures: &mut [Departure],
        added: Option<usize>,
    ) {
        let changed = if let Some(index) = added {
            &formations[index]
        } else {
            &departures.last().unwrap().bay
        };
        let flies = |bay: &Formation| {
            catalog().units[bay.card.transport.unwrap_or(bay.card.unit)].can_fly()
        };
        if flies(changed) {
            return;
        }
        let lane = changed.lane();
        let mut trips = Vec::new();
        let mut parked = Vec::new();
        let mut new_trip = None;
        for (index, bay) in formations.iter_mut().enumerate() {
            if flies(bay) || bay.lane() != lane {
                continue;
            }
            if bay
                .arrival
                .as_ref()
                .is_some_and(|arrival| arrival.seconds < arrival.drive.duration())
            {
                let arrival = bay.arrival.as_mut().unwrap();
                let trip = Trip {
                    seconds: arrival.seconds,
                    drive: Arc::make_mut(&mut arrival.drive),
                    leaving: false,
                };
                if Some(index) == added {
                    new_trip = Some(trip);
                } else {
                    trips.push(trip);
                }
            } else {
                let mover = self.parked(bay);
                let radius = self.models[&mover.id].radius * mover.pose.scale.x * METRES;
                parked.push(
                    DrivePreview::new(
                        mover.id,
                        bay.card.veterancy,
                        (mover.pose.translation.xz() * METRES).into(),
                        0.,
                    )
                    .with_radius(radius),
                );
            }
        }
        let last = departures.len().checked_sub(1);
        for (i, out) in departures.iter_mut().enumerate() {
            if flies(&out.bay) || out.bay.lane() != lane {
                continue;
            }
            let seconds = out.elapsed - out.boarding_time();
            let trip = Trip {
                seconds,
                drive: &mut out.drive,
                leaving: true,
            };
            if added.is_none() && Some(i) == last {
                new_trip = Some(trip);
            } else {
                trips.push(trip);
            }
        }
        let Some(new_trip) = new_trip else {
            return;
        };
        if !trips.iter().any(|other| new_trip.meets(other)) {
            return;
        }
        trips.push(new_trip);
        let plans = simulate(&trips, &parked, 0).or_else(|| {
            // Holding the newest departure is unsafe if a neighbour's
            // turning arc sweeps through its bay. Give the occupant a
            // head start, trying short waits first and bounding edit cost.
            let (newest, others) = trips.split_last()?;
            if !newest.leaving || !others.iter().any(|t| t.crosses_bay(newest)) {
                return None;
            }
            [1, 2, 4, 8]
                .into_iter()
                .find_map(|seconds| simulate(&trips, &parked, seconds * HZ))
        });
        if let Some(plans) = plans {
            for (trip, plan) in trips.iter_mut().zip(plans) {
                *trip.drive = plan.route;
            }
        } else {
            // The yard can be too narrow for a pass between occupied bays.
            // Keep the new vehicle at the gate or on its slab until clear.
            let newest = trips.pop().unwrap();
            let wait = trips.iter().map(Trip::remaining).fold(0., f32::max);
            if let Some(i) = added {
                let delay = wait.max(-newest.seconds);
                formations[i].arrival.as_mut().unwrap().seconds = -delay;
            } else {
                newest.drive.hold((wait + newest.seconds).max(0.));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::armoury::muster::{Arrival, ROWS};
    use isle_rules::catalog::Card;
    fn bay(id: &str, x: f32) -> Formation {
        Formation {
            card: Card {
                unit: catalog()
                    .units
                    .iter()
                    .position(|data| data.id == id)
                    .unwrap(),
                transport: None,
                quantity: 1,
                veterancy: 0,
            },
            arrival: None,
            center: vec2(x, ROWS[1].0),
            size: vec2(4., 5.),
        }
    }

    fn arrival(layout: &mut YardLayout, id: &str, x: f32, seconds: f32) -> Formation {
        let mut bay = bay(id, x);
        bay.arrival = Some(Arrival {
            seconds,
            carrier_only: false,
            drive: Arc::new(layout.drive(&bay, false).unwrap()),
        });
        bay
    }

    fn check_clearance(a: &YardDrive, ta: f32, b: &YardDrive, tb: f32) -> usize {
        let required = a.radius() + b.radius();
        let stop = (a.duration() - ta).min(b.duration() - tb);
        let mut last = None;
        let mut shared = 0;
        for i in 0..=(stop * HZ as f32) as usize {
            let t = i as f32 / HZ as f32;
            if ta + t < 0. || tb + t < 0. {
                continue;
            }
            let offset = a.at(ta + t).pos - b.at(tb + t).pos;
            let prior = last.unwrap_or(offset);
            let v = offset - prior;
            let fraction = (-prior.dot(v) / v.length_squared().max(1e-9)).clamp(0., 1.);
            let distance = (prior + v * fraction).length();
            assert!(
                distance + 0.002 >= required,
                "overlap at {t:.2} s, {distance:.4} < {required:.4}"
            );
            last = Some(offset);
            shared += 1;
        }
        shared
    }

    #[test]
    fn oncoming_vehicles_steer_clear_and_finish_at_their_own_gate_and_bay() {
        let mut layout = YardLayout::new(0);
        for (leaving, arriving, elapsed) in [
            ("support_truck", "support_truck_small", 5.),
            ("sdf_behemoth", "sdf_bastion_mbt", 8.),
            ("sdf_scout_carrier", "sdf_transport_truck", 5.),
        ] {
            let bay = bay(leaving, -2.);
            let drive = layout.drive(&bay, true).unwrap();
            let current = drive.at(elapsed);
            let exit = drive.samples.last().unwrap().pos;
            let mut departures = [Departure {
                bay,
                drive,
                elapsed,
            }];
            let mut arrivals = [arrival(&mut layout, arriving, -6., 0.)];
            layout.traffic(&mut arrivals, &mut departures, Some(0));
            let a = &departures[0].drive;
            let b = arrivals[0].arrival.as_ref().unwrap();
            assert_eq!(current, a.at(elapsed));
            assert_eq!(a.samples.last().unwrap().pos, exit);
            assert_eq!(b.drive.samples.last().unwrap().pos, b.drive.parked);
            assert!(
                check_clearance(a, elapsed, &b.drive, b.seconds) > HZ as usize,
                "{leaving} and {arriving} should pass"
            );
        }
    }

    #[test]
    fn neighbouring_departures_clear_each_others_bays_even_between_ticks() {
        let mut layout = YardLayout::new(0);
        for (a, b, x, y, elapsed) in [
            ("sdf_scout_carrier", "sdf_transport_truck", -2., -6., 0.15),
            ("support_truck", "support_truck_small", -6., -2., 1.21),
            ("sdf_behemoth", "sdf_bastion_mbt", 2., 6., 3.),
        ] {
            let mut departures = [(a, x, elapsed), (b, y, 0.)].map(|(id, x, elapsed)| {
                let bay = bay(id, x);
                let drive = layout.drive(&bay, true).unwrap();
                Departure {
                    bay,
                    drive,
                    elapsed,
                }
            });
            let current = departures[0].drive.at(elapsed);
            layout.traffic(&mut [], &mut departures, None);
            let [a, b] = &departures;
            assert_eq!(a.drive.at(elapsed), current);
            check_clearance(&a.drive, elapsed, &b.drive, 0.);
            for out in &departures {
                assert!(out.drive.samples.last().unwrap().pos.x.abs() > WIDTH * METRES / 2.);
            }
        }
    }

    #[test]
    fn rapid_arrivals_wait_outside_a_crowded_gate_without_spawning_on_top_of_each_other() {
        let mut layout = YardLayout::new(0);
        let mut formations = vec![];
        for (i, name) in [
            "support_truck_heavy",
            "support_truck_small",
            "support_truck",
            "sdf_scout_carrier",
        ]
        .into_iter()
        .enumerate()
        {
            formations.push(arrival(
                &mut layout,
                name,
                -2. - 4. * i as f32,
                -0.62 * (i.min(2) as f32),
            ));
            layout.traffic(&mut formations, &mut [], Some(i));
        }
        for (i, bay) in formations.iter().enumerate() {
            let a = bay.arrival.as_ref().unwrap();
            assert_eq!(a.drive.samples.last().unwrap().pos, a.drive.parked);
            for other in &formations[..i] {
                let b = other.arrival.as_ref().unwrap();
                check_clearance(&a.drive, a.seconds, &b.drive, b.seconds);
            }
        }
    }
}

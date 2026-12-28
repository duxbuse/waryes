//! Approach and departure share a clock. At zero a formation is outside
//! the gate. A transport parks before opening its doors and unloading.
mod road;

use super::*;
use crate::hud::armoury::muster::{DURATION, Departure, PARK, TRANSFER};
use road::drive;

#[derive(Debug, Clone, Copy)]
struct Motion {
    pose: Transform,
    remaining: f32,
    yaw: f32,
    progress: f32,
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn fly(bay: &Formation, parked: Transform, seconds: f32, outbound: bool) -> Motion {
    let mut pose = parked;
    let progress = (seconds / PARK).clamp(0., 1.);
    let down = 1. - ease((seconds - 0.48) / 1.60);
    let heading = parked.rotation * Vec3::X;
    // Clear the full overview even when the pad is in an overflow row.
    let edge = if outbound { 33. } else { -26. };
    let run = (parked.translation.z - edge) / heading.z;
    let distance = run * (1. - (seconds / 1.98).clamp(0., 1.)).powi(2);
    pose.translation -= heading * distance;
    pose.translation.y += 4.5 * down;
    let drift = 0.27 * bay.center.x.signum() * down;
    pose.rotation *= Quat::from_rotation_x(drift) * Quat::from_rotation_z(-0.09 * down);
    Motion {
        pose,
        remaining: distance,
        yaw: 0.,
        progress,
    }
}

fn march(bay: &Formation, parked: Transform, seconds: f32, departing: bool) -> Motion {
    let end = parked.translation.xz();
    let lane = bay.lane();
    let south = lane > 15. && bay.center.x.abs() < 3.;
    let gate = if south {
        vec2(bay.center.x.signum() * 0.82, 23.)
    } else {
        vec2(bay.center.x.signum() * (WIDTH * 0.5 + 2.), lane)
    };
    let corner = if south { gate } else { vec2(end.x, lane) };
    let progress = (seconds / DURATION).clamp(0., 1.);
    let u = (progress / 0.9).min(1.);
    let length = gate.distance(corner) + corner.distance(end);
    let remaining = length * (1. - (u + u.powi(6) * (1. - u)));
    let sample = |d: f32| {
        let first = end.distance(corner);
        if d < first {
            end.move_towards(corner, d.max(0.))
        } else {
            corner.move_towards(gate, d - first)
        }
    };
    let sign = if departing { -1. } else { 1. };
    let heading = (sample(remaining - 0.6) - sample(remaining + 0.6)) * sign;
    let mut pose = parked;
    let p = sample(remaining);
    pose.translation.x = p.x;
    pose.translation.z = p.y;
    pose.rotation = Quat::from_rotation_y(-heading.to_angle())
        .slerp(parked.rotation, ease((progress - 0.83) / 0.17));
    Motion {
        pose,
        remaining: remaining * sign,
        yaw: 0.,
        progress,
    }
}

fn transfer(
    gallery: &preview::Gallery,
    faction: usize,
    ride: Parked,
    seconds: f32,
    departing: bool,
) -> (march::Passage, f32) {
    const DOOR_TIME: f32 = 0.2;
    let root = ride.pose * gallery.normalization(ride.id, faction);
    let (threshold, clear) = running::doorway(ride.id);
    let t = seconds - PARK;
    let passage = march::Passage {
        door: root.transform_point(threshold),
        outside: root.transform_point(clear).with_y(0.025),
        progress: ((t - DOOR_TIME) / (TRANSFER - 2. * DOOR_TIME)).clamp(0., 1.),
        departing,
    };
    (passage, ease(t.min(TRANSFER - t) / DOOR_TIME))
}

pub(super) fn draw(
    art: &Art,
    faction: usize,
    bay: &Formation,
    out: Option<&Departure>,
    unit: Parked,
    ride: Option<Parked>,
    mut place: impl FnMut(usize, Transform),
) {
    let mut seconds = out.map_or_else(|| bay.arrival.unwrap().seconds, Departure::remaining);
    let mut departing = out.is_some();
    if seconds > bay.duration() {
        // A replacement carrier is still on its way to collect the squad.
        seconds = PARK - (seconds - bay.duration());
        departing = false;
    }
    let waiting = !departing && bay.arrival.is_some_and(|a| a.carrier_only);
    if waiting {
        place(unit.mesh, unit.pose);
    }
    if seconds < 0. {
        return;
    }
    let squad = models::classify(&catalog().units[unit.id]).squad();
    if let Some(carrier) = ride
        && squad
        && !waiting
        && seconds >= PARK
    {
        let (passage, open) = transfer(&art.previews, faction, carrier, seconds, departing);
        if !running::loading(art, faction, carrier.id, carrier.pose, open, &mut place) {
            place(carrier.mesh, carrier.pose);
        }
        art.previews
            .transfer(unit.id, faction, unit.pose, passage, place);
        return;
    }
    if squad && ride.is_none() && !waiting {
        let step = march(bay, unit.pose, seconds, departing);
        art.previews
            .march(unit.id, faction, step.pose, step.remaining, place);
        return;
    }
    // A removal partway through an approach retraces only the path already
    // covered. A parked vehicle can choose its forward route out of the gate.
    let outbound = departing
        && bay
            .arrival
            .is_none_or(|a| bay.passengers() && (a.seconds >= PARK || a.carrier_only));
    for vehicle in ride.into_iter().chain((!squad && !waiting).then_some(unit)) {
        let Parked { id, mesh, pose } = vehicle;
        let data = &catalog().units[id];
        let moving = if data.can_fly() {
            fly(bay, pose, seconds, outbound)
        } else {
            // Aim and turn about the chassis centre. The bounding box of
            // a tank with a long gun can be well ahead of its track centre.
            let center = art.previews.normalization(id, faction).translation;
            let chassis = pose * Transform::from_translation(center);
            let mut step = drive(
                bay,
                chassis,
                seconds,
                outbound,
                models::Tracks::fitted(models::classify(data)),
            );
            step.pose.translation -= step.pose.rotation * (center * pose.scale);
            step
        };
        if moving.progress >= 1. {
            place(mesh, pose);
        } else if !running::draw(
            art,
            faction,
            id,
            moving.pose,
            (moving.remaining, moving.yaw),
            if departing {
                -moving.progress
            } else {
                moving.progress
            },
            &mut place,
        ) {
            place(mesh, moving.pose);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::armoury::muster::{Muster, ROWS};

    #[test]
    fn tank_pivots_on_its_tracks_then_reverses_without_sliding() {
        let tank = *catalog().starters[0]
            .cards
            .iter()
            .find(|c| catalog().units[c.unit].id == "sdf_bastion_mbt")
            .unwrap();
        let mut deck = catalog().starters[0].clone();
        deck.cards = vec![tank];
        let yard = Muster::new(&deck);
        let bay = &yard.formations()[0];
        let parked = Transform::from_xyz(bay.center.x, 0.025, bay.center.y)
            .with_rotation(Quat::from_rotation_y(-1.10));
        let mut last = drive(bay, parked, 0., false, true);
        let (mut turn, mut reverse) = (0., 0.);
        for i in 1..=432 {
            let next = drive(bay, parked, i as f32 / 120., false, true);
            let delta = next.pose.translation - last.pose.translation;
            let nose = next.pose.rotation * Vec3::X;
            // The signed drive and yaw used by each belt must match the
            // motion on screen, including while the hull is stationary.
            assert!((last.remaining - next.remaining - delta.dot(nose)).abs() < 1e-4);
            let prior = (last.pose.rotation * Vec3::X).xz();
            let angle = motion::gap(prior.to_angle(), nose.xz().to_angle());
            assert!((next.yaw - last.yaw - angle).abs() < 1e-4);
            assert!(
                delta.dot(next.pose.rotation * Vec3::Z).abs() < 0.0001,
                "lateral slide {delta:?}"
            );
            if delta.length() < 0.0001 {
                turn += (last.pose.rotation * Vec3::X).distance(nose);
            }
            reverse += (-delta.dot(nose)).max(0.);
            last = next;
        }
        assert!(turn > 1. && reverse > 3.9, "{turn} {reverse}");
    }

    #[test]
    fn a_drive_crosses_the_correct_gate_before_turning_and_braking() {
        let deck = crate::hud::armoury::muster::capacity::maximum(0, false);
        let muster = Muster::new(&deck);
        for bay in muster.formations() {
            let parked = Transform::from_xyz(bay.center.x, 0.025, bay.center.y)
                .with_rotation(Quat::from_rotation_y(-1.1));
            let mut previous = drive(bay, parked, 0., false, true);
            assert!(previous.pose.translation.x.abs() > WIDTH * 0.5);
            assert_eq!(previous.pose.translation.z, bay.lane());
            for frame in 1..=216 {
                let step = drive(bay, parked, frame as f32 / 60., false, true);
                assert_eq!(step.pose.translation.y, parked.translation.y);
                assert!(step.pose.translation.distance(previous.pose.translation) < 0.6);
                assert!((step.remaining - previous.remaining).abs() < 0.6);
                if (step.pose.translation.x - bay.center.x).abs() > 2.5 {
                    assert!((step.pose.translation.z - bay.lane()).abs() < 1e-5);
                }
                previous = step;
            }
            assert_eq!(previous.progress, 1.);
            assert_eq!(previous.remaining, 0.);
            assert!(
                previous
                    .pose
                    .translation
                    .abs_diff_eq(parked.translation, 1e-5)
            );
            assert!(previous.pose.rotation.dot(parked.rotation).abs() > 0.999999);
        }
    }

    #[test]
    fn wheeled_turns_follow_the_rolling_axis_in_both_directions() {
        let yard = Muster::new(&crate::hud::armoury::muster::capacity::maximum(0, false));
        for bay in yard.formations() {
            let parked = Transform::from_xyz(bay.center.x, 0.025, bay.center.y)
                .with_rotation(Quat::from_rotation_y(-1.32));
            for outbound in [false, true] {
                let mut last = drive(bay, parked, 0., outbound, false);
                for frame in 1..=432 {
                    let next = drive(bay, parked, frame as f32 / 120., outbound, false);
                    let delta = next.pose.translation - last.pose.translation;
                    let direction = last.pose.rotation.slerp(next.pose.rotation, 0.5);
                    let distance = last.remaining - next.remaining;
                    assert!(delta.distance(direction * Vec3::X * distance) < 0.0005);
                    last = next;
                }
            }
        }
    }

    #[test]
    fn infantry_cover_real_ground_and_aircraft_touch_down_before_the_rotors_stop() {
        let deck = catalog().starters[0].clone();
        let yard = Muster::new(&deck);
        let squad = &yard.formations()[0];
        assert_eq!(squad.center.y, ROWS[4].0);
        let parked = Transform::from_xyz(squad.center.x, 0.025, squad.center.y)
            .with_rotation(Quat::from_rotation_y(-1.41));
        let enter = march(squad, parked, 0.36, false);
        let mid = march(squad, parked, 2.1, false);
        let last = march(squad, parked, DURATION, false);
        assert!(enter.pose.translation.z > 20.);
        assert!(enter.remaining > mid.remaining && mid.remaining > 1.);
        assert!(last.pose.translation.abs_diff_eq(parked.translation, 0.001));
        // Slerp can return -q, which is the same orientation as q.
        assert!(last.pose.rotation.dot(parked.rotation).abs() > 0.999999);
        let back = march(squad, parked, 2.1, true);
        assert_eq!(back.pose.translation, mid.pose.translation);
        assert!(back.remaining < 0.);
        assert!((back.pose.rotation * Vec3::X).dot(mid.pose.rotation * Vec3::X) < -0.999);
        assert!(march(squad, parked, 0., true).pose.translation.z > 22.);
        let lift = yard.formations().iter().find(|b| b.helicopter()).unwrap();
        let airborne = fly(lift, parked, 0., false);
        let touchdown = fly(lift, parked, 2.1, true);
        assert!(airborne.pose.translation.y > parked.translation.y + 4.);
        assert_eq!(touchdown.pose.translation, parked.translation);
        assert!(touchdown.progress < 1.);
        assert_eq!(fly(lift, parked, 2.6, true).progress, 1.);
        let takeoff = fly(lift, parked, 1.2, true);
        assert!(takeoff.pose.translation.y > parked.translation.y);
        assert!(takeoff.pose.translation.z > parked.translation.z);
        assert!(fly(lift, parked, 0., true).pose.translation.z > 32.);
    }
}

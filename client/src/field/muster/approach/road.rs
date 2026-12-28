//! Chassis centreline and the signed distance and heading used by the field
//! renderer. Both belts must roll to a stop before a tracked vehicle pivots.
use super::*;

pub(super) fn drive(
    bay: &Formation,
    parked: Transform,
    seconds: f32,
    outbound: bool,
    tracked: bool,
) -> Motion {
    let nose = (parked.rotation * Vec3::X).xz();
    let end = parked.translation.xz();
    let lane = bay.lane();
    let entry = vec2(bay.center.x.signum() * (WIDTH * 0.5 + 3.), lane);
    // Intersect the lane with the actual parking axis. For a nose-out
    // space this puts the pivot beyond the bay, ready for a straight reverse.
    let depth = (end.y - lane) / nose.y;
    let junction = end - nose * depth;
    let road = Vec2::X * (junction.x - entry.x).signum();
    let gear = depth.signum();
    let road_gear = if outbound { -1. } else { 1. };
    let ahead = road * road_gear;
    let yaw = motion::gap(nose.to_angle(), ahead.to_angle());
    // A wheeled vehicle rolls around a tangent arc instead of turning
    // on the spot. Backing into a space starts the arc in reverse gear.
    let radius = if tracked { 0. } else { 1.2 };
    let cut = radius * (yaw.abs() * 0.5).tan();
    let tangent = ahead * gear;
    let brake = junction - tangent * cut;
    let into_bay = depth - gear * cut;
    let road_length = entry.distance(brake);
    let arc_length = radius * yaw.abs();

    let run_time = road_length / 15.;
    let turn_time = 0.13 + yaw.abs() / 3.2;
    let park_time = 0.12 + into_bay.abs() / if gear < 0. { 6.5 } else { 10. };
    let duration = if bay.passengers() { PARK } else { DURATION };
    let progress = (seconds / duration).clamp(0., 1.);
    let time = progress * (run_time + turn_time + park_time);
    let (position, remaining, turn) = if time < run_time {
        let u = time / run_time;
        let u = u + u.powi(3) * (1. - u);
        (
            entry.lerp(brake, u),
            road_gear * road_length * (1. - u) + gear * arc_length + into_bay,
            yaw,
        )
    } else if time < run_time + turn_time {
        let u = ease((time - run_time) / turn_time);
        let direction = Vec2::from_angle(-yaw * u).rotate(tangent);
        let offset = (direction - tangent).perp() * (radius * yaw.signum());
        (
            brake + offset,
            gear * arc_length * (1. - u) + into_bay,
            yaw * (1. - u),
        )
    } else {
        let remaining = into_bay * (1. - ease((time - run_time - turn_time) / park_time));
        (end - nose * remaining, remaining, 0.)
    };
    let mut pose = parked;
    pose.translation.x = position.x;
    pose.translation.z = position.y;
    pose.rotation = Quat::from_rotation_y(-turn) * parked.rotation;
    Motion {
        pose,
        remaining,
        yaw: turn,
        progress,
    }
}

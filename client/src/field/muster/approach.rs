//! Approach and departure share a clock. At zero a formation is outside
//! the gate. A transport parks before opening its doors and unloading.
pub(super) mod road;

use super::*;
use crate::hud::armoury::muster::{Departure, TRANSFER};

#[derive(Debug, Clone, Copy)]
struct Motion {
    pose: Transform,
    remaining: f32,
    yaw: f32,
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn transfer(
    gallery: &preview::Gallery,
    faction: usize,
    ride: Parked,
    t: f32,
    departing: bool,
) -> (march::Passage, f32) {
    const DOOR_TIME: f32 = 0.2;
    let root = ride.pose * gallery.normalization(ride.id, faction);
    let (threshold, clear) = running::doorway(ride.id);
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
    let (drive, seconds, departing) = if let Some(out) = out
        && out.boarding_time() - out.elapsed <= TRANSFER
    {
        (&out.drive, out.elapsed - out.boarding_time(), true)
    } else {
        // A replacement carrier continues to its waiting squad even if
        // the player removes the card before pickup.
        let incoming = bay.arrival.as_ref().expect("active arrival");
        let elapsed = out.map_or(0., |d| d.elapsed);
        (incoming.drive.as_ref(), incoming.seconds + elapsed, false)
    };
    let transfer_time = if departing {
        -seconds
    } else {
        seconds - drive.duration()
    };
    let waiting = !departing && bay.arrival.as_ref().is_some_and(|a| a.carrier_only);
    if waiting {
        place(unit.mesh, unit.pose);
    }
    let squad = models::classify(&catalog().units[unit.id]).squad();
    if let Some(carrier) = ride
        && squad
        && !waiting
        && transfer_time >= 0.
        && (!departing || transfer_time > 0.)
    {
        let (passage, open) = transfer(&art.previews, faction, carrier, transfer_time, departing);
        if !running::loading(art, faction, carrier.id, carrier.pose, open, &mut place) {
            place(carrier.mesh, carrier.pose);
        }
        art.previews
            .transfer(unit.id, faction, unit.pose, passage, place);
        return;
    }
    if seconds < 0. {
        return;
    }
    let Parked { id, mesh, pose } = ride.unwrap_or(unit);
    let center = art.previews.normalization(id, faction).translation;
    let moving = drive.motion(pose, center, seconds);
    if squad && ride.is_none() {
        art.previews
            .march(id, faction, moving.pose, moving.remaining, place);
        return;
    }

    // A towed piece follows its own carrier's route and parking clock.
    if ride.is_some() && !squad && !waiting {
        let relative = pose.rotation.inverse() * unit.pose.rotation;
        let offset = pose.rotation.inverse() * (unit.pose.translation - pose.translation);
        place(
            unit.mesh,
            Transform {
                translation: moving.pose.translation + moving.pose.rotation * offset,
                rotation: moving.pose.rotation * relative,
                ..unit.pose
            },
        );
    }
    let rotor_time = if departing {
        -seconds
    } else {
        drive.duration() - seconds
    };
    if !running::draw(
        art,
        faction,
        id,
        moving.pose,
        (moving.remaining, moving.yaw),
        rotor_time,
        &mut place,
    ) {
        place(mesh, moving.pose);
    }
}

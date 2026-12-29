//! Reuse the actual chassis, with a separate, unmarked finish. No unit
//! handles, tactical markers, pose extrapolation or selection proxies.
use super::*;
use feedback::{AIR_WRECK_LIFETIME, BURN_LIFETIME, Burn, HullPose, shot_seed};
use models::Kind;

use isle_rules::AircraftFall;

// Only the filtered snapshot can tell us whether a ground chassis still
// exists. A kill report can outlive a wreck cleared by the next shell.
pub(super) fn sites(g: &Game) -> impl DoubleEndedIterator<Item = (Burn, bool)> {
    let s = g.state();
    let temporary = g
        .feedback
        .burns
        .iter()
        .filter(|b| !catalog().units[b.kind].leaves_wreck())
        .map(|&b| (b, false));
    let hulls = s.wrecks.iter().map(|w| {
        let burn = Burn {
            unit_id: w.id,
            id: w.id,
            pos: w.pos,
            kind: w.kind,
            age: s.tick.saturating_sub(w.tick) as f32 / HZ as f32,
            pose: HullPose {
                heading: w.heading,
                turret: w.turret,
                vanguard: w.vanguard,
            },
            ..default()
        };
        (burn, true)
    });
    temporary.chain(hulls)
}

// The same path drives the fuselage, hot trail and final wreck. Cull
// departures before touching terrain beyond the playable boundary.
pub(super) fn airframe(g: &Game, fall: AircraftFall, age: f32) -> Option<Vec3> {
    let pos = Vec2::from(fall.position(age));
    if pos.abs().max_element() > g.map().size * 0.5 {
        return None;
    }
    let p = pos * g.scale();
    let y = terrain::surface(g, p) + fall.altitude(age) * g.scale();
    Some(vec3(p.x, y, p.y))
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

pub(super) fn sink(age: f32) -> f32 {
    ease(1. - (BURN_LIFETIME - age) / 7.)
}

// Field tag layout in finish.wesl. Keep the sentinel after the metal cools.
pub(super) fn tag(age: f32, breakup: f32) -> u32 {
    let heat = (0.19 + 0.81 * (-age * 1.8).exp()) * (1. - age / 9.).max(0.);
    1 | (((heat * 255.).round() as u32) << 8) | (((breakup * 255.).round() as u32) << 16)
}

fn pivot(axis: Vec3, turn: Quat) -> Transform {
    Transform::from_translation(axis - turn * axis).with_rotation(turn)
}

impl Painter<'_> {
    pub(super) fn wrecks(&self, art: &Art, mut place: impl FnMut(usize, Transform, u32)) {
        let g = self.g;
        if atmosphere::wreck_detail(g) == 0. {
            return;
        }
        let scale = g.scale();
        let view = self.visible.inflate(90. * scale);
        for (b, persistent) in sites(g) {
            let p = Vec2::from(b.fall.map_or(b.pos, |fall| fall.position(b.age))) * scale;
            if b.age < 0. || b.train_owner.is_some() || !view.contains(p) {
                continue;
            }
            let kind = models::classify(&catalog().units[b.kind]);
            if kind.squad() {
                continue;
            }
            let index = if b.pose.vanguard {
                art.supply_variants.get(&b.kind).copied().unwrap_or(b.kind)
            } else {
                b.kind
            };
            let rig = &art.rigs[index];
            let k = kind.metres() * scale;
            let seed = shot_seed(b.id);
            let side = if seed > 0.5 { 1. } else { -1. };
            let t = b.age;
            if let Some(fall) = b.fall {
                let Some(point) = airframe(g, fall, t) else {
                    continue;
                };
                let elapsed = t - fall.duration();
                let flight = t.min(fall.duration());
                let crush = ease(elapsed / 0.36);
                let sink = if elapsed >= 0. && !g.map().ground(fall.touchdown()) {
                    if elapsed >= 0.64 {
                        continue;
                    }
                    ease(elapsed / 0.64)
                } else {
                    ease(1. - (AIR_WRECK_LIFETIME - elapsed) / 3.)
                };
                // A jet keeps its nose nearer the velocity vector. A rotor
                // failure allows the slower airframe to yaw as it rolls.
                let (yaw, pitch) = if kind == Kind::Jet {
                    (0.10, 0.36)
                } else {
                    (0.56, 0.96)
                };
                let spin = Quat::from_rotation_z(-pitch * flight)
                    * Quat::from_rotation_x(side * (1.38 + seed) * flight);
                let rest = Quat::from_rotation_z(-0.33) * Quat::from_rotation_x(side * 1.52);
                let attitude =
                    Transform::from_translation(point - Vec3::Y * k * (0.5 * crush + 3. * sink))
                        .with_rotation(Quat::from_rotation_y(side * yaw * flight - b.pose.heading))
                        .with_scale(Vec3::splat(k));
                let body = attitude * pivot(Vec3::Y * 0.8, spin.slerp(rest, crush));
                let tear = 0.27 * ease((t - 0.42) / 1.04) + 0.15 * crush;
                place(rig.body, body, tag(t, tear));
                if let Some(rotor) = rig.mount {
                    let coast = t.min(0.7);
                    let turn = Quat::from_rotation_y(19. * coast * (1.4 - coast));
                    place(
                        rotor,
                        body * Transform::from_rotation(turn),
                        tag(t, 0.51 * ease(t / 1.4) + 0.16 * crush),
                    );
                }
                continue;
            }

            // The suspension compresses before the turret comes down on a
            // broken bearing. Keep the ground footprint through both motions.
            let ground = self.ground(p);
            let duration = 0.38 + 0.038 * kind.metres();
            let settled = ease(t / duration);
            let (roll, pitch, drop) = match kind {
                Kind::Walker => (0.22, -1.31, 0.25),
                Kind::Bike => (1.32, 0., 0.22),
                _ => (0.10 + seed * 0.06, -0.072, -0.17),
            };
            let lift = vehicle_lift(g, p / scale) + 4.905 * t * (0.27 - t).max(0.);
            let sinking = if persistent { 0. } else { sink(t) };
            let y = lift * scale + k * (drop * settled - 4. * sinking);
            let tilt = self.ground_rotation(p, k, b.pose.heading)
                * Quat::from_rotation_x(side * roll * settled)
                * Quat::from_rotation_z(pitch * settled);
            let body = Transform::from_translation(ground + Vec3::Y * y)
                .with_rotation(tilt)
                .with_scale(k * vec3(1., 1. - 0.16 * settled, 1.));
            let charred = tag(t, 0.);
            let mut draw = |part, pose| place(part, pose, charred);
            draw(rig.body, body);
            art.tracks
                .draw(kind, self.metres_per_pixel, (0., 0.), body, &mut draw);
            art.wheels
                .draw(kind, 0, self.metres_per_pixel, (0., 0.), body, &mut draw);
            if let Some(mount) = rig.mount {
                let topple = ease((t - 0.07) / (duration * 1.08));
                let height = kind.tank_muzzle().map_or(1.3, |tip| tip.y);
                let turn = Quat::from_rotation_x(side * topple * 0.30)
                    * Quat::from_rotation_y(-b.pose.turret + side * topple * 0.24);
                let mut broken = pivot(Vec3::Y * (height - 0.3), turn);
                let flight = duration * 1.15;
                let rise = 4.905 * t * (flight - t).max(0.) / kind.metres();
                broken.translation += vec3(-0.12, -0.16, -side * 0.36) * topple + Vec3::Y * rise;
                let turret = body * broken;
                draw(mount, turret);
                if let Some(gun) = rig.barrel {
                    let sag = Quat::from_rotation_z(-topple * 0.34);
                    let barrel = pivot(vec3(0.7, height, 0.), sag);
                    draw(gun, turret * barrel);
                }
            }
        }
    }
}

#[test]
fn clearing_a_fresh_wreck_stops_its_hull_and_smoke_even_with_the_kill_still_on_tape() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.view.state.phase = Phase::Playing;
    let wreck = isle_rules::Wreck {
        id: 41,
        kind: catalog()
            .units
            .iter()
            .position(|u| u.id == "sdf_bastion_mbt")
            .unwrap(),
        ..default()
    };
    g.view.state.wrecks.push(wreck);
    g.feedback.burns.push_back(Burn {
        id: 77,
        unit_id: wreck.id,
        kind: wreck.kind,
        age: 2.,
        ..default()
    });
    assert_eq!(sites(&g).count(), 1);
    g.view.state.wrecks.clear();
    assert_eq!(sites(&g).count(), 0);
}

#[test]
fn a_stationary_helicopter_has_no_random_sideways_drift_at_touchdown() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    let fall = AircraftFall::new(4, 0, [-3460., 812.], [0.; 2], 42.);
    let landed = airframe(&g, fall, 4.).unwrap();
    assert_eq!(landed.xz(), Vec2::from(fall.origin) * g.scale());
}

#[test]
fn an_aircraft_leaving_the_map_has_no_wreck_on_the_boundary() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    let fall = AircraftFall::new(4, 0, [g.map().size * 0.5 - 10., 0.], [150., 0.], 64.);
    assert!(airframe(&g, fall, 0.).is_some());
    assert!(airframe(&g, fall, fall.duration()).is_none());
}

#[test]
fn a_falling_airframe_carries_its_velocity_to_the_reported_ground_strike() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    for kind in [Kind::Lift, Kind::Jet] {
        let v = if kind == Kind::Jet {
            [185., 9.]
        } else {
            [-42., 18.]
        };
        let fall = AircraftFall::new(2, 0, [-3460., 812.], v, kind.altitude());
        let burn = feedback::Burn {
            id: 12,
            pos: fall.origin,
            kind: catalog()
                .units
                .iter()
                .position(|u| models::classify(u) == kind)
                .unwrap(),
            fall: Some(fall),
            ..default()
        };
        let start = airframe(&g, fall, 0.).unwrap();
        assert!(
            (start.y - terrain::surface(&g, start.xz()) - kind.altitude() * g.scale()).abs() < 1e-4
        );
        let moving = airframe(&g, fall, 0.7).unwrap();
        let velocity = (moving.xz() - start.xz()) / g.scale() / 0.7;
        assert!(velocity.distance(Vec2::from(v)) < 0.1 * Vec2::from(v).length());
        let landed = airframe(&g, fall, fall.duration()).unwrap();
        assert_eq!(landed.xz(), Vec2::from(fall.touchdown()) * g.scale());
        assert!((landed.y - terrain::surface(&g, landed.xz())).abs() < 1e-4);
        assert_eq!(airframe(&g, fall, 10.).unwrap(), landed);
        let mut feedback = feedback::Feedback::default();
        feedback.restore_burns(&[(0, burn)], f64::from(HZ) * 17.);
        assert_eq!(feedback.burns.len(), 1);
        assert!(feedback.new.is_empty() && feedback.active.is_empty());
        feedback.restore_burns(&[(0, burn)], f64::from(HZ) * 28.);
        assert!(feedback.burns.is_empty());
    }
}

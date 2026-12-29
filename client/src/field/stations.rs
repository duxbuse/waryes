//! One station may have several moving parts and several launch points.
//! Store the immutable mesh once and animate only the transforms in view.
use super::*;

pub(super) struct Station {
    mesh: usize,
    slot: usize,
    tip: Option<Vec3>,
    ordinal: usize,
    count: usize,
    motion: fn(&models::Action) -> Transform,
}

pub(super) fn build(
    mut parts: Vec<models::Detail>,
    mut store: impl FnMut(Mesh) -> usize,
) -> Vec<Station> {
    parts.sort_by_key(|d| d.slot);
    let mut stations = Vec::with_capacity(parts.len());
    let mut it = parts.into_iter().peekable();
    while let Some(first) = it.peek() {
        let slot = first.slot;
        let start = stations.len();
        let mut count = 0;
        while let Some(d) = it.next_if(|d| d.slot == slot) {
            stations.push(Station {
                mesh: store(d.mesh),
                slot,
                tip: d.tip,
                ordinal: count,
                count: 1,
                motion: d.motion,
            });
            count += usize::from(d.tip.is_some());
        }
        for s in &mut stations[start..] {
            s.count = count;
        }
    }
    stations
}

pub(super) fn draw(
    parts: &[Station],
    root: Transform,
    mut action: impl FnMut(usize) -> models::Action,
    mut place: impl FnMut(usize, Transform),
    mut register: impl FnMut(usize, Muzzle),
) {
    let mut last = None;
    let mut state = models::Action::default();
    for part in parts {
        if last != Some(part.slot) {
            state = action(part.slot);
            // Accessory-only groups follow the main barrel's cell index.
            if part.count > 0 {
                state.index %= part.count;
            }
            last = Some(part.slot);
        }
        let pose = (part.motion)(&state);
        if let Some(p) = part.tip
            && state.index == part.ordinal
        {
            let socket = if pose.scale == Vec3::ZERO {
                (part.motion)(&models::Action::default())
            } else {
                pose
            };
            let world = root * socket;
            register(
                part.slot,
                Muzzle {
                    tip: world.transform_point(p),
                    forward: (world.rotation * Vec3::X).xz(),
                },
            );
        }
        if pose.scale != Vec3::ZERO {
            place(part.mesh, root * pose);
        }
    }
}

#[test]
fn every_fitted_profile_keeps_its_firing_origins_when_animated() {
    for u in &catalog().units {
        let kind = models::classify(u);
        if kind.squad() || u.category == "RAIL" {
            continue;
        }
        let outfit = models::outfit(0, u);
        let tube = outfit.parts.barrel.is_some() && kind.tank_muzzle().is_some();
        let parts = build(outfit.details, |_| 0);
        for i in 0..8 {
            let mut seen = vec![false; u.weapons.len()];
            if tube {
                seen[0] = true;
            }
            let t = i as f32 / 7.;
            draw(
                &parts,
                Transform::IDENTITY,
                |_| models::Action {
                    time: t * 4.,
                    age: t,
                    aimed: true,
                    yaw: t - 0.5,
                    pitch: 0.37,
                    turret: 1.7 * t,
                    load: 1. - t,
                    land: t,
                    service: t,
                    distance: 6. * t,
                    turn: t,
                    stow: t,
                    index: i,
                    bank: t,
                    speed: t - 0.25,
                    kick: 1. - t,
                },
                |_, pose| assert!(pose.is_finite(), "{} {i}", u.id),
                |slot, Muzzle { tip, .. }| {
                    assert!(
                        tip.is_finite() && tip.length() < 15.,
                        "{} {slot}: {tip:?}",
                        u.id
                    );
                    assert!(!seen[slot], "{} duplicates slot {slot}", u.id);
                    seen[slot] = true;
                },
            );
            assert!(
                seen.iter().all(|b| *b),
                "{} missing weapon sockets: {seen:?}",
                u.id
            );
        }
    }
}

#[test]
fn separate_aa_barrels_alternate_recoil_and_emit_from_the_active_bore() {
    let unit = catalog()
        .units
        .iter()
        .find(|u| u.id == "sdf_skywatch")
        .unwrap();
    let stations = build(models::outfit(0, unit).details, |_| 0);
    let shot = |index, kick| {
        let mut muzzle = Vec3::ZERO;
        draw(
            &stations,
            Transform::IDENTITY,
            |_| models::Action {
                index,
                kick,
                ..default()
            },
            |_, _| {},
            |_, p| muzzle = p.tip,
        );
        muzzle
    };
    assert!((shot(0, 0.).z - shot(1, 0.).z).abs() > 0.65);
    for index in 0..2 {
        assert!(shot(index, 1.).x < shot(index, 0.).x - 0.15);
    }
}

#[test]
fn sibling_chassis_have_distinct_hard_structure_before_mounts_are_fitted() {
    use models::Kind::*;
    let mut hulls: Vec<(String, Vec<[f32; 3]>)> = Vec::new();
    let mut clones = Vec::new();
    for u in &catalog().units {
        let k = models::classify(u);
        if !(k.tank_muzzle().is_some()
            || matches!(k, TrackedAA | Towed | FieldGun | Battery | Walker))
        {
            continue;
        }
        let body = models::outfit(0, u).parts.body;
        let points = body
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap()
            .to_vec();
        if let Some((name, _)) = hulls.iter().find(|(_, p)| *p == points) {
            clones.push((name.to_owned(), u.id.clone()));
        }
        hulls.push((u.id.clone(), points));
    }
    assert!(clones.is_empty(), "Shared naked chassis: {clones:?}");
}

#[test]
fn a_barrage_cycles_every_rocket_cell_and_has_a_separate_bow() {
    let u = catalog()
        .units
        .iter()
        .find(|u| u.id == "sdf_barrage_launcher")
        .unwrap();
    let stations = build(models::outfit(0, u).details, |_| 0);
    let mut tips = Vec::new();
    for round in 0..8 {
        draw(
            &stations,
            Transform::IDENTITY,
            |_| models::Action {
                index: round,
                ..default()
            },
            |_, _| {},
            |slot, p| {
                if slot == 0 {
                    tips.push(p.tip)
                }
            },
        );
    }
    assert_eq!(tips.len(), 8);
    for (i, p) in tips.iter().enumerate() {
        assert!(!tips[..i].contains(p), "tube reused on round {i}");
    }
    assert!(tips.windows(2).all(|w| w[0].z * w[1].z < 0.));
}

#[test]
fn kinetic_suit_cycles_five_independent_slides_under_two_shoulders() {
    let unit = catalog()
        .units
        .iter()
        .find(|u| u.id == "vanguard_exo_armor_kinetic")
        .unwrap();
    let parts = models::outfit(0, unit).details;
    let guns: Vec<_> = parts.iter().filter(|p| p.tip.is_some()).collect();
    assert_eq!(guns.len(), 5);
    for i in 0..5 {
        let a = models::Action {
            age: 0.042,
            index: i,
            ..default()
        };
        for (j, part) in guns.iter().enumerate() {
            let p = part.tip.unwrap();
            let dx = p.x - (part.motion)(&a).transform_point(p).x;
            if i == j {
                assert!(dx > 0.224);
            } else {
                assert!(dx.abs() < 0.001);
            }
        }
    }
}

#[test]
fn missile_noses_follow_the_rack_and_the_active_socket_clears_then_reseats() {
    let u = catalog()
        .units
        .iter()
        .find(|u| u.id == "vanguard_missile_tank")
        .unwrap();
    let parts = build(models::outfit(0, u).details, |_| 0);
    for i in 0..8 {
        let sample = |age: f32| {
            let mut count = 0;
            draw(
                &parts,
                Transform::IDENTITY,
                |_| models::Action {
                    age,
                    index: i,
                    turret: 0.62,
                    pitch: 0.134,
                    ..default()
                },
                |_, _| count += 1,
                |_, _| {},
            );
            count
        };
        assert_eq!(sample(0.09) + 1, sample(1.3));
    }
}

#[test]
fn related_airframes_and_carriers_keep_distinct_movement_with_the_same_orders() {
    let motion = |id: &str| {
        let u = catalog().units.iter().find(|u| u.id == id).unwrap();
        let parts = models::outfit(0, u).details;
        (0..8)
            .map(|i| {
                let t = i as f32 / 7.;
                let a = models::Action {
                    time: t * 3.,
                    speed: t,
                    service: t,
                    age: t,
                    aimed: i > 4,
                    load: t,
                    yaw: 0.51,
                    pitch: 0.37,
                    ..default()
                };
                parts
                    .iter()
                    .filter_map(|p| {
                        let pose = (p.motion)(&a);
                        (pose != (p.motion)(&default())).then_some(pose)
                    })
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>()
    };
    for (a, b) in [
        ("sdf_falcon_aa", "vanguard_raven_aa"),
        ("sdf_command_lift", "vanguard_command_lift"),
        ("sdf_horizon", "vanguard_zenith"),
        ("sdf_cloudguard", "vanguard_skyguard"),
        ("vanguard_storm_transport", "vanguard_apc_mk1"),
    ] {
        assert!(
            motion(a) != motion(b),
            "{a} and {b} have identical moving parts"
        );
    }
}

use super::*;
use isle_rules::catalog::catalog;

fn outfit(id: &str) -> Outfit {
    let unit = catalog().units.iter().find(|u| u.id == id).unwrap();
    refit(
        unit,
        classify(unit),
        LIVERY[0],
        unit.id.starts_with("vanguard_"),
    )
}

#[test]
fn mark_three_transports_aim_each_weapon_from_its_own_mount() {
    for id in [
        "sdf_centurion_mk3",
        "sdf_wheeled_apc_mk3",
        "vanguard_heavy_ifv_mk3",
        "vanguard_apc_mk3",
    ] {
        let model = outfit(id);
        let tips = [0, 1, 2].map(|slot| {
            let gun = model
                .details
                .iter()
                .find(|d| d.slot == slot && d.tip.is_some())
                .expect(id);
            let tip = gun.tip.unwrap();
            let moved = (gun.motion)(&Action {
                yaw: FRAC_PI_2,
                ..default()
            })
            .transform_point(tip);
            assert!(moved.distance(tip) > 0.4);
            tip
        });
        assert!(tips[1].z * tips[2].z < 0.);
    }
}

#[test]
fn scout_rider_does_not_inherit_an_assault_saw() {
    let bike = outfit("vanguard_recon_bike");
    let assault = outfit("vanguard_spur");
    assert_eq!(
        bike.parts.body.count_vertices(),
        assault.parts.body.count_vertices()
    );
    assert!(!bike.details.iter().any(|part| part.slot == 1));
    let saw = assault.details.iter().find(|part| part.slot == 1).unwrap();
    let attack = Action {
        age: 0.12,
        kick: 0.6,
        ..default()
    };
    assert_ne!((saw.motion)(&attack).rotation, Quat::IDENTITY);
}

#[test]
fn launcher_tips_stay_on_the_moving_tubes_and_clear_the_cab() {
    let model = outfit("sdf_cloudguard");
    let tubes: Vec<_> = model.details.iter().filter(|d| d.tip.is_some()).collect();
    assert_eq!(tubes.len(), 6);
    for (i, d) in tubes.iter().enumerate() {
        let tip = d.tip.unwrap();
        assert!(
            tubes[..i]
                .iter()
                .all(|other| tip.distance(other.tip.unwrap()) > 0.31)
        );
        for pitch in [0., 0.42, 1.] {
            let action = Action {
                pitch,
                yaw: 0.7,
                ..default()
            };
            let pose = (d.motion)(&action);
            let p = pose.transform_point(tip);
            let centre = vec3(-0.456, 1.757, 0.);
            assert!((p - centre).dot(vec3(0.7f32.cos(), 0., 0.7f32.sin())) > 1.);
            assert!(p.y > 2.4);
            let rim = d
                .mesh
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
                .unwrap();
            assert!(
                rim.iter()
                    .map(|&v| pose.transform_point(v.into()).distance(p))
                    .any(|r| r < 0.08)
            );
        }
    }
}

#[test]
fn supply_capacity_changes_the_load_and_service_lowers_the_platform() {
    let heights = [
        "support_truck_small",
        "support_truck",
        "support_truck_heavy",
    ]
    .map(|id| {
        let truck = outfit(id);
        let lift = truck.details.iter().find(|d| d.tip.is_none()).unwrap();
        let edge = vec3(-2.554, 1.883, 0.);
        let down = (lift.motion)(&Action {
            service: 1.,
            ..default()
        })
        .transform_point(edge);
        assert!(down.x < -3.4 && (down.y - 0.981).abs() < 1e-4);
        truck
            .assembled()
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap()
            .iter()
            .filter(|p| p[0] < -1.35)
            .map(|p| p[1])
            .fold(0., f32::max)
    });
    assert!(
        heights[0] < heights[1] && heights[1] < heights[2],
        "{heights:?}"
    );
}

#[test]
fn delivered_pallets_leave_the_bed_and_skimmer_hatch_opens_for_boarding() {
    let truck = outfit("support_truck");
    let count = |load| {
        truck
            .details
            .iter()
            .filter(|d| (d.motion)(&Action { load, ..default() }).scale != Vec3::ZERO)
            .count()
    };
    assert!(count(1.) > count(0.5) && count(0.5) > count(0.));
    let skimmer = outfit("vanguard_scout_skimmer");
    assert!(skimmer.details.iter().any(|d| {
        (d.motion)(&Action {
            service: 1.,
            ..default()
        })
        .rotation
            != Quat::IDENTITY
    }));
}

#[test]
fn radar_canisters_stay_fixed_when_their_lids_swing_out() {
    let radar = outfit("sdf_horizon");
    let cells: Vec<_> = radar.details.iter().filter(|d| d.tip.is_some()).collect();
    assert_eq!(cells.len(), 4);
    for (index, cell) in cells.iter().enumerate() {
        let a = Action {
            index,
            age: 0.,
            ..default()
        };
        let p = cell.tip.unwrap();
        assert_eq!((cell.motion)(&a).transform_point(p), p);
        assert_eq!(
            radar
                .details
                .iter()
                .filter(|d| d.tip.is_none() && (d.motion)(&a).rotation != Quat::IDENTITY)
                .count(),
            1
        );
    }
}

#[test]
fn canvas_buckles_reach_the_bed_on_both_sides() {
    for id in ["sdf_transport_truck", "vanguard_supply_transport"] {
        let model = outfit(id);
        let points = model
            .parts
            .body
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        for x in [-1.504, -1.06, -0.613] {
            for s in [-1., 1.] {
                let reaches = |z: f32| {
                    points.iter().any(|p| {
                        (p[0] - x).abs() < 0.09
                            && (p[1] - 1.219).abs() < 0.065
                            && (p[2] * s - z).abs() < 0.033
                    })
                };
                assert!(
                    reaches(0.75) && reaches(1.025),
                    "{id}: strap at {x}, side {s}"
                );
            }
        }
    }
}

#[test]
fn variants_have_different_fixed_bodywork_under_identical_paint() {
    // Ignore detail meshes. Empty trucks, stripped command cars and AA
    // platforms must remain identifiable below the moving equipment.
    for pair in [
        ["sdf_centurion_mk1", "vanguard_heavy_ifv_mk1"],
        ["sdf_wheeled_apc_mk1", "vanguard_apc_mk1"],
        ["sdf_cloudguard", "vanguard_skyguard"],
        ["sdf_sunflare", "sdf_cloudguard"],
        ["sdf_horizon", "vanguard_zenith"],
        [
            "vanguard_swift_skimmer_auto",
            "vanguard_swift_skimmer_fusion",
        ],
        [
            "vanguard_swift_skimmer_auto",
            "vanguard_swift_skimmer_missile",
        ],
        ["support_truck_small", "support_truck"],
        ["support_truck", "support_truck_heavy"],
    ] {
        let [a, b] = pair.map(|id| outfit(id).parts.body);
        let points = |m: Mesh| {
            m.attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
                .unwrap()
                .to_vec()
        };
        let diff = {
            let a = points(a);
            let b = points(b);
            let same = a.iter().zip(&b).filter(|(x, y)| x == y).count();
            a.len().max(b.len()) - same
        };
        assert!(diff > 100, "{pair:?} share bodywork");
    }
}

#[test]
fn each_twin_barrel_cycles_by_itself() {
    for id in [
        "vanguard_heavy_ifv_mk2",
        "sdf_centurion_apc",
        "vanguard_apc",
        "vanguard_outrider",
    ] {
        let model = outfit(id);
        let barrels: Vec<_> = model
            .details
            .iter()
            .filter(|d| d.slot == 0 && d.tip.is_some())
            .collect();
        assert_eq!(barrels.len(), 2);
        for index in 0..2 {
            for (i, d) in barrels.iter().enumerate() {
                let move_at = |kick| {
                    (d.motion)(&Action {
                        yaw: 0.1,
                        pitch: 0.14,
                        index,
                        kick,
                        ..default()
                    })
                    .transform_point(d.tip.unwrap())
                };
                assert_eq!(
                    move_at(0.).distance(move_at(1.)) > 0.015,
                    i == index,
                    "{id}"
                );
            }
        }
    }
}

#[test]
fn riders_tuck_steer_and_keep_their_feet_planted() {
    for id in ["vanguard_recon_bike", "vanguard_spur"] {
        let m = outfit(id);
        let shifted = m
            .details
            .iter()
            .filter(|d| {
                d.tip.is_none()
                    && (d.motion)(&Action {
                        bank: 0.25,
                        speed: 0.92,
                        ..default()
                    })
                    .rotation
                        != (d.motion)(&default()).rotation
            })
            .count();
        assert!(
            shifted >= 4,
            "{id} needs a turning head and moving shoulders"
        );
    }
}

#[test]
fn trucks_move_the_load_and_transport_doors_open() {
    let m = outfit("support_truck");
    let staged = |a: f32| {
        m.details
            .iter()
            .filter(|d| {
                (d.motion)(&Action {
                    load: a,
                    service: 0.8,
                    ..default()
                })
                .translation
                    != (d.motion)(&Action {
                        load: 1.,
                        service: 0.8,
                        ..default()
                    })
                    .translation
            })
            .count()
    };
    assert!(staged(0.7) > 0);
    for id in [
        "sdf_centurion_apc",
        "vanguard_apc",
        "sdf_armored_transport",
        "vanguard_supply_transport",
    ] {
        assert!(
            outfit(id)
                .details
                .iter()
                .filter(|d| d.tip.is_none()
                    && (d.motion)(&Action {
                        service: 1.,
                        ..default()
                    })
                    .rotation
                        != (d.motion)(&default()).rotation)
                .count()
                >= 2,
            "{id}"
        );
    }
}

#[test]
fn local_launch_cells_follow_magazine_and_close_as_individual_shots_leave() {
    for id in ["sdf_cloudguard", "vanguard_skyguard", "sdf_sunflare"] {
        let model = outfit(id);
        let n = catalog().units.iter().find(|u| u.id == id).unwrap().weapons[0].ammo as usize;
        assert_eq!(
            model.details.iter().filter(|d| d.tip.is_some()).count(),
            n,
            "{id}"
        );
        for remaining in 0..=n {
            let active = model
                .details
                .iter()
                .filter(|d| {
                    (d.motion)(&Action {
                        load: remaining as f32 / n as f32,
                        ..default()
                    })
                    .scale
                        == Vec3::ZERO
                })
                .count();
            assert_eq!(active, n - remaining, "{id} with {remaining} rounds");
        }
    }
}

#[test]
fn truck_bogies_share_the_odometer_and_do_not_inherit_a_heavy_axle() {
    for (capacity, extra) in [(500, 0), (750, 2), (1500, 4)] {
        let mut truck = outfit("support_truck_small");
        truck.details.clear();
        transport::bogie(&mut truck, &mut Hull::default(), capacity);
        assert_eq!(truck.details.len(), extra);
        for (i, d) in truck.details.iter().enumerate() {
            let s = if i % 2 == 0 { -1. } else { 1. };
            let x = if i < 2 { -0.9 } else { 0.119 };
            let p = vec3(x, 0.46, 1.105 * s);
            let motion = (d.motion)(&Action {
                distance: 1.1,
                turn: 0.14,
                ..default()
            });
            assert!(motion.transform_point(p).distance(p) < 1e-5);
            let roll = -(1.1 - 0.14 * p.z) / 0.46;
            assert!(
                motion
                    .rotation
                    .abs_diff_eq(Quat::from_rotation_z(roll), 1e-5)
            )
        }
    }
}

#[test]
fn command_aerials_flex_when_the_driver_moves_off() {
    for id in ["sdf_command_rover", "vanguard_command_skimmer"] {
        let model = outfit(id);
        let flex = model
            .details
            .iter()
            .filter(|d| {
                d.mesh
                    .attribute(Mesh::ATTRIBUTE_POSITION)
                    .unwrap()
                    .as_float3()
                    .unwrap()
                    .iter()
                    .any(|p| p[1] > 2.2 && p[0] < -0.67)
                    && (d.motion)(&default()).rotation
                        != (d.motion)(&Action {
                            speed: 1.,
                            ..default()
                        })
                        .rotation
            })
            .count();
        assert!(flex >= 2, "{id}");
    }
}

#[test]
fn locomotive_has_a_protected_roof_searchlight_ahead_of_the_horns() {
    let [engine, _, _] = rolling_stock(0);
    assert!(
        engine
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap()
            .iter()
            .any(|p| p[0] > 7.3 && p[1] > 6.4 && p[2].abs() < 0.67)
    );
}

#[test]
fn the_open_hatch_reveals_the_passenger_headrest() {
    let skimmer = outfit("vanguard_scout_skimmer");
    let points = skimmer
        .parts
        .body
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap();
    assert!(points.iter().any(|p| (-1.16..-0.58).contains(&p[0])
        && (1.41..1.43).contains(&p[1])
        && p[2].abs() < 0.264));
}

// Read the bare front edge in chassis space. This ignores paint, mounts,
// ordnance and wheel treads. The bow must remain recognisable as a shadow.
#[test]
fn faction_silhouettes_read_in_bare_armour_at_vehicle_scale() {
    for (flat, fork) in [
        ("sdf_wheeled_apc_mk1", "vanguard_apc_mk1"),
        ("sdf_centurion_apc", "vanguard_heavy_ifv_mk2"),
        ("sdf_horizon", "vanguard_zenith"),
        ("sdf_cloudguard", "vanguard_skyguard"),
    ] {
        for id in [flat, fork] {
            let model = outfit(id);
            let points = model
                .parts
                .body
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
                .unwrap();
            let edge = |side: f32| {
                points
                    .iter()
                    .filter(|p| {
                        p[1] > 0.609
                            && if side == 0. {
                                p[2].abs() < 0.292
                            } else {
                                side * p[2] > 0.71
                            }
                    })
                    .map(|p| p[0])
                    .fold(0., f32::max)
            };
            for side in [-1., 1.] {
                let depth = edge(side) - edge(0.);
                if id == fork {
                    assert!(depth > 0.55, "{id}: fork depth {depth}");
                } else {
                    assert!(depth.abs() < 0.194, "{id}: flat prow {depth}");
                }
            }
        }
    }
}

#[test]
fn faction_zenith_search_wings_splay_and_horizon_keeps_one_backplane() {
    let span = |id| {
        let model = outfit(id);
        let panel = model.parts.mount.unwrap();
        let points = panel
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        let sides = points.iter().filter(|p| p[2].abs() > 1.21 && p[1] > 2.63);
        let mid = points.iter().filter(|p| p[2].abs() < 0.28 && p[1] > 2.63);
        let outer = sides.map(|p| p[0]).fold(f32::INFINITY, f32::min);
        let centre = mid.map(|p| p[0]).fold(f32::NEG_INFINITY, f32::max);
        assert!(outer.is_finite() && centre.is_finite());
        centre - outer
    };
    assert!(span("vanguard_zenith") > span("sdf_horizon") + 0.35);
}

#[test]
fn vanguard_tail_lift_stays_in_contact_with_its_guides_during_descent() {
    for unit in catalog()
        .units
        .iter()
        .filter(|u| u.id.starts_with("support_truck"))
    {
        let rig = refit(unit, Kind::SupplyTruck, LIVERY[0], true);
        let hinge = vec3(-2.554, 0.981, 0.718);
        let platform = &rig.details[0];
        for step in 0..=50 {
            let pose = (platform.motion)(&Action {
                service: 0.5 + step as f32 * 0.01,
                ..default()
            });
            let heel = pose.transform_point(hinge);
            let on_hinge = heel.y + 0.04 >= 0.9215;
            let on_rail = (-2.443..=-2.369).contains(&heel.x);
            assert!(on_hinge || on_rail, "{} at {step}: {heel:?}", unit.id);
        }
    }
}

//! Reuse the field rigs for arrivals, loading and departures.
use super::*;

pub(in crate::field) struct Running {
    rigs: HashMap<(usize, usize), Motor>,
    bikes: [usize; 2],
}

enum Motor {
    Walker(models::Walker),
    Vehicle {
        body: usize,
        rotor: Option<usize>,
        equipment: Vec<stations::Station>,
    },
}

impl Running {
    pub(in crate::field) fn new(mut store: impl FnMut(Mesh) -> usize) -> Self {
        let mut rigs = HashMap::new();
        let bikes = [0, 1].map(|f| store(models::showroom_tread(f)));
        let mut shade = |mut mesh| {
            occlusion::shade(&mut mesh);
            store(mesh)
        };
        for division in &catalog().divisions {
            let faction = usize::from(division.faction != "sdf");
            for row in &division.roster {
                for &id in std::iter::once(&row.unit).chain(&row.transports) {
                    let unit = &catalog().units[id];
                    let kind = models::classify(unit);
                    if kind.squad()
                        || matches!(kind, Kind::Jet | Kind::Base)
                        || unit.tags.iter().any(|t| t == "off_map")
                    {
                        continue;
                    }
                    rigs.entry((faction, id)).or_insert_with(|| {
                        if kind == Kind::Walker {
                            return Motor::Walker(models::Walker::showroom(
                                faction, unit, &mut shade,
                            ));
                        }
                        let mut outfit = models::showroom_outfit(faction, unit);
                        let rotor = if kind == Kind::Lift {
                            outfit.parts.mount.take().map(&mut shade)
                        } else {
                            None
                        };
                        // Keep the field's animated loading equipment and extra
                        // cargo axles. Bake fixed details into the chassis once.
                        let open = models::Action {
                            service: 1.,
                            ..default()
                        };
                        let parts = outfit
                            .details
                            .extract_if(.., |detail| {
                                kind == Kind::SupplyTruck
                                    || (unit.capacity > 0
                                        && (detail.motion)(&open) != (detail.motion)(&default()))
                            })
                            .collect();
                        let equipment = stations::build(parts, &mut shade);
                        Motor::Vehicle {
                            body: shade(outfit.assembled()),
                            rotor,
                            equipment,
                        }
                    });
                }
            }
        }
        Self { rigs, bikes }
    }
}

// Integrate backwards from the parked blade angle. Run at flight speed
// until touchdown, then brake evenly over the last 0.6 seconds.
fn rotor_phase(rate: f32, progress: f32) -> f32 {
    // Outbound runs from -1 (parked) towards zero. Mirror the angle
    // as well as the clock so the blades keep their original direction.
    let left = 2.6 * (1. - progress.abs());
    -rate
        * progress.signum()
        * if left < 0.6 {
            left * left / 1.2
        } else {
            left - 0.3
        }
}

/// Threshold and first clear footfall in the transport's own model space.
/// The helicopter's folding steps and the skimmer's hatch face the left
/// side of the yard. All other troop carriers load through their rear.
pub(super) fn doorway(id: usize) -> (Vec3, Vec3) {
    let unit = &catalog().units[id];
    debug_assert!(unit.capacity > 0);
    match models::classify(unit) {
        Kind::Lift => (vec3(-0.198, 0.30, 0.817), vec3(-0.198, 0., 1.54)),
        Kind::Scout => (vec3(-0.811, 1.43, 0.), vec3(-0.811, 0., 1.8)),
        kind => {
            let rear = if kind == Kind::Carrier {
                -1.809
            } else {
                -1.668
            };
            (vec3(rear, 0.671, 0.), vec3(rear - 1.08, 0., 0.))
        }
    }
}

pub(super) fn loading(
    art: &Art,
    faction: usize,
    id: usize,
    parked: Transform,
    open: f32,
    place: impl FnMut(usize, Transform),
) -> bool {
    let root = parked * art.previews.normalization(id, faction);
    let action = models::Action {
        service: open,
        ..default()
    };
    render(art, faction, id, root, action, 1., place)
}

pub(super) fn draw(
    art: &Art,
    faction: usize,
    id: usize,
    pose: Transform,
    (remaining, yaw): (f32, f32),
    progress: f32,
    place: impl FnMut(usize, Transform),
) -> bool {
    // Turn the signed remaining distance in yard units into the local
    // odometer reading that reaches zero on the parked frame.
    let root = pose * art.previews.normalization(id, faction);
    let action = models::Action {
        distance: -remaining / root.scale.x,
        turn: yaw,
        ..default()
    };
    render(art, faction, id, root, action, progress, place)
}

fn render(
    art: &Art,
    faction: usize,
    id: usize,
    root: Transform,
    action: models::Action,
    progress: f32,
    mut place: impl FnMut(usize, Transform),
) -> bool {
    let Some(motor) = art.running.rigs.get(&(faction, id)) else {
        return false;
    };
    let unit = &catalog().units[id];
    let kind = models::classify(unit);
    match motor {
        Motor::Walker(walker) => {
            for (mesh, pose) in walker.approach(root, action.distance) {
                place(mesh, pose);
            }
        }
        Motor::Vehicle {
            body,
            rotor,
            equipment,
        } => {
            place(*body, root);
            if matches!(kind, Kind::Lift | Kind::Scout) {
                let speed = if rotor.is_some() {
                    models::flight(unit).rotor
                } else {
                    7.2
                };
                let phase = rotor_phase(speed, progress);
                if let Some(rotor) = rotor {
                    place(
                        *rotor,
                        root * Transform::from_rotation(Quat::from_rotation_y(-phase)),
                    );
                }
                for fan in models::fans(kind, phase) {
                    place(art.impeller, root * fan);
                }
            }
            let odometer = (action.distance * kind.metres(), action.turn);
            art.tracks.draw(kind, 0., odometer, root, &mut place);
            art.wheels
                .draw(kind, faction, 0., odometer, root, |mesh, pose| {
                    let mesh = if kind == Kind::Bike {
                        art.running.bikes[faction]
                    } else {
                        mesh
                    };
                    place(mesh, pose);
                });
            if !equipment.is_empty() {
                stations::draw(equipment, root, |_| action, place, |_, _| {});
            }
        }
    }
    true
}

#[test]
fn moving_parts_depend_on_travel_and_rejoin_the_parked_model() {
    let mut app = App::new();
    app.init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .init_resource::<Assets<finish::Surface>>()
        .init_resource::<Assets<Image>>()
        .add_systems(Startup, setup);
    app.update();
    let art = app.world().resource::<Art>();
    let meshes = app.world().resource::<Assets<Mesh>>();
    let bounds = |parts: &[(usize, Transform)]| {
        let mut lo = Vec3::splat(f32::INFINITY);
        let mut hi = Vec3::splat(f32::NEG_INFINITY);
        let mut total = 0;
        for &(mesh, pose) in parts {
            for p in preview::positions(meshes.get(&art.chassis[mesh]).unwrap()) {
                let p = pose.transform_point(p);
                lo = lo.min(p);
                hi = hi.max(p);
                total += 1;
            }
        }
        (total, lo, hi)
    };
    for (faction, name) in [
        (0, "sdf_grav_lander"),
        (1, "support_heli_heavy"),
        (0, "sdf_centurion_mk1"),
        (0, "sdf_transport_truck"),
        (1, "support_truck_heavy"),
        (1, "vanguard_recon_bike"),
        (0, "sdf_scout_walker"),
        (1, "vanguard_iron_walker_assault"),
    ] {
        let id = catalog().units.iter().position(|u| u.id == name).unwrap();
        let pose = art.previews.parked(id, faction);
        let sample = |remaining, yaw, progress| {
            let mut parts = Vec::new();
            assert!(draw(
                art,
                faction,
                id,
                pose.pose,
                (remaining, yaw),
                progress,
                |m, t| { parts.push((m, t)) }
            ));
            parts
        };
        let parked = sample(0., 0., 1.);
        let moving = sample(0.38, 0., 0.72);
        assert!(parked.len() > 1 && parked != moving, "{name}");
        if matches!(
            name,
            "sdf_centurion_mk1" | "sdf_transport_truck" | "support_truck_heavy"
        ) {
            assert_ne!(parked, sample(0., 0.23, 1.), "{name}");
        }
        if catalog().units[id].helicopter {
            assert_ne!(moving, sample(0.38, 0., -0.72));
            assert_eq!(parked, sample(0., 0., -1.));
        }
        let (vertices, lo, hi) = bounds(&parked);
        let (expected, min, max) = bounds(&[(pose.mesh, pose.pose)]);
        assert_eq!(vertices, expected, "{name}");
        assert!(
            lo.abs_diff_eq(min, 1e-4) && hi.abs_diff_eq(max, 1e-4),
            "{name}"
        );
    }

    // A transport's boarding gear must actually move, without replacing the
    // chassis, shifting the wheels or spinning a parked rotor.
    for (id, unit) in catalog()
        .units
        .iter()
        .enumerate()
        .filter(|(_, u)| u.capacity > 0)
    {
        let faction = usize::from(unit.id.starts_with("vanguard_"));
        let parked = art.previews.parked(id, faction);
        let boarding = |open| {
            let mut parts = Vec::new();
            let drawn = loading(art, faction, id, parked.pose, open, |m, t| {
                parts.push((m, t))
            });
            assert!(drawn, "{}", unit.id);
            parts
        };
        let closed = boarding(0.);
        let halfway = boarding(0.5);
        let open = boarding(1.);
        assert_eq!(closed[0], open[0]);
        assert_ne!(closed, halfway, "{}", unit.id);
        assert_ne!(halfway, open, "{}", unit.id);
        let (vertices, lo, hi) = bounds(&closed);
        let (expected, min, max) = bounds(&[(parked.mesh, parked.pose)]);
        assert_eq!(vertices, expected, "{}", unit.id);
        assert!(
            lo.abs_diff_eq(min, 1e-4) && hi.abs_diff_eq(max, 1e-4),
            "{}",
            unit.id
        );
        let (door, outside) = doorway(id);
        assert!(door.y > outside.y && outside.xz().length() > door.xz().length());
    }
}

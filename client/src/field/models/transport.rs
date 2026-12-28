//! Common fittings for the recovery points and running gear.
use super::*;

#[test]
fn recon_bike_uses_the_two_wheel_rig_and_skimmers_have_no_tyres() {
    let units = &isle_rules::catalog::catalog().units;
    let bike = units
        .iter()
        .find(|u| u.id == "vanguard_recon_bike")
        .unwrap();
    assert_eq!(classify(bike), Kind::Bike);
    for unit in units.iter().filter(|u| u.skimmer()) {
        assert_eq!(classify(unit), Kind::Scout, "{}", unit.id);
        assert!(Axles::for_kind(classify(unit)).is_none());
    }
}

impl Hull {
    pub(super) fn towing_eyes(&mut self, front: f32, height: f32) {
        for z in [-0.5, 0.5] {
            self.panel([front, height, z], [0.134, 0.184, 0.274], GUNMETAL);
            for edge in [-0.083, 0.083] {
                self.panel(
                    [front + 0.121, height, z + edge],
                    [0.172, 0.072, 0.058],
                    STEEL,
                );
            }
            self.panel([front + 0.199, height, z], [0.059, 0.078, 0.226], 0xd8853b);
        }
    }

    // Follow the tyre shoulder in to the recessed wheel face. Reversing
    // the angular direction on the far side keeps every face outward.
    pub(super) fn road_wheel(&mut self, x: f32, z: f32, radius: f32, paint: u32) {
        let sign = z.signum();
        let ring = |r: f32, depth: f32| -> [Vec3; 12] {
            std::array::from_fn(|i| {
                let (s, c) = (i as f32 * sign * std::f32::consts::TAU / 12.).sin_cos();
                vec3(
                    x + c * r * radius,
                    radius * (1. + s * r),
                    z + sign * radius * depth,
                )
            })
        };
        let mut from = ring(0.951, -0.92);
        self.facets((1..11).map(|i| [from[0], from[i + 1], from[i]]), DARK);
        for (r, depth, color) in [
            (1., 0., DARK),
            (0.89, 0.115, 0x303743),
            (0.65, 0.115, DARK),
            (0.56, 0.165, STEEL),
            (0.51, 0.107, GUNMETAL),
            (0.255, 0.153, DARK),
            (0.207, 0.211, STEEL),
        ] {
            let to = ring(r, depth);
            self.ring_band(&from, &to, color);
            from = to;
        }
        self.facets((1..11).map(|i| [from[0], from[i], from[i + 1]]), paint);
    }

    // The field support vehicle carries two side-mounted hose reels and
    // a single whip antenna. Keep the central cooling channel unobstructed.
    pub(super) fn service_rack(&mut self, paint: u32) {
        let mast = vec3(-1.436, 2.09, -0.584);
        self.collar(mast, 0.121, 0.213, DARK);
        self.collar(mast + Vec3::Y * 0.14, 0.073, 0.126, STEEL);
        self.limb(
            mast + Vec3::Y * 0.158,
            mast + vec3(-0.17, 1.13, 0.),
            0.032,
            0.032,
            DARK,
        );
        for side in [-1., 1.] {
            for (z, radius, width, color) in [
                (0.872, 0.241, 0.149, DARK),
                (0.959, 0.266, 0.059, STEEL),
                (1., 0.212, 0.044, GUNMETAL),
                (1.03, 0.092, 0.05, paint),
            ] {
                self.add(
                    Cylinder::new(radius, width).mesh().resolution(10).build(),
                    Transform::from_xyz(-0.82, 1.815, z * side)
                        .with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
                    color,
                );
            }
            for n in 0..3 {
                let roll = Quat::from_rotation_z(n as f32 * std::f32::consts::TAU / 3.);
                self.plate(
                    vec3(-0.82, 1.815, 1.03 * side) + roll * Vec3::Y * 0.143,
                    vec3(0.039, 0.138, 0.033),
                    roll,
                    STEEL,
                );
            }
        }
    }
}

impl Hull {
    // A two-digit fleet number in a segmented stencil. Each stroke is a
    // single outward-facing quad. Local +Z points out of the painted face.
    pub(super) fn stencil(&mut self, p: Vec3, turn: Quat, height: f32, code: u8) {
        const DIGITS: [u8; 10] = [0x3f, 0x06, 0x5b, 0x4f, 0x66, 0x6d, 0x7d, 0x07, 0x7f, 0x6f];
        let mut ink = Vec::new();
        for (digit, offset) in [(code / 10, -0.41), (code % 10, 0.41)] {
            for (i, (x, y, horizontal)) in [
                (0., 0.43, true),
                (0.266, 0.22, false),
                (0.266, -0.22, false),
                (0., -0.43, true),
                (-0.266, -0.22, false),
                (-0.266, 0.22, false),
                (0., 0., true),
            ]
            .into_iter()
            .enumerate()
            {
                if DIGITS[digit as usize] & (1 << i) == 0 {
                    continue;
                }
                let (w, h) = if horizontal {
                    (0.187, 0.07)
                } else {
                    (0.071, 0.184)
                };
                let [a, b, c, d] = [(-w, -h), (w, -h), (w, h), (-w, h)]
                    .map(|(u, v)| p + turn * vec3(x + offset + u, y + v, 0.) * height);
                ink.extend([[a, b, c], [a, c, d]]);
            }
        }
        self.facets(ink, 0xeee1bc);
    }

    pub(super) fn carrier_fittings(&mut self, side: f32, paint: u32) {
        let out = Quat::from_rotation_y(if side > 0. { 0. } else { std::f32::consts::PI });
        // Rail fastening plates, recessed observation slits and non-slip rungs.
        for x in [-0.41, 0.32] {
            self.panel([x, 1.196, 0.927 * side], [0.57, 0.171, 0.054], GUNMETAL);
            self.panel([x, 1.201, 0.958 * side], [0.397, 0.093, 0.029], DARK);
            self.panel([x, 1.208, 0.973 * side], [0.339, 0.051, 0.012], GLASS);
        }
        for i in -4..=4 {
            self.plate(
                vec3(i as f32 * 0.15 - 0.07, 1.092, 1.159 * side),
                vec3(0.044, 0.018, 0.21),
                Quat::from_rotation_y(side * 0.32),
                STEEL,
            );
        }
        let top = vec3(-0.552, 1.621, 0.47 * side);
        self.handrail(top, Quat::from_rotation_y(FRAC_PI_2), 0.174, GUNMETAL);
        for dz in [-0.12, 0.12] {
            self.add(
                Cylinder::new(0.045, 0.103).mesh().resolution(8).build(),
                Transform::from_translation(top + vec3(-0.323, 0.027, dz))
                    .with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
                STEEL,
            );
        }
        // Tail lamp clusters and the lower ramp's diagonal strengthening ribs.
        self.panel([-1.829, 0.882, 1.095 * side], [0.08, 0.237, 0.433], DARK);
        for (z, c) in [(0.968, 0xf98236), (1.112, 0xee4730), (1.23, 0xbe2c24)] {
            self.panel([-1.873, 0.94, z * side], [0.033, 0.077, 0.093], c);
        }
        self.plate(
            vec3(-1.846, 0.775, 0.391 * side),
            vec3(0.036, 0.47, 0.055),
            Quat::from_rotation_x(0.61 * side),
            GUNMETAL,
        );
        self.stencil(
            vec3(-1.842, 1.008, 0.315 * side),
            Quat::from_rotation_y(-FRAC_PI_2),
            0.118,
            24,
        );
        // A short row of replaceable skirt plates, with an exposed hinge pin.
        for n in 0..6 {
            let x = n as f32 * 0.6 - 1.5;
            self.panel([x, 0.948, 1.447 * side], [0.191, 0.061, 0.084], DARK);
            self.tube(vec3(x, 0.96, 1.489 * side), 0.141, 0.026, STEEL);
        }
        self.stencil(vec3(-0.9, 0.818, 1.497 * side), out, 0.12, 24);
        self.panel(
            [-1.334, 1.319, 0.926 * side],
            [0.467, 0.186, 0.081],
            GUNMETAL,
        );
        self.panel([-1.334, 1.325, 0.968 * side], [0.387, 0.137, 0.034], paint);
        self.panel([-1.33, 1.303, 0.993 * side], [0.068, 0.062, 0.032], STEEL);
    }

    pub(super) fn cab_fittings(&mut self, side: f32, paint: u32) {
        // Slender wing mirrors connect to both windshield posts.
        let turn = Quat::from_rotation_y(-side * 0.31);
        let mirror = vec3(0.967, 1.304, 0.982 * side);
        self.limb(
            vec3(0.806, 1.185, 0.759 * side),
            mirror - Vec3::Y * 0.074,
            0.036,
            0.039,
            STEEL,
        );
        self.plate(mirror, vec3(0.08, 0.219, 0.131), turn, DARK);
        self.plate(
            mirror - turn * Vec3::X * 0.044,
            vec3(0.022, 0.172, 0.104),
            turn,
            GLASS,
        );
        self.panel([0.406, 1.037, 0.89 * side], [0.063, 0.161, 0.044], STEEL);
        self.panel([0.532, 1.037, 0.889 * side], [0.117, 0.081, 0.052], DARK);
        self.panel(
            [0.533, 1.049, 0.917 * side],
            [0.081, 0.042, 0.023],
            0xffa443,
        );
        self.panel(
            [-1.124, 1.267, 0.768 * side],
            [0.784, 0.377, 0.066],
            GUNMETAL,
        );
        for x in [-1.383, -0.878] {
            self.panel([x, 1.282, 0.81 * side], [0.211, 0.323, 0.063], paint);
            self.panel([x, 1.399, 0.841 * side], [0.12, 0.064, 0.038], STEEL);
        }
        let out = Quat::from_rotation_y(if side > 0. { 0. } else { std::f32::consts::PI });
        self.stencil(vec3(0.173, 1.036, 0.898 * side), out, 0.121, 37);
        self.panel([-1.509, 0.573, 0.932 * side], [0.063, 0.593, 0.355], DARK);
        self.panel([-1.548, 0.321, 0.932 * side], [0.033, 0.061, 0.32], STEEL);
    }
}

// Static tyres remain in the silhouette at map scale. At close range a
// reusable insert turns against each tyre, including when reversing.
#[derive(Clone, Copy)]
struct Axles {
    radius: f32,
    outer: f32,
    stations: &'static [f32],
}

impl Axles {
    fn for_kind(kind: Kind) -> Option<Self> {
        let (radius, outer, stations) = match kind {
            Kind::Guard | Kind::Radar | Kind::Array | Kind::Support => {
                (0.415, 1.07, &[-1.09, -0.1, 1.02][..])
            }
            Kind::SupplyTruck => (0.46, 1.105, &[-1.91, 1.7][..]),
            Kind::FieldGun | Kind::Towed => (0.46, 0.994, &[0.][..]),
            Kind::Bike => (0.44, 0., &[-1.03, 1.03][..]),
            _ => return None,
        };
        Some(Self {
            radius,
            outer,
            stations,
        })
    }

    fn pose(self, travel: f32, yaw: f32, mut place: impl FnMut(Transform)) {
        let bike = self.outer == 0.;
        for &x in self.stations {
            for sign in [1., -1.] {
                let z = sign * self.outer;
                let angle = -(travel - yaw * z) / self.radius;
                let face = Quat::from_rotation_y(if sign > 0. { 0. } else { std::f32::consts::PI });
                let spin = Quat::from_rotation_z(angle);
                place(
                    Transform::from_xyz(x, self.radius, z)
                        .with_rotation(spin * face)
                        .with_scale(Vec3::splat(if bike { 1. } else { self.radius })),
                );
                if bike {
                    break;
                }
            }
        }
    }
}

// The front and rear axles are common. A cargo truck carries one extra
// axle under the bed, and the heavy chassis carries a second one.
pub(super) fn bogie(out: &mut Outfit, deck: &mut Hull, capacity: u32) {
    fn roll<const RIGHT: bool, const FRONT: bool>(a: &Action) -> Transform {
        let z = if RIGHT { 1.105 } else { -1.105 };
        let at = vec3(if FRONT { 0.119 } else { -0.9 }, 0.46, z);
        hinge(at, Quat::from_rotation_z(-(a.distance - a.turn * z) / 0.46))
    }
    let axles: &[f32] = match capacity {
        ..=500 => return,
        501..=1000 => &[-0.9],
        _ => &[-0.9, 0.119],
    };
    for &x in axles {
        deck.panel([x, 0.477, 0.], [0.201, 0.211, 1.917], DARK);
        for s in [-1., 1.] {
            deck.road_wheel(x, s * 1.105, 0.46, GUNMETAL);
            let mut band = tread();
            let turn = if s < 0. { std::f32::consts::PI } else { 0. };
            band.transform_by(
                Transform::from_translation(Vec3::X * x)
                    .with_rotation(Quat::from_rotation_y(turn))
                    .with_scale(Vec3::splat(0.46)),
            );
            // Store the wheel about its own axle in chassis space.
            band.transform_by(Transform::from_xyz(0., 0.46, s * 1.105));
            out.add(
                band,
                0,
                None,
                match (s > 0., x > 0.) {
                    (true, true) => roll::<true, true>,
                    (true, false) => roll::<true, false>,
                    (false, true) => roll::<false, true>,
                    _ => roll::<false, false>,
                },
            );
        }
    }
}

fn tread() -> Mesh {
    let mut insert = Hull::default();
    for i in 0..16 {
        let turn = Quat::from_rotation_z(i as f32 * std::f32::consts::TAU / 16.);
        // Shoulder blocks terminate in the sidewall. Fillets and continuous
        // rubber are part of the low-detail wheel, so no gaps open on a turn.
        insert.plate(
            turn * vec3(0., 0.897, 0.031),
            vec3(0.185, 0.114, 0.181),
            turn * Quat::from_rotation_x(-0.52),
            0x292d35,
        );
        // The staggered crossbars reach the inner shoulder. Keep their
        // outer corners inside the rolling radius even between frames.
        let skew = if i % 2 == 0 { 0.089 } else { -0.089 };
        insert.plate(
            turn * vec3(0., 0.948, -0.471),
            vec3(0.154, 0.089, 0.817),
            turn * Quat::from_rotation_y(skew),
            0x303743,
        );
        if i % 2 == 0 {
            insert.plate(
                turn * vec3(0., 0.388, 0.146),
                vec3(0.118, 0.221, 0.066),
                turn,
                STEEL,
            );
            insert.plate(
                turn * vec3(0., 0.346, 0.181),
                Vec3::splat(0.071),
                turn,
                DARK,
            );
        }
    }
    insert.0.unwrap()
}

pub(super) fn parked(body: &mut Mesh, kind: Kind, paint: u32) {
    let Some(axles) = Axles::for_kind(kind) else {
        return;
    };
    let detail = if kind == Kind::Bike {
        assault::bike_tread(paint)
    } else {
        tread()
    };
    axles.pose(0., 0., |pose| {
        let mut part = detail.clone();
        part.transform_by(pose);
        body.merge(&part).unwrap();
    });
}

pub(in crate::field) struct Wheels {
    tread: usize,
    bikes: [usize; 2],
}

impl Wheels {
    pub(in crate::field) fn new(store: &mut impl FnMut(Mesh) -> usize) -> Self {
        Self {
            tread: store(tread()),
            bikes: LIVERY.map(|p| store(assault::bike_tread(p))),
        }
    }

    pub(in crate::field) fn draw(
        &self,
        kind: Kind,
        team: usize,
        metres_per_pixel: f32,
        (distance, yaw): (f32, f32),
        body: Transform,
        mut place: impl FnMut(usize, Transform),
    ) {
        let Some(axles) = Axles::for_kind(kind) else {
            return;
        };
        // At maximum street zoom a bike tyre is about seven pixels across.
        let min_radius = if kind == Kind::Bike { 3. } else { 6. };
        if kind.metres() * axles.radius < min_radius * metres_per_pixel {
            return;
        }
        let mesh = if kind == Kind::Bike {
            self.bikes[team]
        } else {
            self.tread
        };
        axles.pose(distance / kind.metres(), yaw, |pose| {
            place(mesh, body * pose)
        });
    }
}

#[test]
fn wheeled_turns_drive_the_inside_and_outside_in_opposite_directions() {
    let axles = Axles::for_kind(Kind::Guard).unwrap();
    let mut sweep = vec![];
    axles.pose(0., 0.1, |p| {
        sweep.push((p.translation.z, (p.rotation * Vec3::Y).x))
    });
    assert_eq!(sweep.len(), 6);
    for (side, spin) in sweep {
        assert!((spin + (side * 0.1 / axles.radius).sin()).abs() < 1e-5);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wagon_treads_meet_the_payload_without_obstructing_it() {
        // freight::trains positions the payload 1.75 metres up.
        let [_, deck, _] = rolling_stock(0);
        for side in [-1., 1.] {
            let height = deck
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
                .unwrap()
                .iter()
                .filter(|[x, _, z]| x.abs() < 8.5 && (0.5..2.7).contains(&(z * side)))
                .map(|p| p[1])
                .fold(0., f32::max);
            assert!((height - 1.75).abs() < 0.001, "deck at {height}");
        }
    }

    #[test]
    fn mirrored_wheels_share_rim_vertices_and_face_outwards() {
        for side in [-1., 1.] {
            let mut hull = Hull::default();
            hull.road_wheel(0., side, 0.46, STEEL);
            let wheel = hull.0.unwrap();
            // Twelve points on either rim of each of the seven bands,
            // plus two flat caps of ten triangles apiece.
            assert!(wheel.count_vertices() <= 7 * 24 + 2 * 30);
            for triangle in wheel.triangles().unwrap() {
                let [a, b, c] = triangle.vertices;
                let normal = (b - a).cross(c - a);
                if a.z * side > 1. && b.z * side > 1. && c.z * side > 1. {
                    assert!(normal.z * side > 0.);
                }
            }
        }
    }

    #[test]
    fn twin_towing_eyes_project_clear_of_each_bumper_and_the_ground() {
        for (kind, bumper) in [
            (Kind::Guard, 1.72),
            (Kind::Carrier, 1.86),
            (Kind::SupplyTruck, 2.5),
        ] {
            let hull = parts(0, kind, None).body;
            for side in [-1., 1.] {
                let points = hull
                    .attribute(Mesh::ATTRIBUTE_POSITION)
                    .unwrap()
                    .as_float3()
                    .unwrap();
                let eyes = || {
                    points.iter().filter(|[x, y, z]| {
                        *x > bumper && *y < 0.66 && (0.3..0.75).contains(&(z * side))
                    })
                };
                assert!(eyes().next().is_some(), "{kind:?} missing tow point");
                assert!(eyes().all(|p| p[1] > 0.23));
            }
        }
    }
}

#[test]
fn wheel_details_recess_into_the_rim_and_clear_the_road() {
    let rover = preview(0, Kind::Guard, 1);
    for side in [-1., 1.] {
        let points = rover
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        for axle in [-1.09, -0.1, 1.02] {
            let bolts = points
                .iter()
                .filter(|&&[x, y, z]| {
                    let r = vec2(x - axle, y - 0.415).length();
                    z * side > 1.07 + 0.15 * 0.415 && (0.12..0.18).contains(&r)
                })
                .count();
            assert!(bolts >= 12, "missing hub on side {side}, axle {axle}");
        }
    }
}

#[test]
fn carrier_hatches_have_room_for_a_hand_between_lid_and_handle() {
    let hull = parts(0, Kind::Carrier, None).body;
    for side in [-1., 1.] {
        assert!(
            hull.triangles()
                .unwrap()
                .any(|tri| tri.vertices.iter().all(|p| p.x < -0.38
                    && p.x > -0.7
                    && p.y > 1.683
                    && (p.z * side - 0.47).abs() < 0.18))
        );
    }
}

#[test]
fn cleats_span_the_road_surface_and_never_dig_into_the_ground() {
    let wheel = tread();
    let vertices = wheel
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap();
    assert!(vertices.iter().all(|[x, y, _]| x.hypot(*y) <= 1.0001));
    for width in [-0.82, -0.16] {
        assert!(
            vertices
                .iter()
                .filter(|&&[x, y, z]| (z - width).abs() < 0.1 && x.hypot(y) > 0.979)
                .count()
                >= 16
        );
    }
}

#[test]
fn bike_wheels_turn_at_street_zoom_on_a_standard_window() {
    let wheels = Wheels {
        bikes: [7, 8],
        tread: 9,
    };
    let visible = |width: f32| {
        let mut count = 0;
        wheels.draw(
            Kind::Bike,
            1,
            width / 976.,
            (0.4, 0.),
            Transform::IDENTITY,
            |mesh, _| {
                assert_eq!(mesh, 8);
                count += 1;
            },
        );
        count
    };
    // 1440px window with the roster open.
    assert_eq!(visible(120.), 2);
    assert_eq!(visible(360.), 0);
}

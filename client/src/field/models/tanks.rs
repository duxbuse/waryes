//! Tanks face +X. The turret turns about the hull origin and the gun
//! slides independently inside the mantlet.
use super::*;

mod variants;
pub(super) use variants::deck;

const BORE: u32 = 0x080d15;

#[test]
fn cannon_muzzles_have_open_bores_behind_the_flash_point() {
    for kind in [
        Kind::Titan,
        Kind::BastionCommand,
        Kind::BastionHunter,
        Kind::BastionSiege,
        Kind::Behemoth,
        Kind::Hunter,
        Kind::HunterCommand,
    ] {
        let gun = parts(0, kind, None).barrel.unwrap();
        let tip = kind.tank_muzzle().unwrap();
        // A recessed bore has faces pointing towards the axis at the lip.
        // A solid cylinder with a black end cap has only outward faces.
        let walls = gun.triangles().unwrap().filter(|face| {
            let [a, b, c] = face.vertices;
            let normal = (b - a).cross(c - a).normalize();
            let radial = (a - tip).yz();
            (tip.x - a.x.max(b.x).max(c.x)).abs() < 0.001
                && normal.yz().dot(radial.normalize_or_zero()) < -0.9
        });
        assert!(walls.count() >= 12, "{kind:?} has a sealed muzzle");
    }
}

#[test]
fn carrier_track_housings_have_no_fixed_shoes_over_the_moving_links() {
    let body = parts(0, Kind::Carrier, None).body;
    let points = body
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap();
    assert!(
        points
            .iter()
            .all(|[x, y, z]| { *y > 0.7 || z.abs() < 1. || x.abs() <= 3.72 / 2. + 0.001 })
    );
}

#[test]
fn all_four_bastion_track_pods_touch_the_ground() {
    for kind in [Kind::Titan, Kind::Battery] {
        let body = parts(0, kind, None).body;
        let points = body
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        assert!(points.iter().all(|p| p[1] >= -0.001));
        for end in [-1., 1.] {
            for side in [-1., 1.] {
                assert!(
                    points
                        .iter()
                        .any(|[x, y, z]| x * end > 1. && z * side > 1. && *y < 0.001),
                    "{kind:?} floats at end {end}, side {side}"
                );
            }
        }
    }
}

#[test]
fn hunter_recognition_bands_fit_on_the_top_of_each_swept_fender() {
    let body = parts(0, Kind::Hunter, None).body;
    let points = body
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap();
    for side in [-1., 1.] {
        let unrotate = Quat::from_rotation_y(-side * 0.22);
        let band = points
            .iter()
            .map(|&p| unrotate * (Vec3::from(p) - Vec3::Z * (side * 1.02)))
            .filter(|p| (p.x + 1.21).abs() < 0.15 && p.y > 0.93 && p.z.abs() <= 0.355)
            .map(|p| p.z.abs())
            .fold(0., f32::max);
        let half_width = 0.71 * 0.5 - 0.123;
        assert!(band > 0.15 && band <= half_width, "half width {band}");
    }
}

#[test]
fn guns_and_turrets_clear_the_outer_deck_through_a_full_traverse() {
    fn outer_heights(mesh: &Mesh) -> impl Iterator<Item = f32> + '_ {
        mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap()
            .iter()
            .filter(|[x, _, z]| x * x + z * z > 1.)
            .map(|p| p[1])
    }
    for kind in KINDS.into_iter().filter(|k| k.tank_muzzle().is_some()) {
        let parts = parts(0, kind, None);
        // Rotation about the vertical axis preserves height and radius.
        let deck = outer_heights(&parts.body).fold(f32::NEG_INFINITY, f32::max);
        let turret = outer_heights(parts.mount.as_ref().unwrap()).fold(f32::INFINITY, f32::min);
        let gun = outer_heights(parts.barrel.as_ref().unwrap()).fold(f32::INFINITY, f32::min);
        assert!(
            turret > deck,
            "{kind:?} turret at {turret} clips the deck at {deck}"
        );
        assert!(gun > deck, "{kind:?} gun at {gun} clips the deck at {deck}");
    }
}

impl Kind {
    pub(in super::super) fn tank_muzzle(self) -> Option<Vec3> {
        let (reach, height) = match self {
            Self::Titan | Self::BastionCommand => (2.775, 2.18),
            Self::BastionHunter => (3.28, 2.18),
            Self::BastionRotary => (2.43, 2.18),
            Self::BastionSiege => (1.85, 2.18),
            Self::Behemoth => (2.91, 1.92),
            Self::Hunter | Self::HunterCommand => (2.75, 1.44),
            Self::HunterLaser => (2.48, 1.44),
            Self::MissileTank => (1.12, 1.52),
            _ => return None,
        };
        Some(vec3(reach, height, 0.))
    }
}

impl Hull {
    const CORNER_CUT: f32 = 0.51;

    // Extrude a convex plate profile along local Z. A shared section keeps
    // the returns on sloping cheeks, skirts and rolled canvas aligned.
    fn section<const N: usize>(
        &mut self,
        p: Vec3,
        turn: Quat,
        width: f32,
        profile: [[f32; 2]; N],
        color: u32,
    ) {
        let face = |z| profile.map(|[x, y]| p + turn * vec3(x, y, z));
        let a = face(-width * 0.5);
        let b = face(width * 0.5);
        let sides = (0..N).flat_map(|i| {
            let j = (i + 1) % N;
            [[a[i], a[j], b[j]], [a[i], b[j], b[i]]]
        });
        let caps = (1..N - 1).flat_map(|i| [[a[0], a[i + 1], a[i]], [b[0], b[i], b[i + 1]]]);
        self.facets(sides.chain(caps), color);
    }

    pub(super) fn handrail(&mut self, p: Vec3, turn: Quat, width: f32, color: u32) {
        let grip = p + turn * Vec3::Y * 0.074;
        self.plate(grip, vec3(width, 0.026, 0.034), turn, color);
        for side in [-1., 1.] {
            let foot = p + turn * Vec3::X * (side * (width * 0.5 + 0.024));
            self.limb(
                foot,
                grip + turn * Vec3::X * (side * (width * 0.5 - 0.014)),
                0.03,
                0.03,
                color,
            );
        }
    }

    // A projecting waist with a shallow lower return. One dark casting
    // behind the replaceable plates makes the seams read through the rake.
    fn cheek(&mut self, p: Vec3, turn: Quat, size: Vec3, paint: u32, side: f32) {
        let shape = |offset: f32| {
            [
                [-0.24 + offset, -0.5],
                [0.315 + offset, -0.5],
                [0.62 + offset, -0.195],
                [0.62 + offset, -0.096],
                [0.143 + offset, 0.5],
                [-0.24 + offset, 0.5],
            ]
            .map(|[x, y]| [x * size.z, y * size.y * (1. + offset * 0.61)])
        };
        let facing = turn * Quat::from_rotation_y(-side * FRAC_PI_2);
        self.section(p, facing, size.x, shape(-0.129), GUNMETAL);
        for dx in [-0.317, 0., 0.317] {
            self.section(
                p + turn * Vec3::X * (dx * size.x),
                facing,
                size.x * 0.292,
                shape(0.),
                paint,
            );
        }
        // Identification paint follows the sloping face instead of rising
        // above it as a separate bright block.
        let mark = p + turn * vec3(-0.317 * size.x, 0.2 * size.y, side * 0.396 * size.z);
        let angle = (0.477 * size.z).atan2(0.596 * size.y);
        self.plate(
            mark,
            vec3(0.095, 0.534 * size.y, 0.019),
            turn * Quat::from_rotation_x(-side * angle),
            BONE,
        );
    }

    // Slung behind the turret with free space below the basket. Keep the
    // canvas distinct from armour, even on the ochre faction.
    fn bustle(&mut self, paint: u32) {
        let floor = vec3(-1.308, 1.965, 0.);
        let at = |x, y, z| floor + vec3(x, y, z);
        self.panel(floor.into(), [0.432, 0.061, 1.54], GUNMETAL);
        for y in [0.127, 0.255] {
            self.panel(at(-0.207, y, 0.).into(), [0.033, 0.036, 1.519], STEEL);
        }
        for z in [-0.742, -0.25, 0.25, 0.742] {
            self.panel(at(-0.214, 0.141, z).into(), [0.041, 0.286, 0.041], GUNMETAL);
            if z.abs() > 0.5 {
                self.panel(at(-0.018, 0.258, z).into(), [0.423, 0.039, 0.038], GUNMETAL);
            }
        }
        // Straps pass over the canvas, behind the outer rails.
        for (z, width, height, tint) in [(0.237, 0.922, 1., 0xa58961), (-0.499, 0.401, 0.84, paint)]
        {
            let offset = 0.275 * width;
            for (dz, w, scale, color) in [
                (0., width, 1., tint),
                (-offset, 0.049, 1.072, DARK),
                (offset, 0.049, 1.072, DARK),
            ] {
                self.section(
                    at(0., 0.202, z + dz),
                    Quat::IDENTITY,
                    w,
                    [
                        [-0.128, -0.2],
                        [0.181, -0.2],
                        [0.164, 0.1],
                        [0.107, 0.175],
                        [-0.082, 0.17],
                        [-0.166, 0.087],
                        [-0.173, -0.109],
                    ]
                    .map(|[x, y]| [x * scale, y * height * scale]),
                    color,
                );
            }
        }
    }

    pub(super) fn bastion_glacis(&mut self, paint: u32, light: u32) {
        // Encased periscopes. The top of the wedge runs into the turret
        // shoulder, the bottom turns sharply back between the towing eyes.
        self.section(
            Vec3::ZERO,
            Quat::IDENTITY,
            1.385,
            [
                [0.73, 1.11],
                [1.717, 1.019],
                [1.849, 1.208],
                [1.805, 1.357],
                [1.043, 1.647],
                [0.763, 1.629],
            ],
            GUNMETAL,
        );
        self.panel([1.834, 1.269, 0.], [0.09, 0.134, 1.169], DARK);
        for lane in [-1., 0., 1.] {
            self.panel(
                [1.881, 1.273, lane * 0.344],
                [0.022, 0.067, 0.287],
                if lane == 0. { light } else { GLASS },
            );
        }
        let rake = Quat::from_rotation_z(-0.364);
        let top = vec3(1.418, 1.508, 0.);
        self.plate(
            top + rake * Vec3::Y * 0.028,
            vec3(0.789, 0.078, 1.424),
            rake,
            paint,
        );
        for side in [-1., 1.] {
            self.plate(
                top + rake * vec3(0., 0.078, 0.594 * side),
                vec3(0.667, 0.044, 0.052),
                rake,
                GUNMETAL,
            );
            let eye = vec3(1.796, 0.765, side * 0.475);
            self.armour(
                eye,
                vec3(0.149, 0.237, 0.201),
                Quat::IDENTITY,
                0.032,
                GUNMETAL,
            );
            self.handrail(
                eye + vec3(0.051, 0., 0.),
                Quat::from_rotation_z(-1.15),
                0.139,
                STEEL,
            );
        }
    }

    pub(super) fn bastion_pods(&mut self, side: f32, paint: u32) {
        let z = side * 1.19;
        for end in [-1., 1.] {
            let x = end * 0.98;
            self.armour(
                vec3(x, 0.848, z),
                vec3(1.8, 0.39, 0.874),
                Quat::IDENTITY,
                0.035,
                GUNMETAL,
            );
            self.armour(
                vec3(x, 1.032, z),
                vec3(1.789, 0.08, 0.87),
                Quat::IDENTITY,
                0.016,
                DARK,
            );
            self.armour(
                vec3(x - end * 0.043, 1.157, z),
                vec3(1.657, 0.219, 0.842),
                Quat::IDENTITY,
                0.08,
                paint,
            );
            // The outer skirt turns under at the ends. Hinge covers pick
            // up the thin highlight just above the shadow between leaves.
            for i in [-1., 0., 1.] {
                let cx = x + 0.51 * i;
                self.section(
                    vec3(cx, 0.79, side * 1.628),
                    Quat::IDENTITY,
                    0.091,
                    [
                        [-0.24 + if i < 0. { 0.096 } else { 0. }, -0.205],
                        [0.24 - if i > 0. { 0.096 } else { 0. }, -0.205],
                        [0.24, 0.13],
                        [0.185, 0.171],
                        [-0.185, 0.171],
                        [-0.24, 0.13],
                    ],
                    paint,
                );
                self.panel([cx, 0.939, side * 1.674], [0.19, 0.058, 0.059], STEEL);
            }
        }
        // A recessed louvre bank aft, a sloping lamp hood at the bow.
        self.panel([-1.1, 1.27, z], [0.817, 0.04, 0.51], DARK);
        for i in -2..=2 {
            self.plate(
                vec3(-1.1 + i as f32 * 0.15, 1.3, z),
                vec3(0.083, 0.069, 0.44),
                Quat::from_rotation_z(-0.45),
                STEEL,
            );
        }
        self.panel([1.814, 0.98, z], [0.146, 0.267, 0.497], DARK);
        self.panel([1.889, 0.977, z], [0.032, 0.079, 0.344], BONE);
        self.plate(
            vec3(1.599, 1.185, z),
            vec3(0.605, 0.094, 0.566),
            Quat::from_rotation_z(-0.294),
            paint,
        );
        self.panel([1.113, 1.27, z], [0.148, 0.017, 0.639], BONE);
        self.panel([1.269, 1.27, z], [0.049, 0.017, 0.639], BONE);
        self.handrail(
            vec3(0.56, 1.264, z + side * 0.209),
            Quat::IDENTITY,
            0.379,
            GUNMETAL,
        );
        // Pivot boss bridging the gap between the two belts.
        for (reach, radius, tint) in [(1.485, 0.201, DARK), (1.594, 0.112, STEEL)] {
            self.add(
                Cylinder::new(radius, 0.23).mesh().resolution(8).build(),
                Transform::from_xyz(0., 0.831, side * reach)
                    .with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
                tint,
            );
        }
    }

    // Clipped corners keep the three-quarter silhouette readable. The
    // tread casing uses the same profile on its side, without a taper.
    pub(super) fn armour(&mut self, p: Vec3, size: Vec3, turn: Quat, inset: f32, paint: u32) {
        let ring = |y, bevel: f32| {
            let x = size.x * 0.5 - bevel;
            let z = size.z * 0.5 - bevel;
            let cut = x.min(z) * Self::CORNER_CUT;
            [
                (x, z - cut),
                (x, cut - z),
                (x - cut, -z),
                (cut - x, -z),
                (-x, cut - z),
                (-x, z - cut),
                (cut - x, z),
                (x - cut, z),
            ]
            .map(|(x, z)| p + turn * vec3(x, y, z))
        };
        let bottom = ring(-size.y * 0.5, 0.);
        let top = ring(size.y * 0.5, inset);
        let sides = (0..8).flat_map(|i| {
            let j = (i + 1) % 8;
            [[bottom[i], bottom[j], top[j]], [top[j], top[i], bottom[i]]]
        });
        let caps = (1..7).flat_map(|i| {
            [
                [bottom[0], bottom[i + 1], bottom[i]],
                [top[0], top[i], top[i + 1]],
            ]
        });
        self.facets(sides.chain(caps), paint);
    }

    pub(super) fn radiator(&mut self, p: Vec3, radius: f32) {
        self.collar(p, radius, 0.065, STEEL);
        self.collar(p + Vec3::Y * 0.024, radius * 0.85, 0.04, DARK);
        for n in -2..=2 {
            let u = n as f32 * 0.30;
            let width = (0.68 - u * u).sqrt();
            self.panel(
                (p + vec3(radius * u, 0.054, 0.)).into(),
                [0.13 * radius, 0.03, width * radius * 2.],
                GUNMETAL,
            );
        }
    }

    pub(super) fn tube(&mut self, centre: Vec3, length: f32, radius: f32, color: u32) {
        self.add(
            Cylinder::new(radius, length).mesh().resolution(12).build(),
            Transform::from_translation(centre).with_rotation(Quat::from_rotation_z(-FRAC_PI_2)),
            color,
        );
    }

    // Turn a chamfered muzzle and its inner wall around +X. The lip
    // stays exactly at the firing point, including on a recoiling barrel.
    pub(super) fn muzzle(&mut self, tip: Vec3, radius: f32, finish: u32, core: u32) {
        let sides = if radius < 0.14 { 8 } else { 12 };
        let point = |i: usize, back: f32, r: f32| {
            let (z, y) = (i as f32 * std::f32::consts::TAU / sides as f32).sin_cos();
            tip + vec3(-back, y * r, z * r) * radius
        };
        let band = |(x, r), (end, outer)| {
            (0..sides).flat_map(move |i| {
                let j = (i + 1) % sides;
                let [a, b] = [i, j].map(|k| point(k, x, r));
                let [c, d] = [i, j].map(|k| point(k, end, outer));
                [[a, b, d], [d, c, a]]
            })
        };
        let rim = [(1., 1.), (0.15, 1.), (0., 0.87), (0., 0.63)];
        let back = (1..sides - 1).map(|i| [0, i + 1, i].map(|k| point(k, 1., 1.)));
        self.facets(
            rim.windows(2).flat_map(|p| band(p[0], p[1])).chain(back),
            finish,
        );
        self.facets(band(rim[3], (0.65, 0.63)), DARK);
        self.facets(
            (1..sides - 1).map(|i| [0, i, i + 1].map(|k| point(k, 0.65, 0.63))),
            core,
        );
    }

    fn slope(&mut self, centre: Vec3, size: Vec3, color: u32) {
        self.add(
            ConicalFrustum {
                radius_top: 0.38,
                radius_bottom: 0.5,
                height: 1.,
            }
            .mesh()
            .resolution(8)
            .build(),
            Transform::from_translation(centre).with_scale(size),
            color,
        );
    }
}

pub(super) fn build(kind: Kind, paint: u32, light: u32, mut hull: Hull) -> Parts {
    let mut mount = Hull::default();
    let mut gun = Hull::default();
    let tip = kind.tank_muzzle().unwrap();
    match kind {
        Kind::Behemoth => {
            behemoth(&mut hull, paint, light);
            siege_turret(&mut mount, &mut gun, tip, paint, light);
        }
        Kind::Hunter | Kind::HunterCommand | Kind::HunterLaser | Kind::MissileTank => {
            vanguard(&mut hull, paint, light);
            vanguard_turret(&mut mount, &mut gun, kind, tip, paint, light);
        }
        _ => {
            hull.titan(paint, light);
            bastion_fittings(&mut hull, paint);
            bastion_turret(&mut mount, kind, paint, light);
            bastion_gun(&mut gun, kind, tip, paint);
        }
    }
    Parts {
        body: hull.0.unwrap(),
        mount: mount.0,
        barrel: gun.0,
    }
}

// The small hull gun stays between the two tow eyes when the turret turns.
fn bastion_fittings(hull: &mut Hull, paint: u32) {
    hull.armour(
        vec3(1.77, 0.85, 0.),
        vec3(0.32, 0.37, 0.65),
        Quat::IDENTITY,
        0.074,
        paint,
    );

    for side in [-1., 1.] {
        hull.panel([-1.828, 1.035, side * 1.19], [0.075, 0.145, 0.47], DARK);
        hull.panel([-1.869, 1.035, side * 1.19], [0.032, 0.076, 0.31], 0xf15c32);
    }
}

fn bastion_turret(mount: &mut Hull, kind: Kind, paint: u32, light: u32) {
    mount.collar(vec3(0., 1.846, 0.), 0.9, 0.122, DARK);
    mount.armour(
        vec3(-0.128, 1.963, 0.),
        vec3(2.18, 0.18, 1.81),
        Quat::IDENTITY,
        0.02,
        DARK,
    );
    mount.armour(
        vec3(-0.138, 2.163, 0.),
        vec3(2.159, 0.478, 1.66),
        Quat::IDENTITY,
        0.156,
        paint,
    );
    // Hinged mantlet and a separate dust seal around the moving sleeve.
    mount.section(
        vec3(0.839, 2.18, 0.),
        Quat::IDENTITY,
        0.683,
        [
            [-0.203, -0.291],
            [0.157, -0.291],
            [0.242, -0.197],
            [0.242, 0.124],
            [0.094, 0.249],
            [-0.203, 0.249],
        ],
        GUNMETAL,
    );
    mount.tube(vec3(1.065, 2.18, 0.), 0.171, 0.268, DARK);
    mount.tube(vec3(1.151, 2.18, 0.), 0.044, 0.23, STEEL);
    mount.bustle(paint);
    for side in [-1., 1.] {
        let cheek = vec3(0.371, 2.161, side * 0.619);
        let turn = Quat::from_rotation_y(0.442 * side);
        mount.cheek(cheek, turn, vec3(1.291, 0.525, 0.6), paint, side);
        // The near-side bin gives way to the rotary cannon's feed drum.
        if kind != Kind::BastionRotary || side < 0. {
            let z = 0.814 * side;
            mount.armour(
                vec3(-0.658, 2.093, z),
                vec3(0.772, 0.316, 0.323),
                Quat::IDENTITY,
                0.029,
                GUNMETAL,
            );
            mount.panel([-0.647, 2.244, z], [0.748, 0.048, 0.29], paint);
            for x in [-0.878, -0.406] {
                mount.panel([x, 2.191, z + side * 0.142], [0.064, 0.125, 0.067], STEEL);
            }
            if kind != Kind::BastionSiege {
                mount.handrail(vec3(-0.649, 2.257, z), Quat::IDENTITY, 0.461, DARK);
            }
        }
    }
    let hatch = vec3(-0.442, 2.407, -0.357);
    mount.collar(hatch, 0.287, 0.117, GUNMETAL);
    mount.collar(hatch + Vec3::Y * 0.076, 0.238, 0.06, paint);
    mount.panel([-0.623, 2.503, -0.357], [0.061, 0.063, 0.22], STEEL);
    mount.handrail(
        hatch + vec3(0.06, 0.098, 0.),
        Quat::from_rotation_y(FRAC_PI_2),
        0.18,
        DARK,
    );
    let eye = vec3(-0.134, 2.551, 0.314);
    mount.collar(eye - Vec3::Y * 0.125, 0.193, 0.113, GUNMETAL);
    mount.armour(eye, vec3(0.396, 0.223, 0.401), Quat::IDENTITY, 0.018, GLASS);
    mount.tube(eye + Vec3::X * 0.204, 0.092, 0.095, DARK);
    mount.tube(eye + Vec3::X * 0.252, 0.017, 0.063, light);
    mount.armour(
        eye + Vec3::Y * 0.117,
        vec3(0.458, 0.066, 0.446),
        Quat::IDENTITY,
        0.034,
        STEEL,
    );
    mount.panel([-0.966, 2.406, 0.], [0.128, 0.025, 0.563], BONE);
    mount.panel([-0.079, 2.415, -0.265], [0.132, 0.078, 0.214], GLASS);
    mount.panel([-0.008, 2.434, -0.265], [0.027, 0.046, 0.167], light);
    match kind {
        Kind::BastionCommand => {
            let socket = vec3(-0.65, 2.477, 0.35);
            mount.collar(socket, 0.177, 0.179, GUNMETAL);
        }
        Kind::BastionHunter => {
            // Long-base stereoscopic rangefinder across the mantlet.
            mount.panel([0.42, 2.436, 0.], [0.304, 0.119, 0.442], DARK);
            mount.armour(
                vec3(0.42, 2.547, 0.),
                vec3(0.264, 0.174, 1.379),
                Quat::IDENTITY,
                0.031,
                GUNMETAL,
            );
            for side in [-1., 1.] {
                let lens = vec3(0.46, 2.545, 0.64 * side);
                mount.tube(lens, 0.43, 0.159, paint);
                mount.muzzle(lens + Vec3::X * 0.302, 0.12, DARK, light);
            }
        }
        Kind::BastionRotary => {
            // The drum feeds the cluster of six barrels from the side.
            mount.tube(vec3(-0.673, 2.275, 0.866), 0.745, 0.277, GUNMETAL);
            for x in [-0.909, -0.424] {
                mount.tube(vec3(x, 2.275, 0.866), 0.105, 0.289, paint);
            }
            mount.tube(vec3(-0.296, 2.275, 0.866), 0.053, 0.164, STEEL);
        }
        Kind::BastionSiege => {
            for side in [-1., 1.] {
                mount.panel([-0.624, 2.292, 0.797 * side], [0.65, 0.073, 0.32], DARK);
                for x in [-0.847, -0.645, -0.443] {
                    let tilt = Quat::from_rotation_z(-0.321) * Quat::from_rotation_x(0.397 * side);
                    let base = vec3(x, 2.292, 0.806 * side);
                    for (rise, r, h, tint) in
                        [(0.106, 0.084, 0.257, STEEL), (0.232, 0.073, 0.038, DARK)]
                    {
                        mount.add(
                            Cylinder::new(r, h).mesh().resolution(8).build(),
                            Transform::from_translation(base + tilt * Vec3::Y * rise)
                                .with_rotation(tilt),
                            tint,
                        );
                    }
                }
            }
        }
        _ => {
            mount.collar(vec3(-0.79, 2.413, 0.29), 0.102, 0.176, GUNMETAL);
            mount.plate(
                vec3(-0.854, 2.742, 0.29),
                vec3(0.039, 0.57, 0.039),
                Quat::from_rotation_z(0.25),
                DARK,
            );
        }
    }
}

// Full-length armoured track skirts, a split ram and two outboard laser
// stations give the super-heavy a wide, uninterrupted silhouette.
fn behemoth(hull: &mut Hull, paint: u32, light: u32) {
    hull.panel([-0.1, 0.62, 0.], [3.22, 0.79, 2.56], DARK);
    hull.panel([-0.16, 1.04, 0.], [3.2, 0.55, 2.28], GUNMETAL);
    hull.slope(vec3(0., 1.32, 0.), vec3(3.07, 0.39, 2.65), paint);
    hull.collar(vec3(0., 1.53, 0.), 0.97, 0.15, DARK);
    hull.panel([-1.759, 0.815, 0.], [0.129, 0.724, 0.575], STEEL);
    for y in [0.604, 0.744, 0.884, 1.024] {
        hull.panel([-1.821, y, 0.], [0.057, 0.078, 0.477], DARK);
    }
    for side in [-1., 1.] {
        let z = side * 1.22;
        // Continuous inner skirt, seven replaceable leaves with an angled
        // return on the belly edge. Only the access covers carry a stripe.
        hull.panel([0., 0.838, side * 1.579], [3.445, 0.484, 0.128], DARK);
        for i in -3_i32..=3 {
            let x = i as f32 * 0.484;
            let turn = Quat::from_rotation_y(-side * FRAC_PI_2);
            let skirt = vec3(x, 0.838, side * 1.596);
            hull.section(
                skirt,
                turn,
                0.453,
                [
                    [-0.035, -0.257],
                    [0.075, -0.257],
                    [0.14, -0.162],
                    [0.14, 0.16],
                    [0.101, 0.226],
                    [-0.035, 0.226],
                ],
                paint,
            );
            hull.panel([x, 0.928, side * 1.736], [0.269, 0.064, 0.032], GUNMETAL);
            if i.abs() == 2 {
                hull.panel([x, 0.793, side * 1.74], [0.109, 0.163, 0.022], BONE);
            }
        }
        hull.armour(
            vec3(0., 1.051, z),
            vec3(3.828, 0.252, 0.91),
            Quat::IDENTITY,
            0.076,
            GUNMETAL,
        );
        hull.armour(
            vec3(-0.43, 1.198, z),
            vec3(2.744, 0.181, 0.849),
            Quat::IDENTITY,
            0.089,
            paint,
        );
        hull.radiator(vec3(-1.46, 1.316, side * 0.56), 0.23);
        hull.panel([-1.25, 1.281, z], [0.82, 0.071, 0.515], DARK);
        for i in -2..=2 {
            hull.plate(
                vec3(-1.25 + 0.152 * i as f32, 1.33, z),
                vec3(0.09, 0.079, 0.47),
                Quat::from_rotation_z(-0.473),
                STEEL,
            );
        }
        hull.panel([-1.69, 1.21, 0.58 * side], [0.26, 0.25, 0.53], DARK);
        hull.panel([-1.83, 1.21, 0.58 * side], [0.04, 0.11, 0.4], EMBER);
        // Long maintenance walkway above the tracks.
        let edge = 1.506 * side;
        hull.panel([-0.075, 1.294, edge], [1.37, 0.024, 0.085], GUNMETAL);
        hull.panel([-0.075, 1.422, edge], [1.311, 0.029, 0.021], STEEL);
        for x in [-0.713, -0.289, 0.139, 0.564] {
            hull.panel([x, 1.359, edge], [0.032, 0.149, 0.031], GUNMETAL);
        }
        hull.armour(
            vec3(0.369, 1.304, z),
            vec3(0.618, 0.158, 0.307),
            Quat::IDENTITY,
            0.054,
            GUNMETAL,
        );
        hull.panel([0.428, 1.388, z], [0.201, 0.019, 0.176], STEEL);

        // Swept breaching blade. The wear shoes project from its lower
        // edge, with the bevel leading the teeth.
        let ram = vec3(1.716, 0.702, 0.517 * side);
        let tilt = Quat::from_rotation_y(-side * 0.216);
        hull.section(
            ram,
            tilt,
            0.963,
            [
                [-0.061, -0.538],
                [0.221, -0.538],
                [0.205, -0.384],
                [0.115, 0.426],
                [0.054, 0.569],
                [-0.174, 0.569],
            ],
            GUNMETAL,
        );
        hull.plate(
            ram + tilt * vec3(0.131, 0.336, 0.),
            vec3(0.09, 0.275, 0.921),
            tilt,
            paint,
        );
        for dz in [-0.317, 0., 0.317] {
            hull.plate(
                ram + tilt * vec3(0.181, 0.336, dz),
                vec3(0.019, 0.219, 0.093),
                tilt * Quat::from_rotation_x(-side * 0.49),
                BONE,
            );
            hull.section(
                ram + tilt * vec3(0., 0., dz),
                tilt,
                0.158,
                [
                    [0.134, -0.579],
                    [0.293, -0.579],
                    [0.241, -0.262],
                    [0.162, 0.097],
                    [0.078, 0.151],
                ],
                STEEL,
            );
        }
        hull.panel([1.87, 1.04, z], [0.14, 0.18, 0.52], DARK);
        hull.panel([1.95, 1.04, z], [0.04, 0.09, 0.37], light);
        // Independent sponsons must stay under the recoiling main gun.
        hull.collar(vec3(1.219, 1.195, z), 0.391, 0.122, DARK);
    }
}

fn siege_turret(mount: &mut Hull, gun: &mut Hull, tip: Vec3, paint: u32, light: u32) {
    mount.armour(
        vec3(-0.123, 1.691, 0.),
        vec3(2.544, 0.181, 2.157),
        Quat::IDENTITY,
        0.061,
        GUNMETAL,
    );
    mount.armour(
        vec3(-0.103, 1.891, 0.),
        vec3(2.468, 0.498, 2.143),
        Quat::IDENTITY,
        0.223,
        paint,
    );
    mount.panel([0.68, tip.y, 0.], [0.84, 0.59, 0.76], DARK);
    mount.tube(vec3(1.02, tip.y, 0.), 0.43, 0.327, STEEL);
    mount.tube(vec3(1.249, tip.y, 0.), 0.101, 0.301, GUNMETAL);
    for side in [-1., 1.] {
        let z = 0.64 * side;
        let turn = Quat::from_rotation_y(0.347 * side);
        let cheek = vec3(0.403, 1.928, 0.725 * side);
        mount.cheek(cheek, turn, vec3(1.371, 0.548, 0.603), paint, side);
        mount.plate(
            cheek + turn * vec3(0.686, 0., 0.),
            vec3(0.093, 0.097, 0.207),
            turn,
            light,
        );
        // Armoured heat exchangers flank the mortar and observation station.
        let bank = vec3(-0.769, 1.917, z);
        mount.armour(
            bank,
            vec3(0.83, 0.419, 0.695),
            Quat::IDENTITY,
            0.062,
            GUNMETAL,
        );
        mount.panel([-0.769, 2.139, z], [0.584, 0.056, 0.46], DARK);
        for x in [-0.992, -0.841, -0.69, -0.539] {
            mount.plate(
                vec3(x, 2.172, z),
                vec3(0.083, 0.083, 0.426),
                Quat::from_rotation_z(-0.39),
                STEEL,
            );
        }
        for x in [-0.93, -0.609] {
            mount.panel([x, 1.927, side * 0.954], [0.292, 0.278, 0.118], paint);
        }
    }
    // Recessed mortar well and a raised observation cupola.
    let well = vec3(-0.45, 2.16, -0.27);
    mount.collar(well, 0.37, 0.18, STEEL);
    mount.collar(well + Vec3::Y * 0.1, 0.27, 0.03, DARK);
    mount.collar(vec3(-0.39, 2.24, 0.32), 0.29, 0.23, DARK);
    mount.collar(vec3(-0.39, 2.33, 0.32), 0.31, 0.07, light);
    mount.insignia(vec3(0.636, 2.216, 0.), Quat::IDENTITY, 0.628, 0.543, false);
    // Range and telemetry mast on the aft quarter.
    let post = vec3(-1.038, 2.267, 0.);
    mount.collar(post, 0.156, 0.321, GUNMETAL);
    for side in [-1., 1.] {
        mount.limb(
            post,
            post + vec3(-0.064, 0.352, 0.233 * side),
            0.044,
            0.044,
            STEEL,
        );
        mount.panel([-1.283, 1.905, 0.316 * side], [0.131, 0.247, 0.546], DARK);
        for y in [1.852, 1.957] {
            mount.panel([-1.355, y, 0.316 * side], [0.031, 0.045, 0.479], STEEL);
        }
    }
    mount.armour(
        vec3(-1.098, 2.616, 0.),
        vec3(0.164, 0.157, 0.724),
        Quat::IDENTITY,
        0.035,
        paint,
    );
    mount.panel([-1.012, 2.621, 0.], [0.018, 0.052, 0.557], light);

    // Reinforced sleeve, vented brake and a dark bore.
    for (back, length, radius, color) in [
        (1.18, 1.78, 0.18, GUNMETAL),
        (1.39, 0.75, 0.245, paint),
        (1.05, 0.12, 0.25, BONE),
        (0.44, 0.13, 0.22, STEEL),
        (0.33, 0.19, 0.257, DARK),
    ] {
        gun.tube(tip - Vec3::X * back, length, radius, color);
    }
    gun.muzzle(tip, 0.275, STEEL, BORE);
    for back in [0.12, 0.22] {
        for side in [-1., 1.] {
            gun.panel(
                (tip + vec3(-back, 0., 0.268 * side)).into(),
                [0.055, 0.12, 0.036],
                DARK,
            );
        }
    }
}

fn bastion_gun(gun: &mut Hull, kind: Kind, tip: Vec3, paint: u32) {
    match kind {
        Kind::BastionHunter => {
            gun.tube(tip - Vec3::X * 1.4, 2.3, 0.1, STEEL);
            gun.tube(tip - Vec3::X * 1.9, 0.87, 0.15, paint);
            gun.panel((tip - Vec3::X * 0.25).into(), [0.31, 0.24, 0.43], DARK);
            gun.panel((tip - Vec3::X * 0.31).into(), [0.08, 0.25, 0.44], BONE);
            gun.muzzle(tip, 0.105, STEEL, BORE);
        }
        Kind::BastionRotary => {
            for i in 0..6 {
                let (y, z) = (i as f32 * std::f32::consts::TAU / 6.).sin_cos();
                let end = tip + vec3(0., y * 0.18, z * 0.18);
                gun.tube(end - Vec3::X * 0.86, 1.6, 0.06, STEEL);
                gun.muzzle(end, 0.067, GUNMETAL, BORE);
            }
            for back in [0.22, 1.03] {
                gun.tube(tip - Vec3::X * back, 0.14, 0.28, DARK);
            }
        }
        Kind::BastionSiege => {
            gun.tube(tip - Vec3::X * 0.74, 0.7, 0.34, GUNMETAL);
            gun.tube(tip - Vec3::X * 0.46, 0.16, 0.41, paint);
            gun.muzzle(tip, 0.44, STEEL, BORE);
        }
        _ => {
            gun.tube(tip - Vec3::X * 1.13, 1.93, 0.105, STEEL);
            gun.tube(tip - Vec3::X * 1.45, 0.71, 0.169, paint);
            gun.tube(tip - Vec3::X * 1.12, 0.083, 0.18, GUNMETAL);
            gun.tube(tip - Vec3::X * 0.28, 0.25, 0.165, DARK);
            gun.tube(tip - Vec3::X * 0.36, 0.08, 0.172, BONE);
            gun.muzzle(tip, 0.176, STEEL, BORE);
        }
    }
}

// A low wedge between swept track housings, with a lit channel on each shoulder.
fn vanguard(hull: &mut Hull, paint: u32, light: u32) {
    hull.armour(
        vec3(-0.25, 0.55, 0.),
        vec3(2.89, 0.66, 1.87),
        Quat::IDENTITY,
        0.08,
        DARK,
    );
    hull.slope(vec3(-0.1, 0.88, 0.), vec3(3.6, 0.56, 2.18), paint);
    // Two independent nose spars leave the centre optics and tow points clear.
    for s in [-1., 1.] {
        hull.prism(
            [
                [2.249, s * 0.49],
                [1.234, s * 1.147],
                [0.624, s * 1.27],
                [1.614, s * 0.432],
            ],
            0.713,
            0.933,
            GUNMETAL,
        );
        hull.prism(
            [
                [2.249, s * 0.49],
                [1.193, s * 1.17],
                [0.935, s * 1.17],
                [1.742, s * 0.466],
            ],
            0.92,
            1.028,
            paint,
        );
        hull.prism(
            [
                [2.076, s * 0.555],
                [1.564, s * 0.869],
                [1.481, s * 0.862],
                [1.961, s * 0.564],
            ],
            1.03,
            1.047,
            light,
        );
    }
    hull.prism(
        [[1.47, 0.], [0.864, 0.591], [0.815, -0.591]],
        1.001,
        1.141,
        paint,
    );
    hull.insignia(vec3(1.139, 1.142, 0.), Quat::IDENTITY, 0.473, 0.793, true);
    hull.collar(vec3(0., 1.14, 0.), 0.76, 0.17, GUNMETAL);
    let intake = vec3(-1.731, 0.84, 0.);
    let tilt = Quat::from_rotation_z(-0.64);
    hull.plate(intake, vec3(0.129, 0.373, 0.848), tilt, DARK);
    for y in [-0.112, 0., 0.112] {
        hull.plate(
            intake + tilt * vec3(-0.067, y, 0.),
            vec3(0.048, 0.063, 0.706),
            tilt,
            STEEL,
        );
    }
    let bow = vec3(1.54, 0.844, 0.);
    let rake = Quat::from_rotation_z(0.62);
    hull.plate(bow, vec3(0.15, 0.64, 0.79), rake, DARK);
    hull.plate(
        bow + rake * vec3(0.081, 0.15, 0.),
        vec3(0.035, 0.136, 0.636),
        rake,
        GLASS,
    );
    for side in [-1., 1.] {
        hull.plate(
            bow + rake * vec3(0.104, 0.15, side * 0.167),
            vec3(0.023, 0.051, 0.262),
            rake,
            light,
        );
        hull.armour(
            bow + rake * vec3(0.083, -0.102, side * 0.187),
            vec3(0.111, 0.303, 0.355),
            rake,
            0.013,
            paint,
        );
        hull.plate(
            bow + rake * vec3(0.137, -0.124, side * 0.196),
            vec3(0.032, 0.077, 0.242),
            rake,
            GUNMETAL,
        );
        hull.plate(
            bow + rake * vec3(0.099, 0.251, side * 0.188),
            vec3(0.108, 0.051, 0.362),
            rake,
            paint,
        );
        let turn = Quat::from_rotation_y(side * 0.22);
        let pod = vec3(0., 0., side * 1.02);
        let at = |x, y, z| pod + turn * vec3(x, y, side * z);
        hull.armour(at(0., 0.74, 0.), vec3(3.68, 0.38, 0.71), turn, 0.123, paint);
        hull.plate(at(0.784, 0.94, 0.), vec3(1.695, 0.075, 0.17), turn, GLASS);
        hull.plate(at(0.83, 0.985, 0.), vec3(1.43, 0.04, 0.084), turn, light);
        // The identification band lies flush on the flat above the bevel.
        hull.plate(at(-1.21, 0.931, 0.), vec3(0.21, 0.022, 0.43), turn, BONE);
        hull.plate(at(-0.45, 0.943, 0.), vec3(0.861, 0.051, 0.407), turn, DARK);
        for x in [-0.778, -0.614, -0.45, -0.286, -0.122] {
            hull.plate(
                at(x, 0.975, 0.),
                vec3(0.094, 0.069, 0.377),
                turn * Quat::from_rotation_z(-0.409),
                GUNMETAL,
            );
        }
        hull.handrail(at(0.814, 0.932, 0.173), turn, 0.583, GUNMETAL);
        hull.plate(at(0., 0.563, 0.298), vec3(3.095, 0.236, 0.104), turn, DARK);
        for x in [-1.254, -0.627, 0., 0.627, 1.254] {
            hull.section(
                at(x, 0.558, 0.344),
                turn,
                0.067,
                [
                    [-0.288, -0.118],
                    [0.232, -0.118],
                    [0.295, -0.012],
                    [0.295, 0.109],
                    [-0.262, 0.109],
                ],
                GUNMETAL,
            );
        }
        hull.plate(
            at(-0.962, 0.761, 0.288),
            vec3(0.712, 0.069, 0.089),
            turn,
            DARK,
        );
        for x in [-1.12, -0.98, -0.84] {
            hull.plate(
                at(x, 0.761, 0.338),
                vec3(0.064, 0.087, 0.021),
                turn * Quat::from_rotation_z(-0.402),
                BONE,
            );
        }
        // An armoured lip and angled cooling slots follow the swept tracks.
        let lean = turn * Quat::from_rotation_x(-side * 0.31);
        hull.plate(
            at(0.54, 0.789, 0.276),
            vec3(1.98, 0.213, 0.124),
            lean,
            GUNMETAL,
        );
        hull.plate(
            at(0.973, 0.79, 0.335),
            vec3(1.034, 0.186, 0.067),
            lean,
            paint,
        );
        for x in [-0.314, -0.126, 0.062, 0.25] {
            hull.plate(
                at(x, 0.792, 0.341),
                vec3(0.073, 0.194, 0.058),
                lean * Quat::from_rotation_z(0.383),
                STEEL,
            );
        }
        let nose = at(1.79, 0.74, 0.);
        let rake = turn * Quat::from_rotation_z(0.313);
        hull.plate(nose, vec3(0.105, 0.37, 0.39), rake, GUNMETAL);
        hull.plate(
            nose + rake * Vec3::X * 0.056,
            vec3(0.04, 0.085, 0.29),
            rake,
            light,
        );
        hull.panel([-1.45, 0.84, 0.67 * side], [0.48, 0.24, 0.57], GUNMETAL);
        hull.panel([-1.7, 0.85, 0.67 * side], [0.064, 0.16, 0.44], DARK);
        hull.panel([-1.74, 0.87, 0.67 * side], [0.032, 0.055, 0.34], EMBER);
        hull.radiator(vec3(-1.48, 0.956, 0.68 * side), 0.215);
        let tail = turn * Quat::from_rotation_z(-0.313);
        let lamp = at(-1.786, 0.733, 0.);
        hull.plate(lamp, vec3(0.082, 0.172, 0.316), tail, GUNMETAL);
        hull.plate(
            lamp - tail * Vec3::X * 0.043,
            vec3(0.021, 0.069, 0.233),
            tail,
            0xf15c32,
        );
        // The recovery cable sags below the engine grilles. Both ends
        // terminate in steel clamps behind the tracks.
        let clamp = vec3(-1.736, 0.729, 0.775 * side);
        let elbow = vec3(-1.826, 0.571, 0.427 * side);
        hull.panel(clamp.into(), [0.141, 0.096, 0.131], STEEL);
        hull.limb(clamp, elbow, 0.039, 0.039, STEEL);
        hull.limb(elbow, vec3(-1.871, 0.509, 0.), 0.039, 0.039, STEEL);
    }
}

// Shared remote pintle on the two Hunters which carry a secondary gun.
fn pintle(mount: &mut Hull, base: Vec3, paint: u32, light: u32) {
    mount.collar(base, 0.187, 0.23, GUNMETAL);
    let pivot = base + Vec3::Y * 0.175;
    mount.armour(
        pivot,
        vec3(0.47, 0.222, 0.338),
        Quat::IDENTITY,
        0.051,
        paint,
    );
    mount.panel(
        (pivot + vec3(-0.066, 0.087, 0.)).into(),
        [0.217, 0.099, 0.293],
        DARK,
    );
    mount.panel(
        (pivot + vec3(0.049, 0.106, 0.)).into(),
        [0.029, 0.048, 0.199],
        light,
    );
    mount.tube(pivot + Vec3::X * 0.38, 0.45, 0.058, GUNMETAL);
    mount.muzzle(pivot + Vec3::X * 0.662, 0.076, STEEL, BORE);
}

// The canisters slide in their rails with the muzzle flash. The trunnions,
// lifting eyes and actuator arms stay on the traversing mount.
fn missile_pods(mount: &mut Hull, gun: &mut Hull, tip: Vec3, paint: u32, light: u32) {
    mount.armour(
        vec3(-0.208, 1.331, 0.),
        vec3(1.62, 0.284, 1.486),
        Quat::IDENTITY,
        0.066,
        GUNMETAL,
    );
    mount.armour(
        vec3(-0.244, 1.604, 0.),
        vec3(0.791, 0.416, 0.516),
        Quat::IDENTITY,
        0.07,
        paint,
    );

    for side in [-1., 1.] {
        let z = side * 0.591;
        let axis = Quat::from_rotation_x(side * FRAC_PI_2);
        let mid = vec3(-0.397, 1.562, z);
        let rack = |x, y, z| mid + vec3(x, y, z * side);
        mount.armour(mid, vec3(1.678, 0.698, 0.731), axis, 0.082, GUNMETAL);
        mount.section(
            rack(-0.002, 0., 0.),
            Quat::IDENTITY,
            0.718,
            [
                [-0.803, 0.173],
                [0.662, 0.172],
                [0.856, 0.263],
                [0.819, 0.354],
                [-0.676, 0.421],
            ],
            paint,
        );
        let slope = Quat::from_rotation_z(-0.045);
        mount.plate(
            rack(-0.191, 0.403, 0.),
            vec3(0.139, 0.021, 0.687),
            slope,
            BONE,
        );
        for x in [-0.537, 0.513] {
            mount.armour(
                rack(x, 0.022, 0.),
                vec3(0.103, 0.798, 0.813),
                Quat::IDENTITY,
                0.032,
                DARK,
            );
            mount.handrail(
                rack(x, 0.424, 0.),
                Quat::from_rotation_y(FRAC_PI_2),
                0.389,
                STEEL,
            );
        }
        mount.armour(
            rack(-0.836, 0., 0.),
            vec3(0.093, 0.604, 0.651),
            Quat::IDENTITY,
            0.051,
            paint,
        );
        for y in [-0.142, 0., 0.142] {
            mount.panel(rack(-0.886, y, 0.).into(), [0.034, 0.064, 0.441], DARK);
        }
        mount.section(
            rack(0., 0., 0.351),
            Quat::IDENTITY,
            0.128,
            [
                [-0.422, -0.108],
                [0.398, -0.214],
                [0.451, -0.131],
                [0.114, 0.128],
                [-0.331, 0.159],
            ],
            paint,
        );
        for (depth, radius, tint) in [(0.416, 0.17, DARK), (0.461, 0.119, STEEL)] {
            mount.add(
                Cylinder::new(radius, 0.067).mesh().resolution(10).build(),
                Transform::from_translation(rack(-0.191, 0., depth)).with_rotation(axis),
                tint,
            );
        }
        mount.limb(
            rack(0.064, 0.123, 0.414),
            rack(0.387, -0.117, 0.412),
            0.047,
            0.047,
            STEEL,
        );
        // Twin rails frame the exposed bundle instead of hiding it inside
        // a solid box. Cut corners on the two load-bearing end plates.
        for x in [0.389, 0.966] {
            gun.armour(
                vec3(x, tip.y, z),
                vec3(0.129, 0.68, 0.713),
                Quat::IDENTITY,
                0.031,
                DARK,
            );
        }
        for dy in [-0.154, 0.154] {
            for dz in [-0.154, 0.154] {
                let end = tip + vec3(0., dy, z + dz);
                gun.tube(end - Vec3::X * 0.413, 0.622, 0.141, GUNMETAL);
                gun.muzzle(end, 0.133, STEEL, BORE);
            }
        }
        gun.panel([0.725, 1.866, z], [0.627, 0.067, 0.646], STEEL);
        gun.panel(
            [0.731, 1.518, z + side * 0.337],
            [0.531, 0.098, 0.053],
            DARK,
        );
        gun.panel(
            [0.814, 1.515, z + side * 0.369],
            [0.203, 0.041, 0.019],
            light,
        );
    }
}

fn vanguard_turret(
    mount: &mut Hull,
    gun: &mut Hull,
    kind: Kind,
    tip: Vec3,
    paint: u32,
    light: u32,
) {
    if kind == Kind::MissileTank {
        missile_pods(mount, gun, tip, paint, light);
        return;
    }
    mount.armour(
        vec3(-0.136, 1.361, 0.),
        vec3(2.104, 0.298, 1.573),
        Quat::IDENTITY,
        0.145,
        GUNMETAL,
    );
    mount.armour(
        vec3(-0.323, 1.467, 0.),
        vec3(1.715, 0.348, 0.928),
        Quat::IDENTITY,
        0.102,
        paint,
    );
    mount.armour(
        vec3(-1.086, 1.457, 0.),
        vec3(0.396, 0.308, 0.738),
        Quat::IDENTITY,
        0.044,
        GUNMETAL,
    );
    for i in -1..=1 {
        mount.panel(
            [-1.262, 1.457, i as f32 * 0.199],
            [0.096, 0.211, 0.171],
            paint,
        );
    }
    mount.handrail(
        vec3(-1.079, 1.609, 0.),
        Quat::from_rotation_y(FRAC_PI_2),
        0.46,
        DARK,
    );
    // Sharp two-piece arrowhead armour leaves only the moving sleeve
    // visible from the front. The waist runs all the way to the tip.
    mount.section(
        vec3(0.777, 1.438, 0.),
        Quat::IDENTITY,
        0.512,
        [
            [-0.411, -0.197],
            [0.247, -0.197],
            [0.303, 0.079],
            [0.101, 0.191],
            [-0.411, 0.191],
        ],
        GUNMETAL,
    );
    mount.tube(vec3(1.075, 1.44, 0.), 0.098, 0.2, DARK);
    for side in [-1., 1.] {
        let cheek = vec3(0.29, 1.444, 0.527 * side);
        let sweep = Quat::from_rotation_y(0.381 * side);
        let at = |x, y, z| cheek + sweep * vec3(x, y, z * side);
        mount.section(
            cheek,
            sweep,
            0.383,
            [
                [-0.498, -0.143],
                [0.328, -0.158],
                [0.817, -0.031],
                [0.829, 0.007],
                [0.366, 0.126],
                [-0.497, 0.154],
            ],
            GUNMETAL,
        );
        mount.section(
            cheek,
            sweep,
            0.449,
            [
                [-0.483, -0.116],
                [-0.409, -0.173],
                [0.031, -0.177],
                [0.114, 0.167],
                [-0.381, 0.219],
                [-0.483, 0.154],
            ],
            paint,
        );
        mount.section(
            cheek,
            sweep,
            0.432,
            [
                [0.065, -0.178],
                [0.34, -0.181],
                [0.848, -0.033],
                [0.866, 0.014],
                [0.367, 0.146],
                [0.144, 0.164],
            ],
            paint,
        );
        mount.plate(
            at(0.559, 0.098, 0.),
            vec3(0.129, 0.024, 0.419),
            sweep * Quat::from_rotation_z(-0.259),
            BONE,
        );
        mount.plate(
            at(0.526, -0.011, 0.215),
            vec3(0.579, 0.041, 0.031),
            sweep,
            GUNMETAL,
        );
        for x in [-0.295, -0.173, -0.051] {
            mount.plate(
                at(x, 0.023, 0.227),
                vec3(0.048, 0.166, 0.029),
                sweep * Quat::from_rotation_z(-0.364),
                DARK,
            );
        }
        let bank = vec3(-0.649, 1.446, side * 0.467);
        let rake = Quat::from_rotation_y(-0.281 * side);
        let vent = |x, y, z| bank + rake * vec3(x, y, z * side);
        mount.armour(bank, vec3(0.874, 0.327, 0.518), rake, 0.047, GUNMETAL);
        mount.armour(
            vent(0., 0.162, 0.),
            vec3(0.8, 0.108, 0.463),
            rake,
            0.038,
            paint,
        );
        mount.plate(
            vent(-0.038, 0.215, 0.),
            vec3(0.554, 0.022, 0.334),
            rake,
            DARK,
        );
        for x in [-0.238, -0.105, 0.028, 0.161] {
            mount.plate(
                vent(x, 0.236, 0.),
                vec3(0.063, 0.047, 0.299),
                rake * Quat::from_rotation_z(-0.55),
                if kind == Kind::HunterLaser {
                    light
                } else {
                    STEEL
                },
            );
        }
        // Smoke launchers kick up and out, above the fender.
        mount.plate(
            vent(-0.051, -0.027, 0.25),
            vec3(0.483, 0.143, 0.109),
            rake,
            STEEL,
        );
        let kick = rake * Quat::from_rotation_x(side * 0.674) * Quat::from_rotation_z(-0.4);
        for x in [-0.194, -0.048, 0.098] {
            let base = vent(x, 0.069, 0.327);
            mount.add(
                Cylinder::new(0.064, 0.245).mesh().resolution(7).build(),
                Transform::from_translation(base).with_rotation(kick),
                GUNMETAL,
            );
            mount.plate(
                base + kick * Vec3::Y * 0.116,
                vec3(0.081, 0.031, 0.081),
                kick,
                STEEL,
            );
        }
    }
    let sight = vec3(0.076, 1.699, -0.092);
    mount.armour(
        sight,
        vec3(0.389, 0.189, 0.291),
        Quat::IDENTITY,
        0.041,
        GLASS,
    );
    mount.panel([0.255, 1.699, -0.092], [0.032, 0.062, 0.167], light);
    mount.panel([0.061, 1.792, -0.092], [0.344, 0.029, 0.237], STEEL);
    mount.handrail(vec3(-0.034, 1.631, 0.222), Quat::IDENTITY, 0.298, GUNMETAL);

    if kind == Kind::HunterCommand {
        let well = vec3(-0.588, 1.703, 0.);
        mount.collar(well, 0.29, 0.201, GUNMETAL);
        mount.collar(well + Vec3::Y * 0.163, 0.274, 0.136, GLASS);
        mount.slope(well + Vec3::Y * 0.277, vec3(0.632, 0.127, 0.619), paint);
        mount.panel([-0.574, 2.046, 0.], [0.124, 0.021, 0.418], BONE);
        for side in [-1., 1.] {
            let foot = well + vec3(-0.274, -0.067, 0.29 * side);
            mount.collar(foot, 0.103, 0.235, GUNMETAL);
            let top = foot + vec3(-0.188, 0.856, side * 0.089);
            let joint = foot.lerp(top, 0.43);
            mount.limb(foot, joint, 0.069, 0.069, STEEL);
            mount.limb(joint, top, 0.03, 0.03, DARK);
            mount.collar(top, 0.039, 0.088, light);
        }
    }
    if kind == Kind::HunterLaser {
        mount.collar(vec3(-0.536, 1.667, 0.), 0.252, 0.097, GUNMETAL);
        mount.collar(vec3(-0.536, 1.731, 0.), 0.212, 0.042, paint);
        mount.handrail(
            vec3(-0.563, 1.751, 0.),
            Quat::from_rotation_y(FRAC_PI_2),
            0.209,
            DARK,
        );
        gun.panel((tip - Vec3::X * 0.84).into(), [1.68, 0.108, 0.172], light);
        for side in [-1., 1.] {
            let at = |x: f32, y, z| tip + vec3(-x, y, z * side);
            gun.section(
                at(0., 0., 0.165),
                Quat::IDENTITY,
                0.176,
                [
                    [-1.549, -0.152],
                    [-0.854, -0.142],
                    [-0.117, -0.086],
                    [-0.037, 0.062],
                    [-1.118, 0.152],
                    [-1.549, 0.138],
                ],
                STEEL,
            );
            gun.section(
                at(0., 0., 0.173),
                Quat::IDENTITY,
                0.215,
                [
                    [-0.36, -0.074],
                    [-0.196, -0.127],
                    [-0.016, -0.104],
                    [-0.025, 0.084],
                    [-0.251, 0.125],
                ],
                DARK,
            );
            gun.panel(at(0.014, 0., 0.18).into(), [0.028, 0.118, 0.102], light);
            for back in [0.546, 0.739, 0.932] {
                gun.armour(
                    at(back, 0., 0.188),
                    vec3(0.133, 0.229, 0.359),
                    Quat::from_rotation_x(FRAC_PI_2 * side) * Quat::from_rotation_y(side * 0.29),
                    0.019,
                    paint,
                );
            }
            gun.panel(
                at(1.237, 0.157, 0.169).into(),
                [0.379, 0.038, 0.098],
                GUNMETAL,
            );
        }
    } else {
        gun.tube(tip - Vec3::X * 1.1, 1.78, 0.095, STEEL);
        for s in [-1., 1.] {
            gun.prism(
                [
                    [2.267, s * 0.051],
                    [1.821, s * 0.177],
                    [1.296, s * 0.192],
                    [1.26, s * 0.072],
                ],
                tip.y - 0.087,
                tip.y + 0.095,
                paint,
            );
            gun.panel(
                [1.565, tip.y + 0.101, s * 0.134],
                [0.398, 0.016, 0.042],
                GUNMETAL,
            );
        }
        gun.tube(tip - Vec3::X * 1.54, 0.69, 0.151, GUNMETAL);
        gun.tube(tip - Vec3::X * 1.24, 0.078, 0.156, light);
        gun.tube(tip - Vec3::X * 0.27, 0.22, 0.144, DARK);
        gun.muzzle(tip, 0.165, GUNMETAL, light);
    }
}

fn sponson(z: f32, paint: u32, light: u32) -> Mesh {
    let mut hull = Hull::default();
    hull.armour(
        vec3(1.243, 1.349, z),
        vec3(0.898, 0.258, 0.723),
        Quat::IDENTITY,
        0.093,
        paint,
    );
    hull.tube(vec3(1.763, 1.365, z), 0.559, 0.095, GUNMETAL);
    hull.tube(vec3(2., 1.365, z), 0.15, 0.124, STEEL);
    hull.tube(vec3(2.08, 1.365, z), 0.03, 0.079, light);
    hull.collar(vec3(1.156, 1.491, z), 0.174, 0.052, GUNMETAL);
    hull.collar(vec3(1.156, 1.521, z), 0.122, 0.038, STEEL);
    hull.panel([1.451, 1.479, z], [0.071, 0.026, 0.421], BONE);
    hull.0.unwrap()
}

fn cupola(paint: u32) -> Mesh {
    let mut mount = Hull::default();
    mount.slope(vec3(-0.39, 2.44, 0.32), vec3(0.72, 0.16, 0.72), paint);

    mount.collar(vec3(-0.43, 2.534, 0.32), 0.169, 0.05, STEEL);
    mount.handrail(
        vec3(-0.43, 2.557, 0.32),
        Quat::from_rotation_y(FRAC_PI_2),
        0.158,
        DARK,
    );

    mount.0.unwrap()
}

// A roof weapon rides on the turret ring but uses its own contact bearing.
pub(super) fn roof(a: &Action, base: Vec3) -> Transform {
    let turn = Quat::from_rotation_y(-a.turret);
    let yaw = if a.aimed { a.yaw } else { a.turret };
    let aim = Quat::from_rotation_y(-yaw) * Quat::from_rotation_z(a.pitch.clamp(-0.09, 0.57));
    Transform::from_translation(turn * base - aim * (base + Vec3::X * a.kick * 0.087))
        .with_rotation(aim)
}

fn add_pintle(
    out: &mut Outfit,
    slot: usize,
    base: Vec3,
    paint: u32,
    light: u32,
    motion: fn(&Action) -> Transform,
) {
    let mut head = Hull::default();
    pintle(&mut head, base, paint, light);
    out.add(
        head.0.unwrap(),
        slot,
        Some(base + vec3(0.662, 0.175, 0.)),
        motion,
    );
}

pub(super) fn bow(out: &mut Outfit, paint: u32, light: u32) {
    let mut rifle = Hull::default();
    let base = vec3(1.82, 0.84, 0.);
    rifle.tube(base, 0.26, 0.151, paint);
    rifle.tube(base + Vec3::X * 0.22, 0.254, 0.094, GUNMETAL);
    rifle.muzzle(base + Vec3::X * 0.416, 0.119, STEEL, BORE);
    rifle.panel([1.923, 0.944, 0.124], [0.081, 0.076, 0.083], DARK);
    rifle.panel([1.967, 0.944, 0.124], [0.016, 0.041, 0.052], light);
    out.add(rifle.0.unwrap(), 1, Some(base + Vec3::X * 0.416), |a| {
        hinge(
            vec3(1.82, 0.84, 0.),
            Quat::from_rotation_y(-a.yaw.clamp(-0.39, 0.39))
                * Quat::from_rotation_z(a.pitch.clamp(-0.17, 0.3)),
        ) * Transform::from_xyz(-0.094 * a.kick, 0., 0.)
    });
}

fn siege_stations(out: &mut Outfit, paint: u32, light: u32) {
    let mut mortar = Hull::default();
    let well = vec3(-0.45, 2.377, -0.27);
    mortar.collar(well - Vec3::Y * 0.156, 0.205, 0.303, DARK);
    for (y, r, h, tint) in [
        (0.06, 0.222, 0.215, GUNMETAL),
        (0.155, 0.235, 0.067, STEEL),
        (0.19, 0.169, 0.01, BORE),
    ] {
        mortar.collar(well + Vec3::Y * y, r, h, tint);
    }
    out.add(mortar.0.unwrap(), 1, Some(well + Vec3::Y * 0.2), |a| {
        Transform::from_xyz(0., -0.234 * stroke(a.age, 0.81), 0.)
            .with_rotation(Quat::from_rotation_y(-a.turret))
    });
    const AA: Vec3 = Vec3::new(-0.39, 2.43, 0.32);
    out.add(cupola(paint), 2, None, |a| {
        roof(
            &Action {
                kick: 0.,
                pitch: 0.,
                ..*a
            },
            AA,
        )
    });
    for side in [-1., 1.] {
        let mut pair = Hull::default();
        let end = AA + vec3(0.956, 0., side * 0.15);
        pair.tube(end - Vec3::X * 0.43, 0.78, 0.061, GUNMETAL);
        pair.tube(end - Vec3::X * 0.53, 0.32, 0.075, STEEL);
        pair.muzzle(end, 0.076, STEEL, BORE);
        out.add(
            pair.0.unwrap(),
            2,
            Some(end),
            if side < 0. {
                |a| {
                    roof(
                        &Action {
                            kick: if a.index == 0 { a.kick } else { 0. },
                            ..*a
                        },
                        AA,
                    )
                }
            } else {
                |a| {
                    roof(
                        &Action {
                            kick: if a.index == 1 { a.kick } else { 0. },
                            ..*a
                        },
                        AA,
                    )
                }
            },
        );
        let z = 1.22 * side;
        let motion = if side < 0. { sweep::<-1> } else { sweep::<1> };
        out.add(
            sponson(z, paint, light),
            3,
            Some(vec3(2.1, 1.365, z)),
            motion,
        );
    }
    fn feed<const N: usize>(a: &Action) -> Transform {
        Transform::from_xyz(if a.index == N { -0.156 * a.kick } else { 0. }, 0., 0.)
    }
    for (i, z) in [-0.28, 0., 0.28].into_iter().enumerate() {
        let p = vec3(1.83, 1.113, z);
        let mut rifle = Hull::default();
        rifle.armour(p, vec3(0.415, 0.26, 0.272), Quat::IDENTITY, 0.035, paint);
        rifle.tube(p + Vec3::X * 0.25, 0.343, 0.086, GUNMETAL);
        rifle.muzzle(p + Vec3::X * 0.472, 0.102, STEEL, BORE);
        out.add(
            rifle.0.unwrap(),
            4,
            Some(p + Vec3::X * 0.472),
            [feed::<0>, feed::<1>, feed::<2>][i],
        );
    }
}

fn sweep<const SIDE: i8>(a: &Action) -> Transform {
    let s = SIDE as f32;
    let angle = if a.aimed {
        (s * a.yaw).clamp(-0.27, 1.26)
    } else {
        0.083
    };
    hinge(
        vec3(1.219, 1.35, s * 1.22),
        Quat::from_rotation_y(-s * angle),
    ) * Transform::from_xyz(
        if a.index == usize::from(SIDE > 0) {
            -0.09 * a.kick
        } else {
            0.
        },
        0.,
        0.,
    )
}

pub(super) fn refit(u: &UnitType, kind: Kind, paint: u32, light: u32) -> Outfit {
    let mut out = Outfit::new(painted_parts(kind, None, paint, light));
    variants::fit(&mut out, kind, u, paint, light);
    if kind == Kind::BastionCommand {
        let mut panel = Hull::default();
        let socket = vec3(-0.65, 2.477, 0.35);
        for side in [-1., 1.] {
            panel.limb(
                socket,
                vec3(-0.672, 2.915, 0.35 + side * 0.317),
                0.091,
                0.089,
                STEEL,
            );
        }
        panel.armour(
            vec3(-0.65, 3., 0.35),
            vec3(0.28, 0.31, 0.91),
            Quat::IDENTITY,
            0.036,
            DARK,
        );
        panel.armour(
            vec3(-0.65, 3.153, 0.35),
            vec3(0.324, 0.063, 0.943),
            Quat::IDENTITY,
            0.03,
            BONE,
        );
        panel.panel([-0.5, 3., 0.35], [0.05, 0.23, 0.83], GLASS);
        for z in [0.086, 0.35, 0.614] {
            panel.panel([-0.471, 3., z], [0.023, 0.123, 0.203], light);
        }
        out.add(panel.0.unwrap(), 0, None, |a| {
            let sweep = if a.aimed {
                (a.turret - a.yaw).sin()
            } else {
                (a.time * 1.93).sin() * 0.634
            };
            Transform::from_rotation(Quat::from_rotation_y(-a.turret))
                * hinge(vec3(-0.65, 2.477, 0.35), Quat::from_rotation_y(sweep))
        });
    }
    match kind {
        Kind::Behemoth => siege_stations(&mut out, paint, light),
        Kind::Hunter => add_pintle(&mut out, 1, vec3(-0.593, 1.751, 0.042), paint, light, |a| {
            roof(a, vec3(-0.593, 1.926, 0.042))
        }),
        Kind::MissileTank => add_pintle(&mut out, 1, vec3(-0.206, 1.85, 0.), paint, light, |a| {
            roof(a, vec3(-0.206, 2.025, 0.))
        }),
        Kind::Titan if u.id == "vanguard_fortress_tank" => {
            out.parts.barrel = None;
            for z in [-0.49, 0.49] {
                for dy in [-0.148, 0.148] {
                    let mut laser = Hull::default();
                    let end = vec3(2.523, 2.18 + dy, z);
                    laser.armour(
                        end - Vec3::X * 0.945,
                        vec3(1.538, 0.262, 0.39),
                        Quat::IDENTITY,
                        0.043,
                        paint,
                    );
                    for x in [0.381, 0.49, 0.599, 0.708] {
                        laser.panel((end - Vec3::X * x).into(), [0.055, 0.298, 0.422], STEEL);
                    }
                    laser.tube(end - Vec3::X * 0.22, 0.32, 0.135, DARK);
                    laser.muzzle(end, 0.14, STEEL, light);
                    out.add(laser.0.unwrap(), 0, Some(end), |a| {
                        Transform::from_rotation(Quat::from_rotation_y(-a.turret))
                            * Transform::from_xyz(-0.081 * a.kick, 0., 0.)
                    });
                }
            }
            for z in [-0.114, 0.114] {
                let mut gun = Hull::default();
                gun.tube(vec3(1.967, 0.84, z), 0.489, 0.098, GUNMETAL);
                let end = vec3(2.269, 0.84, z);
                gun.muzzle(end, 0.105, STEEL, BORE);
                out.add(gun.0.unwrap(), 1, Some(end), |a| {
                    Transform::from_xyz(-0.12 * a.kick, 0., 0.)
                });
            }
            add_pintle(
                &mut out,
                2,
                vec3(-0.466, 2.563, -0.357),
                paint,
                light,
                |a| roof(a, vec3(-0.466, 2.738, -0.357)),
            );
        }
        Kind::Titan | Kind::BastionHunter | Kind::BastionRotary | Kind::BastionSiege => {
            bow(&mut out, paint, light)
        }
        Kind::HunterCommand | Kind::BastionCommand => {
            let y = if kind == Kind::HunterCommand {
                1.786
            } else {
                2.474
            };
            let mut aerial = Hull::default();
            for side in [-1., 1.] {
                let p = vec3(-0.891, y - 0.114, 0.567 * side);
                aerial.collar(p, 0.102, 0.292, DARK);
                aerial.limb(p, p + vec3(-0.19, 0.986, 0.076 * side), 0.026, 0.026, STEEL);
                aerial.collar(p + vec3(-0.19, 0.986, 0.076 * side), 0.034, 0.094, light);
            }
            out.add(aerial.0.unwrap(), 0, None, |a| {
                Transform::from_rotation(Quat::from_rotation_y(-a.turret))
                    * hinge(
                        vec3(-0.891, 2., 0.),
                        Quat::from_rotation_z(a.speed * 0.097 + a.kick * 0.07),
                    )
            });
        }
        _ => {}
    }
    out
}

/// The muzzle, the visible tube and any live stores use the same trunnion.
pub(in crate::field) fn gun_cycle(kind: Kind, a: &Action, mut tip: Vec3) -> (Transform, Vec3) {
    let pivot = vec3(0.92, tip.y, 0.);
    let sign = |bit: usize| if (a.index >> bit) & 1 == 0 { -1. } else { 1. };
    let (travel, duration, rise) = match kind {
        Kind::BastionRotary => {
            tip.z = 0.18;
            (0.109, 0.19, 0.012)
        }
        Kind::BastionSiege => (0.46, 1.02, 0.097),
        Kind::BastionHunter => (0.41, 0.76, 0.047),
        Kind::Behemoth => (0.39, 0.89, 0.069),
        Kind::HunterLaser => {
            tip.z = 0.18 * sign(0);
            (0.051, 0.28, 0.009)
        }
        Kind::MissileTank => {
            tip.y += 0.154 * sign(1);
            tip.z = 0.591 * sign(0) + 0.154 * sign(2);
            (0.093, 0.34, 0.038)
        }
        Kind::Hunter | Kind::HunterCommand => (0.264, 0.46, 0.035),
        _ => (0.323, 0.607, 0.054),
    };
    let kick = if matches!(
        kind,
        Kind::Hunter | Kind::HunterCommand | Kind::HunterLaser | Kind::MissileTank
    ) {
        slide_return(a.age, duration)
    } else {
        stroke(a.age, duration)
    };
    let pitch = a.pitch.clamp(-0.067, 0.24) + kick * rise;
    let roll = if kind == Kind::BastionRotary {
        spool(a.age)
    } else {
        0.
    };
    let rotation = Quat::from_rotation_z(pitch) * Quat::from_rotation_x(roll);
    (
        hinge(pivot, rotation) * Transform::from_xyz(-travel * kick, 0., 0.),
        tip,
    )
}

//! Geometry is local to the midpoint of the shoulder sockets. The hands,
//! receiver, sights and bore travel together, even when the weapon recoils.
use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(in crate::field) enum Kit {
    Rifle,
    Kinetic,
    Militia,
    Storm,
    Command,
    Scout,
    Sniper,
    Launcher,
    Seeker,
    Flame,
    Auto,
    Laser,
    Fusion,
    Ion,
    Mortar,
    Plasma,
    Jump,
    Pistol,
    Loader,
    MissileCarrier,
    CellCarrier,
    Observer,
    Tablet,
    Charge,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(in crate::field) enum Harness {
    Regular,
    Mechanized,
    Airborne,
    Recon,
    Reserve,
    Assault,
    Vanguard,
}

impl Kit {
    pub(in crate::field) fn shoulder_tube(self) -> bool {
        matches!(self, Self::Launcher | Self::Seeker)
    }

    pub(in crate::field) fn jump(self) -> bool {
        matches!(self, Self::Jump | Self::Charge)
    }
    pub(in crate::field) fn fires(self) -> bool {
        !self.loader() && !matches!(self, Self::Observer | Self::Tablet)
    }
    pub(in crate::field) fn loader(self) -> bool {
        matches!(
            self,
            Self::Loader | Self::MissileCarrier | Self::CellCarrier
        )
    }
    pub(in crate::field) fn two_handed(self) -> bool {
        self.fires()
            && !self.mortar()
            && !self.jump()
            && !matches!(self, Self::Pistol | Self::Launcher | Self::Seeker)
    }
    pub(in crate::field) fn mortar(self) -> bool {
        matches!(self, Self::Mortar | Self::Plasma)
    }
    pub(in crate::field) fn heavy(self) -> bool {
        matches!(self, Self::Auto | Self::Laser)
    }
}

pub(in crate::field) const TUBE_SADDLE: Vec3 = Vec3::new(0., 0.149, 0.267);
const ORIGIN: Vec3 = Vec3::new(0., 1.2, 0.);
const PLATE: Vec3 = Vec3::new(0.227, -0.793, 0.034);
pub(in crate::field) const MORTAR_TILT: f32 = 0.135;
const RIGHT_HAND: Vec3 = Vec3::new(0.474, -0.081, 0.166);

fn centered(hull: Hull) -> Mesh {
    let mut mesh = hull.0.unwrap();
    mesh.transform_by(Transform::from_translation(-ORIGIN));
    mesh
}

pub(in crate::field) fn arms(
    kit: Kit,
    harness: Harness,
    vanguard: bool,
    (paint, _): (u32, u32),
) -> (Mesh, Vec3) {
    let mut hull = Hull::default();
    let light = if vanguard { GOLD } else { MINT };
    let mut sleeve = |side: f32, hand: Vec3| {
        let shoulder = ORIGIN + Vec3::Z * (side * 0.222);
        let elbow = hinge(shoulder, hand, 0.256, vec3(-0.27, -1., 0.523 * side));
        hull.sleeve([shoulder, elbow, hand], side, Quat::IDENTITY, paint, STEEL);
    };
    use Kit::*;
    let grip = ORIGIN + vec3(0.231, -0.025, 0.118);
    let tip = match kit {
        Tablet => {
            let p = ORIGIN + vec3(0.359, -0.148, 0.);
            for s in [-1., 1.] {
                sleeve(s, p + vec3(-0.05, -0.031, s * 0.142));
            }
            let q = Quat::from_rotation_z(0.62);
            hull.armour(p, vec3(0.241, 0.045, 0.343), q, 0.009, DARK);
            hull.plate(p + q * Vec3::Y * 0.024, vec3(0.202, 0.01, 0.306), q, GLASS);
            for (x, z, w) in [
                (0.054, -0.04, 0.16),
                (0.001, 0.023, 0.155),
                (-0.046, 0.072, 0.076),
            ] {
                hull.plate(p + q * vec3(x, 0.032, z), vec3(0.018, 0.008, w), q, light);
            }
            p
        }
        Observer => {
            let p = ORIGIN + vec3(0.293, 0.217, 0.);
            for side in [-1., 1.] {
                sleeve(side, p + vec3(-0.023, -0.045, 0.113 * side));
            }
            hull.plate(p, vec3(0.135, 0.091, 0.187), Quat::IDENTITY, paint);
            for side in [-1., 1.] {
                let q = p + Vec3::Z * side * 0.066;
                hull.bore_ring(q, 0.061, 0.205, GUNMETAL);
                hull.bore_ring(q + Vec3::X * 0.095, 0.066, 0.042, STEEL);
                hull.bore_ring(q + Vec3::X * 0.112, 0.047, 0.013, light);
            }
            p
        }
        MissileCarrier => {
            let tube = ORIGIN + vec3(0.329, -0.19, 0.);
            for side in [-1., 1.] {
                sleeve(side, tube + vec3(0., -0.045, side * 0.181));
            }
            // Keep the spare missile sealed with safety caps on both ends.
            let q = Quat::from_rotation_x(FRAC_PI_2);
            hull.shell_sections(
                tube,
                q,
                &[
                    (-0.45, 0., 0.144, 0.144, STEEL),
                    (-0.413, 0., 0.204, 0.204, DARK),
                    (-0.333, 0., 0.204, 0.204, BONE),
                    (-0.294, 0., 0.166, 0.166, paint),
                    (0.293, 0., 0.166, 0.166, paint),
                    (0.314, 0., 0.198, 0.198, 0xbe6127),
                    (0.413, 0., 0.198, 0.198, DARK),
                    (0.45, 0., 0.144, 0.144, STEEL),
                ],
            );
            for z in [-0.165, 0.165] {
                hull.plate(
                    tube + Vec3::Z * z,
                    vec3(0.196, 0.192, 0.055),
                    Quat::IDENTITY,
                    GUNMETAL,
                );
            }
            tube
        }
        Loader | CellCarrier => {
            for side in [-1., 1.] {
                sleeve(side, ORIGIN + vec3(0.342, -0.157, side * 0.133));
            }
            let p = ORIGIN + vec3(0.331, -0.257, 0.);
            hull.armour(p, vec3(0.189, 0.225, 0.278), Quat::IDENTITY, 0.019, paint);
            for side in [-1., 1.] {
                hull.plate(
                    p + Vec3::Z * 0.104 * side,
                    vec3(0.202, 0.239, 0.041),
                    Quat::IDENTITY,
                    GUNMETAL,
                );
            }
            if kit == CellCarrier {
                for z in [-0.061, 0., 0.061] {
                    hull.armour(
                        p + vec3(0.029, 0.139, z),
                        vec3(0.11, 0.148, 0.056),
                        Quat::IDENTITY,
                        0.008,
                        STEEL,
                    );
                    hull.plate(
                        p + vec3(0.087, 0.16, z),
                        vec3(0.013, 0.059, 0.032),
                        Quat::IDENTITY,
                        light,
                    );
                }
            } else {
                for i in 0..4 {
                    hull.bore_ring(
                        p + vec3(-0.026, 0.133, 0.047 * (i as f32 - 1.5)),
                        0.021,
                        0.128,
                        0xb57f37,
                    );
                }
            }
            p
        }
        Jump | Charge | Pistol => {
            let hand = ORIGIN + vec3(0.413, -0.09, -0.215);
            sleeve(-1., hand);
            if kit == Pistol {
                sleeve(1., ORIGIN + vec3(0.327, -0.136, -0.122));
            }
            hull.pistol(hand, Quat::IDENTITY, paint);
            hand + vec3(0.255, 0.061, 0.)
        }
        Mortar | Plasma => {
            let base = ORIGIN + PLATE;
            sleeve(-1., base + vec3(0.066, 0.516, -0.116));
            hull.mortar_tube(base, kit == Plasma, paint, light)
        }
        Launcher | Seeker => {
            let tube = ORIGIN + TUBE_SADDLE + Vec3::X * 0.198;
            sleeve(1., tube - Vec3::Y * 0.183);
            sleeve(-1., ORIGIN + vec3(0.305, 0.013, 0.142));
            hull.shoulder_tube(tube, kit == Seeker, paint, light);
            // A bolted-on blast shield makes the mechanised gun team
            // recognisable from the weapon side, where the tube hides the arm.
            if harness == Harness::Mechanized {
                let panel = tube + vec3(0.028, 0., 0.112);
                hull.armour(
                    panel,
                    vec3(0.398, 0.239, 0.074),
                    Quat::IDENTITY,
                    0.021,
                    GUNMETAL,
                );
                for x in [-0.137, -0.011, 0.115] {
                    hull.armour(
                        panel + vec3(x, 0., 0.044),
                        vec3(0.112, 0.207, 0.036),
                        Quat::from_rotation_z(-0.13),
                        0.008,
                        paint,
                    );
                    hull.plate(
                        panel + vec3(x, 0.038, 0.063),
                        vec3(0.071, 0.046, 0.015),
                        Quat::IDENTITY,
                        STEEL,
                    );
                }
            } else if harness == Harness::Recon {
                let sight = tube + vec3(0.282, 0.073, 0.068);
                hull.bore_ring(sight, 0.062, 0.158, GUNMETAL);
                hull.bore_ring(sight + Vec3::X * 0.082, 0.041, 0.014, light);
            }
            tube + Vec3::X * 0.551
        }
        _ => {
            // The left arm reaches for the magazine independently.
            sleeve(1., grip - Vec3::Y * 0.086);
            let arm = if kit == Kit::Command && harness == Harness::Vanguard {
                Kit::Kinetic
            } else {
                kit
            };
            grip + Vec3::X * hull.small_arm(arm, grip, paint, light)
        }
    };
    if kit.fires() {
        hull.weapon_jacket(kit, tip, vanguard, paint);
    }
    hull.pauldron(harness, light);

    if harness == Harness::Reserve {
        hull.plate(
            ORIGIN + vec3(0.01, -0.025, 0.316),
            vec3(0.166, 0.045, 0.045),
            Quat::from_rotation_x(0.33),
            0xcd803d,
        );
    }
    (centered(hull), tip - ORIGIN)
}

impl Hull {
    // Keep each original muzzle and sight clear. The cast SDF sleeves and
    // Vanguard slide rails end behind the actual point of discharge.
    fn weapon_jacket(&mut self, kit: Kit, tip: Vec3, vanguard: bool, paint: u32) {
        use Kit::*;
        if kit.mortar() {
            let at = tip - Quat::from_rotation_z(-MORTAR_TILT) * Vec3::Y * 0.461;
            let turn = Quat::from_rotation_z(-MORTAR_TILT);
            if vanguard {
                for side in [-1., 1.] {
                    self.shell_sections(
                        at + Vec3::Z * 0.099 * side,
                        turn,
                        &[
                            (-0.397, 0., 0.082, 0.068, GUNMETAL),
                            (-0.291, 0., 0.144, 0.086, paint),
                            (0.124, -0.027, 0.105, 0.067, paint),
                            (0.163, -0.028, 0.088, 0.062, BONE),
                            (0.294, -0.035, 0.038, 0.046, paint),
                        ],
                    );
                }
            } else {
                for height in [0.115, 0.24] {
                    self.add(
                        Cylinder::new(0.092, 0.052).mesh().resolution(10).build(),
                        Transform::from_translation(at + turn * Vec3::Y * height)
                            .with_rotation(turn),
                        paint,
                    );
                }
            }
            return;
        }
        let tube = matches!(kit, Seeker | Launcher);
        if !vanguard {
            let (r, offset, spacing, count) = match kit {
                Seeker | Launcher => (0.123, 0.218, 0.076, 2),
                Flame => (0.097, 0.312, 0.12, 1),
                Sniper => (0.059, 0.502, 0.054, 2),
                Militia => (0.052, 0.164, 0.099, 2),
                Laser => (0.117, 0.133, 0.072, 2),
                Auto => (0.093, 0.119, 0.103, 2),
                Storm => (0.074, 0.123, 0.052, 2),
                _ => (0.051, 0.112, 0.061, 2),
            };
            for i in 0..count {
                let at = tip - Vec3::X * (offset + spacing * i as f32);
                self.bore_ring(at, r, spacing * 0.64, if i == 0 { GUNMETAL } else { paint });
                self.bore_ring(
                    at + Vec3::X * spacing * 0.27,
                    r * 1.036,
                    spacing * 0.21,
                    STEEL,
                );
            }
            if tube {
                let collar = tip - Vec3::X * 0.789;
                self.bore_ring(collar, 0.116, 0.213, paint);
                self.plate(
                    collar + Vec3::Y * 0.109,
                    vec3(0.219, 0.041, 0.143),
                    Quat::IDENTITY,
                    paint,
                );
                self.insignia(collar + Vec3::Y * 0.13, Quat::IDENTITY, 0.213, 0.132, false);
            }
            return;
        }

        let (length, width, height, setback) = match kit {
            Launcher | Seeker => (0.382, 0.279, 0.142, 0.064),
            Pistol | Jump | Charge => (0.186, 0.104, 0.063, 0.019),
            Sniper => (0.394, 0.119, 0.062, 0.271),
            Auto | Laser => (0.359, 0.211, 0.113, 0.049),
            Ion | Fusion => (0.261, 0.214, 0.123, 0.027),
            Scout => (0.197, 0.125, 0.071, 0.019),
            _ => (0.283, 0.141, 0.078, 0.026),
        };
        let at = tip - Vec3::X * (setback + length * 0.5);
        let x = length * 0.5;
        let z = width * 0.5;
        // Tapered, open-sided jackets leave the coils visible in profile.
        let corners = [
            [-x, -z],
            [0.39 * x, -z],
            [x, -0.46 * z],
            [x, 0.46 * z],
            [0.39 * x, z],
            [-x, z],
        ]
        .map(|[u, v]| [u + at.x, v + at.z]);
        self.prism(corners, at.y + height * 0.37, at.y + height, paint);
        self.insignia(
            at + Vec3::Y * height,
            Quat::IDENTITY,
            length * 0.655,
            width * 0.81,
            true,
        );
        if tube {
            self.prism(corners, at.y - height, at.y - height * 0.43, GUNMETAL);
            let rear = tip - Vec3::X * 0.919;
            self.shell_sections(
                rear,
                Quat::from_rotation_z(-FRAC_PI_2),
                &[
                    (-0.124, 0., 0.217, 0.217, GUNMETAL),
                    (-0.057, -0.021, 0.289, 0.273, paint),
                    (0.117, 0., 0.205, 0.211, paint),
                ],
            );
        }
    }

    // Shoulder insignia stay legible above the rifle, even when a
    // launcher or radio already occupies the pack attachment.
    fn pauldron(&mut self, harness: Harness, light: u32) {
        use Harness::*;
        if matches!(harness, Regular) {
            return;
        }
        let p = ORIGIN + vec3(0., 0.081, -0.28);
        match harness {
            Mechanized | Assault => (),
            Airborne | Recon => {
                self.armour(
                    p + Vec3::Y * 0.075,
                    vec3(0.195, 0.102, 0.129),
                    Quat::IDENTITY,
                    0.018,
                    if harness == Airborne { BONE } else { GUNMETAL },
                );
                self.bore_ring(p + vec3(0.096, 0.074, 0.), 0.039, 0.042, STEEL);
                self.bore_ring(p + vec3(0.115, 0.074, 0.), 0.028, 0.011, light);
                let high = p + vec3(-0.138, 0.314, -0.051);
                self.limb(p + vec3(-0.072, 0.094, 0.), high, 0.012, 0.015, GUNMETAL);
                self.plate(high, vec3(0.023, 0.054, 0.023), Quat::IDENTITY, STEEL);
            }
            Reserve | Vanguard => {
                for x in [-0.034, 0.034] {
                    self.plate(
                        p + vec3(x, 0.063, 0.),
                        vec3(0.041, 0.015, 0.123),
                        Quat::from_rotation_x(-0.271),
                        if harness == Reserve { 0xb77c38 } else { BONE },
                    );
                }
            }
            Regular => (),
        }
    }

    pub(super) fn bore_ring(&mut self, p: Vec3, r: f32, length: f32, colour: u32) {
        self.add(
            Cylinder::new(r, length).mesh().resolution(10).build(),
            Transform::from_translation(p).with_rotation(Quat::from_rotation_z(-FRAC_PI_2)),
            colour,
        );
    }

    fn small_arm(&mut self, kit: Kit, p: Vec3, paint: u32, light: u32) -> f32 {
        use Kit::*;
        if matches!(kit, Rifle | Command) {
            self.rifle(p, Quat::IDENTITY, paint, light);
            for x in [0.267, 0.336] {
                self.bore_ring(p + Vec3::X * x, 0.059, 0.031, GUNMETAL);
            }
            self.bore_ring(p + Vec3::X * 0.437, 0.039, 0.036, light);
            if kit == Command {
                let tracker = p + vec3(0.201, 0.085, 0.);
                self.armour(
                    tracker,
                    vec3(0.139, 0.083, 0.12),
                    Quat::IDENTITY,
                    0.011,
                    paint,
                );
                self.bore_ring(tracker + Vec3::X * 0.071, 0.034, 0.017, light);
            }
            return 0.677;
        }
        let (length, radius) = match kit {
            Sniper => (1.01, 0.026),
            Auto => (0.87, 0.069),
            Laser => (0.916, 0.074),
            Flame => (0.645, 0.06),
            Fusion => (0.586, 0.096),
            Ion => (0.699, 0.057),
            Storm => (0.702, 0.049),
            Scout => (0.459, 0.032),
            Militia => (0.617, 0.022),
            _ => (0.57, 0.037),
        };
        let shell = if kit == Militia { 0x835638 } else { paint };
        let block = |h: &mut Hull, x, y, z, a, b, c, col| {
            let size = vec3(a, b, c);
            h.armour(
                p + vec3(x, y, z),
                size,
                Quat::IDENTITY,
                (size.min_element() * 0.18).min(0.007),
                col,
            )
        };
        block(self, -0.116, -0.014, 0., 0.169, 0.082, 0.067, shell);
        block(self, -0.184, -0.042, 0., 0.049, 0.141, 0.081, DARK);
        block(self, 0., -0.092, 0., 0.053, 0.148, 0.057, DARK);
        block(self, 0.122, 0., 0., 0.356, 0.124, 0.119, GUNMETAL);
        block(self, 0.116, 0.067, 0., 0.291, 0.026, 0.069, STEEL);
        block(self, 0.236, 0., 0., 0.172, 0.131, 0.124, shell);
        self.bore_ring(
            p + Vec3::X * ((length + 0.243) * 0.5),
            radius,
            length - 0.259,
            STEEL,
        );
        for sign in [-1., 1.] {
            block(self, 0.081, 0.016, 0.06 * sign, 0.108, 0.039, 0.009, DARK);
            block(self, 0.117, 0.016, 0.068 * sign, 0.021, 0.018, 0.009, STEEL);
        }
        if matches!(kit, Fusion | Laser | Ion | Storm) {
            let cells = if kit == Laser { 6 } else { 3 };
            let spacing = (length - 0.43) / cells as f32;
            for i in 0..cells {
                let axis = p + Vec3::X * (0.309 + spacing * (i as f32 + 0.5));
                self.bore_ring(axis, radius * 1.25, spacing * 0.97, GUNMETAL);
                self.bore_ring(axis, radius * 1.3, spacing * 0.39, light);
                if kit == Ion || kit == Laser {
                    for side in [-1., 1.] {
                        block(
                            self,
                            axis.x - p.x,
                            side * radius * 1.26,
                            0.,
                            spacing * 0.96,
                            0.037,
                            0.108,
                            shell,
                        );
                    }
                }
            }
            block(self, 0.117, -0.103, 0., 0.071, 0.11, 0.075, STEEL);
        } else if kit == Flame {
            self.bore_ring(p + Vec3::X * 0.458, 0.087, 0.253, DARK);
            for i in 0..4 {
                self.bore_ring(
                    p + Vec3::X * (0.356 + i as f32 * 0.061),
                    0.092,
                    0.032,
                    0xb56833,
                );
            }
            block(self, 0.552, -0.089, 0., 0.149, 0.041, 0.033, GUNMETAL);
            block(self, 0.628, -0.089, 0., 0.03, 0.025, 0.024, EMBER);
        } else if kit == Auto {
            block(self, 0.17, -0.084, 0.127, 0.215, 0.233, 0.15, paint);
            for x in [0.092, 0.203] {
                block(self, x, -0.084, 0.207, 0.023, 0.215, 0.015, STEEL);
            }
            self.bore_ring(p + Vec3::X * 0.428, 0.089, 0.252, DARK);
            for i in 0..4 {
                self.bore_ring(
                    p + Vec3::X * (0.338 + 0.064 * i as f32),
                    0.094,
                    0.024,
                    STEEL,
                );
            }
        } else {
            self.plate(
                p + vec3(0.094, -0.117, 0.),
                vec3(0.076, 0.144, 0.074),
                Quat::from_rotation_z(0.19),
                DARK,
            );
            if kit == Sniper {
                self.bore_ring(p + Vec3::X * 0.411, 0.054, 0.219, shell);
                self.bore_ring(p + Vec3::X * 0.866, 0.049, 0.201, DARK);
                for side in [-1., 1.] {
                    self.limb(
                        p + vec3(0.445, -0.026, side * 0.041),
                        p + vec3(0.748, -0.065, side * 0.065),
                        0.019,
                        0.021,
                        STEEL,
                    );
                }
            }
        }
        match kit {
            Militia => {
                for x in [0.348, 0.413, 0.478] {
                    self.bore_ring(p + Vec3::X * x, 0.042, 0.054, shell);
                }
                block(self, 0.541, 0.031, 0., 0.035, 0.078, 0.019, DARK);
                block(self, 0.016, 0.09, 0., 0.038, 0.044, 0.041, STEEL);
            }
            Auto => {
                for i in 0..6 {
                    let a = i as f32 * 0.37;
                    let at = p + vec3(0.158, 0.055 + 0.059 * a.sin(), 0.147 + 0.086 * a.cos());
                    self.bore_ring(at, 0.019, 0.12, 0xb98143);
                    self.bore_ring(at - Vec3::X * 0.024, 0.021, 0.017, DARK);
                }
            }
            Sniper => {
                for x in [0.811, 0.858, 0.905] {
                    self.bore_ring(p + Vec3::X * x, 0.052, 0.013, STEEL);
                }
                block(self, 0.118, 0., 0.082, 0.027, 0.027, 0.08, STEEL);
                self.bore_ring(p + vec3(0.108, 0., 0.113), 0.024, 0.042, DARK);
            }
            Ion | Fusion | Laser => {
                for s in [-1., 1.] {
                    let r = radius * 1.17;
                    block(self, length - 0.129, 0., r * s, 0.168, 0.088, 0.053, shell);
                    block(
                        self,
                        length - 0.123,
                        0.,
                        (r + 0.029) * s,
                        0.104,
                        0.029,
                        0.011,
                        light,
                    );
                }
            }
            Kinetic | Scout => {
                for x in [0.178, 0.226, 0.274] {
                    for z in [-0.063, 0.063] {
                        self.plate(
                            p + vec3(x, 0., z),
                            vec3(0.023, 0.066, 0.011),
                            Quat::from_rotation_z(-0.29),
                            DARK,
                        );
                    }
                }
            }
            _ => (),
        }
        if kit != Militia {
            let r = if kit == Sniper { 0.061 } else { 0.037 };
            let scope = p + vec3(0.094, 0.082 + r, 0.);
            self.bore_ring(scope, r, r * 4.2, DARK);
            self.bore_ring(scope + Vec3::X * r * 1.81, r * 1.17, r, STEEL);
            self.bore_ring(scope + Vec3::X * r * 2.33, r * 0.79, 0.009, light);
        }
        self.bore_ring(p + Vec3::X * (length - 0.043), radius * 1.27, 0.079, DARK);
        self.bore_ring(
            p + Vec3::X * (length - 0.004),
            radius * 0.83,
            0.008,
            if matches!(kit, Fusion | Laser | Ion | Storm) {
                light
            } else {
                GUNMETAL
            },
        );
        length
    }

    fn shoulder_tube(&mut self, p: Vec3, seeker: bool, paint: u32, light: u32) {
        let tube = if seeker { 0x607287 } else { paint };
        self.bore_ring(p - Vec3::X * 0.037, 0.099, 1.102, tube);
        for (x, r, w, c) in [
            (-0.58, 0.127, 0.084, DARK),
            (-0.51, 0.109, 0.038, STEEL),
            (-0.287, 0.102, 0.109, GUNMETAL),
            (-0.014, 0.108, 0.162, DARK),
            (0.209, 0.101, 0.04, BONE),
            (0.394, 0.107, 0.033, STEEL),
            (0.481, 0.124, 0.111, GUNMETAL),
            (0.535, 0.114, 0.022, STEEL),
            (0.544, 0.094, 0.014, DARK),
        ] {
            self.bore_ring(p + Vec3::X * x, r, w, c);
        }
        self.plate(
            p + vec3(0.025, -0.161, 0.),
            vec3(0.094, 0.144, 0.061),
            Quat::IDENTITY,
            DARK,
        );
        self.armour(
            p + vec3(0.118, -0.107, -0.075),
            vec3(0.235, 0.124, 0.126),
            Quat::IDENTITY,
            0.014,
            paint,
        );
        if seeker {
            self.armour(
                p + vec3(0.188, 0.038, -0.112),
                vec3(0.236, 0.134, 0.141),
                Quat::IDENTITY,
                0.016,
                GUNMETAL,
            );
            self.bore_ring(p + vec3(0.31, 0.038, -0.112), 0.046, 0.018, light);
            for x in [0.119, 0.184, 0.249] {
                self.plate(
                    p + vec3(x, 0.107, -0.112),
                    vec3(0.024, 0.022, 0.094),
                    Quat::IDENTITY,
                    STEEL,
                );
            }
        } else {
            self.bore_ring(p + vec3(0.121, 0.006, -0.113), 0.045, 0.236, GUNMETAL);
            self.bore_ring(p + vec3(0.24, 0.006, -0.113), 0.031, 0.011, light);
        }
    }

    fn mortar_tube(&mut self, base: Vec3, plasma: bool, paint: u32, light: u32) -> Vec3 {
        let axis = Quat::from_rotation_z(-MORTAR_TILT);

        self.shell_sections(
            base,
            axis,
            &[
                (0., 0., 0.18, 0.18, DARK),
                (0.124, 0., 0.246, 0.246, STEEL),
                (0.407, 0., 0.186, 0.186, paint),
                (0.586, 0., 0.174, 0.174, GUNMETAL),
                (0.631, 0., 0.142, 0.142, STEEL),
                (1.038, 0., 0.142, 0.142, GUNMETAL),
                (1.062, 0., 0.183, 0.183, STEEL),
                (1.121, 0., 0.183, 0.183, STEEL),
                (1.121, 0., 0.137, 0.137, DARK),
                (1.064, 0., 0.137, 0.137, DARK),
            ],
        );
        for i in 0..if plasma { 5 } else { 1 } {
            let p = base + axis * Vec3::Y * (0.707 + i as f32 * 0.064);
            self.add(
                Cylinder::new(if plasma { 0.102 } else { 0.077 }, 0.036)
                    .mesh()
                    .resolution(10)
                    .build(),
                Transform::from_translation(p).with_rotation(axis),
                if plasma && i % 2 == 0 { light } else { paint },
            );
        }
        base + axis * Vec3::Y * 1.121
    }
}

pub(in crate::field) fn equipment(
    kit: Kit,
    harness: Harness,
    (paint, light): (u32, u32),
) -> Option<Mesh> {
    let mut hull = Hull::default();
    let p = ORIGIN + vec3(-0.306, -0.129, 0.);
    match kit {
        Kit::Sniper if harness == Harness::Vanguard => {
            hull.pistol(
                ORIGIN + vec3(-0.166, -0.306, 0.213),
                Quat::from_rotation_z(-1.305),
                paint,
            );
            hull.armour(
                ORIGIN + vec3(-0.076, -0.395, 0.186),
                vec3(0.139, 0.17, 0.113),
                Quat::IDENTITY,
                0.012,
                DARK,
            );
        }
        Kit::Mortar | Kit::Plasma => {
            let arm = ORIGIN + Vec3::Z * 0.222;
            let hand = ORIGIN + RIGHT_HAND;
            hull.sleeve(
                [arm, hinge(arm, hand, 0.256, vec3(-0.21, -1., 0.4)), hand],
                1.,
                Quat::IDENTITY,
                paint,
                STEEL,
            );
        }
        Kit::Jump | Kit::Charge => {
            let arm = ORIGIN + Vec3::Z * 0.222;
            let hand = ORIGIN + vec3(0.271, -0.297, 0.333);
            hull.sleeve(
                [arm, hinge(arm, hand, 0.256, vec3(-0.27, -1., 0.523)), hand],
                1.,
                Quat::from_rotation_z(0.54),
                paint,
                BONE,
            );
            if kit == Kit::Jump {
                hull.saw(hand, 0.54, paint, light);
            } else {
                hull.bore_ring(hand + Vec3::X * 0.09, 0.115, 0.107, DARK);
                hull.bore_ring(hand + Vec3::X * 0.124, 0.122, 0.061, 0xb84b31);
                hull.bore_ring(hand + Vec3::X * 0.16, 0.072, 0.02, STEEL);
                hull.bore_ring(hand + Vec3::X * 0.176, 0.033, 0.016, light);
            }
        }
        Kit::Command => {
            hull.armour(p, vec3(0.142, 0.384, 0.338), Quat::IDENTITY, 0.022, paint);
            for s in [-1., 1.] {
                let tip = p + vec3(-0.104, 0.564 + s * 0.083, s * 0.123);
                hull.limb(p + vec3(0., 0.158, s * 0.123), tip, 0.019, 0.019, GUNMETAL);
                hull.plate(tip, vec3(0.026, 0.058, 0.026), Quat::IDENTITY, light);
            }
            for y in [-0.117, -0.043, 0.031] {
                hull.plate(
                    p + vec3(-0.076, y, 0.),
                    vec3(0.018, 0.032, 0.221),
                    Quat::IDENTITY,
                    STEEL,
                );
            }
        }
        Kit::Flame | Kit::Seeker | Kit::Launcher => {
            for s in [-1., 1.] {
                let q = p + vec3(-0.028, 0., s * 0.096);
                hull.shell_sections(
                    q,
                    Quat::IDENTITY,
                    &[
                        (-0.235, 0., 0.112, 0.112, DARK),
                        (-0.198, 0., 0.158, 0.158, STEEL),
                        (-0.142, 0., 0.158, 0.158, paint),
                        (
                            0.116,
                            0.,
                            0.158,
                            0.158,
                            if kit == Kit::Flame {
                                0xb34a27
                            } else {
                                GUNMETAL
                            },
                        ),
                        (0.148, 0., 0.168, 0.168, BONE),
                        (0.192, 0., 0.153, 0.153, paint),
                        (0.229, 0., 0.106, 0.106, STEEL),
                    ],
                );
            }
        }
        Kit::Militia | Kit::Rifle | Kit::Storm | Kit::Kinetic | Kit::Scout | Kit::Pistol
            if harness == Harness::Airborne || kit == Kit::Militia =>
        {
            let q = Quat::from_rotation_x(FRAC_PI_2);
            let airborne = harness == Harness::Airborne;
            let roll = p + Vec3::Y * if airborne { 0.19 } else { 0.128 };
            if airborne {
                hull.armour(p, vec3(0.203, 0.367, 0.36), Quat::IDENTITY, 0.017, paint);
            }
            hull.shell_sections(
                roll,
                q,
                &[
                    (-0.225, 0., 0.132, 0.132, DARK),
                    (-0.199, 0., 0.18, 0.18, STEEL),
                    (
                        0.199,
                        0.,
                        0.18,
                        0.18,
                        if airborne { BONE } else { 0x8c7147 },
                    ),
                    (0.225, 0., 0.132, 0.132, DARK),
                ],
            );
            for z in [-0.117, 0.117] {
                hull.armour(
                    roll + Vec3::Z * z,
                    vec3(0.188, 0.189, 0.04),
                    Quat::IDENTITY,
                    0.01,
                    GUNMETAL,
                );
            }
        }
        _ => return None,
    }
    Some(centered(hull))
}

/// The exhaust sockets are the recessed ends of the two pack nozzles,
/// relative to the midpoint between the shoulders.
pub(in crate::field) fn exhaust(team: usize) -> Mesh {
    let mut hull = Hull::default();
    let (_, light) = paint(team);
    for side in [-1., 1.] {
        let tilt = Quat::from_rotation_x(side * 0.186);
        hull.shell_sections(
            Vec3::Z * side * 0.234,
            tilt,
            &[
                (-0.487, 0., 0.012, 0.016, light),
                (-0.196, 0., 0.131, 0.137, light),
                (-0.119, 0., 0.109, 0.113, BONE),
                (0.023, 0., 0.148, 0.148, light),
            ],
        );
    }
    hull.0.unwrap()
}

/// A shared left arm leaves the stock, reaches the magazine, then drops to
/// the belt and comes back. Interpolate the grip and solve the elbow on each
/// frame so neither sleeve has to stretch.
pub(in crate::field) fn offhand(paint: u32, reach: f32) -> Mesh {
    let mut hull = Hull::default();
    let shoulder = ORIGIN - Vec3::Z * 0.222;
    let forward = vec3(0.399, -0.111, 0.06);
    let magazine = vec3(0.303, -0.179, 0.093);
    let belt = vec3(0.144, -0.364, -0.131);
    let grip = if reach < 0.5 {
        forward.lerp(magazine, reach * 2.)
    } else {
        magazine.lerp(belt, reach * 2. - 1.)
    };
    let hand = ORIGIN + grip;
    let elbow = hinge(shoulder, hand, 0.256, vec3(-0.27, -1., -0.523));
    hull.sleeve(
        [shoulder, elbow, hand],
        -1.,
        Quat::from_rotation_z(-reach * 0.81),
        paint,
        STEEL,
    );
    centered(hull)
}

/// Gun rests travel on the weapon. The bottom plate swings against the
/// mortar tube and the telescoping legs retract on the same hinge.
pub(in crate::field) fn stand(mortar: bool, open: f32, paint: u32) -> Mesh {
    let mut hull = Hull::default();
    let base = ORIGIN + PLATE;
    let axis = Quat::from_rotation_z(-MORTAR_TILT);
    if mortar {
        let fold = Quat::from_rotation_z((FRAC_PI_2 - MORTAR_TILT) * (1. - open));
        let pivot = vec3(-0.1715, 0., 0.);
        hull.armour(
            base + pivot - fold * pivot,
            vec3(0.343, 0.056, 0.394 - 0.12 * (1. - open)),
            fold,
            0.023,
            GUNMETAL,
        );
        let optic = base + axis * vec3(0., 0.596, 0.147);
        hull.plate(optic, vec3(0.109, 0.071, 0.174), axis, paint);
        hull.bore_ring(optic + Vec3::Y * 0.064, 0.048, 0.134, STEEL);
        hull.bore_ring(optic + vec3(0.069, 0.064, 0.), 0.037, 0.007, GLASS);
    } else {
        let hub = ORIGIN + vec3(0.59, -0.099, 0.118);
        hull.armour(
            hub,
            vec3(0.189, 0.132, 0.184),
            Quat::IDENTITY,
            0.021,
            GUNMETAL,
        );
        hull.bore_ring(hub - Vec3::Y * 0.028, 0.069, 0.241, paint);
    }
    for side in if mortar {
        &[-1., 1.][..]
    } else {
        &[-1., 0., 1.][..]
    } {
        let (joint, stowed, foot) = if mortar {
            (
                base + axis * vec3(0., 0.556, 0.073 * side),
                base + vec3(0.072, 0.087, 0.134 * side),
                base + vec3(0.482, 0., 0.262 * side),
            )
        } else {
            let hub = ORIGIN + vec3(0.59, -0.137, 0.118);
            let at = if *side == 0. {
                vec3(0.257, -0.8215, 0.118)
            } else {
                vec3(0.819, -0.8215, 0.118 + 0.308 * side)
            };
            (
                hub + Vec3::Z * side * 0.061,
                hub + vec3(0.339, -0.047, 0.089 * side),
                ORIGIN + at,
            )
        };
        let end = stowed.lerp(foot, open) + Vec3::X * (open * (1. - open) * 0.56);
        hull.limb(joint, joint.lerp(end, 0.958), 0.037, 0.038, STEEL);
        hull.limb(joint, joint.lerp(end, 0.48), 0.064, 0.062, paint);
        hull.limb(
            joint.lerp(end, 0.461),
            joint.lerp(end, 0.505),
            0.069,
            0.068,
            GUNMETAL,
        );
        hull.plate(end, vec3(0.103, 0.037, 0.073), Quat::IDENTITY, DARK);
    }
    centered(hull)
}

/// A unit-radius core. The weapon scales it from a charge glint into a
/// very short afterglow without adding a light to the scene.
pub(in crate::field) fn pulse(team: usize) -> Mesh {
    let mut hull = Hull::default();
    hull.shell_sections(
        Vec3::ZERO,
        Quat::from_rotation_z(-FRAC_PI_2),
        &[
            (-0.28, 0., 1.42, 1.42, paint(team).1),
            (0., 0., 2., 2., paint(team).1),
            (0.41, 0., 1.37, 1.37, BONE),
            (1., 0., 0.19, 0.19, paint(team).1),
        ],
    );
    hull.0.unwrap()
}

/// The round is its own mesh, so it can leave the hand at the tube lip.
pub(in crate::field) fn mortar_round(kit: Kit, light: u32) -> Mesh {
    let mut hull = Hull::default();
    hull.shell_sections(
        ORIGIN + RIGHT_HAND + vec3(0.106, 0.04, -0.08),
        Quat::from_rotation_z(-1.022),
        &[
            (-0.122, 0., 0.086, 0.086, STEEL),
            (-0.098, 0., 0.072, 0.072, DARK),
            (-0.047, 0., 0.092, 0.092, GUNMETAL),
            (
                0.061,
                0.,
                0.094,
                0.094,
                if kit == Kit::Plasma { light } else { 0xb9792e },
            ),
            (0.092, 0., 0.068, 0.068, STEEL),
            (0.118, 0., 0.02, 0.02, DARK),
        ],
    );
    centered(hull)
}

pub(in crate::field) fn hose() -> Mesh {
    let mut hull = Hull::default();
    hull.shell_sections(
        Vec3::ZERO,
        Quat::IDENTITY,
        &[
            (-0.028, 0., 0.052, 0.052, DARK),
            (0.091, 0., 0.051, 0.051, STEEL),
            (0.145, 0., 0.046, 0.046, DARK),
            (0.928, 0., 0.045, 0.045, DARK),
            (1.026, 0., 0.055, 0.055, STEEL),
        ],
    );
    hull.0.unwrap()
}

/// Outboard control planes are carried by the armoured assault pack.
pub(in crate::field) fn fins((paint, light): (u32, u32)) -> Mesh {
    let mut hull = Hull::default();
    for s in [-1., 1.] {
        let root = ORIGIN + Vec3::Z * 0.365 * s;
        let tilt = Quat::from_rotation_x(0.936 * s) * Quat::from_rotation_z(0.34);
        hull.bore_ring(root, 0.068, 0.181, STEEL);
        hull.shell_sections(
            root,
            tilt,
            &[
                (0., 0., 0.216, 0.091, GUNMETAL),
                (0.074, -0.013, 0.221, 0.078, GUNMETAL),
                (0.233, -0.069, 0.134, 0.056, paint),
                (0.272, -0.079, 0.119, 0.051, BONE),
                (0.301, -0.089, 0.096, 0.046, paint),
                (0.321, -0.095, 0.091, 0.043, light),
            ],
        );
    }
    centered(hull)
}

//! Infantry headgear rotates at the neck independently of the shoulder rig.
use super::*;

#[test]
fn faction_helmets_have_distinct_silhouettes_under_identical_team_paint() {
    for team in 0..2 {
        for leader in [false, true] {
            for vanguard in [false, true] {
                let model = head(Kit::Seeker, Harness::Regular, vanguard, leader, paint(team));
                let points = model
                    .attribute(Mesh::ATTRIBUTE_POSITION)
                    .unwrap()
                    .as_float3()
                    .unwrap();
                for side in [-1., 1.] {
                    let crest = points.iter().any(|p| p[1] > 0.193 && side * p[2] > 0.113);
                    assert_eq!(crest, vanguard, "twin outboard crests");
                }
                if !vanguard {
                    assert!(
                        points
                            .iter()
                            .any(|p| p[1] > 0.16 && p[0].abs() < 0.07 && p[2].abs() < 0.07),
                        "SDF dome"
                    );
                }
            }
        }
    }
}

pub(in crate::field) fn head(
    kit: Kit,
    harness: Harness,
    vanguard: bool,
    leader: bool,
    (paint, _): (u32, u32),
) -> Mesh {
    use Harness::*;
    let mut h = Hull::default();
    let light = if vanguard { GOLD } else { MINT };
    let pos = Vec3::Y * 1.44;
    let shell = if leader { BONE } else { paint };
    let rim = Quat::from_rotation_z(-0.083);
    h.battle_helmet(pos, vanguard, paint, leader);
    if kit == Kit::Militia || harness == Reserve {
        // Rolled cloth cover, broad sun brim and an amber recognition band.
        h.shell_sections(
            pos,
            rim,
            &[
                (0.031, -0.017, 0.397, 0.348, GUNMETAL),
                (0.061, -0.018, 0.389, 0.345, 0x896947),
                (0.066, -0.019, 0.365, 0.337, 0xc77938),
                (0.091, -0.024, 0.349, 0.326, 0xc77938),
            ],
        );
        h.plate(
            pos + vec3(0.155, 0.077, 0.),
            vec3(0.034, 0.054, 0.075),
            rim,
            shell,
        );
    } else if harness == Recon || kit == Kit::Sniper {
        h.armour(
            pos + vec3(0.115, 0.083, 0.),
            vec3(0.125, 0.089, 0.198),
            rim,
            0.01,
            GUNMETAL,
        );
        for side in [-1., 1.] {
            let n = pos + vec3(0.179, 0.079, side * 0.051);
            h.bore_ring(n, 0.048, 0.118, DARK);
            h.bore_ring(n + Vec3::X * 0.044, 0.052, 0.037, STEEL);
            h.bore_ring(n + Vec3::X * 0.064, 0.037, 0.011, light);
            // Soft camouflage strips break up the rear edge of the helmet.
            for i in 0..4 {
                let at = pos + vec3(-0.116 + 0.039 * i as f32, 0.058, side * 0.092);
                let end = at + vec3(-0.068, -0.137 - (i % 2) as f32 * 0.064, side * 0.073);
                h.limb(
                    at,
                    end,
                    0.044,
                    0.025,
                    [0x667055, 0x434633, 0x877c55, 0x495249][i],
                );
            }
        }
    } else if kit == Kit::Command {
        h.armour(
            pos + vec3(0.139, 0.091, 0.),
            vec3(0.113, 0.067, 0.211),
            rim,
            0.012,
            shell,
        );
        for s in [-1., 1.] {
            h.plate(
                pos + vec3(0.082, 0.135, 0.037 * s),
                vec3(0.081, 0.031, 0.046),
                rim,
                paint,
            );
            let ear = pos + vec3(-0.028, 0., 0.166 * s);
            h.armour(ear, vec3(0.122, 0.139, 0.055), rim, 0.009, GUNMETAL);
            h.limb(
                ear,
                pos + vec3(0.133, -0.089, s * 0.054),
                0.014,
                0.014,
                STEEL,
            );
        }
    }
    if matches!(harness, Mechanized | Assault) || kit == Kit::Storm {
        // Armoured surround, two cheek vents and over-width impact rail.
        let frame = pos + vec3(-0.035, 0.069, 0.);
        h.armour(frame, vec3(0.249, 0.107, 0.317), rim, 0.027, paint);
        h.plate(
            frame + vec3(0.036, 0.061, 0.),
            vec3(0.179, 0.037, 0.103),
            rim,
            shell,
        );
        for s in [-1., 1.] {
            h.armour(
                pos + vec3(-0.045, -0.021, 0.163 * s),
                vec3(0.124, 0.176, 0.05),
                rim,
                0.009,
                GUNMETAL,
            );
            for y in [-0.057, -0.012, 0.033] {
                h.plate(
                    pos + vec3(-0.042, y, 0.19 * s),
                    vec3(0.078, 0.021, 0.012),
                    rim,
                    STEEL,
                );
            }
        }
    }
    if harness == Airborne || kit.jump() {
        // Swept stabilisers and high-visibility crown identify drop troops.
        for s in [-1., 1.] {
            let q = Quat::from_rotation_z(-0.52);
            h.armour(
                pos + vec3(-0.099, 0.084, s * 0.109),
                vec3(0.25, 0.078, 0.046),
                q,
                0.01,
                if kit.jump() { paint } else { BONE },
            );
            h.plate(
                pos + vec3(-0.186, 0.14, 0.11 * s),
                vec3(0.046, 0.088, 0.049),
                q,
                light,
            );
        }
    }
    let mut mesh = h.0.unwrap();
    mesh.transform_by(Transform::from_translation(-pos));
    mesh
}

impl Hull {
    /// The helmet colour belongs to the player. Visor glass and crown
    /// construction are permanent faction identifiers, including for leaders.
    pub(super) fn battle_helmet(&mut self, p: Vec3, vanguard: bool, paint: u32, leader: bool) {
        let trim = if leader { BONE } else { STEEL };
        if vanguard {
            self.shell_sections(
                p,
                Quat::IDENTITY,
                &[
                    (-0.125, 0.004, 0.189, 0.18, DARK),
                    (-0.063, 0.018, 0.266, 0.239, paint),
                    (-0.032, 0.017, 0.301, 0.248, paint),
                    (0.021, 0.014, 0.304, 0.251, GLASS),
                    (0.047, 0.013, 0.337, 0.273, DARK),
                    (0.073, 0.011, 0.349, 0.287, BONE),
                    (0.133, -0.016, 0.266, 0.241, paint),
                    (0.158, -0.041, 0.162, 0.113, paint),
                ],
            );
            self.insignia(
                p + vec3(-0.039, 0.159, 0.),
                Quat::IDENTITY,
                0.141,
                0.109,
                true,
            );
            for s in [-1., 1.] {
                // Each lens is a shallow V. Its outer return is visible
                // between the crown and cheek guard from the side.
                let corners = [
                    vec3(0.179, -0.021, 0.),
                    vec3(0.174, -0.007, 0.069 * s),
                    vec3(0.098, 0.004, 0.131 * s),
                    vec3(-0.001, 0.003, 0.136 * s),
                ];
                self.facets(
                    corners.windows(2).flat_map(|pair| {
                        let a = p + pair[0];
                        let b = p + pair[1];
                        let c = b + Vec3::Y * 0.035;
                        let d = a + Vec3::Y * 0.035;
                        if s > 0. {
                            [[a, c, b], [a, d, c]]
                        } else {
                            [[a, b, c], [a, c, d]]
                        }
                    }),
                    GOLD,
                );
                // Swept, tapered vanes project above the crown.
                let root = p + vec3(-0.045, 0.036, s * 0.128);
                let tilt = Quat::from_rotation_z(0.43) * Quat::from_rotation_x(s * 0.162);
                self.shell_sections(
                    root,
                    tilt,
                    &[
                        (-0.065, 0., 0.133, 0.063, DARK),
                        (0.012, 0., 0.159, 0.074, paint),
                        (0.178, -0.028, 0.081, 0.057, paint),
                        (
                            0.217,
                            -0.04,
                            0.056,
                            0.044,
                            if leader { BONE } else { paint },
                        ),
                    ],
                );
                self.armour(
                    p + vec3(0.034, -0.069, 0.111 * s),
                    vec3(0.176, 0.095, 0.061),
                    Quat::from_rotation_z(0.16),
                    0.014,
                    paint,
                );
            }
            self.plate(
                p + vec3(0.145, -0.073, 0.),
                vec3(0.047, 0.079, 0.098),
                Quat::from_rotation_z(-0.094),
                GUNMETAL,
            );
        } else {
            self.shell_sections(
                p,
                Quat::IDENTITY,
                &[
                    (-0.132, 0., 0.196, 0.182, DARK),
                    (-0.072, 0., 0.268, 0.241, GUNMETAL),
                    (-0.044, 0.012, 0.285, 0.255, paint),
                    (-0.027, 0.011, 0.304, 0.269, DARK),
                    (0.007, 0.012, 0.311, 0.274, MINT),
                    (0.029, 0.008, 0.329, 0.286, GLASS),
                    (0.046, 0.003, 0.345, 0.298, paint),
                ],
            );
            self.dome(p, Vec3::ONE, paint);
            self.armour(
                p + vec3(0.129, -0.083, 0.),
                vec3(0.096, 0.091, 0.152),
                Quat::IDENTITY,
                0.017,
                DARK,
            );
            for z in [-0.042, 0., 0.042] {
                self.plate(
                    p + vec3(0.179, -0.083, z),
                    vec3(0.01, 0.059, 0.015),
                    Quat::IDENTITY,
                    STEEL,
                );
            }
            for s in [-1., 1.] {
                for (z, r, length, c) in [
                    (0.129, 0.084, 0.057, trim),
                    (0.161, 0.063, 0.017, GLASS),
                    (0.174, 0.048, 0.019, paint),
                ] {
                    self.add(
                        Cylinder::new(r, length).mesh().resolution(10).build(),
                        Transform::from_translation(p + vec3(-0.055, -0.016, z * s))
                            .with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
                        c,
                    );
                }
            }
        }
    }

    // Longitudinal panels form the dome itself. This keeps the twin white
    // strips flush all the way from the brow to the nape.
    pub(in crate::field::models) fn dome(&mut self, p: Vec3, size: Vec3, paint: u32) {
        let arc = |z: f32, i: usize| {
            let (sin, cos) = (i as f32 * std::f32::consts::PI / 8.).sin_cos();
            let r = (1. - (z / 0.162).powi(2)).sqrt();
            p + size * vec3(0.002 + 0.181 * r * cos, 0.037 + 0.149 * r * sin, z)
        };
        for s in [-1., 1.] {
            for (a, b, color) in [
                (0., 0.02, paint),
                (0.02, 0.057, BONE),
                (0.057, 0.108, paint),
                (0.108, 0.143, paint),
                (0.143, 0.162, paint),
            ] {
                self.facets(
                    (0..8).map(|i| {
                        let x = arc(a * s, i);
                        let y = arc(a * s, i + 1);
                        let z = arc(b * s, i + 1);
                        if s > 0. { [x, y, z] } else { [x, z, y] }
                    }),
                    color,
                );
                if b < 0.162 {
                    self.facets(
                        (0..8).map(|i| {
                            let x = arc(a * s, i);
                            let y = arc(b * s, i + 1);
                            let z = arc(b * s, i);
                            if s > 0. { [x, y, z] } else { [x, z, y] }
                        }),
                        color,
                    );
                }
            }
        }
    }
}

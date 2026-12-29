//! Ground installations face +X. Keep their original foundations and
//! recognition markings so they read the same way at tactical zoom.
use super::*;

const STONE: u32 = 0x958878;
const SAND: u32 = 0xc6ae89;
const TIMBER: u32 = 0x86654a;

#[test]
fn ruined_trench_has_no_bright_fresh_canvas_at_the_blast_centre() {
    let trench = earthwork(false, true);
    let points = trench
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap();
    let Some(bevy::mesh::VertexAttributeValues::Float32x4(colours)) =
        trench.attribute(Mesh::ATTRIBUTE_COLOR)
    else {
        unreachable!()
    };
    let brightest = |inner: bool| {
        points
            .iter()
            .zip(colours)
            .filter(|([x, y, z], _)| *y > 0.14 && ((x * x + z * z) < 0.38) == inner)
            .map(|(_, rgba)| rgba[0] + rgba[1] + rgba[2])
            .fold(0., f32::max)
    };
    assert!(brightest(true) > 0. && brightest(true) < 0.7 * brightest(false));
    // The ground in the crater should carry the scorch between fragments.
    let dark_soil = points.iter().zip(colours).any(|([x, y, z], c)| {
        *y > 0. && *y < 0.05 && x * x + z * z < 0.0001 && c[0] + c[1] + c[2] < 0.017
    });
    assert!(dark_soil);
}

#[test]
fn sandbags_are_full_in_the_middle_and_pinched_at_each_sewn_end() {
    let mut bag = Hull::default();
    bag.sandbag(Vec3::ZERO, 0., SAND);
    let mesh = bag.0.unwrap();
    let points = mesh
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap();
    for end in [-1., 1.] {
        let mut seam = points.iter().filter(|p| p[2] * end > 0.315);
        assert!(seam.clone().count() >= 4 && seam.all(|p| p[1].abs() < 0.085));
    }
    assert!(points.iter().any(|p| p[2].abs() < 0.1 && p[1] > 0.135));
}

impl Hull {
    pub(super) fn depot(&mut self, paint: u32, light: u32) {
        self.panel([0., 0.12, 0.], [5.6, 0.24, 4.6], DARK);
        self.panel([-0.8, 0.96, 0.], [3.2, 1.5, 3.6], GUNMETAL);
        self.panel([-0.8, 1.76, 0.], [3.4, 0.16, 3.8], paint);
        for x in [-1.32, -0.28] {
            self.panel([x, 1.841, 0.], [0.411, 0.028, 1.88], BONE);
        }
        // Loading shutter and a shallow ramp with raised guides.
        self.panel([0.805, 0.93, 0.], [0.07, 1.3, 1.57], DARK);
        for i in 0..6 {
            self.panel(
                [0.858, 0.473 + 0.17 * i as f32, 0.],
                [0.06, 0.138, 1.362],
                STEEL,
            );
        }
        self.panel([0.907, 1.543, 0.], [0.135, 0.092, 1.14], light);
        let grade = Quat::from_rotation_z(-0.079);
        self.plate(
            vec3(1.783, 0.287, 0.),
            vec3(1.933, 0.115, 1.565),
            grade,
            STEEL,
        );
        for s in [-1., 1.] {
            self.plate(
                vec3(1.793, 0.353, 0.691 * s),
                vec3(1.921, 0.051, 0.106),
                grade,
                0xf6ae31,
            );
            // Louvered equipment cabinets flank the lane.
            let z = 1.479 * s;
            self.panel([1.85, 0.8, z], [1.4, 1.2, 1.2], GUNMETAL);
            self.panel([1.85, 1.42, z], [1.45, 0.14, 1.26], paint);
            self.radiator(vec3(1.85, 1.494, z), 0.444);
            for i in 0..5 {
                self.panel(
                    [2.568, 0.452 + i as f32 * 0.177, z],
                    [0.088, 0.102, 0.827],
                    STEEL,
                );
            }
            for x in [1.279, 2.449] {
                self.panel([x, 0.823, z + 0.602 * s], [0.135, 1.189, 0.123], paint);
            }
            let side = 1.8 * s;
            self.panel([-0.8, 1.253, side], [2.976, 0.475, 0.097], GLASS);
            self.panel([-0.8, 0.733, side], [3.071, 0.407, 0.123], STEEL);
            for x in [-2.308, -1.488, -0.662, 0.16, 0.698] {
                self.panel([x, 0.957, 1.845 * s], [0.148, 1.389, 0.192], paint);
            }
            for x in [-1.621, 0.021] {
                self.panel([x, 1.858, 1.711 * s], [1.321, 0.038, 0.104], GUNMETAL);
            }
            self.panel([0.379, 1.881, 1.242 * s], [0.492, 0.135, 0.531], GUNMETAL);
            for x in [0.252, 0.377, 0.502] {
                self.panel([x, 1.962, 1.242 * s], [0.061, 0.061, 0.406], STEEL);
            }
        }
        // Rear access stays on the concrete landing, clear of the mast.
        for z in [0.844, 1.376] {
            self.panel([-2.603, 1.187, z], [0.062, 1.847, 0.064], GUNMETAL);
            for y in [0.388, 1.583] {
                self.panel([-2.502, y, z], [0.241, 0.055, 0.052], STEEL);
            }
            self.limb(
                vec3(-2.603, 2.066, z),
                vec3(-2.297, 2.066, z),
                0.055,
                0.055,
                STEEL,
            );
            self.panel([-2.296, 1.958, z], [0.062, 0.249, 0.061], STEEL);
        }
        for i in 0..7 {
            self.panel(
                [-2.619, 0.429 + i as f32 * 0.228, 1.11],
                [0.065, 0.049, 0.551],
                STEEL,
            );
        }
        self.panel([-2.416, 0.892, -0.553], [0.114, 1.158, 0.969], DARK);
        self.panel([-2.478, 0.858, -0.551], [0.063, 1.058, 0.792], STEEL);
        self.panel([-2.51, 1.149, -0.552], [0.046, 0.216, 0.593], GLASS);
        self.panel([-2.543, 0.746, -0.312], [0.083, 0.049, 0.167], DARK);
        self.panel([-2.477, 1.463, -0.561], [0.127, 0.067, 0.498], light);
        for z in [-1.517, -1.293] {
            self.limb(
                vec3(-2.489, 0.237, z),
                vec3(-2.489, 1.493, z),
                0.126,
                0.131,
                STEEL,
            );
            self.limb(
                vec3(-2.489, 1.493, z),
                vec3(-2.328, 1.598, z),
                0.145,
                0.149,
                GUNMETAL,
            );
            self.panel([-2.49, 0.943, z], [0.164, 0.155, 0.174], DARK);
        }

        // A recessed gantry above the shutter and ribbed tyre tracks guide
        // vehicles onto the ramp. The crossbars follow the ramp angle.
        self.armour(
            vec3(0.993, 1.67, 0.),
            vec3(0.716, 0.157, 1.993),
            Quat::IDENTITY,
            0.069,
            paint,
        );
        for side in [-1., 1.] {
            self.panel([0.924, 0.921, 0.844 * side], [0.187, 1.294, 0.104], paint);
            self.panel([1.016, 0.734, 0.849 * side], [0.044, 0.728, 0.126], DARK);
            for y in [0.473, 0.708, 0.943] {
                self.plate(
                    vec3(1.041, y, side * 0.849),
                    vec3(0.034, 0.117, 0.113),
                    Quat::from_rotation_x(-side * 0.429),
                    0xf6ae31,
                );
            }
            for i in 0..8 {
                let p = vec3(1.783, 0.287, 0.)
                    + grade * vec3(i as f32 * 0.216 - 0.762, 0.056, 0.407 * side);
                self.plate(p, vec3(0.077, 0.025, 0.304), grade, GUNMETAL);
            }
            // Side cabinets carry a service panel and external cooling lines.
            let z = 2.098 * side;
            self.panel([1.856, 0.828, z], [0.859, 0.789, 0.062], DARK);
            self.panel([1.856, 0.842, 2.136 * side], [0.772, 0.638, 0.061], STEEL);
            for x in [1.706, 1.979] {
                self.panel([x, 0.851, 2.171 * side], [0.232, 0.407, 0.051], GUNMETAL);
            }
            self.panel([1.715, 0.963, 2.195 * side], [0.126, 0.053, 0.026], light);
            for y in [0.609, 0.889] {
                self.tube(vec3(0.992, y, 1.624 * side), 0.419, 0.095, STEEL);
                self.tube(vec3(1.082, y, 1.624 * side), 0.076, 0.121, DARK);
            }
            self.panel(
                [-0.798, 1.664, 1.91 * side],
                [3.271, 0.079, 0.278],
                GUNMETAL,
            );
            for x in [-1.856, -1.092, -0.245, 0.396] {
                self.panel([x, 1.273, 1.857 * side], [0.293, 0.031, 0.029], light);
            }
        }
        // A service hatch hides the cable duct at the base of the mast.
        self.armour(
            vec3(-2.082, 1.884, -0.307),
            vec3(0.462, 0.151, 0.871),
            Quat::IDENTITY,
            0.031,
            GUNMETAL,
        );
        for x in [-2.174, -2.023] {
            self.panel([x, 1.974, -0.329], [0.075, 0.049, 0.631], STEEL);
        }
        // Braced radio mast. The bright beacon remains the highest point.
        let foot = vec3(-2.089, 1.864, -1.3);
        self.collar(foot, 0.311, 0.184, DARK);
        self.collar(foot + Vec3::Y * 0.973, 0.071, 2.04, STEEL);
        for i in 0..3 {
            let yaw = Quat::from_rotation_y(i as f32 * std::f32::consts::TAU / 3.);
            self.limb(
                foot + yaw * Vec3::X * 0.262,
                foot + Vec3::Y * 1.385,
                0.093,
                0.093,
                GUNMETAL,
            );
        }
        for h in [0.34, 0.752, 1.131] {
            self.collar(foot + Vec3::Y * h, 0.306 - h * 0.176, 0.084, paint);
        }
        self.panel(
            (foot + Vec3::Y * 1.525).into(),
            [0.857, 0.113, 0.152],
            STEEL,
        );
        for x in [-0.34, 0.34] {
            self.panel(
                (foot + vec3(x, 1.585, 0.)).into(),
                [0.137, 0.393, 0.173],
                paint,
            );
        }
        self.collar(foot + Vec3::Y * 1.961, 0.189, 0.153, DARK);
        self.collar(foot + Vec3::Y * 2.114, 0.115, 0.196, light);
    }

    fn bunker(&mut self, roof: &mut Hull, lamp: u32) {
        // The roof projects beyond a continuous recessed observation slit,
        // with a battered concrete skirt below the sills.
        for (y, width, height, depth, bevel, tint) in [
            (0.143, 3.362, 0.314, 3.813, 0.046, 0x695f54),
            (0.664, 3.295, 0.849, 3.765, 0.186, STONE),
            (1.047, 2.997, 0.111, 3.493, 0.034, GUNMETAL),
            (1.281, 2.683, 0.492, 3.081, 0.023, DARK),
            (1.511, 3.112, 0.145, 3.614, 0.029, GUNMETAL),
            (1.696, 3.411, 0.369, 3.829, 0.169, STONE),
            (1.904, 3.012, 0.089, 3.458, 0.039, GUNMETAL),
        ] {
            let slab = if y >= 1.5 { &mut *roof } else { &mut *self };
            slab.armour(
                vec3(0., y, 0.),
                vec3(width, height, depth),
                Quat::IDENTITY,
                bevel,
                tint,
            );
        }
        for s in [-1., 1.] {
            self.panel([1.397, 1.273, 0.477 * s], [0.215, 0.219, 0.777], GLASS);
            self.panel([1.505, 1.239, 0.477 * s], [0.028, 0.081, 0.604], lamp);
            self.panel([1.421, 1.127, 0.474 * s], [0.302, 0.067, 0.777], STEEL);
            self.panel([0., 1.272, 1.604 * s], [1.243, 0.219, 0.177], GLASS);
            self.panel([0., 1.229, 1.698 * s], [0.898, 0.057, 0.034], STEEL);
            self.panel([0., 1.264, 1.64 * s], [0.104, 0.396, 0.186], GUNMETAL);
            let rake = Quat::from_rotation_x(-s * 0.226);
            for x in [-0.686, 0.686] {
                self.plate(
                    vec3(x, 0.674, s * 1.693),
                    vec3(0.274, 1.493, 0.265),
                    rake,
                    0x807268,
                );
            }
            self.plate(
                vec3(0., 0.648, 1.839 * s),
                vec3(1.016, 0.404, 0.092),
                rake,
                0x6e655f,
            );
            for x in [-0.269, 0., 0.269] {
                self.plate(
                    vec3(x, 0.652, s * 1.895),
                    vec3(0.161, 0.241, 0.068),
                    rake,
                    GUNMETAL,
                );
            }
            // Blast shutters run under the edge of the concrete brow.
            let corner = vec3(1.037, 1.264, s * 1.239);
            self.armour(
                corner,
                vec3(0.316, 0.523, 0.511),
                Quat::from_rotation_y(-s * std::f32::consts::FRAC_PI_4),
                0.043,
                STONE,
            );
            self.panel([-1.653, 0.758, 0.215 * s], [0.067, 0.947, 0.399], STEEL);
            for y in [0.442, 1.087] {
                self.panel([-1.697, y, 0.384 * s], [0.083, 0.079, 0.134], GUNMETAL);
            }
            self.panel([-1.701, 0.758, 0.094 * s], [0.047, 0.194, 0.031], DARK);
        }
        self.panel([1.423, 1.271, 0.], [0.244, 0.379, 0.129], GUNMETAL);
        self.panel([-1.496, 0.774, 0.], [0.31, 1.329, 1.091], DARK);
        self.panel([-1.667, 1.313, 0.], [0.132, 0.082, 0.494], lamp);
        self.panel([-1.658, 0.167, 0.], [0.247, 0.193, 0.943], 0x736357);
        for z in [-0.692, 0., 0.692] {
            self.plate(
                vec3(1.567, 0.681, z),
                vec3(0.163, 0.684, 0.179),
                Quat::from_rotation_z(0.217),
                0x766a5d,
            );
        }
        let hatch = vec3(-0.165, 1.982, -0.174);
        roof.collar(hatch, 0.612, 0.119, DARK);
        roof.collar(hatch + Vec3::Y * 0.084, 0.536, 0.102, STEEL);
        roof.collar(hatch + Vec3::Y * 0.142, 0.437, 0.038, GUNMETAL);
        roof.handrail(
            hatch + Vec3::Y * 0.148,
            Quat::from_rotation_y(FRAC_PI_2),
            0.411,
            STEEL,
        );
        roof.panel([-0.643, 2.09, -0.174], [0.114, 0.148, 0.488], 0x827e74);
        for s in [-1., 1.] {
            roof.radiator(vec3(-0.817, 1.962, 0.919 * s), 0.291);
            let bar = vec3(0.25, 1.957, 1.258 * s);
            roof.handrail(bar, Quat::IDENTITY, 0.912, STEEL);
        }
        // Recessed periscope under a steel hood and an offset whip aerial.
        roof.armour(
            vec3(0.928, 2.033, 0.),
            vec3(0.569, 0.214, 1.211),
            Quat::IDENTITY,
            0.054,
            DARK,
        );
        roof.panel([1.197, 2.059, 0.], [0.089, 0.101, 0.731], GLASS);
        roof.armour(
            vec3(0.953, 2.158, 0.),
            vec3(0.681, 0.142, 1.245),
            Quat::IDENTITY,
            0.054,
            STONE,
        );
        for z in [-0.371, -0.187, 0., 0.187, 0.371] {
            roof.panel([0.963, 2.237, z], [0.378, 0.024, 0.079], 0x766b5c);
        }
        // The roof overhang hides the slit from above. Repeat its power
        // signal on the periscope hood so the blackout reads from overhead.
        for side in [-1., 1.] {
            roof.panel([1.188, 2.234, 0.32 * side], [0.082, 0.042, 0.42], lamp);
        }
        roof.collar(vec3(-0.387, 2.001, 0.878), 0.119, 0.176, STEEL);
        roof.limb(
            vec3(-0.387, 2.043, 0.878),
            vec3(-0.471, 2.693, 0.972),
            0.036,
            0.036,
            DARK,
        );
    }

    fn sandbag(&mut self, centre: Vec3, angle: f32, colour: u32) {
        self.filled_bag(centre, Quat::from_rotation_y(angle), 1., colour);
    }

    fn filled_bag(&mut self, centre: Vec3, turn: Quat, fill: f32, colour: u32) {
        use bevy::mesh::{Indices, PrimitiveTopology};
        // Cross sections through the cloth, from one sewn end to the
        // other. The hem stays broad as the filling tapers to nothing.
        const PROFILE: [[f32; 2]; 12] = [
            [1., 0.06],
            [0.911, 0.697],
            [0.613, 0.952],
            [0., 1.],
            [-0.66, 0.982],
            [-0.913, 0.668],
            [-1., 0.068],
            [-0.952, -0.668],
            [-0.657, -0.944],
            [0., -0.984],
            [0.69, -0.957],
            [0.917, -0.633],
        ];
        const RINGS: [[f32; 3]; 7] = [
            [-0.325, 0.219, 0.014],
            [-0.269, 0.203, 0.11],
            [-0.178, 0.231, 0.146],
            [0., 0.247, 0.153],
            [0.167, 0.234, 0.154],
            [0.275, 0.207, 0.106],
            [0.324, 0.214, 0.014],
        ];
        const N: u32 = PROFILE.len() as u32;
        let seed = centre.dot(vec3(5.04, 14.82, 3.74));
        let rings = RINGS.map(|[z, width, height]| {
            PROFILE.map(|[u, v]| {
                let ear = z.abs() > 0.3;
                let tilt = (seed + z * 6.1).sin();
                let hem = if ear { 0.037 * u * u - 0.017 } else { 0. };
                let x = u * width + 0.018 * tilt;
                let collapse = (1. - fill)
                    * (0.042 * (u * 3.8 + z * 14. + seed).sin()
                        - 0.59 * height * fill * (1. - u.abs()) * v);
                let y = v * height * fill + 0.023 * tilt * u + hem + collapse;
                let z = z + 0.008 * (seed + u * 2.6 + z * 10.).sin() + hem * z.signum();
                centre + turn * vec3(x, y, z)
            })
        });
        let cap = (RINGS.len() as u32 - 1) * N;
        let faces = (0..cap).flat_map(|i| {
            let j = if (i + 1).is_multiple_of(N) {
                i + 1 - N
            } else {
                i + 1
            };
            [i, j, j + N, i, j + N, i + N]
        });
        let ends = (1..N - 1).flat_map(|i| [0, i + 1, i, cap, cap + i, cap + i + 1]);
        let points: Vec<_> = rings.iter().flatten().map(Vec3::to_array).collect();
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
            .with_inserted_indices(Indices::U32(faces.chain(ends).collect()))
            .with_computed_smooth_normals();
        self.add(mesh, Transform::IDENTITY, colour);
        // Narrow welt following the bowed side of the sack.
        for (index, side) in [(0, 1.), (6, -1.)] {
            let offset = turn * Vec3::X * side * 0.004;
            let dy = turn * Vec3::Y * side * 0.005;
            self.facets(
                rings.windows(2).flat_map(|pair| {
                    let a = pair[0][index] + offset;
                    let b = pair[1][index] + offset;
                    [[a - dy, a + dy, b + dy], [b + dy, b - dy, a - dy]]
                }),
                0x897456,
            );
        }
    }

    fn trench(&mut self, parapet: &mut Hull, lamp: u32) {
        // Cross-laid duckboards sit on two runners above the mud. Vary the
        // ends and the grain but keep the walking surface level.
        for x in [-0.452, 0.182] {
            self.panel([x, 0.121, 0.], [0.114, 0.144, 3.461], 0x644636);
        }
        for i in 0..14 {
            let z = i as f32 * 0.235 - 1.531;
            let wobble = (z * 12.).sin();
            self.plate(
                vec3(-0.131 + wobble * 0.023, 0.211, z),
                vec3(1.007 + wobble * 0.034, 0.087, 0.21),
                Quat::from_rotation_y(wobble * 0.014),
                [0x9d7955, TIMBER, 0x75523c, TIMBER][i % 4],
            );
        }
        for i in 0..6 {
            let z = i as f32 * 0.63 - 1.575;
            let yaw = (z * 6.41).sin() * 0.137;
            parapet.sandbag(vec3(0.718, 0.188, z), yaw, 0x917c63);
            let top = [0xbda27e, SAND, 0xd1b895, 0xaf987b, SAND, 0xb9a384][i];
            parapet.sandbag(vec3(0.697 - yaw * 0.15, 0.722 + yaw * 0.087, z), -yaw, top);
            if i < 5 {
                parapet.sandbag(vec3(0.713, 0.454, z + 0.315), yaw * 0.61, 0xab8f69);
            }
        }
        parapet.panel([0.395, 0.583, 0.], [0.084, 0.1, 3.47], 0xb98d62);
        for z in [-1.53, -0.724, 0.017, 0.794, 1.48] {
            parapet.plate(
                vec3(0.405, 0.363, z),
                vec3(0.098, 0.682, 0.102),
                Quat::from_rotation_z(-0.134),
                TIMBER,
            );
        }
        for side in [-1., 1.] {
            let z = 1.731 * side;
            for y in [0.173, 0.401] {
                self.panel([-0.117, y, z], [1.319, 0.218, 0.419], TIMBER);
            }
            for x in [-0.413, 0.211] {
                self.sandbag(vec3(x, 0.646, z), FRAC_PI_2 + 0.073 * side, SAND);
            }
            // Turn one sack into each return, covering the half-width joint.
            self.sandbag(
                vec3(0.617, 0.452, z * 0.972),
                FRAC_PI_2 + side * 0.063,
                STONE,
            );
            for x in [-0.579, 0.219] {
                self.panel([x, 0.321, 1.51 * side], [0.092, 0.602, 0.09], GUNMETAL);
                self.panel([x, 0.433, 1.456 * side], [0.058, 0.064, 0.032], STEEL);
            }
            let post = vec3(0.337, 1.068, 1.176 * side);
            self.panel([post.x, 0.636, post.z], [0.065, 0.847, 0.065], GUNMETAL);
            for (dy, r, h, tint) in [
                (-0.076, 0.098, 0.097, STEEL),
                (0.027, 0.067, 0.141, lamp),
                (0.103, 0.092, 0.042, GUNMETAL),
            ] {
                self.collar(post + Vec3::Y * dy, r, h, tint);
            }
        }
    }

    // A fractured slab has unequal shoulders and a sheared top. The same
    // five-sided section gives gravel its broken silhouette at small scales.
    fn fragment(&mut self, centre: Vec3, size: Vec3, angle: f32, tint: u32) {
        let pose = Quat::from_rotation_y(angle);
        let edge = |points: [[f32; 3]; 5]| points.map(|p| centre + pose * (Vec3::from(p) * size));
        let lo = edge([
            [0.51, -0.46, 0.132],
            [0.37, -0.43, -0.47],
            [-0.42, -0.51, -0.34],
            [-0.48, -0.47, 0.45],
            [0.24, -0.52, 0.493],
        ]);
        let hi = edge([
            [0.423, 0.149, 0.13],
            [0.241, 0.43, -0.28],
            [-0.26, 0.515, -0.312],
            [-0.377, 0.415, 0.31],
            [0.128, 0.216, 0.444],
        ]);
        let sides = (0..5).flat_map(|i| {
            let j = (i + 1) % 5;
            [[lo[i], lo[j], hi[j]], [hi[j], hi[i], lo[i]]]
        });
        let caps = (1..4).flat_map(|i| [[lo[0], lo[i + 1], lo[i]], [hi[0], hi[i], hi[i + 1]]]);
        self.facets(sides.chain(caps), tint);
    }

    fn ground(&mut self, reach: f32, heavy: bool, ruined: bool) {
        // The deep footing sinks into the map, leaving a ragged apron
        // where the ground meets the wall.
        let depth = if ruined { 0.171 } else { 0.144 };
        self.panel([0., -depth, 0.], [reach, 0.389, 3.94], 0x483a30);
        if ruined {
            // A shallow lip of displaced earth carries the colour gradient
            // across the crater. Sink its perimeter into the footing.
            let soil = |x: i32, z: i32| {
                let x = x as f32 * 0.114 * reach;
                let z = z as f32 * 0.364;
                let r = vec2(x * 2.52 / reach, z * 0.641).length();
                let y = 0.038 + r * (0.105 - 0.112 * r + 0.01 * (x * 11. + z * 7.).sin());
                vec3(x, y, z)
            };
            self.facets(
                (-4..4).flat_map(|x| {
                    (-5..5).flat_map(move |z| {
                        let a = soil(x, z);
                        let b = soil(x + 1, z + 1);
                        [[a, soil(x, z + 1), b], [a, b, soil(x + 1, z)]]
                    })
                }),
                0x4f3f33,
            );
        }
        let count = if ruined { 56 } else { 22 };
        for i in 0..count {
            let phase = i as f32 * 2.399;
            let scale = 0.094 + 0.086 * (phase * 1.788).cos().abs();
            let x = if ruined {
                0.418 * reach * phase.sin()
            } else {
                (0.348 + 0.084 * phase.sin()) * reach * if i % 2 == 0 { -1. } else { 1. }
            };
            let z = if ruined {
                1.721 * (phase * 0.722).sin()
            } else {
                i as f32 * 0.154 - 1.616 + 0.179 * (phase * 0.944).cos()
            };
            let colour = if heavy && i % 4 == 0 {
                STONE
            } else {
                [0x5b4a37, 0x92775b, 0x695039, 0x7a6352][i % 4]
            };
            self.fragment(
                vec3(x, 0.067, z),
                vec3(scale, scale * 0.857, scale * 1.146),
                phase,
                colour,
            );
        }
    }

    fn rubble(&mut self, heavy: bool, reach: f32, loose: &mut Hull) {
        if heavy {
            for (x, z, y, angle) in [
                (0.237, -1.324, 0.21, -0.23),
                (-0.23, -1.07, 0.16, 0.37),
                (0.11, -0.71, 0.27, 0.7),
                (-0.19, -0.18, 0.25, -0.42),
                (0.24, 0.17, 0.19, 0.14),
                (-0.15, 0.68, 0.11, 0.51),
                (0.34, 1.06, 0.22, 0.18),
                (-0.241, 1.398, 0.16, -0.582),
            ] {
                self.fragment(
                    vec3(x * reach, y, z),
                    vec3(1.197 - y * 1.45, y * 2.47, 0.751),
                    angle,
                    if x < 0. { GUNMETAL } else { STONE },
                );
                self.fragment(
                    vec3(-x * reach, 0.124, z - 0.14),
                    vec3(0.716, y * 1.993, 0.586),
                    angle + 0.427,
                    0x80756a,
                );
            }
            // One roof corner and its access hatch remain above
            // the broken concrete. Exposed rods bend away from the break.
            loose.plate(
                vec3(-0.473, 0.329, 0.357),
                vec3(1.37, 0.203, 0.756),
                Quat::from_rotation_y(-0.407) * Quat::from_rotation_z(0.322),
                GUNMETAL,
            );
            let axis = Quat::from_rotation_y(-0.407) * Quat::from_rotation_z(0.322);
            let hatch = vec3(-0.473, 0.329, 0.357) + axis * vec3(0.109, 0.109, 0.);
            for (offset, radius, tint) in [(0., 0.332, STEEL), (0.037, 0.262, DARK)] {
                loose.add(
                    Cylinder::new(radius, 0.061).mesh().resolution(8).build(),
                    Transform::from_translation(hatch + axis * Vec3::Y * offset)
                        .with_rotation(axis),
                    tint,
                );
            }
            loose.handrail(hatch + axis * Vec3::Y * 0.055, axis, 0.221, STEEL);
            // Torn rods splay outward from three different fractures.
            // One pillar lost both bars, leaving only a short stump.
            for (x, z, height) in [
                (1.244, -1.337, 0.632),
                (1.184, 0.663, 0.426),
                (-1.274, -0.673, 0.754),
            ] {
                self.fragment(
                    vec3(x, height * 0.47, z),
                    vec3(0.634, height, 0.698),
                    z,
                    STONE,
                );
            }
            for (root, knee, tip) in [
                (
                    [1.148, 0.349, -1.408],
                    [1.12, 0.609, -1.491],
                    [0.887, 0.749, -1.55],
                ),
                (
                    [1.284, 0.328, -1.347],
                    [1.339, 0.586, -1.398],
                    [1.415, 0.583, -1.217],
                ),
                (
                    [1.152, 0.204, 0.713],
                    [1.131, 0.393, 0.767],
                    [1.066, 0.427, 0.776],
                ),
                (
                    [-1.279, 0.405, -0.573],
                    [-1.308, 0.811, -0.408],
                    [-1.122, 0.946, -0.283],
                ),
                (
                    [-1.362, 0.42, -0.641],
                    [-1.461, 0.759, -0.594],
                    [-1.576, 0.642, -0.302],
                ),
                (
                    [-0.102, 0.271, -0.446],
                    [0.086, 0.55, -0.437],
                    [0.367, 0.628, -0.37],
                ),
            ] {
                self.limb(root.into(), knee.into(), 0.043, 0.04, GUNMETAL);
                self.limb(knee.into(), tip.into(), 0.038, 0.036, 0x754b36);
            }
            self.limb(
                vec3(1.312, 0.183, 0.89),
                vec3(0.723, 0.299, 1.366),
                0.06,
                0.064,
                GUNMETAL,
            );
            self.limb(
                vec3(0.73, 0.299, 1.366),
                vec3(0.544, 0.162, 1.647),
                0.045,
                0.044,
                0x7e5547,
            );
        } else {
            // Keep two runs of broken duckboards at the edges of the
            // crater. The collapsed bags lie across or beside them.
            for z in [-1.641, -1.438, -1.224, -1.012, 0.602, 0.823] {
                self.plate(
                    vec3(-0.383, 0.104, z),
                    vec3(0.787, 0.132, 0.171),
                    Quat::from_rotation_y((z * 13.17_f32).sin() * 0.038),
                    0x866047,
                );
            }
            for (x, y, z, yaw, lean, fill, colour) in [
                (0.563, 0.159, 1.492, 0.11, -0.33, 0.78, 0xbca080),
                (0.381, 0.138, 0.888, -0.584, 0.29, 0.53, 0x9e7955),
                (0.48, 0.15, -1.473, -0.298, -0.196, 0.693, 0xbb9771),
                (0.594, 0.116, -0.889, 0.229, 0.11, 0.52, 0x8d745a),
                (0.261, 0.102, 0.136, 0.923, -0.237, 0.326, 0xb0835d),
                (-0.496, 0.127, 1.414, 1.417, -0.166, 0.53, 0x9d8567),
                (-0.271, 0.143, -0.529, -0.817, 0.291, 0.59, 0xb99c75),
            ] {
                loose.filled_bag(
                    vec3(x, y, z),
                    Quat::from_rotation_y(yaw) * Quat::from_rotation_z(lean),
                    fill,
                    colour,
                );
            }
            for (x, z, tilt) in [
                (-0.697, 0.321, 0.372),
                (-0.694, -0.198, -0.709),
                (-0.164, 0.241, 1.551),
                (0.533, -0.429, 0.358),
                (0.228, -1.022, 0.887),
            ] {
                self.fragment(vec3(x, 0.109, z), vec3(0.379, 0.132, 0.096), tilt, 0x482e1f);
                self.fragment(
                    vec3(x + 0.088, 0.091, z - 0.083),
                    vec3(0.309, 0.074, 0.068),
                    tilt - 0.38,
                    0x694331,
                );
            }
            self.limb(
                vec3(-0.785, 0.064, 0.105),
                vec3(-0.532, 0.396, 0.284),
                0.116,
                0.104,
                0x543527,
            );
            self.fragment(
                vec3(-0.534, 0.413, 0.292),
                vec3(0.138, 0.122, 0.089),
                0.53,
                0x95724d,
            );
            self.limb(
                vec3(-0.587, 0.199, -1.087),
                vec3(-0.124, 0.164, -1.778),
                0.068,
                0.068,
                GUNMETAL,
            );
            self.collar(vec3(-0.128, 0.151, -1.772), 0.087, 0.183, STEEL);
        }
    }
}

// Bake a broken-edged scorch mark across both the debris and fabric.
// Using the same position for shared corners keeps the burn continuous.
fn scorch(mesh: &mut Mesh, reach: f32) {
    let ash: Vec<_> = mesh
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap()
        .iter()
        .map(|[x, y, z]| {
            let p = vec2(1.72 * x / reach, 0.725 * z);
            let edge = 0.099 * (x * 13.21 + z * 6.05).sin() + 0.111 * (x * 5.37 - z * 11.64).cos();
            (0.114 + 0.54 * p.length_squared() + edge * p.length().min(1.) + 0.071 * y)
                .clamp(0.079, 1.)
        })
        .collect();
    let Some(bevy::mesh::VertexAttributeValues::Float32x4(colours)) =
        mesh.attribute_mut(Mesh::ATTRIBUTE_COLOR)
    else {
        unreachable!()
    };
    for ([r, g, b, _], shade) in colours.iter_mut().zip(ash) {
        let grey = (*r + *g + *b) / 3.;
        for channel in [r, g, b] {
            *channel = shade * (*channel * shade + grey * (1. - shade));
        }
    }
}

// Split on construction joints so the slab keeps its hatch and the
// sandbag wall keeps its timber rail throughout the fall.
pub(in crate::field) fn earthwork_parts(heavy: bool, ruined: bool, powered: bool) -> [Mesh; 3] {
    let [mut floor, mut wall, mut top] = [(); 3].map(|_| Hull::default());
    let reach = if heavy { 3.42 } else { 2.01 };
    let lamp = if powered { EMBER } else { DARK };
    floor.ground(reach, heavy, ruined);
    if ruined {
        wall.rubble(heavy, reach, &mut top);
    } else if heavy {
        wall.bunker(&mut top, lamp);
    } else {
        wall.trench(&mut top, lamp);
    }
    [floor, wall, top].map(|part| {
        let mut mesh = part.0.expect("every earthwork section has geometry");
        if ruined {
            scorch(&mut mesh, reach);
        }
        mesh
    })
}

/// Garrison tint belongs to the occupancy band, never to the masonry.
pub(in crate::field) fn earthwork(heavy: bool, ruined: bool) -> Mesh {
    let [mut floor, wall, top] = earthwork_parts(heavy, ruined, true);
    floor.merge(&wall).unwrap();
    floor.merge(&top).unwrap();
    floor
}

#[test]
fn depot_maintenance_ladder_reaches_the_roof_and_stays_on_the_slab() {
    let rear = model(0, Kind::Base);
    let steps = || {
        rear.triangles()
            .unwrap()
            .flat_map(|t| t.vertices)
            .filter(|p| p.x < -2.51 && p.z > 0.79 && p.y > 0.25)
    };
    assert!(steps().all(|p| p.x > -2.8));
    assert!(steps().any(|p| p.y > 1.95));
    assert!(steps().any(|p| p.y > 0.28 && p.y < 0.61));
}

#[test]
fn depot_has_an_open_approach_between_the_supply_lockers() {
    let base = model(0, Kind::Base);
    let front = base
        .triangles()
        .unwrap()
        .flat_map(|t| t.vertices)
        .filter(|p| p.x > 1. && p.z.abs() < 0.75 && p.y < 1.2)
        .map(|p| p.y)
        .fold(0., f32::max);
    assert!((0.26..0.5).contains(&front), "loading ramp at {front}");
}

#[test]
fn collapsed_bunker_retains_deeper_rubble_than_a_sandbag_wall() {
    let top = |heavy| {
        earthwork(heavy, true)
            .triangles()
            .unwrap()
            .flat_map(|f| f.vertices)
            .map(|p| p.y)
            .fold(0., f32::max)
    };
    assert!(top(true) > top(false) + 0.17);
}

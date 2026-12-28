//! Recognition details follow each lifting surface. White bands on SDF
//! wings are part of the skin. The Vanguard arrow follows the swept chord.
use super::*;

pub(super) fn wing_arrow(hull: &mut Hull, side: f32, wing: jet::Wing) {
    let on_skin = |t: f32, chord: f32| {
        let z = 1.04 + t * (wing.span - 1.04);
        let station = vec4(1.04, -0.91, 0.246, 0.09).lerp(wing.tip(), t);
        let x = station.y + (station.z - station.y) * chord + wing.at(z);
        let y = 1.07 + station.w * (0.92 + 0.08 * (chord - 0.06) / 0.70);
        vec3(x, y, z * side)
    };
    let [a, b, c, d, e, f] = [
        (0.51, 0.062),
        (0.56, 0.218),
        (0.958, 0.438),
        (0.759, 0.438),
        (0.56, 0.586),
        (0.51, 0.753),
    ]
    .map(|(t, x)| on_skin(t, x));
    let mut faces = [[a, b, d], [a, d, c], [e, f, c], [e, c, d]];
    for face in &mut faces {
        if (face[1] - face[0]).cross(face[2] - face[0]).y < 0. {
            face.swap(1, 2);
        }
    }
    hull.facets(faces, BONE);
}

pub(super) fn spine(hull: &mut Hull, u: &UnitType, paint: u32, light: u32) {
    let vanguard = u.id.starts_with("vanguard_");
    let big = mission::span(u) > 3.;
    if vanguard {
        // A low fork joins the canopy to the engine shoulders. The central
        // nose of the chevron stays visible from the pursuit camera.
        for side in [-1., 1.] {
            hull.prism(
                [
                    [-1.441, side * 0.651],
                    [-1.128, side * 0.342],
                    [-0.093, side * 0.29],
                    [0.843, side * 0.684],
                ],
                1.22,
                1.337,
                paint,
            );
            hull.prism(
                [
                    [0.189, side * 0.567],
                    [0.549, side * 0.646],
                    [0.497, side * 0.946],
                    [0.354, side * 1.117],
                ],
                1.284,
                1.394,
                paint,
            );
            hull.prism(
                [
                    [0.083, side * 0.68],
                    [0.372, side * 0.873],
                    [0.344, side * 1.035],
                    [0.122, side * 0.85],
                ],
                1.371,
                1.405,
                light,
            );
        }
        let y = if big { 1.492 } else { 1.46 };
        hull.prism(
            [
                [-0.691, -0.486],
                [0.102, -0.351],
                [0.504, 0.],
                [0.102, 0.351],
                [-0.691, 0.486],
            ],
            1.31,
            y,
            paint,
        );
        hull.insignia(vec3(-0.061, y, 0.), Quat::IDENTITY, 0.59, 0.806, true);
    } else {
        let height = if big { 1.478 } else { 1.465 };
        hull.armour(
            vec3(-0.59, height - 0.089, 0.),
            vec3(1.951, 0.178, 0.547),
            Quat::IDENTITY,
            0.041,
            paint,
        );
        hull.insignia(
            vec3(-0.571, height, 0.),
            Quat::IDENTITY,
            1.619,
            0.421,
            false,
        );
        for side in [-1., 1.] {
            let z = side * 0.912;
            hull.armour(
                vec3(-0.687, 1.264, z),
                vec3(1.837, 0.292, 0.648),
                Quat::IDENTITY,
                0.087,
                paint,
            );
            hull.panel([0.619, 1.067, z], [0.038, 0.033, 0.523], light);
            for x in [-1.46, -1.286] {
                hull.panel([x, 1.414, z], [0.087, 0.034, 0.519], STEEL);
            }
        }
    }
}

pub(super) fn stabiliser(hull: &mut Hull, side: f32, vanguard: bool, paint: u32, light: u32) {
    if vanguard {
        // A fork with raked, upturned tips replaces the single tall fin.
        striped(
            hull,
            [0.072, -2.457, -1.863, 0.074],
            [1.207, -2.012, -1.697, 0.036],
            |v| vec3(v.y, 1.121 + side * v.z + 0.136 * v.x, side * v.x),
            &[(0.17, GUNMETAL), (0.89, paint), (1., STEEL)],
        );
        striped(
            hull,
            [0., -2.147, -1.74, 0.066],
            [0.551, -2.443, -2.276, 0.017],
            |v| {
                vec3(
                    v.y,
                    1.256 + v.x + 0.384 * side * v.z,
                    side * (1.029 + 0.393 * v.x) - v.z,
                )
            },
            &[(0.579, paint), (0.70, BONE), (0.93, paint), (1., GUNMETAL)],
        );
        hull.panel([-1.724, 1.281, side * 1.165], [0.129, 0.051, 0.083], light);
    } else {
        striped(
            hull,
            [0.046, -2.493, -1.882, 0.074],
            [0.821, -2.591, -2.134, 0.045],
            |v| vec3(v.y, 1.12 + side * v.z, side * v.x),
            &[
                (0.38, paint),
                (0.5, BONE),
                (0.596, paint),
                (0.716, BONE),
                (0.908, paint),
                (1., GUNMETAL),
            ],
        );
        hull.panel(
            [-2.362, 1.116, 0.809 * side],
            [0.548, 0.124, 0.085],
            GUNMETAL,
        );
    }
}

pub(super) fn lift_engines(hull: &mut Hull, u: &UnitType, vanguard: bool, paint: u32, light: u32) {
    let freight = u.supply_capacity > 0;
    let width = if freight {
        match u.supply_capacity {
            1..=500 => 0.596,
            501..=999 => 0.732,
            _ => 0.892,
        }
    } else {
        0.498
    };
    for side in [-1., 1.] {
        let z = side * width;
        if vanguard {
            let x = if freight { -1.838 } else { -1.495 };
            hull.prism(
                [
                    [x, z + 0.268 * side],
                    [-0.734, z - 0.172 * side],
                    [0.062, z - 0.179 * side],
                    [0.303, z + 0.117 * side],
                    [-0.362, z + 0.27 * side],
                ],
                1.173,
                1.417,
                paint,
            );
            hull.insignia(
                vec3(-0.441, 1.419, z + side * 0.039),
                Quat::IDENTITY,
                0.614,
                0.414,
                true,
            );
            hull.prism(
                [
                    [-1.21, z + side * 0.212],
                    [-0.6, z + side * 0.232],
                    [-0.891, z + side * 0.303],
                ],
                1.246,
                1.317,
                light,
            );
        } else {
            hull.armour(
                vec3(-0.613, 1.242, z),
                vec3(1.409, 0.366, 0.436),
                Quat::IDENTITY,
                0.072,
                paint,
            );
            hull.panel([-0.924, 1.433, z], [0.578, 0.033, 0.311], GUNMETAL);
            for i in -1..=1 {
                hull.panel(
                    [-0.927 + 0.158 * i as f32, 1.451, z],
                    [0.072, 0.035, 0.27],
                    STEEL,
                );
            }
            hull.insignia(vec3(-0.295, 1.426, z), Quat::IDENTITY, 0.532, 0.303, false);
            hull.insignia(
                vec3(-0.613, 1.245, z + side * 0.219),
                Quat::from_rotation_x(side * FRAC_PI_2),
                0.954,
                0.213,
                false,
            );
        }
    }
}

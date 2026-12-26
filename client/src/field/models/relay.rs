//! The four heat shields are hinged at the landing collar. Once deployed
//! their inner faces form a cross of solar collectors around the antenna.
use super::*;
use std::f32::consts::TAU;

const SAFFRON: u32 = 0xe88a20;
const CERAMIC: u32 = 0xeee0bd;
const CELL: u32 = 0x205676;

pub(in crate::field) fn relay() -> [Mesh; 3] {
    let mut pod = Hull::default();
    for (y, r, h, color) in [
        (1.2, 9., 2.4, DARK),
        (2.5, 8.2, 1., SAFFRON),
        (5., 7.2, 4., GUNMETAL),
        (7., 7.6, 1., DARK),
        (10., 6.8, 5., CERAMIC),
        (13., 7., 1.3, SAFFRON),
        (14., 6.4, 0.65, EMBER),
        (15., 7., 1.4, DARK),
        (16., 5., 1.5, STEEL),
    ] {
        pod.collar(Vec3::Y * y, r, h, color);
    }
    for i in 0..8 {
        let rot = Quat::from_rotation_y((i as f32 + 0.5) * TAU / 8.);
        for (y, radius, width, height, color) in [
            (4.9, 6.9, 3.8, 3.6, STEEL),
            (9.8, 6.4, 2.9, 4.3, DARK),
            (9.8, 6.8, 1.3, 3.1, EMBER),
            (1.4, 8.6, 3.6, 1.6, GUNMETAL),
        ] {
            pod.plate(
                rot * vec3(0., y, radius),
                vec3(width, height, 0.8),
                rot,
                color,
            );
        }
    }

    // A common local hinge at the origin lets all four panels share one mesh.
    let mut wing = Hull::default();
    wing.panel([0., 9., 0.], [8., 18., 1.8], GUNMETAL);
    wing.panel([0., 9., 1.], [7., 16.5, 0.7], CERAMIC);
    wing.panel([0., 13.5, 1.4], [7., 2.8, 0.3], SAFFRON);
    wing.panel([0., 0., 0.], [9.6, 3., 3.], STEEL);
    for side in [-1., 1.] {
        wing.panel([side * 4., 9.5, 0.], [0.8, 17., 2.5], SAFFRON);
        wing.panel([side * 3.6, 0., 0.], [1.1, 3.4, 3.4], DARK);
        for row in 0..6 {
            wing.panel(
                [side * 1.8, 3. + row as f32 * 2.35, -1.],
                [3.25, 2.07, 0.45],
                CELL,
            );
        }
    }
    wing.panel([0., 18., 0.], [6.8, 2., 2.6], DARK);
    wing.panel([0., 18., -1.4], [4.8, 0.9, 0.4], AZURE);

    // A telescoping receiver with a segmented, tilted parabolic dish.
    let mut head = Hull::default();
    head.collar(Vec3::Y * -7., 2.6, 16., STEEL);
    head.collar(Vec3::Y * -3., 3.1, 1.3, EMBER);
    head.collar(Vec3::ZERO, 3.8, 2., DARK);
    let tilt = Quat::from_rotation_x(0.62);
    let hub = Vec3::Y * 3.;
    for i in 0..16 {
        let spoke = tilt * Quat::from_rotation_y(i as f32 * TAU / 16.);
        for (r, height, slope, width, color) in [
            (2., 0.2, -0.12, 1.6, STEEL),
            (5., 0.9, -0.34, 2.8, CERAMIC),
            (8., 2.2, -0.49, 3.65, CERAMIC),
            (9.4, 3.1, -0.49, 3.78, SAFFRON),
        ] {
            let depth = if r > 9. { 0.8 } else { 3.5 };
            head.plate(
                hub + spoke * vec3(0., height, r),
                vec3(width, 0.7, depth),
                spoke * Quat::from_rotation_x(slope),
                color,
            );
        }
        if i % 4 == 0 {
            head.limb(
                hub + spoke * vec3(0., 2.6, 7.8),
                hub + tilt * Vec3::Y * 8.,
                0.45,
                0.45,
                DARK,
            );
        }
    }
    head.limb(hub, hub + tilt * Vec3::Y * 8., 1., 1., GUNMETAL);
    head.plate(hub + tilt * Vec3::Y * 8., vec3(2.3, 2., 2.3), tilt, AZURE);
    [pod.0.unwrap(), wing.0.unwrap(), head.0.unwrap()]
}

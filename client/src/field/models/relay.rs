//! The four heat shields are hinged at the landing collar. Once deployed
//! their inner faces form a cross of solar collectors around the antenna.
use super::*;
use std::f32::consts::TAU;

const SAFFRON: u32 = 0xe88a20;
const CERAMIC: u32 = 0xeee0bd;
const CELL: u32 = 0x205676;

#[test]
fn telescoping_mast_keeps_its_finish_below_the_sweep_pivot() {
    use bevy::mesh::VertexAttributeValues;

    let [_, _, head] = relay();
    let Some(VertexAttributeValues::Float32x4(paint)) = head.attribute(Mesh::ATTRIBUTE_COLOR)
    else {
        panic!("missing relay paint");
    };
    assert!(paint.iter().flatten().all(|&v| v >= 0.));
}

#[test]
fn collectors_clear_the_ground_through_the_hinge_arc() {
    let [_, wing, _] = relay();
    for step in 0..=16 {
        let open = step as f32 / 16.;
        let hinge = Quat::from_rotation_x(0.14 + open * (FRAC_PI_2 - 0.065));
        assert!(
            wing.triangles()
                .unwrap()
                .all(|f| f.vertices.iter().all(|&p| (hinge * p).y + 3. > 0.))
        );
    }
}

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
            (9.8, 6.8, 1.14, 2.82, EMBER),
            (1.4, 8.6, 3.6, 1.6, GUNMETAL),
        ] {
            pod.plate(
                rot * vec3(0., y, radius),
                vec3(width, height, 0.8),
                rot,
                color,
            );
        }
        for y in [4.05, 4.87, 5.69] {
            pod.plate(rot * vec3(0., y, 7.31), vec3(2.95, 0.37, 0.124), rot, DARK);
        }
        pod.plate(
            rot * vec3(0., 9.8, 7.21),
            vec3(1.81, 0.32, 0.127),
            rot,
            STEEL,
        );
    }

    // Each diagonal buttress locks two neighbouring collector hinges to
    // the landing ring, clear of the heat shields while they are folded.
    for i in 0..4 {
        let yaw = Quat::from_rotation_y((i as f32 + 0.5) * FRAC_PI_2);
        pod.plate(
            yaw * vec3(0., 1.37, 8.96),
            vec3(2.481, 2.72, 1.89),
            yaw,
            GUNMETAL,
        );
        pod.limb(
            yaw * vec3(0., 2.12, 9.371),
            yaw * vec3(0., 6.49, 6.819),
            0.961,
            0.914,
            SAFFRON,
        );
        pod.plate(
            yaw * vec3(0., 1.171, 9.902),
            vec3(1.634, 0.493, 0.216),
            yaw,
            STEEL,
        );
        pod.plate(
            yaw * vec3(0., 9.83, 6.764),
            vec3(1.274, 5.247, 0.846),
            yaw,
            GUNMETAL,
        );
        pod.plate(
            yaw * vec3(0., 10.254, 7.149),
            vec3(0.611, 3.743, 0.316),
            yaw,
            SAFFRON,
        );
        for side in [-1., 1.] {
            let rot = Quat::from_rotation_y(i as f32 * FRAC_PI_2);
            pod.plate(
                rot * vec3(side * 2.711, 3.284, 7.76),
                vec3(0.909, 2.41, 2.253),
                rot,
                DARK,
            );
        }
    }
    // A common local hinge at the origin lets all four panels share one mesh.
    let mut wing = Hull::default();
    wing.panel([0., 9., 0.], [8., 18., 1.8], GUNMETAL);
    // The outer ceramic heat shield is divided by expansion joints.
    for y in [3.24, 7.224, 11.208, 15.192] {
        wing.panel([0., y, 1.117], [6.991, 3.841, 0.463], CERAMIC);
    }
    wing.panel([0., 8.76, 1.373], [3.951, 2.402, 0.129], GUNMETAL);
    wing.panel([0., 8.76, 1.458], [3.556, 2.023, 0.121], STEEL);
    for x in [-1., 1.] {
        wing.panel([x, 8.76, 1.537], [0.472, 1.294, 0.131], DARK);
    }
    wing.panel([0., 13.5, 1.4], [7., 2.8, 0.3], SAFFRON);
    wing.tube(Vec3::ZERO, 9.6, 1.42, STEEL);
    wing.panel([0., 9.5, -0.93], [0.25, 15.5, 0.41], STEEL);
    for side in [-1., 1.] {
        wing.panel([side * 4., 9.56, 0.], [0.8, 17.12, 2.5], SAFFRON);
        wing.tube(Vec3::X * (side * 3.6), 1.11, 1.71, DARK);
        wing.tube(Vec3::X * (side * 4.84), 0.33, 0.98, SAFFRON);
        wing.tube(Vec3::X * (side * 5.), 0.21, 0.56, GUNMETAL);
        for y in [3.7, 15.8] {
            wing.panel([side * 4., y, 0.], [0.97, 0.86, 2.63], STEEL);
        }
        // Counter the hinge's final 0.075 radians so each skid lands flat.
        wing.plate(
            vec3(side * 2.53, 18., 1.458),
            vec3(1.467, 1.466, 0.36),
            Quat::from_rotation_x(-0.075),
            GUNMETAL,
        );
        wing.panel([side * 2.913, 18., -1.325], [0.574, 1.328, 0.27], STEEL);
        wing.panel([side * 4.331, 9.67, 0.], [0.226, 10.447, 1.155], GUNMETAL);
        for y in [6.077, 9.61, 13.144] {
            wing.panel([side * 4.451, y, 0.], [0.136, 1.526, 0.514], SAFFRON);
        }
        // Thin, dark glass tiles and raised collector traces share a bus.
        for row in 0..6 {
            let y = 3. + row as f32 * 2.35;
            wing.panel(
                [side * 1.8, y, -0.956],
                [3.25, 2.07, 0.138],
                if row % 2 == 0 { CELL } else { 0x2c6584 },
            );
            wing.panel([side * 1.8, y, -1.034], [3.23, 0.081, 0.039], 0x7196ac);
        }
        wing.panel([side * 1.8, 8.875, -1.041], [0.094, 13.94, 0.047], 0x86adba);
    }
    wing.panel([0., 18., 0.], [6.8, 2., 2.6], DARK);
    wing.panel([0., 18., -1.4], [4.8, 0.9, 0.4], AZURE);

    [pod.0.unwrap(), wing.0.unwrap(), receiver()]
}

// Small square truss members do not need the bevels of the larger hull panels.
fn strut(head: &mut Hull, a: Vec3, b: Vec3, thickness: f32, color: u32) {
    let transform = Transform::from_translation((a + b) * 0.5)
        .with_rotation(Quat::from_rotation_arc(Vec3::Y, (b - a).normalize()));
    head.add(
        Cuboid::new(thickness, a.distance(b) + 0.04, thickness).into(),
        transform,
        color,
    );
}

fn receiver() -> Mesh {
    // Bake the height-dependent paint from the foot of the mast before
    // moving the local origin to the sweep pivot.
    let mut head = Hull::default();
    let pivot = Vec3::Y * 15.;
    for (y, r, h, color) in [
        (3.65, 3.22, 7.3, GUNMETAL),
        (6.9, 3.48, 0.96, SAFFRON),
        (9.43, 2.68, 5.1, STEEL),
        (11.74, 3.07, 0.82, DARK),
        (12.34, 2.87, 0.52, EMBER),
        (13.41, 2.25, 1.92, CERAMIC),
        (15., 3.8, 2., DARK),
        (16.72, 2.41, 1.64, STEEL),
    ] {
        head.collar(Vec3::Y * y, r, h, color);
    }
    for i in 0..4 {
        let rot = Quat::from_rotation_y(i as f32 * FRAC_PI_2);
        head.plate(
            rot * vec3(0., 3.57, 3.04),
            vec3(1.02, 6.19, 0.6),
            rot,
            STEEL,
        );
        head.plate(
            rot * vec3(0., 9.37, 2.65),
            vec3(0.611, 4.2, 0.41),
            rot,
            DARK,
        );
        head.plate(
            rot * vec3(0., 15., 3.66),
            vec3(1.93, 0.55, 0.36),
            rot,
            SAFFRON,
        );
    }

    // Four telescoping guide rods, with ferrules at each bearing.
    for i in 0..4 {
        let turn = Quat::from_rotation_y((i as f32 + 0.5) * FRAC_PI_2);
        for (y, width, height, color) in [
            (3.982, 0.536, 5.634, STEEL),
            (6.498, 0.789, 0.896, DARK),
            (9.371, 0.352, 5.354, 0xc6cbd3),
            (11.787, 0.642, 0.721, SAFFRON),
        ] {
            head.add(
                Cuboid::new(width, height, width).into(),
                Transform::from_translation(turn * vec3(0., y, 3.162)).with_rotation(turn),
                color,
            );
        }
    }
    // Each ring shares its edge with the next. The focus sits eight metres
    // above the vertex of the paraboloid, at the centre of the feed horn.
    let tilt = Quat::from_rotation_x(0.62);
    let hub = pivot + Vec3::Y * 3.;
    let focus = hub + tilt * Vec3::Y * 8.;
    const SECTORS: usize = 24;
    let point = |i: usize, r: f32, y: f32| {
        let spoke = tilt * Quat::from_rotation_y(i as f32 * TAU / SECTORS as f32);
        hub + spoke * vec3(0., r * r / 32. + y, r)
    };
    let rim = |r, y| std::array::from_fn(|i| point(i, r, y));
    let mut band = |a: [Vec3; SECTORS], b: [Vec3; SECTORS], color| {
        head.facets(
            (0..SECTORS).flat_map(|i| {
                let j = (i + 1) % SECTORS;
                [[a[i], b[i], b[j]], [a[i], b[j], a[j]]]
            }),
            color,
        );
    };
    for (inner, outer, finish) in [
        (1., 3.1, STEEL),
        (3.1, 5.3, CERAMIC),
        (5.3, 7.2, 0xe4d2ac),
        (7.2, 8.94, CERAMIC),
        (8.94, 9.6, SAFFRON),
    ] {
        band(rim(inner, 0.), rim(outer, 0.), finish);
        band(rim(outer, -0.57), rim(inner, -0.57), GUNMETAL);
    }
    band(rim(9.6, 0.), rim(9.6, -0.57), SAFFRON);
    // Joint strips follow each reflector segment down to the throat.
    let spokes = (0..SECTORS).step_by(3);
    for i in spokes {
        let spin = tilt * Quat::from_rotation_y(i as f32 * TAU / SECTORS as f32);
        let joint = spin * Vec3::X * 0.059;
        let mut start = point(i, 3.1, 0.034);
        let mut seams = Vec::new();
        for r in [5.3, 7.2, 8.94] {
            let end = point(i, r, 0.034);
            seams.extend([
                [start - joint, end - joint, end + joint],
                [start - joint, end + joint, start + joint],
            ]);
            start = end;
        }
        head.facets(seams, 0xb69e7a);
        // Truss chords run below the bowl with triangular webs up to the skin.
        let root = point(i, 1.53, -1.487);
        let brace = point(i, 5.303, -1.557);
        let lip = point(i, 9.206, -0.549);
        strut(&mut head, root, brace, 0.356, STEEL);
        strut(&mut head, brace, lip, 0.33, STEEL);
        strut(&mut head, brace, point(i, 4.059, -0.429), 0.232, SAFFRON);
        strut(&mut head, root, point(i, 1.491, -0.427), 0.428, GUNMETAL);
        head.plate(
            point(i, 9.212, -0.18),
            vec3(0.873, 0.986, 0.962),
            spin,
            STEEL,
        );
        if i % 6 == 0 {
            let foot = point(i, 7.92, 0.133);
            head.plate(foot, vec3(0.792, 0.526, 0.776), spin, GUNMETAL);
            // Terminate inside the two sockets, short of the other struts.
            strut(
                &mut head,
                foot.lerp(focus, 0.17),
                foot.lerp(focus, 0.915),
                0.296,
                DARK,
            );
            strut(&mut head, foot, foot.lerp(focus, 0.193), 0.424, STEEL);
        }
    }
    for (height, radius, length, finish) in [
        (-0.22, 1.48, 1.64, DARK),
        (0.66, 1.31, 0.51, SAFFRON),
        (6.471, 1.714, 0.492, SAFFRON),
        (6.97, 1.33, 0.58, STEEL),
        (7.86, 0.96, 1.32, AZURE),
        (8.65, 1.13, 0.49, DARK),
        (8.94, 0.81, 0.25, AZURE),
    ] {
        head.add(
            Cylinder::new(radius, length).mesh().resolution(12).build(),
            Transform::from_translation(hub + tilt * Vec3::Y * height).with_rotation(tilt),
            finish,
        );
    }
    let mut mesh = head.0.unwrap();
    mesh.transform_by(Transform::from_translation(-pivot));
    mesh
}

#[test]
fn both_collector_feet_bear_on_the_ground_when_open() {
    let [_, wing, _] = relay();
    let hinge = Quat::from_rotation_x(FRAC_PI_2 + 0.075);
    for side in [-1., 1.] {
        let foot = wing
            .triangles()
            .unwrap()
            .flat_map(|f| f.vertices)
            .filter(|p| p.x * side > 2. && p.y > 17.)
            .map(|p| (hinge * p).y + 3.)
            .fold(f32::INFINITY, f32::min);
        assert!(
            (0.0..0.035).contains(&foot),
            "collector foot hangs {foot} metres up"
        );
    }
}

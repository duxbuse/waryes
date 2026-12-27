//! Airframes face +X. Only the rotor turns independently of the hull.
use super::*;

pub(super) fn build(kind: Kind, paint: u32, light: u32) -> Parts {
    let mut hull = Hull::default();
    let mount = match kind {
        Kind::Lift => {
            helicopter(&mut hull, paint, light);
            let mut rotor = Hull::default();
            blades(&mut rotor);
            rotor.0
        }
        Kind::Jet => {
            fighter(&mut hull, paint, light);
            None
        }
        _ => unreachable!("airframe required"),
    };
    Parts {
        body: hull.0.unwrap(),
        mount,
        barrel: None,
    }
}

// Join chamfered sections perpendicular to +X. Each station holds its
// distance, lower and upper edge, and half-width. For wings the same
// stations run out along the span, with the two edges describing sweep.
fn skin(hull: &mut Hull, stations: &[[f32; 4]], pose: impl Fn(Vec3) -> Vec3, color: u32) {
    let section = |[x, min, max, w]: [f32; 4]| {
        let cut = 0.22 * (max - min);
        [
            (max, -0.48 * w),
            (max, 0.48 * w),
            (max - cut, w),
            (min + cut, w),
            (min, 0.48 * w),
            (min, -0.48 * w),
            (min + cut, -w),
            (max - cut, -w),
        ]
        .map(|(y, z)| pose(vec3(x, y, z)))
    };
    let mut last = section(stations[0]);
    let mut faces = Vec::with_capacity(16 * (stations.len() - 1) + 12);
    let mut panes = Vec::new();
    let mut shoulders = Vec::new();
    for i in 1..7 {
        faces.push([last[0], last[i + 1], last[i]]);
    }
    for &station in &stations[1..] {
        let next = section(station);
        for i in 0..8 {
            let j = (i + 1) % 8;
            // Sky-facing canopy panels reflect more than the side glass.
            let panel = match (color, i) {
                (GLASS, 0) => &mut panes,
                (GLASS, 1 | 7) => &mut shoulders,
                _ => &mut faces,
            };
            panel.push([last[i], last[j], next[j]]);
            panel.push([last[i], next[j], next[i]]);
        }
        last = next;
    }
    for i in 1..7 {
        faces.push([last[0], last[i], last[i + 1]]);
    }
    hull.facets(faces, color);
    if !panes.is_empty() {
        hull.facets(panes, 0x48859e);
        hull.facets(shoulders, 0x275978);
    }
}

fn fighter(hull: &mut Hull, paint: u32, light: u32) {
    // Broad shoulders blend into the leading edges. The raised windscreen
    // sits behind a contrasting radome so heading reads from overhead.
    skin(
        hull,
        &[
            [-2.04, 0.96, 1.15, 0.15],
            [-1.30, 0.81, 1.25, 0.68],
            [-0.25, 0.70, 1.34, 0.80],
            [0.62, 0.73, 1.29, 0.56],
            [1.25, 0.81, 1.21, 0.35],
            [2.00, 0.86, 1.13, 0.22],
        ],
        |v| v,
        paint,
    );
    skin(
        hull,
        &[[1.97, 0.86, 1.13, 0.22], [2.73, 0.95, 0.99, 0.022]],
        |v| v,
        STEEL,
    );
    skin(
        hull,
        &[
            [0.36, 1.18, 1.31, 0.17],
            [0.80, 1.16, 1.55, 0.255],
            [1.30, 1.13, 1.49, 0.24],
            [1.78, 1.10, 1.16, 0.14],
        ],
        |v| v,
        GLASS,
    );
    skin(
        hull,
        &[[1.18, 1.13, 1.518, 0.25], [1.23, 1.13, 1.512, 0.25]],
        |v| v,
        DARK,
    );
    // Low spine fairing over the split dorsal airbrake, tapering into
    // the aft deck. Leave the nose and most of the wings in team paint.
    skin(
        hull,
        &[
            [-1.97, 1.04, 1.18, 0.145],
            [-1.18, 1.19, 1.34, 0.30],
            [-0.25, 1.27, 1.42, 0.28],
            [0.51, 1.20, 1.36, 0.17],
        ],
        |v| v,
        GUNMETAL,
    );
    skin(
        hull,
        &[
            [-1.70, 1.18, 1.261, 0.101],
            [-1.18, 1.25, 1.366, 0.112],
            [-0.25, 1.32, 1.446, 0.117],
            [0.29, 1.26, 1.403, 0.092],
        ],
        |v| v,
        STEEL,
    );
    hull.collar(vec3(-0.43, 1.434, 0.), 0.118, 0.045, DARK);
    hull.collar(vec3(-0.43, 1.466, 0.), 0.078, 0.026, BONE);
    for side in [-1., 1.] {
        let z = 0.88 * side;
        let hinge = Quat::from_rotation_z(0.087);
        let brake = vec3(-0.76, 1.294, 0.372 * side);
        hull.plate(brake, vec3(0.91, 0.063, 0.29), hinge, DARK);
        hull.plate(
            brake + Vec3::Y * 0.032,
            vec3(0.815, 0.029, 0.213),
            hinge,
            STEEL,
        );
        let wing = |v: Vec3| vec3(v.y, 1.06 + side * v.z, side * v.x);
        skin(
            hull,
            &[
                [0.30, -1.42, 1.54, 0.112],
                [0.72, -1.27, 0.43, 0.095],
                [1.04, -1.15, 0.28, 0.085],
                [2.27, -1.36, -0.79, 0.042],
            ],
            wing,
            paint,
        );
        skin(
            hull,
            &[[1.23, -1.18, -0.96, 0.079], [2.19, -1.35, -1.22, 0.051]],
            wing,
            GUNMETAL,
        );
        skin(
            hull,
            &[[1.82, -1.249, -0.432, 0.068], [1.95, -1.266, -0.545, 0.064]],
            wing,
            BONE,
        );
        skin(
            hull,
            &[[0.79, -2.17, -1.13, 0.065], [1.63, -2.39, -1.94, 0.03]],
            wing,
            STEEL,
        );
        // The two canted stabilisers rise from the engine spines.
        let tail = |v: Vec3| {
            vec3(
                v.y,
                1.27 + v.x * 0.94 + side * v.z * 0.34,
                z + side * v.x * 0.34 - v.z * 0.94,
            )
        };
        skin(
            hull,
            &[[0., -1.65, -0.49, 0.072], [0.92, -1.94, -1.52, 0.025]],
            tail,
            paint,
        );
        skin(
            hull,
            &[[0.71, -1.88, -1.28, 0.044], [0.82, -1.91, -1.40, 0.039]],
            tail,
            BONE,
        );
        // Exhaust lips meet the contrail origins in atmosphere::jet.
        let engine = |v: Vec3| v + Vec3::Z * z;
        skin(
            hull,
            &[
                [-1.63, 0.84, 1.36, 0.27],
                [-0.68, 0.78, 1.43, 0.31],
                [0.29, 0.79, 1.36, 0.28],
                [0.52, 0.81, 1.29, 0.26],
            ],
            engine,
            GUNMETAL,
        );
        for (x, length, radius, color) in [
            (0.52, 0.115, 0.245, STEEL),
            (0.56, 0.059, 0.193, DARK),
            (0.581, 0.047, 0.067, GUNMETAL),
            (-1.63, 0.14, 0.28, STEEL),
            (-1.80, 0.25, 0.238, DARK),
            (-1.90, 0.07, 0.22, STEEL),
            (-1.935, 0.03, 0.17, light),
        ] {
            hull.tube(
                vec3(x, if x > 0. { 1.05 } else { 1.1 }, z),
                length,
                radius,
                color,
            );
        }
        let rake = Quat::from_rotation_z(-0.072);
        let vent = vec3(-0.14, 1.39, z);
        hull.plate(vent, vec3(0.64, 0.063, 0.315), rake, DARK);
        for i in -2..=2 {
            hull.plate(
                vent + rake * vec3(0.121 * i as f32, 0.036, 0.),
                vec3(0.053, 0.042, 0.27),
                rake,
                STEEL,
            );
        }
        hull.plate(
            vec3(0.41, 1.337, z),
            vec3(0.086, 0.036, 0.24),
            Quat::from_rotation_z(-0.29),
            paint,
        );
        hull.panel([-1.05, 1.06, 2.27 * side], [0.84, 0.13, 0.105], DARK);
        hull.panel([-0.63, 1.06, 2.27 * side], [0.084, 0.076, 0.081], light);
    }
}

fn helicopter(hull: &mut Hull, paint: u32, light: u32) {
    // A raised tandem canopy leaves a stepped line from nose to mast.
    skin(
        hull,
        &[
            [-1.36, 0.69, 1.07, 0.24],
            [-0.76, 0.34, 1.30, 0.43],
            [0.37, 0.30, 1.29, 0.43],
            [1.18, 0.38, 0.99, 0.335],
            [1.63, 0.55, 0.82, 0.185],
        ],
        |v| v,
        paint,
    );
    skin(
        hull,
        &[
            [0.17, 1.06, 1.30, 0.32],
            [0.43, 0.97, 1.47, 0.35],
            [0.78, 0.93, 1.38, 0.34],
            [1.12, 0.84, 1.20, 0.315],
            [1.53, 0.76, 0.83, 0.175],
        ],
        |v| v,
        GLASS,
    );
    skin(
        hull,
        &[[0.79, 0.94, 1.387, 0.35], [0.85, 0.91, 1.35, 0.35]],
        |v| v,
        STEEL,
    );
    hull.collar(vec3(1.44, 0.43, 0.), 0.185, 0.33, DARK);
    hull.tube(vec3(1.615, 0.44, 0.), 0.077, 0.11, STEEL);
    hull.tube(vec3(1.656, 0.44, 0.), 0.034, 0.075, light);
    // A ducted tail thruster sits behind the main blade sweep.
    skin(
        hull,
        &[
            [-2.94, 1.08, 1.30, 0.093],
            [-2.29, 0.95, 1.25, 0.14],
            [-1.08, 0.66, 1.11, 0.239],
        ],
        |v| v,
        paint,
    );
    let fin = |v: Vec3| vec3(v.y, v.x, -v.z);
    skin(
        hull,
        &[[0.98, -2.90, -2.25, 0.074], [1.90, -3.17, -2.92, 0.042]],
        fin,
        paint,
    );
    skin(
        hull,
        &[[1.69, -3.12, -2.76, 0.062], [1.79, -3.15, -2.83, 0.056]],
        fin,
        BONE,
    );
    for (radius, length, color) in [
        (0.295, 0.215, GUNMETAL),
        (0.25, 0.25, STEEL),
        (0.209, 0.27, DARK),
        (0.08, 0.30, GUNMETAL),
    ] {
        hull.add(
            Cylinder::new(radius, length).mesh().resolution(12).build(),
            Transform::from_xyz(-2.81, 1.27, 0.).with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
            color,
        );
    }
    for side in [-1., 1.] {
        let foil = |height| move |v: Vec3| vec3(v.y, height + side * v.z, side * v.x);
        skin(
            hull,
            &[[0.04, -2.38, -1.85, 0.056], [0.78, -2.56, -2.28, 0.027]],
            foil(1.12),
            GUNMETAL,
        );
        skin(
            hull,
            &[[0.31, -0.65, 0.43, 0.096], [1.26, -0.52, 0.02, 0.058]],
            foil(0.77),
            paint,
        );
        skin(
            hull,
            &[[0.82, -0.60, 0.22, 0.084], [0.96, -0.58, 0.154, 0.08]],
            foil(0.77),
            BONE,
        );
        hull.tube(vec3(-0.17, 0.66, side * 1.21), 1., 0.154, GUNMETAL);
        hull.tube(vec3(-0.588, 0.66, side * 1.21), 0.12, 0.169, STEEL);
        hull.tube(vec3(-0.66, 0.66, side * 1.21), 0.045, 0.129, DARK);
        hull.tube(vec3(0.33, 0.66, side * 1.21), 0.05, 0.136, DARK);
        hull.tube(vec3(0.36, 0.66, side * 1.21), 0.025, 0.082, light);
        let z = side * 0.44;
        skin(
            hull,
            &[
                [-1.18, 0.94, 1.32, 0.196],
                [-0.41, 0.91, 1.51, 0.24],
                [0.11, 1.02, 1.42, 0.221],
            ],
            |v| v + Vec3::Z * z,
            GUNMETAL,
        );
        hull.tube(vec3(0.095, 1.219, z), 0.12, 0.219, STEEL);
        hull.tube(vec3(0.147, 1.219, z), 0.064, 0.18, DARK);
        hull.tube(vec3(0.172, 1.219, z), 0.053, 0.068, GUNMETAL);
        let pitch = Quat::from_rotation_z(0.24);
        let inlet = vec3(-0.783, 1.425, z);
        hull.plate(inlet, vec3(0.565, 0.05, 0.273), pitch, DARK);
        for i in -2..=2 {
            hull.plate(
                inlet + pitch * vec3(i as f32 * 0.104, 0.03, 0.),
                vec3(0.054, 0.041, 0.223),
                pitch,
                STEEL,
            );
        }
        hull.tube(vec3(-1.227, 1.13, z), 0.18, 0.17, STEEL);
        hull.tube(vec3(-1.30, 1.13, z), 0.068, 0.132, DARK);
        for x in [-0.70, 0.61] {
            hull.limb(
                vec3(x, 0.49, 0.30 * side),
                vec3(x, 0.061, 0.52 * side),
                0.093,
                0.078,
                STEEL,
            );
        }
        hull.tube(vec3(-0.027, 0.054, 0.52 * side), 1.91, 0.054, DARK);
        hull.limb(
            vec3(0.91, 0.055, 0.52 * side),
            vec3(1.16, 0.19, 0.52 * side),
            0.086,
            0.083,
            DARK,
        );
    }
    hull.collar(vec3(0., 1.335, 0.), 0.307, 0.18, GUNMETAL);
    hull.collar(vec3(0., 1.516, 0.), 0.167, 0.201, STEEL);
    hull.collar(vec3(0., 1.73, 0.), 0.093, 0.32, DARK);
    hull.collar(vec3(0., 1.662, 0.), 0.209, 0.084, GUNMETAL);
    hull.collar(vec3(0., 1.711, 0.), 0.195, 0.026, STEEL);
}

fn blades(rotor: &mut Hull) {
    rotor.collar(vec3(0., 1.90, 0.), 0.195, 0.13, GUNMETAL);
    rotor.collar(vec3(0., 1.99, 0.), 0.123, 0.063, STEEL);
    rotor.collar(vec3(0., 2.03, 0.), 0.072, 0.046, DARK);
    for arm in 0..4 {
        let yaw = Quat::from_rotation_y(arm as f32 * FRAC_PI_2);
        let blade = |v: Vec3| yaw * vec3(v.y, 1.91 + v.z + v.x * 0.033, v.x);
        rotor.plate(
            yaw * vec3(0., 1.92, 0.26),
            vec3(0.11, 0.083, 0.41),
            yaw,
            STEEL,
        );
        // Each pitch link joins the rotating grip to the swashplate.
        rotor.limb(
            yaw * vec3(0.07, 1.72, 0.161),
            yaw * vec3(0.05, 1.91, 0.36),
            0.04,
            0.041,
            STEEL,
        );
        rotor.collar(yaw * vec3(0., 1.924, 0.302), 0.081, 0.116, GUNMETAL);
        rotor.collar(yaw * vec3(0., 1.988, 0.302), 0.045, 0.03, STEEL);
        skin(
            rotor,
            &[
                [0.38, -0.081, 0.081, 0.027],
                [2.06, -0.085, 0.101, 0.022],
                [2.42, 0.016, 0.15, 0.017],
            ],
            blade,
            DARK,
        );
        skin(
            rotor,
            &[[2.26, -0.035, 0.136, 0.024], [2.36, -0.006, 0.15, 0.023]],
            blade,
            STEEL,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn points(mesh: &Mesh) -> impl Iterator<Item = Vec3> + '_ {
        mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap()
            .iter()
            .copied()
            .map(Vec3::from)
    }

    #[test]
    fn all_four_blades_sweep_the_same_disc_clear_of_the_tail() {
        let lift = parts(0, Kind::Lift, None);
        let rotor = lift.mount.unwrap();
        let disc = points(&rotor).map(|p| p.xz().length()).fold(0., f32::max);
        for axis in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
            let radius = points(&rotor)
                .filter(|p| p.dot(axis) > 0.9 * disc)
                .map(|p| p.xz().length())
                .fold(0., f32::max);
            assert!(
                radius > 2. && (radius - disc).abs() < 0.001,
                "{axis} {radius} vs {disc}"
            );
        }
        let clearance = points(&rotor)
            .filter(|p| p.xz().length() > 0.3)
            .map(|p| p.y)
            .fold(f32::INFINITY, f32::min);
        assert!(
            points(&lift.body)
                .filter(|p| p.xz().length() > 0.3 && p.xz().length() <= disc)
                .all(|p| p.y < clearance)
        );
    }

    #[test]
    fn jet_has_a_swept_planform_and_twin_exhausts_at_the_trail_origins() {
        let jet = parts(0, Kind::Jet, None).body;
        let length = points(&jet).map(|p| p.x).fold(f32::NEG_INFINITY, f32::max)
            - points(&jet).map(|p| p.x).fold(f32::INFINITY, f32::min);
        let span = points(&jet).map(|p| 2. * p.z.abs()).fold(0., f32::max);
        assert!(span < length && span > length * 0.6);
        for z in [-0.88, 0.88] {
            let origin = vec3(-1.95, 1.1, z);
            let lip: Vec<_> = points(&jet)
                .filter(|p| (p.x - origin.x).abs() < 0.001 && p.distance(origin) < 0.25)
                .collect();
            assert!(lip.len() >= 8);
            assert!((lip.iter().sum::<Vec3>() / lip.len() as f32).distance(origin) < 0.01);
            let mut tip = points(&jet)
                .filter(|p| p.z * z.signum() > 0.45 * span)
                .peekable();
            assert!(tip.peek().is_some() && tip.all(|p| p.x < 0.));
        }
    }
}

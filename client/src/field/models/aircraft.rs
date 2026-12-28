//! Airframes face +X. The rotor and ducted fans turn independently.
use super::*;

mod faction;
mod jet;
mod lift;
mod mission;

/// Rendering response only. The simulation remains responsible for the track,
/// speed and turn radius. Rotor rates stay below 12 blade passes/s at 24 fps.
pub(in crate::field) struct Flight {
    pub bank: f32,
    pub response: f32,
    pub hover: f32,
    pub rotor: f32,
    pub tilt: f32,
}

pub(in crate::field) fn flight(unit: &UnitType) -> Flight {
    let [bank, response, hover, rotor, tilt] = if !unit.can_fly() {
        [1., 10., 1., 0., 0.]
    } else {
        match unit.id.as_str() {
            "support_heli_heavy" => [0.44, 3.7, 0.39, 9.5, -0.046],
            "support_heli" => [0.61, 5.2, 0.58, 11., -0.072],
            "support_heli_small" => [0.94, 8., 0.94, 14.2, -0.099],
            "sdf_grav_lander" => [0.66, 5.4, 0.59, 11.6, -0.072],
            "vanguard_kestrel" => [0.79, 6.2, 0.77, 13.7, -0.096],
            "sdf_command_lift" => [0.8, 7.4, 0.5, 13., -0.1],
            "vanguard_command_lift" => [0.63, 5.7, 0.41, 11.9, -0.061],
            "vanguard_raven_aa" => [1.01, 9.3, 0.673, 14.6, -0.119],
            "vanguard_raven_dropship" => [0.69, 6., 0.68, 11.65, -0.083],
            "vanguard_raven_hunter" => [1.03, 8.4, 0.82, 12.3, -0.118],
            "sdf_falcon_gunship_rotary" => [1.1, 9., 0.78, 14.7, -0.142],
            "sdf_falcon_gunship_at" => [1.04, 8.9, 0.67, 13.7, -0.108],
            _ if unit.helicopter => [0.92, 8.25, 0.73, 13.2, -0.082],
            "vanguard_titan_bomber" => [0.47, 3.9, 0., 0., 0.035],
            "vanguard_titan_dropship" => [0.58, 5., 0., 0., 0.026],
            "sdf_skyfortress_bomber" => [0.54, 4.3, 0., 0., 0.03],
            "sdf_skyfortress_destroyer" => [0.67, 5.5, 0., 0., 0.021],
            "sdf_nova_fighter_strike" | "vanguard_talon_strike" => [0.82, 8., 0., 0., -0.019],
            "sdf_nova_fighter_bomber" => [0.73, 7., 0., 0., 0.015],
            s if s.ends_with("_ace") || s.contains("interceptor") => [1., 14., 0., 0., -0.006],
            _ => [1., 10., 0., 0., 0.],
        }
    };
    Flight {
        bank,
        response,
        hover,
        rotor,
        tilt,
    }
}

pub(super) fn build(kind: Kind, paint: u32, light: u32) -> Parts {
    airframe(kind, paint, light, None, false)
}

pub(super) fn refit(u: &UnitType, paint: u32, team_light: u32, vanguard: bool) -> Outfit {
    // Emitters belong to the airframe manufacturer. Reserve the team
    // light for the external identification lamps, independent of optics.
    let light = if vanguard { GOLD } else { MINT };
    let mut outfit = Outfit::new(airframe(classify(u), paint, light, Some(u), vanguard));
    mission::equip(&mut outfit, u, paint, light, vanguard, team_light);
    outfit
}

fn airframe(kind: Kind, paint: u32, light: u32, unit: Option<&UnitType>, vanguard: bool) -> Parts {
    let mut hull = Hull::default();
    let mount = match kind {
        Kind::Lift => {
            helicopter(&mut hull, paint, light, unit, vanguard);
            let mut rotor = Hull::default();
            blades(&mut rotor, unit, vanguard);
            rotor.0
        }
        Kind::Jet => {
            fighter(&mut hull, paint, light, unit);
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
    loft(
        hull,
        stations[0],
        pose,
        stations[1..].iter().map(|&s| (s, color)),
    );
}

fn loft(
    hull: &mut Hull,
    root: [f32; 4],
    pose: impl Fn(Vec3) -> Vec3,
    bands: impl ExactSizeIterator<Item = ([f32; 4], u32)>,
) {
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
    let mut last = section(root);
    let mut faces = std::collections::BTreeMap::<u32, Vec<_>>::new();
    let count = bands.len();
    for (n, (station, color)) in bands.enumerate() {
        let next = section(station);
        if n == 0 {
            faces
                .entry(color)
                .or_default()
                .extend((1..7).map(|i| [last[0], last[i + 1], last[i]]));
        }
        for i in 0..8 {
            let j = (i + 1) % 8;
            // Sky-facing canopy panels reflect more than the side glass.
            let finish = match (color, i) {
                (GLASS, 0) => 0x48859e,
                (GLASS, 1 | 7) => 0x275978,
                _ => color,
            };
            faces
                .entry(finish)
                .or_default()
                .extend([[last[i], last[j], next[j]], [last[i], next[j], next[i]]]);
        }
        last = next;
        if n + 1 == count {
            faces
                .entry(color)
                .or_default()
                .extend((1..7).map(|i| [last[0], last[i], last[i + 1]]));
        }
    }
    for (color, triangles) in faces {
        hull.facets(triangles, color);
    }
}

// Paint the stripe and tip in the skin instead of wrapping a second mesh
// around a tapered part. Adjacent strips share their cross sections.
fn striped(
    hull: &mut Hull,
    root: [f32; 4],
    tip: [f32; 4],
    pose: impl Fn(Vec3) -> Vec3,
    bands: &[(f32, u32)],
) {
    let section =
        |&(t, color): &(f32, u32)| (Vec4::from(root).lerp(tip.into(), t).to_array(), color);
    loft(hull, root, pose, bands.iter().map(section));
}

// Nine identical blades have nine equivalent rest poses. Gearing the tail
// to four blade pitches per main revolution keeps the wrap continuous and
// the on-screen blade frequency below the Nyquist limit at 24 fps.
pub(in crate::field) fn fans(kind: Kind, phase: f32) -> impl Iterator<Item = Transform> {
    let count = match kind {
        Kind::Scout => 2,
        Kind::Lift => 1,
        _ => 0,
    };
    (0..count).map(move |i| {
        let side = if i == 0 { -1. } else { 1. };
        if kind == Kind::Lift {
            Transform::from_xyz(-2.81, 1.27, 0.)
                .with_scale(Vec3::splat(0.334))
                .with_rotation(
                    Quat::from_rotation_x(FRAC_PI_2) * Quat::from_rotation_y(-4. * phase / 9.),
                )
        } else {
            Transform::from_xyz(-0.43, 0.759, 1.19 * side)
                .with_scale(Vec3::splat(0.513))
                .with_rotation(Quat::from_rotation_y(side * phase))
        }
    })
}

/// A rolled intake rim around an open throat. The stator carries the motor
/// below the pitched blades. Local Y is the fan axis, including on the tail.
pub(super) fn ducts(hull: &mut Hull, kind: Kind, paint: u32, beacon: u32) {
    for pose in fans(kind, 0.) {
        duct(hull, pose, paint, beacon);
    }
}

fn duct(hull: &mut Hull, pose: Transform, paint: u32, beacon: u32) {
    let rotation = pose.rotation;
    let radius = pose.scale.x;
    let place = |v: Vec3| pose.transform_point(v);
    let ring = |r, height| -> [Vec3; 16] {
        std::array::from_fn(|i| {
            let (s, c) = (i as f32 * FRAC_PI_2 / 4.).sin_cos();
            place(vec3(s * r, height, c * r))
        })
    };
    let mut edge = ring(0.69, -0.44);
    for (r, height, color) in [
        (0.82, -0.44, STEEL),
        (0.98, -0.24, GUNMETAL),
        (1., 0.18, paint),
        (0.965, 0.29, paint),
        (0.907, 0.38, GUNMETAL),
        (0.785, 0.38, STEEL),
        (0.718, 0.30, GUNMETAL),
        (0.69, -0.44, DARK),
    ] {
        let next = ring(r, height);
        hull.ring_band(&edge, &next, color);
        edge = next;
    }
    for (height, width, length, color) in [
        (0., 0.216, 0.58, GUNMETAL),
        (0.302, 0.175, 0.056, STEEL),
        (0.336, 0.107, 0.047, beacon),
    ] {
        hull.add(
            Cylinder::new(width * radius, length * radius)
                .mesh()
                .resolution(10)
                .build(),
            Transform::from_translation(place(Vec3::Y * height)).with_rotation(rotation),
            color,
        );
    }
    for i in 0..3 {
        let turn = Quat::from_rotation_y(i as f32 * std::f32::consts::TAU / 3.);
        hull.plate(
            place(turn * vec3(0.425, -0.20, 0.)),
            vec3(0.60, 0.11, 0.075) * radius,
            rotation * turn,
            GUNMETAL,
        );
    }
}

pub(in crate::field) fn impeller() -> Mesh {
    let mut hull = Hull::default();
    // Triangular sections give a sharp trailing edge on both sides.
    hull.facets(
        (0..9).flat_map(|i| {
            let turn = Quat::from_rotation_y(i as f32 * std::f32::consts::TAU / 9.);
            let [a, b, c, d, e, f] = [
                (0.185, 0.16, -0.051),
                (0.185, 0.058, 0.06),
                (0.185, 0.064, -0.039),
                (0.659, 0.205, 0.027),
                (0.644, 0.131, 0.192),
                (0.659, 0.164, 0.044),
            ]
            .map(|(x, y, z)| turn * vec3(x, y, z));
            [
                [a, b, e],
                [a, e, d],
                [b, c, f],
                [b, f, e],
                [c, a, d],
                [c, d, f],
                [d, e, f],
            ]
        }),
        STEEL,
    );
    hull.0.unwrap()
}

// Swept vanes on the dark inlet face. Build each as a single quad so
// the small compressor stages cost less than another ring of cylinders.
fn vanes(hull: &mut Hull, centre: Vec3, radius: f32) {
    let faces = (0..10).flat_map(|i| {
        let turn = Quat::from_rotation_x(std::f32::consts::TAU * i as f32 / 10.);
        let [a, b, c, d] = [(0.32, -0.06), (0.97, 0.04), (0.91, 0.33), (0.32, 0.02)]
            .map(|(y, z)| centre + turn * vec3(0., y, z) * radius);
        [[a, b, c], [a, c, d]]
    });
    hull.facets(faces, STEEL);
}

fn wing_store(hull: &mut Hull, side: f32) {
    let spine = vec3(-0.47, 0.754, 1.49 * side);
    // A narrow saddle beneath the wing carries a long, pale store. The
    // fin tips sit between the nacelle and the outer control surface.
    hull.plate(
        spine + vec3(-0.11, 0.188, 0.),
        vec3(0.58, 0.218, 0.088),
        Quat::from_rotation_z(-0.085),
        GUNMETAL,
    );
    hull.tube(spine, 1.30, 0.098, 0xc8d1cc);
    hull.tube(spine - Vec3::X * 0.65, 0.06, 0.105, DARK);
    hull.tube(spine + Vec3::X * 0.51, 0.095, 0.104, 0xe3a344);
    skin(
        hull,
        &[[0.63, -0.10, 0.10, 0.10], [0.90, -0.019, 0.019, 0.019]],
        |v| spine + v,
        GUNMETAL,
    );
    for quadrant in 0..4 {
        let bank = Quat::from_rotation_x((quadrant as f32 + 0.5) * FRAC_PI_2);
        skin(
            hull,
            &[[0.078, -0.65, -0.29, 0.018], [0.24, -0.74, -0.61, 0.011]],
            |v| spine + bank * v.yzx(),
            STEEL,
        );
    }
}

// Cut the leading-edge slat, recessed joint and recognition bands into the
// airfoil itself. Each section holds the trailing and leading edges, then
// the thickness. The separate flaperons hang on short hinges.
fn flaperon(hull: &mut Hull, side: f32, wing: jet::Wing) {
    let pose = |v: Vec3| vec3(v.y + wing.at(v.x), 1.06 + side * v.z, side * v.x);
    let root = vec4(1.04, -0.91, 0.246, 0.09);
    let tip = wing.tip();
    let reach = |z: f32| root.x + (z - root.x) * (wing.span - root.x) / (2.27 - root.x);
    let at = |span| root.lerp(tip, (span - root.x) / (tip.x - root.x));
    for (inner, outer, finish) in [(1.11, 1.62, GUNMETAL), (1.64, 2.208, STEEL)] {
        let section = |span| {
            let span = reach(span);
            let s = at(span);
            [span, -1.18 - 0.16 * (span - 1.1), s.y - 0.036, s.w * 0.73]
        };
        skin(
            hull,
            &[section(inner), section(outer)],
            |v| pose(v) + Vec3::Y * (v.y - at(v.x).y) * 0.113,
            finish,
        );
    }
}

fn wing(hull: &mut Hull, side: f32, paint: u32, light: u32, unit: Option<&UnitType>) {
    let wing = jet::wing(unit);
    let vanguard = unit.is_some_and(|u| u.id.starts_with("vanguard_"));
    if vanguard {
        faction::wing_arrow(hull, side, wing);
    }
    let stripe = if vanguard { paint } else { BONE };
    let pose = |v: Vec3| vec3(v.y + wing.at(v.x), 1.06 + side * v.z, side * v.x);
    let root = vec4(1.04, -0.91, 0.246, 0.09);
    let span = wing.span;
    let tip = wing.tip();
    let reach = |z: f32| root.x + (z - root.x) * (span - root.x) / (2.27 - root.x);
    let at = |span| root.lerp(tip, (span - root.x) / (tip.x - root.x));
    let profile = |s: Vec4| {
        [
            (0., 0.29),
            (0.06, 0.92),
            (0.76, 1.),
            (0.783, 0.80),
            (0.812, 0.91),
            (0.956, 0.50),
            (1., 0.),
            (0.76, -0.88),
            (0.12, -0.80),
            (0., -0.46),
        ]
        .map(|(t, h)| pose(vec3(s.x, s.y + t * (s.z - s.y), h * side * s.w)))
    };
    let mut last = profile(vec4(0.221, -1.41, 1.214, 0.102));
    let mut slot = Vec::new();
    let mut slat = Vec::new();
    for (station, color) in [
        (vec4(0.604, -1.21, 0.256, 0.098), paint),
        (root, paint),
        (at(reach(1.691)), paint),
        (at(reach(1.821)), stripe),
        (at(reach(1.912)), paint),
        (at(reach(2.042)), stripe),
        (at(reach(2.143)), paint),
        (tip, GUNMETAL),
    ] {
        let next = profile(station);
        let mut faces = Vec::new();
        for i in 0..last.len() {
            let j = (i + 1) % last.len();
            let mut band = [[last[i], next[j], last[j]], [last[i], next[i], next[j]]];
            if side < 0. {
                for triangle in &mut band {
                    triangle.swap(1, 2);
                }
            }
            match i {
                2 | 3 => slot.extend(band),
                4 | 5 => slat.extend(band),
                _ => faces.extend(band),
            }
        }
        hull.facets(faces, color);
        last = next;
    }
    hull.facets(slot, DARK);
    hull.facets(slat, STEEL);
    if unit.is_none() {
        flaperon(hull, side, wing);
    }
    for span in [1.226, 1.58, 1.707, 2.068] {
        let span = reach(span);
        let hinge = at(span);
        hull.panel(
            [hinge.y - 0.067 + wing.at(span), 1.022, side * span],
            [0.218, 0.063, 0.058],
            DARK,
        );
    }
    if unit.is_none() {
        wing_store(hull, side);
    }
    if vanguard {
        let q = wing.at(span);
        skin(
            hull,
            &[
                [-1.329, -0.048, 0.046, 0.059],
                [-1.084, -0.073, 0.071, 0.082],
                [-0.492, -0.014, 0.019, 0.018],
            ],
            |v| v + vec3(q, 1.06, side * (span + 0.105 * (v.x + 1.17))),
            paint,
        );
        hull.panel(
            [q - 0.525, 1.064, side * (span + 0.068)],
            [0.113, 0.052, 0.051],
            light,
        );
        return;
    }
    let rail = |v: Vec3| v + vec3(wing.at(span), 1.06, side * span);
    skin(
        hull,
        &[
            [-1.508, -0.038, 0.036, 0.035],
            [-1.23, -0.071, 0.072, 0.073],
            [-0.704, -0.073, 0.071, 0.07],
            [-0.52, -0.034, 0.03, 0.04],
        ],
        rail,
        GUNMETAL,
    );
    hull.panel(
        [-0.637 + wing.at(span), 1.064, (span + 0.049) * side],
        [0.12, 0.052, 0.042],
        light,
    );
}

// The swept lip stands proud of the compressor. Returning its inside wall
// to the fan face keeps the mouth visibly hollow even from a low angle.
fn intake(hull: &mut Hull, side: f32, paint: u32) {
    let origin = vec3(0., 1.07, side * 0.88);
    let section = |x, half, rake| {
        [
            (1., -0.48),
            (1., 0.48),
            (0.56, 1.),
            (-0.56, 1.),
            (-1., 0.48),
            (-1., -0.48),
            (-0.56, -1.),
            (0.56, -1.),
        ]
        .map(|(y, z)| origin + vec3(x + rake * (y - 0.5 * z * side), half * y, half * z))
    };
    let mut last = section(0.16, 0.276, 0.);
    for (x, half, rake, color) in [
        (0.503, 0.301, 0.095, paint),
        (0.607, 0.288, 0.095, STEEL),
        (0.618, 0.238, 0.095, GUNMETAL),
        (0.296, 0.217, 0., DARK),
    ] {
        let next = section(x, half, rake);
        hull.ring_band(&last, &next, color);
        last = next;
    }
    hull.facets((1..7).map(|i| [last[0], last[i], last[i + 1]]), DARK);
    vanes(hull, origin + Vec3::X * 0.307, 0.213);
    hull.tube(origin + Vec3::X * 0.324, 0.071, 0.071, GUNMETAL);
}

// Keep the inner edges of the movable stabilizers clear of the plumes.
fn tailplane(hull: &mut Hull, side: f32, extent: f32) {
    skin(
        hull,
        &[[1.06, -1.64, -1.09, 0.065], [extent, -2.39, -1.94, 0.03]],
        |v| vec3(v.y, 1.06 + side * v.z, side * v.x),
        STEEL,
    );
}

fn fighter(hull: &mut Hull, paint: u32, light: u32, unit: Option<&UnitType>) {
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
    if let Some(u) = unit {
        jet::profile(hull, u, paint, light);
        faction::spine(hull, u, paint, light);
    }
    if unit.is_some_and(|u| mission::span(u) > 3.) {
        // A wider bridge fits two crew stations. The forward observer looks
        // through a sloping glass panel below the main cockpit.
        skin(
            hull,
            &[
                [0.74, 0.72, 1.26, 0.495],
                [1.76, 0.77, 1.21, 0.446],
                [2.22, 0.818, 1.119, 0.323],
                [2.491, 0.902, 1.013, 0.172],
            ],
            |p| p,
            paint,
        );
        skin(
            hull,
            &[
                [0.516, 1.238, 1.374, 0.327],
                [0.983, 1.106, 1.68, 0.424],
                [1.442, 1.117, 1.637, 0.419],
                [1.872, 1.094, 1.17, 0.299],
            ],
            |p| p,
            GLASS,
        );
        skin(
            hull,
            &[[1.216, 1.13, 1.683, 0.448], [1.29, 1.147, 1.674, 0.442]],
            |p| p,
            STEEL,
        );
        hull.limb(
            vec3(1.442, 1.633, 0.),
            vec3(1.87, 1.166, 0.),
            0.055,
            0.057,
            GUNMETAL,
        );
        skin(
            hull,
            &[[2.197, 0.81, 1.123, 0.333], [2.372, 0.869, 1.044, 0.259]],
            |p| p,
            GLASS,
        );
        hull.panel([2.486, 0.948, 0.], [0.052, 0.085, 0.25], GUNMETAL);
        hull.panel([2.517, 0.95, 0.], [0.028, 0.047, 0.128], light);
    } else if let Some(u) = unit.filter(|u| u.id.starts_with("vanguard_")) {
        jet::flight_deck(hull, u, paint, light);
    } else {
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
                [0.685, 1.16, 1.50, 0.231],
                [0.918, 1.14, 1.565, 0.255],
                [1.18, 1.13, 1.548, 0.241],
                [1.39, 1.116, 1.469, 0.217],
                [1.78, 1.10, 1.16, 0.14],
            ],
            |v| v,
            GLASS,
        );
        skin(
            hull,
            &[[1.18, 1.13, 1.565, 0.251], [1.23, 1.13, 1.548, 0.247]],
            |v| v,
            DARK,
        );
    }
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
    if unit.is_none() {
        hull.collar(vec3(-0.43, 1.434, 0.), 0.118, 0.045, DARK);
        hull.collar(vec3(-0.43, 1.466, 0.), 0.078, 0.026, BONE);
    }
    for side in [-1., 1.] {
        let z = 0.88 * side;
        skin(
            hull,
            &[
                [0.426, 1.193, 1.345, 0.055],
                [0.93, 1.133, 1.25, 0.057],
                [1.686, 1.098, 1.164, 0.032],
            ],
            |v| v + Vec3::Z * side * (0.285 - v.x * 0.064),
            GUNMETAL,
        );
        for x in [-0.98, -0.649] {
            hull.plate(
                vec3(x, 1.329 + 0.085 * (x + 0.76), 0.377 * side),
                vec3(0.03, 0.043, 0.234),
                Quat::from_rotation_z(0.087),
                DARK,
            );
        }
        let hinge = Quat::from_rotation_z(0.087);
        let brake = vec3(-0.76, 1.294, 0.372 * side);
        hull.plate(brake, vec3(0.91, 0.063, 0.29), hinge, DARK);
        if unit.is_none() {
            hull.plate(
                brake + Vec3::Y * 0.032,
                vec3(0.815, 0.029, 0.213),
                hinge,
                STEEL,
            );
        }
        wing(hull, side, paint, light, unit);
        if unit.is_none() {
            tailplane(hull, side, 1.73);
        }
        if !unit.is_some_and(|u| u.id.starts_with("vanguard_")) {
            // The two canted stabilisers rise from the engine spines.
            let (height, cant) = match unit.map(|u| u.id.as_str()) {
                Some("sdf_nova_fighter_interceptor") => (0.786, 0.58),
                Some("sdf_nova_fighter_strike") => (0.856, 0.139),
                Some("sdf_nova_fighter_bomber") => (1.062, 0.207),
                Some("sdf_skyfortress_bomber") => (1.149, 0.091),
                Some("sdf_nova_aa_ace") => (1.091, 0.434),
                _ => (0.94, 0.34),
            };
            let tail = |v: Vec3| {
                vec3(
                    v.y,
                    1.27 + v.x * height + side * v.z * cant,
                    z + side * v.x * cant - v.z * height,
                )
            };
            striped(
                hull,
                [0., -1.65, -0.49, 0.072],
                [0.92, -1.94, -1.52, 0.025],
                tail,
                &[
                    (0.734, paint),
                    (0.853, BONE),
                    (0.922, paint),
                    (1., GUNMETAL),
                ],
            );
            skin(
                hull,
                &[[0.24, -1.73, -1.49, 0.067], [0.66, -1.86, -1.68, 0.049]],
                tail,
                GUNMETAL,
            );
            // Paired bars follow the taper and cant of the fin face.
            for bottom in [0.301, 0.466] {
                let [a, b, c, d] = [
                    (bottom, -1.095),
                    (bottom, -1.572),
                    (bottom + 0.084, -1.614),
                    (bottom + 0.084, -1.149),
                ]
                .map(|(y, x)| tail(vec3(y, x - 0.28 * y, -side * (0.079 - 0.047 * y / 0.92))));
                let mut face = [[a, b, c], [a, c, d]];
                if side > 0. {
                    for t in &mut face {
                        t.swap(1, 2);
                    }
                }
                hull.facets(face, BONE);
            }
        }
        // Exhaust lips meet the contrail origins in atmosphere::jet.
        let engine = |v: Vec3| v + Vec3::Z * z;
        skin(
            hull,
            &[
                [-1.63, 0.84, 1.36, 0.27],
                [-0.68, 0.78, 1.43, 0.31],
                [0.203, 0.79, 1.36, 0.28],
            ],
            engine,
            GUNMETAL,
        );
        for (x, length, radius, color) in [
            (-1.63, 0.14, 0.28, STEEL),
            (-1.80, 0.25, 0.238, DARK),
            (-1.90, 0.07, 0.22, STEEL),
            (-1.935, 0.03, 0.17, light),
        ] {
            if unit.is_some() && x < -1.81 {
                continue;
            }
            hull.tube(vec3(x, 1.1, z), length, radius, color);
        }
        intake(hull, side, paint);
        // Staggered petals break up the dark nozzle behind the ring.
        for i in 0..8 {
            let angle = Quat::from_rotation_x(i as f32 * FRAC_PI_2 * 0.5);
            hull.plate(
                vec3(-1.78, 1.1, z) + angle * Vec3::Y * 0.238,
                vec3(0.218, 0.043, 0.127),
                angle * Quat::from_rotation_z(0.124),
                GUNMETAL,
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
    }
}

fn sensor(hull: &mut Hull, light: u32) {
    hull.armour(
        vec3(1.506, 0.424, 0.),
        vec3(0.356, 0.319, 0.42),
        Quat::IDENTITY,
        0.079,
        DARK,
    );
    for (x, radius, depth, color) in [
        (1.685, 0.125, 0.075, STEEL),
        (1.725, 0.094, 0.032, GLASS),
        (1.743, 0.069, 0.023, light),
    ] {
        hull.tube(vec3(x, 0.426, 0.047), depth, radius, color);
    }
    hull.panel([1.687, 0.434, -0.106], [0.041, 0.086, 0.069], BONE);
}

fn helicopter(hull: &mut Hull, paint: u32, light: u32, unit: Option<&UnitType>, vanguard: bool) {
    // A raised tandem canopy leaves a stepped line from nose to mast.
    skin(
        hull,
        &[
            [-1.36, 0.69, 1.07, 0.24],
            [-0.76, 0.34, 1.30, 0.43],
            [0.31, 0.30, 1.182, 0.42],
            [1.18, 0.38, 0.91, 0.323],
            [1.555, 0.55, 0.801, 0.186],
        ],
        |v| v,
        paint,
    );
    if let Some(u) = unit {
        lift::profile(hull, u, paint, light, vanguard);
        faction::lift_engines(hull, u, vanguard, paint, light);
    }
    if !unit.is_some_and(|u| u.commander || mission::has_cabin(u) || u.id.starts_with("vanguard_"))
    {
        // Two roofs at different heights joined by the armoured windscreen
        // frame. The pilot in back can see over the forward gunner.
        skin(
            hull,
            &[
                [0.157, 1.013, 1.307, 0.314],
                [0.364, 0.939, 1.513, 0.365],
                [0.676, 0.904, 1.487, 0.361],
                [0.90, 0.86, 1.238, 0.329],
            ],
            |v| v,
            GLASS,
        );
        skin(
            hull,
            &[[0.638, 0.919, 1.509, 0.372], [0.689, 0.891, 1.504, 0.371]],
            |v| v,
            GUNMETAL,
        );
        skin(
            hull,
            &[[0.835, 0.853, 1.334, 0.356], [0.924, 0.837, 1.271, 0.35]],
            |v| v,
            paint,
        );
        skin(
            hull,
            &[
                [0.896, 0.844, 1.239, 0.33],
                [1.18, 0.786, 1.219, 0.319],
                [1.568, 0.739, 0.853, 0.20],
            ],
            |v| v,
            GLASS,
        );
        skin(
            hull,
            &[[1.132, 0.81, 1.239, 0.335], [1.18, 0.786, 1.236, 0.331]],
            |v| v,
            GUNMETAL,
        );
    }
    // Chin turret suspended on a swivel, with separate range and imaging optics.
    hull.collar(vec3(1.482, 0.536, 0.), 0.201, 0.134, GUNMETAL);
    if unit.is_none() {
        sensor(hull, light);
    }
    skin(
        hull,
        &[[1.525, 0.561, 0.834, 0.226], [1.693, 0.612, 0.766, 0.14]],
        |v| v,
        GUNMETAL,
    );
    hull.panel([1.687, 0.689, 0.], [0.037, 0.054, 0.214], light);
    // A ducted tail thruster sits behind the main blade sweep.
    skin(
        hull,
        &[
            [-2.55, 1.09, 1.30, 0.093],
            [-2.29, 0.95, 1.25, 0.14],
            [-1.08, 0.66, 1.11, 0.239],
        ],
        |v| v,
        paint,
    );
    skin(
        hull,
        &[[-2.529, 1.23, 1.31, 0.085], [-1.21, 1.07, 1.164, 0.165]],
        |v| v,
        GUNMETAL,
    );
    skin(
        hull,
        &[[-1.92, 0.835, 1.249, 0.188], [-1.81, 0.815, 1.231, 0.194]],
        |v| v,
        BONE,
    );
    if !vanguard {
        let fin = |v: Vec3| vec3(v.y, v.x, -v.z);
        striped(
            hull,
            [1.47, -3.02, -2.64, 0.083],
            [1.94, -3.17, -2.92, 0.042],
            fin,
            &[(0.54, paint), (0.74, BONE), (0.91, paint), (1., GUNMETAL)],
        );
    }
    ducts(hull, Kind::Lift, paint, DARK);
    for side in [-1., 1.] {
        let foil = |height| move |v: Vec3| vec3(v.y, height + side * v.z, side * v.x);
        if unit.is_some() {
            faction::stabiliser(hull, side, vanguard, paint, light);
        }
        if unit.is_none() {
            skin(
                hull,
                &[[0.04, -2.38, -1.85, 0.056], [0.78, -2.56, -2.28, 0.027]],
                foil(1.12),
                GUNMETAL,
            );
            striped(
                hull,
                [0.31, -0.65, 0.43, 0.096],
                [1.26, -0.52, 0.02, 0.058],
                foil(0.77),
                &[(0.526, paint), (0.67, BONE), (0.887, paint), (1., GUNMETAL)],
            );
        }
        if unit.is_none() {
            hull.armour(
                vec3(-0.186, 0.67, side * 1.203),
                vec3(0.474, 0.187, 0.174),
                Quat::IDENTITY,
                0.041,
                STEEL,
            );
            hull.tube(vec3(-0.17, 0.511, side * 1.21), 1., 0.154, GUNMETAL);
            hull.tube(vec3(-0.588, 0.511, side * 1.21), 0.12, 0.169, STEEL);
            hull.tube(vec3(-0.66, 0.511, side * 1.21), 0.045, 0.129, DARK);
            hull.tube(vec3(0.33, 0.511, side * 1.21), 0.05, 0.136, DARK);
            let pod = vec3(0.36, 0.511, side * 1.21);
            hull.tube(pod, 0.046, 0.036, light);
            let turn = |i| Quat::from_rotation_x(i as f32 * std::f32::consts::TAU / 6.);
            let caps = (0..6).flat_map(|i| {
                let centre = pod + turn(i) * Vec3::Y * 0.089;
                let edge = move |n| centre + turn(n) * Vec3::Y * 0.032;
                (1..5).map(move |n| [edge(0), edge(n), edge(n + 1)])
            });
            hull.facets(caps, STEEL);
            hull.tube(vec3(0.156, 0.511, side * 1.21), 0.071, 0.16, paint);
        }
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
        vanes(hull, vec3(0.184, 1.219, z), 0.18);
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
        for y in [1.065, 1.13, 1.195] {
            hull.plate(
                vec3(-1.334, y, z),
                vec3(0.052, 0.029, 0.226),
                Quat::from_rotation_z(0.39),
                GUNMETAL,
            );
        }
        if !unit.is_some_and(mission::has_cabin) {
            // Boarding steps span the skid struts, outboard of the cockpit.
            hull.panel(
                [-0.045, 0.238, 0.564 * side],
                [1.45, 0.062, 0.267],
                GUNMETAL,
            );
            hull.panel([-0.045, 0.248, 0.692 * side], [1.44, 0.052, 0.044], STEEL);
            for x in [-0.58, 0.49] {
                hull.panel([x, 0.274, 0.58 * side], [0.111, 0.024, 0.213], BONE);
            }
        }
        if !unit.is_some_and(|u| u.commander || mission::has_cabin(u)) {
            // Layered cheek plates below the tandem canopy.
            let cheek = |v: Vec3| v + Vec3::Z * side * (0.47 - 0.132 * v.x);
            skin(
                hull,
                &[
                    [0.275, 0.52, 1.01, 0.077],
                    [0.672, 0.528, 0.97, 0.079],
                    [1.311, 0.604, 0.824, 0.052],
                ],
                cheek,
                GUNMETAL,
            );
            skin(
                hull,
                &[
                    [0.34, 0.57, 0.956, 0.091],
                    [0.679, 0.561, 0.933, 0.097],
                    [1.245, 0.631, 0.81, 0.071],
                ],
                cheek,
                paint,
            );
            for x in [0.441, 0.54, 0.639] {
                hull.plate(
                    cheek(vec3(x, 0.757, side * 0.094)),
                    vec3(0.046, 0.185, 0.027),
                    Quat::from_rotation_z(-0.323),
                    GUNMETAL,
                );
            }
            hull.panel([0.942, 0.729, side * 0.429], [0.143, 0.044, 0.039], BONE);
        }
        // Heat shields over each engine follow the rake of the upper deck.
        skin(
            hull,
            &[
                [-1.087, 1.051, 1.246, 0.036],
                [-0.708, 1.026, 1.335, 0.055],
                [-0.16, 1.085, 1.303, 0.037],
            ],
            |v| v + Vec3::Z * side * 0.654,
            paint,
        );
        let heavy = unit.is_some_and(|u| u.id == "support_heli_heavy");
        let skid = if heavy { 0.791 } else { 0.52 };
        for x in [-0.70, 0.61] {
            hull.limb(
                vec3(x, 0.49, 0.30 * side),
                vec3(x, 0.061, skid * side),
                0.093,
                0.078,
                STEEL,
            );
        }
        hull.tube(vec3(-0.027, 0.054, skid * side), 1.91, 0.054, DARK);
        hull.limb(
            vec3(0.91, 0.055, skid * side),
            vec3(1.16, 0.19, skid * side),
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

fn blades(rotor: &mut Hull, unit: Option<&UnitType>, vanguard: bool) {
    rotor.collar(vec3(0., 1.90, 0.), 0.195, 0.13, GUNMETAL);
    rotor.collar(vec3(0., 1.99, 0.), 0.123, 0.063, STEEL);
    rotor.collar(vec3(0., 2.03, 0.), 0.072, 0.046, DARK);
    let count = unit.map_or(4, lift::rotors);
    let chord = if count <= 3 {
        1.3
    } else if count == 6 {
        0.862
    } else {
        1.
    };
    if unit.is_some_and(|u| u.id.ends_with("_aa")) {
        rotor.collar(vec3(0., 2.109, 0.), 0.081, 0.181, GUNMETAL);
        rotor.collar(vec3(0., 2.232, 0.), 0.27, 0.158, DARK);
        rotor.collar(vec3(0., 2.291, 0.), 0.281, 0.043, STEEL);
        rotor.collar(vec3(0., 2.329, 0.), 0.211, 0.052, GUNMETAL);
    }
    for arm in 0..count {
        let yaw = Quat::from_rotation_y(arm as f32 * std::f32::consts::TAU / count as f32);
        let blade = |v: Vec3| {
            yaw * vec3(
                v.y * chord
                    - if vanguard {
                        0.27 * (v.x - 1.25).max(0.)
                    } else {
                        0.
                    },
                1.91 + v.z + v.x * 0.033,
                v.x,
            )
        };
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
            if unit.is_some_and(|u| u.commander || mission::has_cabin(u)) {
                BONE
            } else {
                STEEL
            },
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
    fn outer_wings_identify_the_manufacturer_without_team_colour() {
        for unit in isle_rules::catalog::catalog()
            .units
            .iter()
            .filter(|u| u.can_fly() && !u.helicopter)
        {
            let wing = jet::wing(Some(unit));
            let leading = wing.tip().z + wing.at(wing.span);
            let forward = unit.id.starts_with("vanguard_");
            assert!(
                if forward {
                    leading > 0.4
                } else {
                    leading < 0.0
                },
                "{} tip reaches {leading}",
                unit.id
            );
        }
    }

    #[test]
    fn shared_lifts_have_faction_profiles_before_team_paint_and_cargo() {
        for u in isle_rules::catalog::catalog()
            .units
            .iter()
            .filter(|u| u.helicopter && u.supply_capacity > 0)
        {
            let tip = |vanguard| {
                let bare = airframe(Kind::Lift, LIVERY[0], AZURE, Some(u), vanguard);
                points(&bare.body)
                    .filter(|p| p.x < -1.62)
                    .map(|p| p.z.abs())
                    .fold(0., f32::max)
            };
            assert!(
                tip(true) > tip(false) + 0.20,
                "{} has an indistinct tail",
                u.id
            );
        }
    }

    #[test]
    fn vanguard_split_brakes_slide_outboard_while_sdf_uses_a_fixed_hinge() {
        let travel = |id| {
            let unit = isle_rules::catalog::catalog()
                .units
                .iter()
                .find(|u| u.id == id)
                .unwrap();
            let out = refit(unit, LIVERY[0], AZURE, unit.id.starts_with("vanguard_"));
            let action = Action {
                bank: 0.734,
                ..default()
            };
            out.details
                .iter()
                .filter(|d| d.tip.is_none() && points(&d.mesh).all(|p| p.z.abs() < 0.734))
                .map(|d| (d.motion)(&action).translation.z.abs())
                .fold(0., f32::max)
        };
        assert!(travel("sdf_nova_aa") < 0.005);
        assert!(travel("vanguard_talon_aa") > 0.082);
    }

    #[test]
    fn airframes_have_different_profiles_even_with_weapons_and_paint_stripped() {
        // Sample longitudinal sections to catch a repeated body with only
        // a new underwing loadout. Ignore individual rivets and paint.
        let mut shapes = std::collections::HashMap::new();
        for u in isle_rules::catalog::catalog()
            .units
            .iter()
            .filter(|u| u.can_fly())
        {
            let model = airframe(
                classify(u),
                LIVERY[0],
                AZURE,
                Some(u),
                u.id.starts_with("vanguard_"),
            );
            let mut shape = [[0u8; 3]; 32];
            for p in points(&model.body) {
                let bin = ((p.x * 5. + 16.) as usize).min(shape.len() - 1);
                let size = [p.z.abs(), p.y, 2. - p.y].map(|n| (n * 10.).round() as u8);
                for (outline, value) in shape[bin].iter_mut().zip(size) {
                    *outline = (*outline).max(value);
                }
            }
            let existing = shapes.insert(shape, &u.id);
            assert!(
                existing.is_none(),
                "{} shares its bare hull with {existing:?}",
                u.id
            );
        }
    }

    #[test]
    fn bombers_span_beyond_the_air_superiority_fighters() {
        let span = |id| {
            let u = isle_rules::catalog::catalog()
                .units
                .iter()
                .find(|u| u.id == id)
                .unwrap();
            let model = refit(u, LIVERY[0], AZURE, u.id.starts_with("vanguard_")).parts;
            points(&model.body).map(|p| p.z.abs()).fold(0., f32::max)
        };
        for (heavy, fighter) in [
            ("sdf_skyfortress_bomber", "sdf_nova_aa"),
            ("vanguard_titan_bomber", "vanguard_talon_aa"),
        ] {
            assert!(span(heavy) > 1.3 * span(fighter), "{heavy}");
        }
    }

    #[test]
    fn every_aircraft_has_a_distinct_outline_or_loadout_and_live_stations() {
        let mut assemblies = std::collections::HashMap::new();
        for u in isle_rules::catalog::catalog()
            .units
            .iter()
            .filter(|u| u.can_fly())
        {
            let out = refit(u, LIVERY[0], AZURE, u.id.starts_with("vanguard_"));
            for (slot, w) in u.weapons.iter().enumerate() {
                let stations: Vec<_> = out
                    .details
                    .iter()
                    .filter(|d| d.slot == slot && d.tip.is_some())
                    .collect();
                assert!(stations.len() >= w.count as usize, "{} {}", u.id, w.id);
                for (i, part) in stations.iter().enumerate() {
                    let at_rest = (part.motion)(&Action::default());
                    let firing = (part.motion)(&Action {
                        index: i,
                        age: 0.06,
                        kick: 0.6,
                        ..default()
                    });
                    assert_ne!(at_rest, firing, "{} {}", u.id, w.id);
                    assert!(stations[..i].iter().all(|other| other.tip != part.tip));
                }
            }
            if mission::has_cabin(u) {
                let open = Action {
                    land: 1.,
                    ..default()
                };
                assert_eq!(
                    out.details
                        .iter()
                        .filter(|d| d.tip.is_none() && (d.motion)(&open).translation.x < -0.5)
                        .count(),
                    2,
                    "{}",
                    u.id
                );
            }
            if u.weapons.is_empty() {
                assert!(out.details.iter().all(|d| d.tip.is_none()));
            }
            let mesh = out.assembled();
            let mut signature = points(&mesh)
                .map(|p| {
                    assert!(p.is_finite() && p.y >= -0.001, "{}: {p}", u.id);
                    p.to_array().map(|v| (v * 1000.).round() as i32)
                })
                .collect::<Vec<_>>();
            signature.sort_unstable();
            let previous = assemblies.insert(signature, &u.id);
            assert!(previous.is_none(), "{} duplicates {previous:?}", u.id);
        }
    }

    #[test]
    fn active_rail_and_remaining_ammunition_determine_visible_stores() {
        let units = &isle_rules::catalog::catalog().units;
        for (id, slot) in [
            ("sdf_skyfortress_destroyer", 1),
            ("vanguard_titan_bomber", 0),
            ("sdf_nova_aa", 0),
            ("vanguard_raven_aa", 0),
        ] {
            let u = units.iter().find(|u| u.id == id).unwrap();
            let out = refit(u, LIVERY[0], AZURE, u.id.starts_with("vanguard_"));
            let rails: Vec<_> = out
                .details
                .iter()
                .filter(|d| d.slot == slot && d.tip.is_some())
                .collect();
            let ammo = u.weapons[slot].ammo;
            for left in 0..ammo {
                let a = Action {
                    index: (ammo - left - 1) as usize % rails.len(),
                    load: left as f32 / ammo as f32,
                    ..default()
                };
                let visible = rails
                    .iter()
                    .filter(|d| (d.motion)(&a).scale != Vec3::ZERO)
                    .count();
                assert_eq!(visible, rails.len().min(left as usize), "{id} {left}");
                let next = &rails[(a.index + 1) % rails.len()];
                assert_eq!((next.motion)(&a).scale != Vec3::ZERO, left > 0);
            }
        }
    }

    #[test]
    fn firing_a_port_mount_does_not_recoil_the_opposite_mount() {
        let units = &isle_rules::catalog::catalog().units;
        for (id, slot) in [
            ("sdf_falcon_gunship_rotary", 0),
            ("sdf_nova_fighter_asf", 0),
            ("vanguard_star_fighter", 1),
            ("vanguard_titan_dropship", 2),
        ] {
            let u = units.iter().find(|u| u.id == id).unwrap();
            let out = refit(u, LIVERY[0], AZURE, u.id.starts_with("vanguard_"));
            let mounts: Vec<_> = out
                .details
                .iter()
                .filter(|d| d.slot == slot && d.tip.is_some())
                .collect();
            let a = Action {
                index: 0,
                age: 0.08,
                kick: 0.64,
                ..default()
            };
            assert_ne!((mounts[0].motion)(&a), Transform::IDENTITY, "{id}");
            assert_eq!((mounts[1].motion)(&a), Transform::IDENTITY, "{id}");
        }
    }

    #[test]
    fn ailerons_deflect_in_opposite_directions_on_every_wing_plan() {
        for u in isle_rules::catalog::catalog()
            .units
            .iter()
            .filter(|u| u.can_fly() && !u.helicopter)
        {
            let out = refit(u, LIVERY[0], AZURE, u.id.starts_with("vanguard_"));
            let mut rise = [0f32; 2];
            for part in out.details.iter().filter(|p| p.tip.is_none()) {
                let pose = (part.motion)(&Action {
                    bank: 0.65,
                    ..default()
                });
                for p in points(&part.mesh).filter(|p| p.z.abs() > 0.80 * mission::span(u)) {
                    let delta = pose.transform_point(p).y - p.y;
                    let h = &mut rise[usize::from(p.z > 0.)];
                    if delta.abs() > h.abs() {
                        *h = delta;
                    }
                }
            }
            assert!(rise[0] * rise[1] < -0.001, "{} {rise:?}", u.id);
        }
    }

    #[test]
    fn cargo_drawers_extend_on_service_and_empty_in_order() {
        for u in isle_rules::catalog::catalog()
            .units
            .iter()
            .filter(|u| u.helicopter && u.supply_capacity > 0)
        {
            let out = refit(u, LIVERY[0], AZURE, u.id.starts_with("vanguard_"));
            let drawers: Vec<_> = out
                .details
                .iter()
                .filter(|d| {
                    (d.motion)(&Action {
                        load: 0.,
                        ..default()
                    })
                    .scale
                        == Vec3::ZERO
                })
                .collect();
            assert!(!drawers.is_empty());
            for (i, d) in drawers.iter().take(drawers.len() / 2).enumerate() {
                let pose = (d.motion)(&Action {
                    service: 1.,
                    ..default()
                });
                assert!(pose.translation.z.abs() > 0.1, "{}", u.id);
                let closed = (d.motion)(&Action {
                    load: (2 * i) as f32 / drawers.len() as f32,
                    ..default()
                });
                assert_eq!(closed.scale, Vec3::ZERO);
            }
        }
    }

    #[test]
    fn heavy_bombers_open_both_leaves_of_the_active_cradle() {
        for id in ["vanguard_titan_bomber", "sdf_skyfortress_bomber"] {
            let u = isle_rules::catalog::catalog()
                .units
                .iter()
                .find(|u| u.id == id)
                .unwrap();
            let out = refit(u, LIVERY[0], AZURE, u.id.starts_with("vanguard_"));
            for index in [0, 1] {
                let a = Action {
                    index,
                    age: 0.19,
                    ..default()
                };
                let moving = out
                    .details
                    .iter()
                    .filter(|d| d.tip.is_none() && (d.motion)(&a).rotation.x.abs() > 0.35)
                    .count();
                assert_eq!(moving, 2, "{id} {index}");
            }
        }
    }

    #[test]
    fn heavy_aircraft_bank_and_settle_more_slowly() {
        let units = &isle_rules::catalog::catalog().units;
        let response = |id| flight(units.iter().find(|u| u.id == id).unwrap());
        for (big, small) in [
            ("support_heli_heavy", "support_heli_small"),
            ("vanguard_titan_bomber", "vanguard_talon_interceptor"),
            ("sdf_skyfortress_bomber", "sdf_nova_aa"),
        ] {
            let (heavy, light) = (response(big), response(small));
            assert!(heavy.bank < light.bank && heavy.response < light.response);
        }
        for u in units.iter().filter(|u| u.helicopter) {
            let frequency = flight(u).rotor * lift::rotors(u) as f32 / std::f32::consts::TAU;
            assert!((5. ..12.).contains(&frequency), "{} {frequency}", u.id);
        }
    }

    #[test]
    fn selected_store_clears_its_rail_while_the_adjacent_round_stays_mounted() {
        let units = &isle_rules::catalog::catalog().units;
        for (id, slot) in [
            ("sdf_skyfortress_destroyer", 1),
            ("vanguard_titan_bomber", 0),
        ] {
            let u = units.iter().find(|u| u.id == id).unwrap();
            let out = refit(u, LIVERY[0], AZURE, u.id.starts_with("vanguard_"));
            let visible = |a: Action| {
                out.details
                    .iter()
                    .filter(|d| {
                        d.slot == slot && d.tip.is_some() && (d.motion)(&a).scale != Vec3::ZERO
                    })
                    .count()
            };
            let stores = u.weapons[slot].count as usize;
            assert_eq!(visible(Action::default()), stores);
            assert_eq!(
                visible(Action {
                    age: 0.04,
                    index: 1,
                    ..default()
                }),
                stores - 1
            );
            assert_eq!(
                visible(Action {
                    load: 0.,
                    ..default()
                }),
                0
            );
        }
    }

    // Project along the airflow to catch hidden backing plates as well as
    // intersecting exterior skins. Check both open and covered samples.
    fn covered(mesh: &Mesh, p: Vec3, axis: Vec3) -> bool {
        mesh.triangles().unwrap().any(|f| {
            let [a, b, c] = f.vertices.map(|v| v - p);
            let signs = [a.cross(b), b.cross(c), c.cross(a)].map(|v| v.dot(axis));
            signs.iter().all(|&s| s > 0.) || signs.iter().all(|&s| s < 0.)
        })
    }

    #[test]
    fn ducted_fans_leave_open_air_between_the_blades() {
        for (kind, hub, axis, radius) in [
            (Kind::Scout, vec3(-0.43, 0.76, 1.19), Vec3::Y, 0.26),
            (Kind::Scout, vec3(-0.43, 0.76, -1.19), Vec3::Y, 0.26),
            (Kind::Lift, vec3(-2.81, 1.27, 0.), Vec3::Z, 0.17),
        ] {
            let mesh = preview(0, kind, 1);
            let open = (0..64)
                .filter(|&i| {
                    let angle = (i as f32 + 0.2) * FRAC_PI_2 / 16.;
                    let p = hub + Quat::from_axis_angle(axis, angle) * Vec3::X * radius;
                    !covered(&mesh, p, axis)
                })
                .count();
            assert!(
                (12..54).contains(&open),
                "{kind:?} at {hub} has {open}/64 open"
            );
        }
    }

    #[test]
    fn wing_slats_follow_the_same_upper_surface_on_both_sides() {
        let jet = parts(0, Kind::Jet, None).body;
        let contour = |side| {
            let mut outline: Vec<_> = points(&jet)
                .filter(|p| p.z * side > 1.8)
                .map(|p| (p.x, p.y, p.z * side))
                .collect();
            outline.sort_unstable_by(|a, b| a.partial_cmp(b).unwrap());
            outline.dedup();
            outline
        };
        assert!(contour(1.) == contour(-1.));
    }

    #[test]
    fn wing_roots_stop_behind_the_compressor_faces() {
        let jet = parts(0, Kind::Jet, None).body;
        for z in [-0.88, 0.88] {
            let centre = vec2(1.07, z);
            assert!(
                points(&jet)
                    .filter(|p| (0.32..0.65).contains(&p.x))
                    .all(|p| !(0.10..0.201).contains(&p.yz().distance(centre)))
            );
        }
    }

    #[test]
    fn jet_has_an_open_hinge_slot_on_each_wing() {
        let mesh = parts(0, Kind::Jet, None).body;
        for side in [-1., 1.] {
            let wing = |x| covered(&mesh, vec3(x, 0., side * 1.855), Vec3::Y);
            assert!(wing(-1.25) && wing(-0.8));
            assert!((82..124).any(|i| !wing(-0.01 * i as f32)));
        }
    }

    #[test]
    fn both_stores_hang_below_the_wings_clear_of_the_engines() {
        let jet = parts(0, Kind::Jet, None).body;
        for side in [-1., 1.] {
            let stores: Vec<_> = points(&jet)
                .filter(|p| p.y < 0.9 && p.z * side > 1.2)
                .collect();
            assert!(stores.iter().any(|p| p.x > 0.2));
            assert!(stores.iter().any(|p| p.x < -1.));
            assert!(stores.iter().all(|p| p.z.abs() < 1.8 && p.y > 0.5));
        }
    }

    #[test]
    fn both_skids_rest_flat_with_clearance_beneath_the_footboards() {
        let lift = parts(0, Kind::Lift, None).body;
        for side in [-1., 1.] {
            let gear = || points(&lift).filter(|p| p.y < 0.3 && p.z * side > 0.48);
            assert!(gear().any(|p| p.y.abs() < 0.001 && p.x > 0.9));
            assert!(gear().any(|p| p.y.abs() < 0.001 && p.x < -0.9));
            assert!(gear().any(|p| p.z.abs() > 0.66));
            assert!(gear().filter(|p| p.z.abs() > 0.58).all(|p| p.y > 0.14));
        }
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
            assert!(
                points(&jet)
                    .filter(|p| p.x < origin.x - 0.001)
                    .all(|p| (p.yz() - origin.yz()).length() > 0.22),
                "tailplane crosses the exhaust at {z}"
            );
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

#[test]
fn turning_fans_stay_in_their_ducts_and_wrap_on_a_blade_pitch() {
    for kind in [Kind::Lift, Kind::Scout] {
        let pose = |phase| fans(kind, phase).collect::<Vec<_>>();
        let start = pose(0.);
        assert_eq!(start.len(), if kind == Kind::Scout { 2 } else { 1 });
        for ((a, b), c) in start
            .into_iter()
            .zip(pose(0.31))
            .zip(pose(std::f32::consts::TAU))
        {
            assert_eq!(a.translation, b.translation);
            assert!((a.rotation * Vec3::Y - b.rotation * Vec3::Y).length() < 1e-5);
            assert!((a.rotation * Vec3::X - b.rotation * Vec3::X).length() > 0.1);
            assert!((0..9).any(|i| {
                let turn = Quat::from_rotation_y(i as f32 * std::f32::consts::TAU / 9.);
                (a.rotation * turn * Vec3::X - c.rotation * Vec3::X).length() < 1e-5
            }));
        }
    }
}

#[test]
fn canopy_roof_and_shoulders_share_the_glazing_finish() {
    for rgb in [0x48859e, 0x275978] {
        assert_eq!(finish_index(rgb), finish_index(GLASS));
    }
}

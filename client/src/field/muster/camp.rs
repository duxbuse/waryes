//! One static setting per livery, with reusable bay and landing markings.
use super::super::marks::{Base, Marks};
use crate::hud::armoury::muster::{LANES, Mark, ROWS};
use bevy::{
    asset::RenderAssetUsages,
    mesh::{PrimitiveTopology, VertexAttributeValues},
    prelude::*,
};

const STEEL: Vec3 = vec3(0.055, 0.072, 0.089);
const CANVAS: Vec3 = vec3(0.174, 0.191, 0.086);
const OCHRE: Vec3 = vec3(1., 0.43, 0.038);
const CHALK: Vec3 = vec3(0.85, 0.79, 0.61);
const EARTH: Vec3 = vec3(0.25, 0.146, 0.069);
const CONCRETE: Vec3 = vec3(0.167, 0.159, 0.131);

pub(super) fn build(faction: usize) -> Mesh {
    ground_mesh(|yard| {
        apron(yard);
        perimeter(yard, faction);
    })
}

/// Centre on the assigned bay and scale X and Z by its width and depth.
/// Keep the category paint below the seams and the helicopter pad.
pub(super) fn marker(rgb: u32, mark: Mark) -> Mesh {
    let color = crate::hud::color(rgb).to_linear();
    // Strong sunlight and tone mapping wash out pastel surface paint.
    let linear = vec3(color.red, color.green, color.blue);
    let tint = linear * linear * 0.8;
    ground_mesh(|m| {
        let floor = Vec3::Y * 0.003;
        let paint = Base::flat(Vec3::Y * 0.006, 1.);
        if mark == Mark::Parked {
            slab(m, floor, 0.96, 0.96, (CONCRETE * 0.78).lerp(tint, 0.19));
            slab(m, paint.at(0., 0.44), 0.94, 0.074, tint);
            for side in [-1., 1.] {
                slab(m, paint.at(side * 0.445, 0.336), 0.05, 0.14, tint);
            }
        } else {
            // Leave a dark centre for the HUD's category label.
            let ink = if mark == Mark::Open { tint } else { tint * 0.3 };
            slab(m, floor, 0.96, 0.96, vec3(0.005, 0.009, 0.014) + ink * 0.01);
            for side in [-0.445, 0.445] {
                for dash in -2..=2 {
                    let offset = dash as f32 * 0.18;
                    slab(m, paint.at(offset, side), 0.13, 0.04, ink);
                    slab(m, paint.at(side, offset), 0.04, 0.13, ink);
                }
            }
        }
    })
}

/// Set the pad back from the category stripe and below the skids at y=0.025.
pub(super) fn pad() -> Mesh {
    ground_mesh(|m| {
        let surface = Base::flat(vec3(0., 0.013, -0.04), 1.);
        surface.arc(m, 0.445, 0.445, 0.0..1., vec3(0.054, 0.058, 0.056));
        let paint = Base::flat(vec3(0., 0.019, -0.04), 1.);
        paint.arc(m, 0.42, 0.034, 0.0..1., OCHRE);
        // Bias the H toward the camera so the elevated fuselage leaves
        // both legs visible even at the small inspector scale.
        for side in [-1., 1.] {
            slab(m, paint.at(side * 0.167, 0.082), 0.067, 0.486, CHALK);
        }
        slab(m, paint.at(0., 0.082), 0.267, 0.072, CHALK);
    })
}

fn ground_mesh(draw: impl FnOnce(&mut Marks)) -> Mesh {
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    );
    let mut yard = Marks::begin(&mut mesh);
    // Flat stripes are in the ground plane, irrespective of camera pose.
    yard.eye = Vec3::Y;
    draw(&mut yard);
    yard.finish(&mut mesh);
    mesh.compute_normals();
    // Keep the field finish, with a coarser grain for the concrete. Only
    // vehicle paint gets chipped edges, so clear the overlay's alpha mask.
    let points = mesh
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap();
    let uv: Vec<_> = points
        .iter()
        .map(|&[x, y, z]| [x * 0.22, (z + y) * 0.22])
        .collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, vec![[0., 1.]; mesh.count_vertices()]);
    let VertexAttributeValues::Float32x4(colors) =
        mesh.attribute_mut(Mesh::ATTRIBUTE_COLOR).unwrap()
    else {
        unreachable!()
    };
    for rgba in colors {
        rgba[3] = 0.;
    }
    mesh
}

fn slab(m: &mut Marks, p: Vec3, width: f32, length: f32, color: Vec3) {
    let x = Vec3::X * (width * 0.5);
    let z = Vec3::Z * (length * 0.5);
    m.quad(p - x + z, p + x + z, p + x - z, p - x - z, color);
}

fn block(m: &mut Marks, p: Vec3, size: Vec3, color: Vec3) {
    let half = size * 0.5;
    let up = Vec3::Y * size.y;
    let corners =
        [(-1., 1.), (1., 1.), (1., -1.), (-1., -1.)].map(|(x, z)| p + vec3(x, -1., z) * half);
    for i in 0..4 {
        let (a, b) = (corners[i], corners[(i + 1) % 4]);
        m.quad(a, b, b + up, a + up, color * 0.85);
    }
    slab(m, p + up * 0.5, size.x, size.z, color);
}

// All three roads extend beyond the camera edges to the staging points.
// The central road carries two-way arrows, the service lanes just a faint
// centre line. Direction markers stay outside every parking bay.
fn road(m: &mut Marks, z: f32, main: bool) {
    let asphalt = if main {
        vec3(0.061, 0.060, 0.056)
    } else {
        vec3(0.118, 0.116, 0.104)
    };
    slab(m, vec3(0., 0.005, z), 52., 3., asphalt);
    for side in [-1., 1.] {
        let edge = vec3(0., 0.01, z + side * 1.39);
        slab(m, edge, 52., 0.084, OCHRE * if main { 1. } else { 0.65 });
        if main {
            for x in [-16., 4.] {
                let tip = vec3(x * side, 0.012, z + side * 0.7);
                m.line(tip - 1.55 * side * Vec3::X, tip, 0.14, CHALK);
                for dz in [-0.26, 0.26] {
                    m.line(tip, tip + vec3(-0.46 * side, 0., dz), 0.14, CHALK);
                }
            }
        }
    }
    let stripe = CHALK * if main { 1. } else { 0.48 };
    for i in -12..=12 {
        slab(m, vec3(i as f32 * 2., 0.01, z), 1., 0.09, stripe);
    }
}

fn apron(m: &mut Marks) {
    slab(m, vec3(0., -0.08, 0.), 52., 50., EARTH);
    slab(m, vec3(0., -0.04, -0.75), 40.6, 32., STEEL);
    // The concrete has ordinary expansion joints, with no baked-in pad
    // count or fixed aircraft positions. Alternate the slab shades slightly.
    for i in 0..8 {
        let x = -17.5 + i as f32 * 5.;
        for (j, (z, depth)) in ROWS.into_iter().enumerate() {
            for offset in [-0.25, 0.25] {
                let tone = 0.94 + ((i * 7 + j * 11) % 5) as f32 * 0.03 + offset * 0.08;
                slab(
                    m,
                    vec3(x, 0., z + depth * offset),
                    4.96,
                    depth * 0.5 - 0.04,
                    CONCRETE * tone,
                );
            }
        }
    }
    for (z, depth) in [ROWS[1], ROWS[3]] {
        slab(m, vec3(0., 0.008, z + 0.5 * depth), 40., 0.079, OCHRE);
    }
    for lane in LANES {
        road(m, lane, lane == LANES[1]);
    }
    // Open the southern gate onto a short strip of access road.
    slab(
        m,
        vec3(0., -0.03, 21.25),
        5.45,
        7.1,
        vec3(0.171, 0.139, 0.096),
    );
    for side in [-1., 1.] {
        let kerb = vec3(side * 2.5, 0., 18.15);
        for i in 0..4 {
            let end = kerb + Vec3::Z * (i as f32 * 0.53);
            m.line(end, end + vec3(-0.77 * side, 0., 0.37), 0.19, OCHRE);
        }
    }
}

fn perimeter(m: &mut Marks, faction: usize) {
    let paint = [vec3(0.034, 0.39, 0.305), vec3(0.814, 0.402, 0.064)][faction];
    // Low earth-filled barriers leave the front rank visible. Break the
    // wall at the road and gate, with a sand cap on each basket.
    for side in [-1., 1.] {
        for i in 0..14 {
            let x = side * (3.125 + i as f32 * 1.25);
            for z in [18.33, -16.79] {
                let center = vec3(x, 0.27, z);
                block(m, center, vec3(1.21, 0.7, 0.85), vec3(0.42, 0.293, 0.16));
                slab(m, center + 0.36 * Vec3::Y, 1.08, 0.71, EARTH);
            }
        }
        for (z, depth) in ROWS {
            let span = depth / 4.;
            for i in 0..4 {
                let p = vec3(side * 20.58, 0.45, z + (i as f32 - 1.5) * span);
                block(m, p, vec3(0.92, 1.06, span - 0.04), vec3(0.40, 0.28, 0.152));
                slab(m, p + Vec3::Y * 0.54, 0.79, span - 0.16, EARTH);
            }
        }
        for (x, shade) in [(2.5, 1.02), (12.5, 0.71), (17.5, 0.87)] {
            shelter(m, x * side, paint, CANVAS * shade);
        }
        for (z, color) in [
            (-13.7, STEEL),
            (-6.16, CANVAS),
            (-1.93, vec3(0.78, 0.156, 0.034)),
            (7., STEEL),
            (10.95, CANVAS),
        ] {
            let p = vec3(side * 22.02, 0.61, z);
            block(m, p, vec3(1.54, 1.38, 3.75), color);
            for j in -4..=4 {
                slab(
                    m,
                    p + vec3(0., 0.704, j as f32 * 0.39),
                    1.42,
                    0.104,
                    color * 0.53,
                );
            }
            for edge in [-1., 1.] {
                slab(
                    m,
                    p + vec3(edge * 0.718, 0.72, 0.),
                    0.075,
                    3.71,
                    CHALK * 0.65,
                );
            }
        }
        // Floodlights on the shoulders, flags flanking the supply road.
        for z in [-3.65, 13.98] {
            let p = vec3(side * 20.78, 0., z);
            block(m, p + Vec3::Y * 1.85, vec3(0.092, 3.7, 0.092), STEEL);
            block(m, p + Vec3::Y * 3.73, vec3(1.28, 0.47, 0.42), STEEL);
            for panel in [-0.28, 0.28] {
                block(
                    m,
                    p + vec3(panel, 3.73, 0.225),
                    vec3(0.46, 0.31, 0.04),
                    CHALK,
                );
            }
        }
        for z in [-12.4, 8.85] {
            let p = vec3(side * 20.32, 0., z);
            block(m, p + Vec3::Y * 1.74, vec3(0.079, 3.48, 0.079), STEEL);
            block(
                m,
                p + vec3(side * 0.89, 2.72, 0.),
                vec3(1.77, 1.24, 0.073),
                paint,
            );
            for stripe in [0.73, 1.13] {
                block(
                    m,
                    p + vec3(side * stripe, 2.72, 0.052),
                    vec3(0.167, 0.83, 0.032),
                    CHALK,
                );
            }
        }
        for x in [3.3, 4.64, 14.8, 16.14] {
            let p = vec3(side * x, 0.42, 19.44);
            block(m, p, vec3(1.26, 0.97, 1.), CANVAS);
            for band in [-0.38, 0.38] {
                block(m, p + Vec3::X * band, vec3(0.092, 1.01, 1.04), STEEL);
            }
        }
        for (x, z, h) in [
            (7.18, -18.56, 3.64),
            (8.89, -18.3, 2.67),
            (21.86, -18., 4.8),
            (23.63, 0.6, 3.15),
            (23.56, 13.53, 3.41),
            // Keep the near treeline below the close inspection angle.
            (19.74, 19.23, 2.24),
            (10.44, 19.77, 2.08),
            (8.37, 21., 2.30),
        ] {
            let drift = if side < 0. {
                0.
            } else {
                (x * 2.0_f32).sin() * 0.53
            };
            pine(m, vec3(side * x, 0., z + drift), h);
        }
    }
    for (x, z, h) in [
        (-23.76, -6.5, 3.24),
        (23.69, 9.1, 3.39),
        (22.46, 19., 2.24),
        (-12.38, 19.31, 2.24),
        (-11.57, 19.93, 1.69),
        (6.63, 19.35, 1.98),
        (17.92, 19.35, 2.27),
        (-5.4, -18.36, 2.12),
    ] {
        pine(m, vec3(x, 0., z), h);
    }
}

fn shelter(m: &mut Marks, x: f32, paint: Vec3, canvas: Vec3) {
    let p = vec3(x, 0., -19.24);
    block(m, p + 0.625 * Vec3::Y, vec3(3.94, 1.41, 3.34), canvas);
    let ridge = p + Vec3::Y * 1.93;
    let half = Vec3::X * 2.13;
    for side in [-1., 1.] {
        let edge = ridge + vec3(0., -0.63, side * 1.91);
        let w = half * side;
        m.quad(edge - w, edge + w, ridge + w, ridge - w, canvas * 1.17);
        // Tension straps run from the ridge to the front stakes.
        let x = 1.65 * side;
        let seam = vec3(x, 0.015, 0.);
        let stake = p + vec3(x, 1.33, 1.94);
        let strap = Vec3::X * 0.045;
        m.quad(
            stake - strap,
            stake + strap,
            ridge + seam + strap,
            ridge + seam - strap,
            canvas * 0.43,
        );
        block(m, stake - Vec3::Y * 0.67, vec3(0.065, 1.35, 0.065), STEEL);
        block(
            m,
            p + vec3(side * 1.31, 0.73, 1.682),
            vec3(0.72, 0.43, 0.036),
            CHALK * 0.8,
        );
    }
    block(
        m,
        p + vec3(0., 0.54, 1.69),
        vec3(1.36, 1.15, 0.064),
        STEEL * 0.45,
    );
    let awning = p + vec3(0., 1.21, 2.48);
    let anchor = p + vec3(0., 1.48, 1.68);
    let flap = Vec3::X * 0.93;
    m.quad(
        awning - flap,
        awning + flap,
        anchor + flap,
        anchor - flap,
        canvas * 0.87,
    );
    block(m, awning - Vec3::Y * 0.08, vec3(1.86, 0.18, 0.06), paint);
}

fn pine(m: &mut Marks, p: Vec3, height: f32) {
    block(
        m,
        p + Vec3::Y * (height * 0.16),
        vec3(0.21, height * 0.38, 0.21),
        EARTH * 0.45,
    );
    for i in 0..3 {
        let base = p + Vec3::Y * ((0.18 + i as f32 * 0.19) * height);
        let radius = (0.33 - i as f32 * 0.06) * height;
        let tip = base + Vec3::Y * (0.45 * height);
        let point = |j: usize| {
            let (s, c) = (std::f32::consts::TAU * (j % 7) as f32 / 7. + i as f32).sin_cos();
            base + vec3(c, 0., -s) * radius
        };
        for j in 0..7 {
            m.tri(
                point(j),
                point(j + 1),
                tip,
                vec3(0.065, 0.14, 0.072) * (0.74 + 0.19 * i as f32),
            );
        }
    }
}

#[test]
fn landing_markings_fit_one_bay_below_the_skids() {
    let mesh = pad();
    let mut bounds = Rect::EMPTY;
    for point in super::preview::positions(&mesh) {
        bounds = bounds.union_point(point.xz());
        assert!((0.01..0.025).contains(&point.y));
    }
    assert!(bounds.size().cmpgt(Vec2::splat(0.88)).all());
    assert!(bounds.min.cmpgt(Vec2::splat(-0.5)).all());
    assert!(bounds.max.cmplt(Vec2::splat(0.5)).all());
}

#[test]
fn scenery_covers_the_view_and_keeps_every_parking_row_clear() {
    let mesh = build(0);
    let positions = mesh
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap();
    for side in [-1., 1.] {
        for end in [-1., 1.] {
            assert!(
                positions
                    .iter()
                    .any(|p| p[0] * side >= 23.1 && p[2] * end >= 20.4 && p[1] <= 0.)
            );
        }
    }
    let north = ROWS[0].0 - ROWS[0].1 * 0.5;
    let south = LANES[2] + 1.5;
    for &[x, y, z] in positions {
        if y <= 0.025 {
            continue;
        }
        assert!(x.abs() >= 20. || !(north..south).contains(&z));
        assert!(x.abs() >= 2.5 || z < south, "south gate at {x}, {z}");
        assert!(
            LANES.iter().all(|&lane| (lane - z).abs() >= 1.5),
            "entrance obstructed at {x}, {z}"
        );
    }
}

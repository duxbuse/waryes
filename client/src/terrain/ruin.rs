use super::Batch;
use bevy::prelude::*;

const ASH: u32 = 0x74737c;
const EDGE: u32 = 0x9b9390;
const IRON: u32 = 0x333039;

fn lancet(mesh: &mut Batch, sill: Vec3, outward: Vec3, width: f32, color: u32) {
    let side = Vec3::Y.cross(outward) * width * 0.5;
    let spring = sill + Vec3::Y * width * 2.1;
    let apex = spring + Vec3::Y * width;
    mesh.quad(
        sill - side,
        sill + side,
        spring + side,
        spring - side,
        color,
    );
    mesh.tri(spring - side, spring + side, apex, color);
}

pub(super) fn tower(stone: &mut Batch, embers: &mut Batch, origin: Vec3, scale: f32) {
    let start = stone.points.len();
    let lights = embers.points.len();
    let v = Vec3::new;
    let axis = v(-0.75, 0., -0.25);
    let at = |y| axis + Vec3::Y * y;

    // Surviving belfry and four stepped, capped buttresses.
    stone.block(at(0.), v(3.22, 1.2, 3.22), IRON);
    stone.block(at(2.55), v(2.6, 4.1, 2.6), ASH);
    stone.block(at(2.16), v(2.83, 0.17, 2.83), EDGE);
    for x in [-1., 1.] {
        for z in [-1., 1.] {
            let foot = axis + v(x, 0., z) * 1.28;
            stone.block(foot + Vec3::Y, v(0.67, 2.6, 0.67), 0x595460);
            stone.block(foot + v(0., 3.46, 0.), v(0.44, 2.4, 0.44), 0x848185);
            stone.block(foot + v(0., 4.72, 0.), v(0.58, 0.19, 0.58), EDGE);
            stone.taper(foot + v(0., 4.8, 0.), 0.38, 0., 1.07, 4, IRON);
        }
    }
    for normal in [Vec3::Z, Vec3::NEG_X, Vec3::X, Vec3::NEG_Z] {
        for offset in [-0.47, 0.47] {
            let base = at(2.47) + normal * 1.31 + Vec3::Y.cross(normal) * offset;
            lancet(stone, base, normal, 0.61, 0x1d1a23);
            // Narrow panes with stone tracery under the main arch.
            for row in 0..4 {
                for col in -1i32..=1 {
                    if row == 3 && col != 0 {
                        continue;
                    }
                    let sill = base
                        + normal * 0.02
                        + Vec3::Y * (0.07 + 0.41 * row as f32)
                        + Vec3::Y.cross(normal) * col as f32 * 0.17;
                    lancet(embers, sill, normal, 0.12, 0xff8b2a);
                }
            }
        }
    }
    stone.block(at(4.58), v(2.96, 0.24, 2.96), 0x565361);
    stone.block(at(4.76), v(3.03, 0.14, 3.03), EDGE);
    stone.taper(at(4.83), 1.72, 1.15, 0.55, 8, 0x39394a);
    stone.taper(at(5.38), 1.22, 0.52, 1.62, 8, 0x272835);
    stone.taper(at(7.), 0.57, 0., 1.55, 8, 0x373847);

    // Recessed door and a flight of worn steps.
    lancet(stone, v(-0.75, 0.5, 1.08), Vec3::Z, 0.75, 0x211f28);
    for i in 0..4 {
        let step = i as f32;
        stone.block(
            v(-0.75, 0.15 - step * 0.13, 1.46 + step * 0.29),
            v(1.43, 0.83, 0.31),
            ASH,
        );
    }

    // The gallery roof has fallen in. Brick courses descend towards the breach.
    for (i, courses) in [8, 7, 5, 3, 4].into_iter().enumerate() {
        for row in 0..courses {
            let x = 0.82 + i as f32 * 0.45 + (row % 2) as f32 * 0.08;
            let p = v(x, row as f32 * 0.38, -1.35);
            let tone = [ASH, 0x56545a, EDGE, 0x656373][(row + i) % 4];
            stone.block(p, v(0.447, 0.375, 0.55), tone);
        }
    }
    for (x, z, h) in [
        (2.6, -0.7, 1.25),
        (2.6, -0.14, 0.69),
        (2.45, 1.2, 0.52),
        (1.5, 1.3, 0.38),
        (1.15, 1.95, 0.36),
        (2.08, 2.1, 0.22),
        (-2.61, 1.62, 0.44),
    ] {
        stone.taper(v(x, -0.22, z), 0.39, 0.29, h + 0.22, 5, ASH);
    }

    // Torn standard billowing out of the broken wing.
    stone.block(v(1.49, 4.43, 0.37), v(2.13, 0.1, 0.1), IRON);
    let hem = [1.3, 2., 1.45, 2.56, 1.54];
    let fold = [0., 0.16, 0.08, 0.27, 0.06];
    let cloth = |i: usize, y: f32| {
        let drop = 4.4 - y;
        v(
            0.8 + 0.4 * i as f32 + drop * 0.11,
            y,
            0.38 + drop * (0.48 + fold[i]),
        )
    };
    let shades = [0x8c1e28, 0xb33331, 0x9c2521, 0xc44534];
    for (i, color) in shades.into_iter().enumerate() {
        stone.quad(
            cloth(i, hem[i]),
            cloth(i + 1, hem[i + 1]),
            cloth(i + 1, 4.4),
            cloth(i, 4.4),
            color,
        );
    }
    for vertices in [&mut stone.points[start..], &mut embers.points[lights..]] {
        for vertex in vertices {
            *vertex = (origin + Vec3::from(*vertex) * scale).to_array();
        }
    }
}

#[test]
fn scaled_tower_stays_inside_the_clearing() {
    let (mut stone, mut embers) = (Batch::default(), Batch::default());
    let origin = vec3(14., 3., -12.);
    tower(&mut stone, &mut embers, origin, 0.75);
    assert!(!embers.points.is_empty());
    assert!(stone.points.iter().any(|p| p[1] > origin.y + 5.6));
    for &p in stone.points.iter().chain(&embers.points) {
        let local = (Vec3::from(p) - origin) / 0.75;
        assert!(local.x.abs() <= 3. && local.z.abs() <= 2.6);
    }
}

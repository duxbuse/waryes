//! Cut grain on the dry terraces above the pumping stations.
use super::*;
use maps::districts::Field;

impl Board {
    pub(in crate::terrain) fn basin_harvest(&self, land: &mut Batch, plot: &Field) {
        let seed = pattern((plot.bounds[0] * self.scale).round().as_ivec2());
        // The dark tramlines are already painted on the parcel. Leave
        // space at each end for the baler to turn across the headland.
        let rows = plot.rows.max(1);
        for i in 0..rows {
            let key = pattern(ivec2(seed as i32, i as i32));
            let u = (i as f32 + 0.5) / rows as f32;
            let a = plot.at(u, 0.06 + 0.07 * byte(key, 0));
            let b = plot.at(u, 0.94 - 0.05 * byte(key, 1));
            let along = (b - a).normalize();
            let straw = mix(0xaf773c, 0xe2bc6c, byte(key, 2));
            if key % 3 != 1 && a.distance(b) * METRES > 9. {
                // Two lashings over a low compressed stack.
                let p = a.lerp(b, 0.08 + 0.84 * byte(key, 3));
                let centre = point(p, self.surface(p)) * METRES + Vec3::Y * 0.49;
                let axis = point(along, 0.);
                industry::beam(
                    land,
                    centre - axis * 1.19,
                    centre + axis * 1.19,
                    1.48,
                    1.08,
                    straw,
                );
                if self.close_detail {
                    for d in [-0.62, 0.62] {
                        let band = centre + axis * d;
                        industry::beam(
                            land,
                            band - axis * 0.064,
                            band + axis * 0.064,
                            1.52,
                            1.12,
                            0x785333,
                        );
                    }
                }
            }
            if !self.close_detail {
                continue;
            }

            // Loose straw catches along the rows in short overlapping
            // bundles. Leave much thinner stubble where the baler passed.
            let count = (a.distance(b) * METRES / 6.).ceil() as i32;
            let cross = along.perp() / METRES;
            for j in 0..count {
                let h = pattern(ivec2(key as i32, j + 81));
                let loose = byte(h, 0) < 0.27 + 0.31 * byte(seed, 2);
                let centre =
                    a.lerp(b, (j as f32 + 0.5) / count as f32) + cross * (byte(h, 1) - 0.5);
                for tuft in 0..6 {
                    let k = pattern(ivec2(h as i32, tuft));
                    let p = centre
                        + (along / METRES) * (byte(k, 0) - 0.5) * 5.
                        + cross * (byte(k, 1) - 0.5) * 3.5;
                    self.sedge(land, p, k);
                }
                if !loose {
                    continue;
                }
                for stem in 0..15 {
                    let k = pattern(ivec2(h as i32, stem + 23));
                    let p = centre
                        + along * ((byte(k, 0) - 0.5) * 4.3 / METRES)
                        + cross * (byte(k, 1) - 0.5) * 1.2;
                    let base = point(p, self.surface(p) + 0.095 / METRES);
                    let dir = along.rotate(Vec2::from_angle((byte(k, 2) - 0.5) * 0.84));
                    let arm = point(dir, 0.) * ((0.24 + byte(k, 3) * 0.39) / METRES);
                    let w = point(dir.perp(), 0.) * (0.117 / METRES);
                    let tip = base + arm + Vec3::Y * (0.17 / METRES);
                    land.gradient(
                        base - arm - w,
                        base - arm + w,
                        tip + w,
                        tip - w,
                        tint(straw, 0.64),
                        tint(straw, 0.87 + 0.23 * byte(k, 2)),
                    );
                }
            }
        }
    }
}

#[test]
fn straw_follows_the_stubble_in_short_tufts() {
    let mut board = Board::new(2);
    board.close_detail = true;
    let mut land = Batch::default();
    let field = Field {
        crop: Settlement::Grain,
        index: 4,
        track: None,
        rows: 5,
        width: 180.,
        shade: 1.,
        bounds: [Vec2::ZERO, Vec2::Y, Vec2::ONE, Vec2::X].map(|p| vec2(-23., 15.) + p * 0.4),
    };
    board.basin_harvest(&mut land, &field);
    for &[a, b, c] in land.points.as_chunks::<3>().0 {
        for (u, v) in [(a, b), (b, c), (c, a)] {
            let distance = Vec3::from(u).distance(Vec3::from(v)) * METRES;
            assert!(distance < 3., "long straw streak of {distance}m");
        }
    }
}

#[test]
fn pumps_grain_fields_have_low_stubble_on_both_sides_of_the_fence() {
    let mut board = Board::new(2);
    board.close_detail = true;
    let mut geo = Geometry::default();
    board.farm_detail(&mut geo, ivec2(-12, 7));
    let mut patches = [0; 2];
    for (&[x, y, z], colour) in geo.land.points.iter().zip(&geo.land.colors) {
        let p = vec2(x, z);
        let delta = p * METRES - vec2(-4615., 3096.);
        if delta.length() < 52. && colour[3] > 11. && colour[3] < 12. {
            assert!((y - board.surface(p)) * METRES < 1.);
            patches[usize::from(delta.y > 12.)] += 1;
        }
    }
    assert!(patches.iter().all(|n| *n > 25), "{patches:?}");
}

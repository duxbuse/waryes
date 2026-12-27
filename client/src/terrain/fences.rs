//! Decorative field boundaries. Only the terrain mesh receives these
//! timbers, so a rail never changes the path or cover of a unit.
use super::*;
use woods::{byte, pattern};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Fence {
    SplitRail,
    Braced,
    Paddock,
}

impl Board {
    pub(super) fn fence(
        &self,
        land: &mut Batch,
        [a, b]: [Vec2; 2],
        style: Fence,
        seed: u32,
        gate: Option<Vec2>,
    ) {
        let u = self.scale.recip();
        // (height, lateral offset) in survey metres. The split rails
        // sit on opposite faces of the posts. Dairy boards share one face.
        let (spacing, wood, rails) = match style {
            Fence::SplitRail => (5.8, 0xb5946b, &[(0.78, 0.23), (1.65, -0.23)][..]),
            Fence::Braced => (5.2, 0xb37f50, &[(0.68, 0.23), (1.72, -0.23)][..]),
            Fence::Paddock => (
                5.6,
                0xc6bda0,
                &[(0.62, -0.2), (1.17, -0.2), (1.72, -0.2)][..],
            ),
        };
        let length = a.distance(b);
        let count = (length / (spacing * u)).round() as i32;
        if count < 1 {
            return;
        }
        let along = (b - a) / length;
        let side = point(along.perp(), 0.) * u;
        let up = Vec3::Y * u;
        let face = if along.x < 0. { -side } else { side };
        let top_rail = rails[rails.len() - 1];
        let at = |i: i32| {
            let p = a.lerp(b, i as f32 / count as f32);
            point(p, self.surface(p))
        };
        // Test the full length of each bay so neither a rail nor a post
        // can straddle the entrance, even on an oblique edge.
        let bay = length / count as f32;
        let open = |i: i32| {
            i < 0
                || i >= count
                || gate.is_some_and(|g| {
                    let start = i as f32 * bay;
                    let t = (g - a).dot(along).clamp(start, start + bay);
                    (a + along * t).distance(g) < 7.5 * u
                })
        };
        let field = tint(wood, 0.94 + 0.14 * byte(pattern(ivec2(seed as i32, 17)), 1));
        // Distant boards become narrow highlights well before the posts
        // are individually visible. Match the timber to the verge there.
        let field = if self.close_detail {
            field
        } else {
            mix(field, 0x645d49, 0.8)
        };
        let start = land.colors.len();
        let mut p = at(0);
        let mut gap = true;
        for i in 0..=count {
            let next_gap = open(i);
            let key = pattern(ivec2(seed as i32, i));
            let end = gap != next_gap;
            if !gap || !next_gap {
                let start = land.points.len();
                let half = if end { 0.32 } else { 0.245 };
                let h = 2.04 + byte(key, 0) * 0.17 + if end { 0.16 } else { 0. };
                let top = p + up * h;
                let paint = tint(field, 0.76 + 0.21 * byte(key, 1));
                let offset = point(along, 0.) * (half * u);
                let [a, b, c, d] = [
                    top - offset + side * half,
                    top + offset + side * half,
                    top + offset - side * half,
                    top - offset - side * half,
                ];
                land.quad(
                    a,
                    b,
                    c,
                    d,
                    tint(paint, if self.close_detail { 1.22 } else { 1.04 }),
                );
                if self.close_detail {
                    let down = up * (h - 0.04);
                    for (l, r) in [(a, b), (b, c), (c, d), (d, a)] {
                        land.gradient(l - down, r - down, r, l, tint(paint, 0.48), paint);
                    }
                }
                land.root(start, p.xz());
            }
            if i == count {
                break;
            }
            let q = at(i + 1);
            if !next_gap {
                let start = land.points.len();
                let colour = tint(field, 0.90 + 0.18 * byte(key, 2));
                let mut timber = |(h1, x1), (h2, x2), width: f32, depth: f32, paint| {
                    let a = p + up * h1 + face * x1;
                    let b = q + up * h2 + face * x2;
                    let w = side * (0.5 * width);
                    land.gradient(
                        a + w,
                        b + w,
                        b - w,
                        a - w,
                        tint(paint, 1.24),
                        tint(paint, 1.08),
                    );
                    if self.close_detail {
                        let h = up * depth;
                        land.quad(a + w - h, b + w - h, b + w, a + w, paint);
                        land.quad(b - w - h, a - w - h, a - w, b - w, paint);
                    }
                };
                // The far mesh only needs the top board and post caps.
                timber(top_rail, top_rail, 0.27, 0.24, colour);
                if self.close_detail {
                    for &rail in &rails[..rails.len() - 1] {
                        timber(rail, rail, 0.21, 0.21, tint(colour, 0.88));
                    }
                    if gap || open(i + 1) || (style == Fence::Braced && i % 4 == 0) {
                        let (from, to) = if gap || i % 8 == 0 {
                            (top_rail, rails[0])
                        } else {
                            (rails[0], top_rail)
                        };
                        timber(from, to, 0.18, 0.18, tint(colour, 0.95));
                    }
                }
                land.root(start, (p + q).xz() * 0.5);
            }
            p = q;
            gap = next_gap;
        }
        // The wind shader retires the entire fence past the pixel limit.
        for c in &mut land.colors[start..] {
            c[3] = 9.;
        }
    }
}

#[test]
fn distant_paddock_caps_do_not_flash_white() {
    let b = Board::new(1);
    let mut land = Batch::default();
    b.fence(
        &mut land,
        [Vec2::ZERO, Vec2::Y * 0.5],
        Fence::Paddock,
        11,
        None,
    );
    assert!(!land.colors.is_empty());
    assert!(
        land.colors
            .iter()
            .all(|c| c[0] < 0.43 && c[1] < 0.43 && c[3] == 9.)
    );
}

//! Small parcels between a settlement's street ends and the first full fields.
use super::*;

impl Board {
    // Work the middle of each plot harder than its margins. Vary the width
    // of the uncut lip with the terrain and blend to the actual ground below.
    pub(super) fn fringe_soil(&self, land: &mut Batch, bounds: [Vec2; 4], colour: u32) {
        let centre = bounds[0].midpoint(bounds[2]);
        let middle = bounds.map(|p| {
            let key = woods::pattern((p * self.scale).round().as_ivec2());
            p.lerp(centre, 0.12 + woods::byte(key, 0) * 0.22)
        });
        let start = land.points.len();
        self.drape_surface(middle, VERGE_LIFT, |[a, b, c]| land.tri(a, b, c, colour));
        land.pasture(start);
        self.soil_rim(land, bounds, middle, VERGE_LIFT, |_| colour);
    }

    pub(super) fn orchard_floor(&self, land: &mut Batch, plot: &Field, paint: u32) {
        // Allow a few metres of rough sward around the trees. Keep the
        // surveyed field boundary and the fence on the same line.
        let inset = |p: Vec2, q: Vec2| (q - p) * (6. / (self.scale * p.distance(q))).min(0.12);
        let middle = std::array::from_fn(|i| {
            let p = plot.bounds[i];
            p + inset(p, plot.bounds[(i + 1) % 4]) + inset(p, plot.bounds[(i + 3) % 4])
        });
        self.crop(land, middle, 0.10, paint);
        self.soil_rim(land, plot.bounds, middle, 0.10, |p| {
            self.hillshade(p, self.surface(p), paint)
        });
    }

    fn soil_rim(
        &self,
        land: &mut Batch,
        bounds: [Vec2; 4],
        middle: [Vec2; 4],
        lift: f32,
        colour: impl Fn(Vec2) -> u32,
    ) {
        let start = land.points.len();
        for i in 0..4 {
            let j = (i + 1) % 4;
            let [a, b, c, d] = [bounds[i], bounds[j], middle[j], middle[i]];
            let outer = (b - a).normalize().perp();
            let inner = (c - d).normalize().perp();
            self.drape_surface([a, b, c, d], lift, |tri| {
                let ink = tri.map(|v| {
                    let p = v.xz();
                    let l = (p - a).dot(outer).abs();
                    let r = (p - d).dot(inner).abs();
                    mix(self.rim_colour(p), colour(p), l / (l + r).max(0.00001))
                });
                land.colored_tri(tri[0], tri[1], tri[2], ink);
            });
        }
        land.pasture(start);
    }

    // Fade from the cultivated centre of the row to the surrounding turf.
    // The two shoulders stop short of the ends where the plough lifts.
    pub(super) fn orchard_furrow(
        &self,
        land: &mut Batch,
        [a, b, c, d]: [Vec2; 4],
        grass: u32,
        soil: u32,
    ) {
        let start = land.points.len();
        let first = a.midpoint(d);
        let last = b.midpoint(c);
        let inset = (5. / (first.distance(last) * self.scale)).min(0.18);
        let centre = (last - first).normalize().perp();
        for (left, right) in [(a, b), (d, c)] {
            let outer = left.lerp(right, inset);
            let inner = right.lerp(left, inset);
            let edge = (inner - outer).normalize().perp();
            self.drape_surface([first, last, inner, outer], 0.17, |tri| {
                let colors = tri.map(|v| {
                    let p = v.xz();
                    let l = (p - first).dot(centre).abs();
                    let r = (p - outer).dot(edge).abs();
                    self.hillshade(
                        p,
                        self.surface(p),
                        mix(soil, grass, l / (l + r).max(0.00001)),
                    )
                });
                land.colored_tri(tri[0], tri[1], tri[2], colors);
            });
        }
        land.crop(start);
    }

    // The cart stops beside the feed, leaving the end of the pen clear.
    // Local coordinates follow the frontage even at an angled field end.
    pub(super) fn stockyard(&self, land: &mut Batch, [a, b, c, d]: [Vec2; 4], seed: usize) {
        let u = self.scale.recip();
        let at = |x: f32, z: f32| a.lerp(b, z).lerp(d.lerp(c, z), x);
        let gate = 0.28 + 0.09 * (seed % 6) as f32;
        let winter = self.id == 3;
        let lateral = (d - a).normalize();
        let key = woods::pattern((a * self.scale).round().as_ivec2());
        let stop = if gate < 0.5 { 0.41 } else { 0.59 };
        let turn = 0.39 + 0.26 * woods::byte(key, 0);
        let track = [at(gate, 0.), at(gate, turn * 0.46), at(stop, turn)];
        // Continue the gravel through the gate with the same local
        // finish. Rut edges soften where the wheels leave the packed lane.
        let start = land.points.len();
        for (i, &[p, q]) in track.array_windows().enumerate() {
            for side in [-1., 1.] {
                let edge = lateral * (side * u);
                let end = if i == 0 {
                    q
                } else {
                    q.lerp(p, 0.11 + 0.08 * side)
                };
                let w = if i == 0 { 1. } else { 0.32 };
                let base = land.points.len();
                self.drape(
                    land,
                    [
                        p + edge,
                        p + edge * 3.,
                        end + edge * (2. + w),
                        end + edge * (2. - w),
                    ],
                    0.223,
                    if winter { 0x72808a } else { 0x917856 },
                );
                if i != 0 {
                    for (v, c) in land.points[base..].iter().zip(&mut land.colors[base..]) {
                        c[3] =
                            blend((Vec3::from(*v).xz().distance(end) - u * 2.) / end.distance(p));
                    }
                }
            }
        }
        land.gravel(start, self.id);
        let far = 0.86 + 0.08 * woods::byte(key, 2);
        let posts = [at(0.07, 0.12), at(0.06, far), at(0.91, far), at(0.94, 0.12)];
        for (i, &line) in posts.array_windows().enumerate() {
            if i == 1 || key % 3 == i as u32 {
                self.fence(land, line, Fence::Paddock, key, None);
                if winter {
                    // Dark timber braces and the lee of the snowy fence
                    // stay visible when its individual rails are too thin.
                    let [l, r] = line;
                    let edge = (r - l).normalize().perp() * u;
                    let start = land.points.len();
                    self.drape(
                        land,
                        [l - edge, l + edge, r + edge, r - edge],
                        0.15,
                        0x627681,
                    );
                    land.pasture(start);
                    let bays = (l.distance(r) / (16. * u)).ceil() as usize;
                    for j in 0..=bays {
                        let p = l.lerp(r, j as f32 / bays as f32);
                        land.block(
                            point(p, self.surface(p) + 1.2 * u),
                            vec3(1.1, 3.3, 1.1) * u,
                            0x614733,
                        );
                    }
                }
            }
        }
        // Drifts and thorn scrub accumulate in pockets against the back rail.
        let width = b.distance(c) * self.scale;
        let left = key & 1 == 0;
        for i in 0..(width / 11.).clamp(2., 6.) as i32 {
            let k = woods::pattern(ivec2(key as i32, i));
            let t = 0.15 + (i as f32 * 0.67 + woods::byte(k, 2) * 0.3) * 10. / width;
            let p = at(
                if left { t } else { 1. - t },
                far - 0.08 - 0.05 * woods::byte(k, 3),
            );
            let r = (2. + 2.1 * woods::byte(k, 1)) * u;
            if winter && k & 1 == 0 {
                land.taper(
                    point(p, self.surface(p)),
                    r * 1.23,
                    r * 0.39,
                    r * 0.59,
                    8,
                    0xc5d5dc,
                );
            } else {
                self.windbreak(land, p, r * 1.22, k as usize % 2);
            }
        }
        // Round bales, a covered silage stack or a water trough. Keep the
        // wider side of the bend for storage, away from the open gate.
        let side = if gate < 0.5 { 0.71 } else { 0.29 };
        let p = at(side, turn);
        let size = |x, y, z| {
            if lateral.x.abs() > 0.5 {
                vec3(x, y, z) * u
            } else {
                vec3(z, y, x) * u
            }
        };
        let base = |p| point(p, self.surface(p));
        let up = Vec3::Y * u;
        // Low, open hay shelters beside the winter tracks. Align the roof
        // with the paddock, with a little exposed tin below the snow line.
        if winter && width.min(a.distance(d) / u) > 56. && a.distance(b) > 38. * u {
            if key.is_multiple_of(3) {
                let at = |x: f32, z: f32| p + (lateral * x + lateral.perp() * z) * u;
                for x in [-10.6, 10.6] {
                    for z in [-4.2, 4.2] {
                        land.block(base(at(x, z)) + up * 2.25, size(0.78, 5.9, 0.78), 0x593a29);
                    }
                }
                for side in [-1., 1.] {
                    let end = |sign: f32, h: f32| base(at(sign * 12., side * 5.)) + up * h;
                    let eave = [end(-side, 5.1), end(side, 5.1)];
                    let ridge = |s| base(at(s * 12., 0.)) + up * 5.75;
                    let [a, b] = eave;
                    let [c, d] = [ridge(side), ridge(-side)];
                    let ink = if side > 0. { 0xdce5ed } else { 0xabbfcf };
                    land.quad(a, b, c, d, ink);
                    land.quad(b, a, a - up * 0.56, b - up * 0.56, 0x784332);
                }
            } else if !left {
                // A low feed sledge at the end of the two runners.
                let sled = base(track[2]);
                for side in [-1., 1.] {
                    let runner = sled + point(lateral, 0.) * (side * 1.8 * u);
                    land.block(runner + up * 0.38, size(0.61, 1.2, 9.), 0x4e3928);
                    land.block(runner + up * 1.65, size(0.44, 1.55, 7.4), 0x913f28);
                }
                land.block(sled + up, size(4.4, 0.5, 7.5), 0x956a45);
                land.block(sled + up * 2.2, size(3.3, 2., 4.5), 0xc39146);
            }
        }
        match key % 3 {
            0 => {
                let n = ((a.distance(d) / u) / 25.).clamp(1., 3.) as i32;
                for i in 0..n {
                    let root = base(p + lateral * ((i as f32 - (n - 1) as f32 * 0.5) * 7.2 * u));
                    let h = 3.3 + 0.7 * (i % 2) as f32;
                    land.taper(root, 3.3 * u, 3.2 * u, h * u, 8, 0xb58943);
                    land.taper(
                        root + up * h,
                        3.2 * u,
                        2.5 * u,
                        0.56 * u,
                        8,
                        if winter { 0xe3ecee } else { 0xe0bd66 },
                    );
                }
            }
            1 => {
                let sheet = [0x7c4630, 0x395652, 0x68757e][(key >> 9) as usize % 3];
                land.block(base(p) + up * 1.4, size(10., 3.4, 6.), sheet);
                land.block(
                    base(p) + up * 3.1,
                    size(9., 0.5, 5.),
                    if winter { 0xdfebee } else { tint(sheet, 1.24) },
                );
                for sign in [-1., 1.] {
                    land.block(
                        base(p) + up * 3.5 + point(lateral, 0.) * (sign * 3. * u),
                        size(0.65, 0.32, 6.1),
                        0x433b32,
                    );
                }
            }
            _ => {
                land.block(base(p) + up, size(11., 2.5, 4.5), 0x57493e);
                land.block(base(p) + up * 2.28, size(9.5, 0.3, 3.), 0x79999d);
                let post = base(p + lateral * 6. * u);
                land.block(post + up * 2., size(1., 4.4, 1.), 0x784733);
            }
        }
    }
}

#[test]
fn large_winter_paddocks_shelter_feed_and_leave_the_gate_clear() {
    let board = Board::new(3);
    let u = board.scale.recip();
    let mut shelters = 0;
    for i in 0..12 {
        let a = vec2(-3800., 40. + i as f32 * 100.) * u;
        let x = Vec2::X * 90. * u;
        let z = Vec2::Y * 64. * u;
        let mut land = Batch::default();
        board.stockyard(&mut land, [a, a + z, a + x + z, a + x], i);
        let mut roof = 0;
        for &[x, y, z] in &land.points {
            let p = vec2(x, z);
            if (y - board.surface(p)) / u > 5. {
                let d = (p - a) / u;
                assert!(d.x > 5. && d.x < 85. && d.y > 12.);
                if d.y < 46. {
                    roof += 1;
                }
            }
        }
        shelters += usize::from(roof >= 12);
    }
    assert!(
        (3..=9).contains(&shelters),
        "snow roofs in {shelters} of 12 paddocks"
    );
}

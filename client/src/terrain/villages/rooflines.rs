//! Ordinary streets seen from the command camera. The main roof, pitches,
//! setbacks and upper storeys live in the permanent town mesh. Streamed
//! lights and glazing use exactly the same planes as their parent building.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct StreetPaint {
    pub roof: u32,
    pub wall: u32,
    pub trim: u32,
}

impl StreetPaint {
    pub(super) fn for_plot(board: &Board, plot: Plot) -> Self {
        // Several streets share a local building material. Vary individual
        // roofs within it, so the next settlement can have a different hue.
        let district = woods::pattern((plot.centre * board.scale / 600.).floor().as_ivec2());
        let (tiles, masonry, trim) = match board.id {
            0 if matches!(plot.kind, b'c' | b'm') && plot.centre.y < 0. => {
                ([0x326365, 0x456078, 0x598481, 0x895044], 0xe1cba0, 0x3a685a)
            }
            0 if matches!(plot.kind, b'c' | b'm') => {
                ([0xb35a38, 0x8e4136, 0xa46438, 0x485762], 0xd6b282, 0x734c36)
            }
            0 => ([0x526470, 0x974c38, 0x604755, 0x9c7356], 0xc7b590, 0x426659),
            1 => ([0x58767d, 0x405369, 0x894e42, 0x817770], 0xa9745c, 0x458682),
            2 => ([0x824236, 0xb15935, 0x525361, 0x74604e], 0xa47756, 0xc17949),
            3 => ([0x9db1ba, 0xd1dade, 0xb1c3cc, 0x7c909c], 0x75919a, 0xb7513d),
            _ => ([0x365f61, 0x85525a, 0x514965, 0x79625a], 0xb9a38d, 0xbb8d50),
        };
        let v = plot.variant;
        let metal = matches!(plot.kind, b'w' | b't');
        let lot = woods::pattern((plot.centre * board.scale).round().as_ivec2());
        let roof = mix(
            tiles[((lot as usize >> 8) + v) % 4],
            tiles[(district % 4) as usize],
            0.28,
        );
        let roof = if metal {
            mix(roof, if board.id == 3 { 0x819299 } else { 0x637178 }, 0.24)
        } else {
            roof
        };
        let wall = [0xb29a88, 0xd1c1a6, 0x899499, 0xa2796b][(v / 3) % 4];
        Self {
            roof: tint(roof, 0.84 + ((v / 4) % 5) as f32 * 0.075),
            wall: mix(wall, masonry, 0.55),
            trim,
        }
    }
}

pub(super) struct PitchedRoof {
    eaves: Vec3,
    across: Vec3,
    along: Vec3,
    rise: f32,
    ridge: f32,
    crest: f32,
    bays: usize,
    metre: f32,
}

impl PitchedRoof {
    pub(super) fn new(plot: Plot, eaves: Vec3, metre: f32) -> Self {
        let [w, d] = (plot.footprint * 0.5).to_array();
        let (across, along) = if w >= d {
            (Vec3::Z * d, -Vec3::X * w)
        } else {
            (Vec3::X * w, Vec3::Z * d)
        };
        // Keep the crest parallel to the long axis. Break up the great
        // spans of the works with twin sheds or a row of steep north lights.
        let industrial = plot.kind == b'w';
        let (bays, ridge, crest, slope) = match plot.variant % 6 {
            0 if industrial => (2, 0., 1., 0.58),
            2 if industrial => (3, 0.55, 1., 0.71),
            4 if industrial => (1, 0.38, 1., 0.64),
            3 if industrial => (2, -0.37, 1., 0.55),
            0 | 4 if !industrial => (1, 0., 0.53, 0.68),
            2 if !industrial => (1, -0.24, 1., 0.47),
            5 if !industrial => (1, 0., 0.78, 0.45),
            _ => (1, 0., 1., 0.55),
        };
        let bays = if w.min(d) < 8. * metre { 1 } else { bays };
        Self {
            eaves,
            across: across / bays as f32,
            along,
            rise: (w.min(d) * slope / bays as f32).min(8. * metre),
            ridge,
            crest,
            bays,
            metre,
        }
    }

    // A warehouse faces the delivery lane along its long wall. The
    // front path of a house always approaches from the positive Z verge.
    fn frontage(&self, geo: &mut Geometry, plot: Plot, paint: StreetPaint, detail: bool) {
        let u = self.metre;
        let v = plot.variant;
        let works = plot.kind == b'w';
        let (face, half) = if works {
            (self.across * self.bays as f32, -self.along)
        } else {
            (
                Vec3::Z * plot.footprint.y * 0.5,
                Vec3::X * plot.footprint.x * 0.5,
            )
        };
        let out = face.normalize() * u;
        let x = half.normalize() * u;
        let up = Vec3::Y * u;
        let base = self.eaves + face - Vec3::Y * plot.height + out * 0.15;
        let width = half.length() / u;
        let height = plot.height / u;
        if !detail {
            if !v.is_multiple_of(3) {
                let at = if works {
                    base + up * (height - 2.8)
                } else {
                    base + up * 1.95 - half * 0.59
                };
                geo.fire
                    .quad(at - x, at + x, at + x + up * 1.5, at - x + up * 1.5, LIGHT);
            }
            return;
        }
        let mut panel = |at: Vec3, radius: f32, h: f32, color| {
            let l = at - x * radius;
            let r = at + x * radius;
            geo.land.quad(l, r, r + up * h, l + up * h, color);
        };
        if works {
            let module = [10., 7., 8.5, 12.][v % 4];
            let doors = (width / module).floor().clamp(1., 5.) as usize;
            let step = width / doors as f32;
            let opening = step.min(5.) * 0.85;
            let lintel = (height - 3.).clamp(3.4, 6.2);
            for i in 0..doors {
                let at = base + x * ((2 * i + 1) as f32 * step - width);
                let shutter = [0x374048, 0x5b666c, 0x303137, 0x5e5554][(v + i) % 4];
                panel(at, opening, lintel, shutter);
                panel(at + up * lintel, opening + 0.5, 0.55, paint.trim);
                if (v + i).is_multiple_of(3) {
                    panel(at + out * 0.08, opening * 0.89, lintel * 0.75, 0x22232b);
                } else {
                    for row in [0.31, 0.66] {
                        panel(
                            at + up * (lintel * row) + out * 0.08,
                            opening,
                            0.27,
                            tint(shutter, 1.48),
                        );
                    }
                }
                if height > 10. {
                    panel(
                        at + up * (height - 2.9) - out * 0.08,
                        step * 0.85,
                        1.8,
                        0x324554,
                    );
                }
            }
            // Keep the clear height of a truck bay. Some stores share
            // a long cantilevered lean-to while others cover only the
            // cold-room doors. The smallest lots have 3.96 m of setback.
            for i in 0..doors {
                let covered = match v % 5 {
                    0 => i < 2,
                    1 => i % 2 == 1,
                    2 => i + 2 >= doors,
                    3 => true,
                    _ => i == doors / 2,
                };
                if !covered || height < 8. || width < 14. {
                    continue;
                }
                let start = base + x * ((2 * i + 1) as f32 * step - width) + up * (lintel + 1.32);
                let lip = start + out * (2.4 + (v % 3) as f32 * 0.53);
                let span = x * (step - 0.08);
                let metal = [paint.trim, 0xb37845, 0x647981, 0x96513f][(v / 2) % 4];
                geo.land.gradient(
                    start - span,
                    lip - span,
                    lip + span,
                    start + span,
                    tint(metal, 0.72),
                    tint(metal, 1.16),
                );
                geo.land.quad(
                    lip - span - up * 0.53,
                    lip + span - up * 0.53,
                    lip + span,
                    lip - span,
                    metal,
                );
            }
        } else {
            let bays = if width >= 10. && v % 3 == 1 { 5 } else { 3 };
            let floors = (height / 4.).floor().max(1.) as usize;
            let ledge = (width * 0.19).min(1.45);
            panel(base, 1.5, 3.6, tint(paint.trim, 0.65));
            panel(base + up * 3.6, 2.1, 0.5, paint.trim);
            for j in 0..floors {
                for i in 0..bays {
                    let primary = (bays - 1) / 2;
                    if j == 0 && (i == primary || (i == 0 && !v.is_multiple_of(3))) {
                        continue;
                    }
                    let at = base
                        + up * (1.95 + j as f32 * 4.)
                        + half * (0.59 * (i as f32 / primary as f32 - 1.));
                    panel(at, ledge, 1.5, 0x30343e);
                }
            }
            if width > 6. && height > 5. && v % 3 != 2 {
                let start = base + up * 4.2;
                let lip = start + out * 1.95 - up * 0.73;
                let span = if v.is_multiple_of(3) {
                    half * 0.8
                } else {
                    x * 2.65
                };
                geo.land.quad(
                    start - span,
                    lip - span,
                    lip + span,
                    start + span,
                    paint.trim,
                );
                geo.land.quad(
                    lip - span - up * 0.39,
                    lip + span - up * 0.39,
                    lip + span,
                    lip - span,
                    tint(paint.trim, 0.73),
                );
            }
        }
    }

    // Join the lower slopes and raised ridge in one section. The loft
    // cheeks are steep tiles on houses and clerestory glass on workshops.
    fn loft(&self, land: &mut Batch, paint: StreetPaint, workshop: bool, detail: bool) {
        let profile = if workshop {
            [
                (-1., 0.),
                (-0.33, 0.39),
                (-0.33, 0.84),
                (0., 1.),
                (0.33, 0.84),
                (0.33, 0.39),
                (1., 0.),
            ]
        } else {
            [
                (-1., 0.),
                (-0.81, 0.12),
                (-0.53, 0.84),
                (0., 1.),
                (0.53, 0.84),
                (0.81, 0.12),
                (1., 0.),
            ]
        };
        let point = |(x, y): (f32, f32), z: f32| {
            self.eaves + self.across * x + self.along * z + Vec3::Y * (self.rise * y)
        };
        for (i, &[a, b]) in profile.array_windows().enumerate() {
            let centre = i == 2 || i == 3;
            let cheek = i == 1 || i == 4;
            if !detail {
                let steel = if workshop && cheek {
                    0x324c60
                } else if centre {
                    tint(paint.roof, 1.24)
                } else {
                    paint.roof
                };
                land.quad(
                    point(a, -1.),
                    point(a, 1.),
                    point(b, 1.),
                    point(b, -1.),
                    steel,
                );
                for s in [-1., 1.] {
                    let (a, b) = if s > 0. { (a, b) } else { (b, a) };
                    land.quad(
                        point((a.0, 0.), s),
                        point((b.0, 0.), s),
                        point(b, s),
                        point(a, s),
                        paint.wall,
                    );
                }
            } else if workshop && !centre {
                for k in -2..=2 {
                    let at = |p, dx| point(p, k as f32 * 0.4 + dx) + Vec3::Y * (0.13 * self.metre);
                    let offset = if cheek {
                        self.across * a.0 * 0.018
                    } else {
                        Vec3::ZERO
                    };
                    land.quad(
                        at(a, -0.012) + offset,
                        at(a, 0.012) + offset,
                        at(b, 0.012) + offset,
                        at(b, -0.012) + offset,
                        tint(paint.wall, 0.88),
                    );
                }
            }
        }
    }

    pub(super) fn draw(&self, geo: &mut Geometry, plot: Plot, paint: StreetPaint, detail: bool) {
        self.frontage(geo, plot, paint, detail);
        let land = &mut geo.land;
        let stack = plot.kind == b'w'
            && plot.variant.is_multiple_of(4)
            && plot.footprint.min_element() > 18. * self.metre;
        if !detail && stack {
            let u = self.metre;
            let at = self.eaves + self.along - self.along.normalize() * 5. * u;
            land.taper(at, 4.9 * u, 2.3 * u, 33. * u, 6, IRON);
            land.taper(
                at + Vec3::Y * 29. * u,
                2.8 * u,
                2.7 * u,
                2.6 * u,
                6,
                0xa24b38,
            );
        }
        if (plot.kind == b'w' && plot.variant % 6 == 5)
            || (plot.kind == b'c' && plot.variant % 6 == 3)
        {
            self.loft(land, paint, plot.kind == b'w', detail);
            return;
        }
        for i in 0..self.bays {
            let offset = (2 * i + 1) as f32 - self.bays as f32;
            let at =
                |x, z, y| self.eaves + self.across * (x + offset) + self.along * z + Vec3::Y * y;
            let slope = |side: f32, t: f32, z: f32| {
                // t runs from gutter to ridge on either side.
                at(side + (self.ridge - side) * t, z, self.rise * t)
            };
            if !detail {
                let [a, b] = [-self.crest, self.crest].map(|z| at(self.ridge, z, self.rise));
                let [p, q, r, s] = [
                    at(-1., -1., 0.),
                    at(-1., 1., 0.),
                    at(1., 1., 0.),
                    at(1., -1., 0.),
                ];
                let roof = tint(paint.roof, if i % 2 == 0 { 1. } else { 0.90 });
                let front = if self.crest < 1. {
                    tint(roof, 0.82)
                } else {
                    paint.wall
                };
                let steep = if self.ridge > 0.5 { 0x395664 } else { roof };
                land.gradient(p, q, b, a, tint(roof, 0.78), tint(roof, 1.19));
                land.gradient(a, b, r, s, tint(steep, 1.08), tint(steep, 0.7));
                land.tri(q, r, b, front);
                land.tri(s, p, a, tint(front, 0.90));
                continue;
            }
            let up = Vec3::Y * self.metre;
            if plot.kind == b'w' {
                // Fit rooflights to each actual slope, including asymmetric
                // sawteeth. The smaller paired panes leave a clean ridge.
                for side in [-1., 1.] {
                    let edge = |t: f32, z: f32| slope(side, t, side * z) + up * 0.15;
                    // Group long ribbon lights on workshops, with
                    // shorter banks of glass on the storage buildings.
                    let (n, fraction, low, high) = match (plot.variant + i) % 4 {
                        0 => (2, 0.77, 0.26, 0.58),
                        1 => (3, 0.68, 0.40, 0.69),
                        2 => (1, 0.92, 0.53, 0.77),
                        _ => (5, 0.57, 0.34, 0.74),
                    };
                    let half = 0.84 / n as f32;
                    for j in 0..n {
                        let z = (2 * j + 1) as f32 * half - 0.84;
                        let mut lo = z - half * fraction;
                        let mut hi = z + half * fraction;
                        if stack {
                            let end = 1. - 11. * self.metre / self.along.length();
                            if side > 0. {
                                hi = hi.min(end);
                            } else {
                                lo = lo.max(-end);
                            }
                        }
                        if hi > lo {
                            land.gradient(
                                edge(low, lo),
                                edge(high, lo),
                                edge(high, hi),
                                edge(low, hi),
                                0x3e5866,
                                0xabc3c3,
                            );
                        }
                    }
                }
            } else {
                let sign = if plot.variant.is_multiple_of(2) {
                    1.
                } else {
                    -1.
                };
                let stack = slope(sign, 0.60, -0.27);
                land.block(
                    stack,
                    vec3(1.6, self.rise / self.metre + 2., 1.6) * self.metre,
                    0x786465,
                );
                if plot.variant % 6 == 2 && self.along.length() > 8. * self.metre {
                    // A broad dormer on the long front slope. Both cheeks
                    // meet the existing roof exactly, even on a narrow lot.
                    let at = |t| slope(1., t, 0.32);
                    let side = -self.along * 0.29;
                    let base = at(0.07);
                    let lintel = base + Vec3::Y * (self.rise * 0.58);
                    let rear = at(0.78);
                    land.quad(
                        base - side,
                        base + side,
                        lintel + side,
                        lintel - side,
                        paint.wall,
                    );
                    let cheek = tint(paint.wall, 0.79);
                    land.tri(base + side, rear + side, lintel + side, cheek);
                    land.tri(base - side, lintel - side, rear - side, cheek);
                    land.quad(
                        lintel - side,
                        lintel + side,
                        rear + side,
                        rear - side,
                        paint.trim,
                    );
                    let pane = base
                        + self.across.normalize() * (0.09 * self.metre)
                        + Vec3::Y * (0.12 * self.rise);
                    let top = pane + Vec3::Y * (0.36 * self.rise);
                    let span = side * 0.79;
                    land.quad(pane - span, pane + span, top + span, top - span, 0x35444f);
                }
                if plot.variant % 3 == 1 && plot.footprint.min_element() >= 12. * self.metre {
                    // Paired collector panels sit opposite the flue.
                    for z in [-0.24, 0.24] {
                        let edge = |t: f32, z: f32| slope(-sign, t, -sign * z) + up * 0.13;
                        land.gradient(
                            edge(0.18, z - 0.21),
                            edge(0.67, z - 0.21),
                            edge(0.67, z + 0.21),
                            edge(0.18, z + 0.21),
                            0x27354b,
                            0x4a687b,
                        );
                    }
                }
            }
        }
    }
}

impl Board {
    pub(super) fn storage_tank(
        &self,
        geo: &mut Geometry,
        plot: Plot,
        foundation: f32,
        crown: Vec3,
        detail: bool,
    ) {
        let u = self.scale.recip();
        let paint = StreetPaint::for_plot(self, plot);
        let radius = plot.footprint.min_element() * 0.5;
        let v = plot.variant;
        // Float roofs sit almost flush with the shell. Fixed roofs carry
        // a central inspection hatch and a steeper steel cone.
        let (rim, pitch) = [(0.91, 0.04), (0.17, 0.26), (0.43, 0.21), (0.69, 0.14)][v % 4];
        let roof = radius * pitch;
        let top = crown + Vec3::Y * roof;
        let shell = radius * 0.96;
        if !detail {
            let body = mix(paint.wall, 0x85929a, 0.6);
            let base = point(plot.centre, foundation);
            geo.land
                .taper(base, shell, shell, crown.y - foundation, 8, body);
            geo.land
                .taper(crown, shell, rim * radius, roof, 8, paint.roof);
            return;
        }
        for (band, fraction) in [0.10, 0.73].into_iter().enumerate() {
            let base = crown - Vec3::Y * (plot.height * fraction);
            let color = if band == 0 { paint.trim } else { IRON };
            geo.land.taper(base, radius, radius, u * 0.76, 8, color);
        }
        let size = (rim * radius).min(2.2 * u);
        geo.land.taper(top, size, size * 0.82, 1.3 * u, 6, IRON);
        if v.is_multiple_of(2) {
            geo.fire
                .block(top + Vec3::Y * 1.7 * u, Vec3::splat(u), 0xf55839);
        }
    }

    pub(super) fn apartments(
        &self,
        geo: &mut Geometry,
        plot: Plot,
        foundation: f32,
        crown: Vec3,
        detail: bool,
    ) {
        let finish = StreetPaint::for_plot(self, plot);
        let u = self.scale.recip();
        let half = plot.footprint * 0.5;
        let orientation = |x, z| {
            if half.x > half.y {
                vec2(x, z)
            } else {
                vec2(z, x)
            }
        };
        let variant = plot.variant;
        // A common street frontage supports different upper floor plans.
        // The two narrowest towers share their podium with a lower wing.
        let plan = variant % 8;
        let (step, offset, extent) = match plan {
            0 => (0.54, orientation(-0.23, 0.), orientation(0.68, 0.83)),
            1 => (0.82, Vec2::ZERO, orientation(0.79, 0.63)),
            2 => (0.39, orientation(0.36, -0.13), orientation(0.55, 0.70)),
            3 => (0.66, orientation(0., 0.26), orientation(0.85, 0.62)),
            4 => (0.30, orientation(-0.52, 0.), orientation(0.39, 0.93)),
            5 => (0.48, orientation(0., -0.46), orientation(0.94, 0.43)),
            6 => (0.70, orientation(0.39, 0.36), orientation(0.50, 0.51)),
            _ => (0.34, orientation(0.54, -0.14), orientation(0.36, 0.77)),
        };
        let ground = crown.y - plot.height;
        let terrace = ground + plot.height * step;
        let centre = plot.centre + offset * half;
        let roof = half * extent;
        let wing = match plan {
            4 => Some((orientation(0.52, -0.38), orientation(0.37, 0.51), 0.64)),
            5 => Some((orientation(-0.55, 0.46), orientation(0.32, 0.43), 0.81)),
            7 => Some((orientation(-0.49, 0.18), orientation(0.41, 0.71), 0.88)),
            _ => None,
        }
        .map(|(shift, size, rise)| {
            (
                plot.centre + shift * half,
                size * half,
                terrace,
                ground + rise * plot.height,
                finish.wall,
                mix(finish.roof, finish.trim, 0.48),
            )
        });
        for (at, radius, low, high, wall, lid) in [
            (
                plot.centre,
                half,
                foundation,
                terrace,
                finish.wall,
                tint(finish.roof, 0.72),
            ),
            (
                centre,
                roof,
                terrace,
                crown.y,
                mix(finish.wall, finish.trim, 0.6),
                finish.roof,
            ),
        ]
        .into_iter()
        .chain(wing)
        {
            let corners = [vec2(-1., -1.), vec2(-1., 1.), vec2(1., 1.), vec2(1., -1.)]
                .map(|v| point(at + v * radius, high));
            if !detail {
                let [a, b, c, d] = corners;
                geo.land.quad(a, b, c, d, lid);
            }
            let height = Vec3::Y * (high - low);
            for n in 0..4 {
                let l = corners[n];
                let r = corners[(n + 1) % 4];
                if !detail {
                    geo.land
                        .gradient(l - height, r - height, r, l, tint(wall, 0.58), wall);
                    continue;
                }
                // Do not continue the window rows into a hillside basement.
                let floors = ((high - low.max(ground)) / (4. * u)).floor() as usize;
                let normal = (r - l).cross(Vec3::Y).normalize();
                let row = (r - l) * 0.42;
                for floor in 0..floors {
                    let y = Vec3::Y * (1.9 + 4. * floor as f32) * u;
                    let sill = l.midpoint(r) - y + normal * (u * 0.11);
                    let jamb = Vec3::Y * 1.7 * u;
                    geo.land.quad(
                        sill - row,
                        sill + row,
                        sill + row + jamb,
                        sill - row + jamb,
                        0x39414b,
                    );
                    if (variant + floor + n).is_multiple_of(3) {
                        let pane = sill
                            + row * (if floor % 2 == 0 { 0.58 } else { -0.45 })
                            + normal * (0.08 * u);
                        let x = row.normalize() * u;
                        geo.fire
                            .quad(pane - x, pane + x, pane + x + jamb, pane - x + jamb, LIGHT);
                    }
                }
            }
        }
        if detail {
            // Roof plant and the stairwell both sit on the recessed storey.
            let cap = point(centre, crown.y);
            // Distinguish planted terraces from the striped service decks
            // on neighbouring apartments. Leave vents and stairwells free.
            if roof.min_element() > 6. * u && variant % 3 != 2 {
                for i in [-1_f32, 1.] {
                    let q = cap + point(orientation(i * 0.32, 0.57) * roof, 0.49 * u);
                    let patch = orientation(0.52, 0.33) * roof;
                    let ink = if variant.is_multiple_of(3) {
                        0x46746a
                    } else {
                        0x263a4d
                    };
                    geo.land.block(q, point(patch, 1.1 * u), ink);
                    let trim = orientation(0.022, 0.33) * roof;
                    geo.land
                        .block(q + Vec3::Y * 0.61 * u, point(trim, 0.19 * u), 0xbabcb7);
                }
            }
            // Keep all plant within the upper roof, including on narrow
            // corner units. Leave the sunny side clear for the collectors.
            let mut plant = |x, z, w, d, h: f32, ink| {
                let pos = cap + point(orientation(x, z) * roof, h * 0.5 * u);
                geo.land
                    .block(pos, point(orientation(w, d) * roof, h * u), ink);
            };
            match plan % 4 {
                0 => {
                    plant(-0.50, -0.22, 0.51, 0.96, 3.8, MORTAR);
                    for x in [0.10, 0.45, 0.8] {
                        plant(x, -0.51, 0.26, 0.39, 1.6, IRON);
                    }
                }
                1 => {
                    plant(0., -0.12, 1.44, 0.33, 2.1, finish.trim);
                    plant(0., -0.57, 0.81, 0.49, 3.4, MORTAR);
                }
                2 => {
                    plant(0.47, -0.21, 0.53, 0.97, 2.8, MORTAR);
                    plant(-0.36, -0.18, 0.83, 0.6, 1.6, IRON);
                    plant(-0.36, -0.18, 0.70, 0.47, 1.88, 0x70949d);
                }
                _ => {
                    plant(0., -0.39, 0.86, 0.69, 3.1, MORTAR);
                    for x in [-0.72, 0.72] {
                        for z in [-0.62, -0.15] {
                            plant(x, z, 0.29, 0.34, 1.9, IRON);
                        }
                    }
                }
            }
        } else {
            let street = plot.centre + Vec2::Y * half.y;
            let door = point(street, self.surface(street) + 2.72 * u) + Vec3::Z * (0.32 * u);
            let jamb = Vec3::X * (1.0 * u);
            geo.fire.quad(
                door - jamb,
                door + jamb,
                door + jamb + Vec3::Y * (0.72 * u),
                door - jamb + Vec3::Y * (0.72 * u),
                LIGHT,
            );
        }
    }
}

#[test]
fn warehouse_awnings_shelter_different_bays_without_blocking_the_apron() {
    let board = Board::new(1);
    let mut patterns = std::collections::HashSet::new();
    for variant in 0..12 {
        let mut g = Geometry::default();
        let plot = Plot {
            centre: Vec2::ZERO,
            footprint: vec2(80., 40.),
            height: 16.,
            kind: b'w',
            variant,
        };
        let roof = PitchedRoof::new(plot, Vec3::Y * 16., 1.);
        roof.draw(&mut g, plot, StreetPaint::for_plot(&board, plot), true);
        let mut bays = [false; 5];
        for [x, y, z] in g.land.points {
            if z > 21. {
                assert!((6.2..10.).contains(&y) && z <= 26.);
                bays[((x + 40.) / 16.) as usize] = true;
            }
        }
        patterns.insert(bays);
    }
    assert!(patterns.len() >= 4, "{patterns:?}");
}

#[test]
fn red_hill_apartments_have_distinct_upper_floors_and_roof_plans() {
    let board = Board::new(2);
    let u = board.scale.recip();
    let mut silhouettes = std::collections::HashSet::new();
    let mut decks = std::collections::HashSet::new();
    for variant in 0..16 {
        let plot = Plot {
            centre: Vec2::ZERO,
            footprint: vec2(56., 36.) * u,
            height: 34. * u,
            kind: b'b',
            variant,
        };
        let mut geo = Geometry::default();
        board.apartments(&mut geo, plot, 0., plot.height * Vec3::Y, false);
        let outline: Vec<_> = geo
            .land
            .points
            .iter()
            .filter(|p| p[1] >= plot.height)
            .map(|p| (Vec3::from(*p) / u).round().as_ivec3())
            .collect();
        silhouettes.insert(outline);
        let mut deck = Geometry::default();
        board.apartments(&mut deck, plot, 0., plot.height * Vec3::Y, true);
        decks.insert(
            deck.land
                .points
                .iter()
                .filter(|p| p[1] > plot.height)
                .count(),
        );
    }
    assert!(silhouettes.len() >= 7, "{} upper floors", silhouettes.len());
    assert!(decks.len() >= 4, "{decks:?}");
}

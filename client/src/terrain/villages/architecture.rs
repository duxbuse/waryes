//! Non-residential buildings. At district scale the roofline carries the
//! silhouette. The near tile adds entrances, roof lights and working yards.
use super::*;

const COPPER: u32 = 0x49766e;
const GLASS: u32 = 0x344552;
const BRASS: u32 = 0xb28c55;

// Local X follows the long side of the lot. X, Z and heights in these
// models are metres. Zero is the high end of the site, with masonry
// extending below ground at the low end.
struct Site {
    origin: Vec3,
    rotated: bool,
    metre: f32,
    base: f32,
    w: f32,
    d: f32,
    h: f32,
    variant: usize,
    roof: u32,
}

impl Board {
    // Leave a pedestrian route between the market doors and the street.
    // Only set up a second rank of stands where the square is deep enough.
    pub(super) fn stalls(&self, g: &mut Geometry, p: Vec2, lot: Vec2, plot: Plot) {
        let u = self.scale.recip();
        let (along, front) = if plot.footprint.x > plot.footprint.y {
            (Vec2::X, Vec2::Y)
        } else {
            (-Vec2::Y, Vec2::X)
        };
        let half = lot * 0.5;
        let edge = (p - plot.centre + half).dot(front);
        let depth = plot.footprint.dot(front) * 0.5;
        let long = ((half - (p - plot.centre).abs()).dot(along.abs()) / u).min(57.);
        let count = ((long - 10.) / 9.).floor() as i32;
        for row in 0..2 {
            let offset = depth + (11. + row as f32 * 13.) * u;
            if offset + 9. * u > edge {
                break;
            }
            for i in -count..=count {
                let v = plot.variant + (i + count) as usize + row * 3;
                if i == 0 || v.is_multiple_of(5) {
                    continue;
                }
                let at = plot.centre + along * (i as f32 * 9. * u) + front * offset;
                let base = point(at, self.surface(at));
                let paint = [0xb27945, 0x56837b, 0xa24b42, 0xc8a87e][v % 4];
                let extent = (along.abs() * 3.5 + front * 2.55) * u;
                let top = base + Vec3::Y * 3.4 * u;
                let corners = [(-1., -1.), (-1., 1.), (1., 1.), (1., -1.)]
                    .map(|(x, z)| top + point(extent * vec2(x, z), 0.));
                for j in 0..4 {
                    g.land.tri(
                        corners[j],
                        corners[(j + 1) % 4],
                        top + Vec3::Y * 1.85 * u,
                        paint,
                    );
                }
                g.land.block(
                    base + Vec3::Y * 1.45 * u,
                    point(extent * 1.67, 3.9 * u),
                    0x655451,
                );
            }
        }
    }

    pub(super) fn special(&self, g: &mut Geometry, plot: Plot, detail: bool) {
        let half = plot.footprint * 0.5;
        let mut lo = self.surface(plot.centre);
        let mut hi = lo;
        for x in [-half.x, half.x] {
            for z in [-half.y, half.y] {
                let y = self.surface(plot.centre + vec2(x, z));
                lo = lo.min(y);
                hi = hi.max(y);
            }
        }
        let site = Site {
            origin: point(plot.centre, hi + 1. / self.scale),
            rotated: half.y > half.x,
            metre: self.scale.recip(),
            base: (lo - hi) * self.scale - 2.,
            w: half.max_element() * self.scale,
            d: half.min_element() * self.scale,
            h: plot.height * self.scale,
            variant: plot.variant,
            roof: if self.id == 3 {
                0xbfc9ce
            } else {
                [self.paint.roof, 0x894f48, 0x6a6158, COPPER][plot.variant % 4]
            },
        };
        match plot.kind {
            b'm' => site.market(g, detail),
            b'h' => site.hall(g, detail),
            // The towers have windows facing the camera on both lot axes.
            b'o' => Site {
                rotated: false,
                w: half.x * self.scale,
                d: half.y * self.scale,
                ..site
            }
            .office(g, detail),
            b's' => site.terminal(self, g, detail),
            b'f' => site.depot(self, g, detail),
            _ => unreachable!(),
        }
    }
}

impl Site {
    fn at(&self, x: f32, y: f32, z: f32) -> Vec3 {
        let v = if self.rotated {
            vec3(z, y, -x)
        } else {
            vec3(x, y, z)
        };
        self.origin + v * self.metre
    }

    fn block(&self, batch: &mut Batch, a: [f32; 3], b: [f32; 3], paint: u32) {
        let [x, y, z] = a;
        let lo = self.at(x, y, z);
        let [x, y, z] = b;
        let hi = self.at(x, y, z);
        batch.block((lo + hi) * 0.5, (hi - lo).abs(), paint);
    }

    fn pane(&self, batch: &mut Batch, centre: Vec3, width: f32, height: f32, paint: u32) {
        let x = if self.rotated { -Vec3::Z } else { Vec3::X } * (width * self.metre * 0.5);
        let y = Vec3::Y * (height * self.metre * 0.5);
        batch.quad(
            centre - x - y,
            centre + x - y,
            centre + x + y,
            centre - x + y,
            paint,
        );
    }

    fn window(&self, g: &mut Geometry, x: f32, y: f32, z: f32, lit: bool) {
        let (batch, paint) = if lit {
            (&mut g.fire, LIGHT)
        } else {
            (&mut g.land, GLASS)
        };
        self.pane(batch, self.at(x, y, z), 1.8, 2.1, paint);
    }

    // Markets have symmetrical gables. Freight buildings have steep lights
    // on one face, giving the roof a sawtooth profile.
    fn gables(&self, land: &mut Batch, front: f32, bays: usize, glazed: bool) {
        let pitch = self.w / bays as f32;
        let (offset, rise, roof, side) = if glazed {
            (pitch * 0.64, 4., 0x787883, 0x39596a)
        } else {
            (0., pitch * 0.40, self.roof, tint(self.roof, 0.78))
        };
        for i in 0..bays {
            let x = (2 * i + 1) as f32 * pitch - self.w;
            let edge = |z| {
                [
                    self.at(x - pitch, self.h, z),
                    self.at(x + offset, self.h + rise, z),
                    self.at(x + pitch, self.h, z),
                ]
            };
            let [a, ridge, b] = edge(-self.d);
            let [c, peak, d] = edge(front);
            land.quad(a, c, peak, ridge, roof);
            land.quad(ridge, peak, d, b, side);
            land.tri(c, d, peak, STONE);
            land.tri(b, a, ridge, STONE);
        }
    }

    // A covered arcade with striped canvas awnings.
    fn market(&self, g: &mut Geometry, detail: bool) {
        let (w, d, h) = (self.w, self.d, self.h);
        let front = 0.58 * d;
        if !detail {
            self.block(&mut g.land, [-w, self.base, -d], [w, h, front], MORTAR);
            let bays = if self.variant.is_multiple_of(3) { 2 } else { 3 };
            self.gables(&mut g.land, front, bays, false);
            return;
        }
        let n = (w / 3.5).floor() as usize;
        let r = w / n as f32;
        let stripe = [0xb2644d, 0x568687, BRASS][self.variant % 3];
        for i in 0..n {
            let x = (2 * i + 1) as f32 * r - w;
            self.pane(
                &mut g.land,
                self.at(x, 2., front + 0.12),
                1.6 * r,
                3.9,
                GLASS,
            );
            self.window(g, x, 2.3, front + 0.2, i % 3 != 0);
            let color = if i % 2 == 0 { stripe } else { 0xc2ae8a };
            if i % 2 == 0 {
                g.fire.block(
                    self.at(x, 3., d - 0.6),
                    Vec3::splat(0.95 * self.metre),
                    LIGHT,
                );
            }
            let rear = |x| self.at(x, 4.7, front);
            let edge = |x| self.at(x, 3.4, d);
            g.land
                .quad(rear(x - r), edge(x - r), edge(x + r), rear(x + r), color);
            self.pane(&mut g.land, self.at(x, 3.12, d), 2. * r, 0.56, color);
            self.block(
                &mut g.land,
                [x - r, self.base, d - 0.45],
                [x - r + 0.36, 3.4, d - 0.09],
                IRON,
            );
        }
    }

    // Twin wings with a stone colonnade, raised lantern and copper cap.
    fn hall(&self, g: &mut Geometry, detail: bool) {
        let (w, d, h) = (self.w, self.d, self.h);
        let r = d.min(w * 0.52) * 0.41;
        let front = d * 0.32;
        let top = self.at(0., h, 0.);
        if !detail {
            self.block(&mut g.land, [-w, self.base, -d], [w, h, front], 0xaca193);
            self.block(&mut g.land, [-w, h, -d], [w, h + 1., front], IRON);
            for sign in [-1., 1.] {
                self.block(
                    &mut g.land,
                    [0.63 * w * sign, self.base, front],
                    [w * sign, h - 2., d - 0.2],
                    STONE,
                );
            }
            g.land.taper(
                top,
                r * self.metre,
                r * self.metre,
                6. * self.metre,
                8,
                STONE,
            );
            g.land.taper(
                top + Vec3::Y * 6. * self.metre,
                r * 1.1 * self.metre,
                0.,
                r * 1.5 * self.metre,
                8,
                COPPER,
            );
            return;
        }
        for i in -3..=3 {
            let x = i as f32 * w * 0.14;
            let foot = self.at(x, self.base, front + 3.);
            g.land.taper(
                foot,
                self.metre,
                0.75 * self.metre,
                (h - 2. - self.base) * self.metre,
                5,
                STONE,
            );
            self.window(g, x, 3., front + 0.15, i % 2 == 0);
        }
        self.block(
            &mut g.land,
            [-0.55 * w, h - 2., front],
            [0.55 * w, h, front + 5.],
            0xc1b29b,
        );
        for side in [-1., 1.] {
            for i in [-1., 0., 1.] {
                self.window(g, w * (0.82 * side + 0.1 * i), h - 5., d - 0.05, i != 0.);
            }
        }
        for j in 0..4 {
            let z = front + 5. + j as f32;
            self.block(
                &mut g.land,
                [-w * 0.52, self.base, z - 1.],
                [w * 0.52, 1.7 - 0.35 * j as f32, z],
                STONE,
            );
        }
        g.land.taper(
            top + Vec3::Y * (5.7 * self.metre),
            r * 1.13 * self.metre,
            r * 1.13 * self.metre,
            self.metre,
            8,
            BRASS,
        );
        self.window(g, 0., h + 3.5, r + 0.1, true);
    }

    // Stepped office towers over a low stone plinth, with occupied floors
    // visible as a few lights behind the curtain wall.
    fn office(&self, g: &mut Geometry, detail: bool) {
        let (w, d, h) = (self.w, self.d, self.h);
        let (skin, cap, setback, half, depth, step) = match self.variant % 4 {
            0 => (0x526879, IRON, 0., 0.55 * w, 0.53 * d, 0.72),
            1 => (0x816d69, 0x91755a, -0.25 * w, 0.55 * w, 0.77 * d, 0.52),
            2 => (0x486063, COPPER, 0.36 * w, 0.41 * w, 0.65 * d, 0.44),
            _ => (0x6f6569, IRON, 0., 0.75 * w, 0.44 * d, 0.84),
        };
        let tier = (h * step / 4.).round() * 4.;
        if !detail {
            self.block(&mut g.land, [-w, self.base, -d], [w, 8., d], STONE);
            self.block(
                &mut g.land,
                [-w * 0.82, 8., -d * 0.82],
                [w * 0.82, tier, d * 0.82],
                skin,
            );
            self.block(
                &mut g.land,
                [setback - half, tier, -depth],
                [setback + half, h, depth],
                tint(skin, 1.17),
            );
            self.block(
                &mut g.land,
                [setback - half, h, -depth],
                [setback + half, h + 1., depth],
                cap,
            );
            return;
        }
        // Windows in neighbouring bays share a shift. Leave whole floors
        // dark, and vary the occupied floors between adjacent towers.
        const SHIFTS: [u8; 13] = [3, 0, 16, 0, 12, 32, 0, 64, 1, 0, 24, 0, 8];
        for floor in 2..(h / 4.).floor() as usize {
            let y = 2. + floor as f32 * 4.;
            let (x, span, z) = if y > tier {
                (setback, 1.85 * half, depth)
            } else {
                (0., 1.55 * w, 0.82 * d)
            };
            self.pane(&mut g.land, self.at(x, y, z + 0.12), span, 2.6, GLASS);
            let lit = SHIFTS[(self.variant / 3 + floor * (1 + self.variant % 5)) % SHIFTS.len()];
            for col in 0..7 {
                if lit & (1 << col) != 0 {
                    self.window(g, x + (col as f32 - 3.) * span * 0.13, y, z + 0.2, true);
                }
            }
        }
        self.block(
            &mut g.land,
            [setback - 0.3 * w, h + 1., -0.3 * d],
            [setback + 0.12 * w, h + 4., 0.12 * d],
            MORTAR,
        );
        if self.variant % 3 == 1 {
            for off in [-0.15, 0.15] {
                let fan = self.at(setback + off * w, h + 1., 0.26 * d);
                g.land.taper(
                    fan,
                    0.12 * w * self.metre,
                    0.12 * w * self.metre,
                    2. * self.metre,
                    6,
                    IRON,
                );
            }
            return;
        }
        let antenna = self.at(setback, h + 4., 0.);
        g.land.taper(
            antenna,
            self.metre * 0.65,
            self.metre * 0.18,
            12. * self.metre,
            4,
            IRON,
        );
        g.fire.block(
            antenna + Vec3::Y * 12. * self.metre,
            Vec3::splat(0.8 * self.metre),
            0xee6745,
        );
    }

    // Pavement-sized scenery has no foundation. Build each layer up from
    // the actual four contact points so the low end stays on the ground.
    fn stack(&self, b: &Board, land: &mut Batch, centre: Vec2, half: Vec2, layers: &[(f32, u32)]) {
        let [a, c, d, e] = [(-1., -1.), (-1., 1.), (1., 1.), (1., -1.)].map(|(dx, dz)| {
            let p = self
                .at(centre.x + dx * half.x, 0., centre.y + dz * half.y)
                .xz();
            point(p, b.surface(p) + 0.7 * self.metre)
        });
        let mut bottom = Vec3::ZERO;
        for &(height, paint) in layers {
            let top = bottom + Vec3::Y * (height * self.metre);
            for (l, r) in [(a, c), (c, d), (d, e), (e, a)] {
                land.quad(l + bottom, r + bottom, r + top, l + top, paint);
            }
            bottom = top;
        }
        if let Some(&(_, paint)) = layers.last() {
            land.quad(a + bottom, c + bottom, d + bottom, e + bottom, paint);
        }
    }

    // Long covered passenger concourse. Bays and buses sit on the apron
    // below, following its slope instead of sharing the building's plinth.
    fn terminal(&self, b: &Board, g: &mut Geometry, detail: bool) {
        let (w, d, h) = (self.w, self.d, self.h);
        let front = -0.24 * d;
        if !detail {
            self.block(&mut g.land, [-w, self.base, -d], [w, h, front], MORTAR);
            self.block(&mut g.land, [-w, h, -d], [w, h + 1.2, front], COPPER);
            self.block(
                &mut g.land,
                [-w, h - 2.4, front],
                [w, h - 1.6, 0.16 * d],
                BRASS,
            );
            self.block(
                &mut g.land,
                [-0.18 * w, h + 1.2, -0.97 * d],
                [0.18 * w, h + 4., front - 0.3],
                GLASS,
            );
            return;
        }
        let bays = (w / 8.).floor() as usize;
        let pitch = w / bays as f32;
        for j in 0..bays {
            let x = (2 * j + 1) as f32 * pitch - w;
            self.block(
                &mut g.land,
                [x - 0.5, self.base, 0.08 * d],
                [x + 0.5, h - 2.4, 0.12 * d],
                IRON,
            );
            self.window(g, x + 1.8, 3., front + 0.1, true);
            g.fire.block(
                self.at(x, h - 2., 0.16 * d),
                vec3(1.7, 0.58, 1.7) * self.metre,
                LIGHT,
            );
            self.pane(&mut g.land, self.at(x, 3., front + 0.05), pitch, 6., GLASS);
            for side in [-1., 1.] {
                let lane = |dx, z| self.at(x + side * 4. + dx, 0., z).xz();
                b.drape(
                    &mut g.land,
                    [
                        lane(0., 0.15 * d),
                        lane(0., d),
                        lane(0.35, d),
                        lane(0.35, 0.15 * d),
                    ],
                    1.1,
                    0xc6b898,
                );
            }
            if !(j + self.variant).is_multiple_of(3) {
                let color = if j % 2 == 0 { 0xa35742 } else { 0xb39762 };
                self.stack(
                    b,
                    &mut g.land,
                    vec2(x, d * 0.54),
                    vec2(1.3, 5.5),
                    &[(1.5, color), (1.1, GLASS), (0.4, STONE)],
                );
            }
        }
    }

    // Freight sheds with glazed sawtooth roofs above dock doors and crates.
    fn depot(&self, b: &Board, g: &mut Geometry, detail: bool) {
        let (w, d, h) = (self.w, self.d, self.h);
        let front = 0.30 * d;
        let n = (w / 12.).ceil() as usize;
        let pitch = w / n as f32;
        if !detail {
            self.block(&mut g.land, [-w, self.base, -d], [w, h, front], 0x89594c);
            self.gables(&mut g.land, front, n, true);
            return;
        }
        for i in 0..n {
            let x = (2 * i + 1) as f32 * pitch - w;
            self.pane(&mut g.land, self.at(x, 3.2, front + 0.1), 9., 6.4, IRON);
            self.block(
                &mut g.land,
                [x - 5.5, 6.5, front],
                [x + 5.5, 7., front + 2.],
                BRASS,
            );
            self.window(g, x, 7.7, front + 0.1, i % 2 == 0);
            let containers: [_; 3] = std::array::from_fn(|j| {
                let color = [0x986652, 0x997d4e, 0x48616e][(i + j + self.variant) % 3];
                (2.8, color)
            });
            self.stack(
                b,
                &mut g.land,
                vec2(x, d * 0.72),
                vec2(5.7, 1.4),
                &containers[..=i % 3],
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_buildings_fit_both_orientations_at_both_levels_of_detail() {
        for board in [Board::new(0), Board::new(4)] {
            let centre = Vec2::from(board.map.buildings[0].pos) / board.scale;
            for (kind, width, depth, height) in [
                (b'm', 55., 30., 5.),
                (b'h', 75., 45., 13.),
                (b's', 85., 50., 9.),
                (b'f', 70., 50., 10.),
                (b'o', 40., 35., 36.),
            ] {
                for variant in 0..4 {
                    let footprint = if variant % 2 == 0 {
                        vec2(width, depth)
                    } else {
                        vec2(depth, width)
                    } / board.scale;
                    let plot = Plot {
                        kind,
                        centre,
                        footprint,
                        height: height / board.scale,
                        variant,
                    };
                    for detail in [false, true] {
                        let mut g = Geometry::default();
                        board.special(&mut g, plot, detail);
                        assert!(
                            !g.land.points.is_empty(),
                            "missing {} at detail={detail}",
                            kind as char
                        );
                        for p in g.land.points.iter().chain(&g.fire.points) {
                            let v = Vec3::from(*p);
                            assert!(
                                v.is_finite()
                                    && (v.xz() - centre)
                                        .abs()
                                        .cmple(footprint * 0.5 + Vec2::splat(1e-5))
                                        .all(),
                                "{} exceeded its parcel at {v}",
                                kind as char
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn stalls_leave_shop_doorways_and_sidewalks_clear() {
        let b = Board::new(1);
        let p = vec2(-3., -20.);
        for rotated in [false, true] {
            let orient = |v: Vec2| if rotated { v.yx() } else { v };
            let extent = orient(vec2(105., 80.)) / b.scale;
            let plot = Plot {
                kind: b'm',
                centre: p + orient(vec2(5., -5.)) / b.scale,
                footprint: orient(vec2(55., 30.)) / b.scale,
                height: 5. / b.scale,
                variant: 3,
            };
            let mut g = Geometry::default();
            b.stalls(&mut g, p, extent, plot);
            assert!(!g.land.points.is_empty());
            for vertex in &g.land.points {
                let xz = Vec3::from(*vertex).xz();
                assert!(
                    (xz - p)
                        .abs()
                        .cmplt(extent * 0.5 - Vec2::splat(5. / b.scale))
                        .all()
                );
                assert!(
                    (xz - plot.centre)
                        .abs()
                        .cmpgt(plot.footprint * 0.5 + Vec2::splat(3. / b.scale))
                        .any()
                );
            }
        }
    }
}

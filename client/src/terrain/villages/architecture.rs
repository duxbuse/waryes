//! Non-residential buildings. At district scale the roofline carries the
//! silhouette. The near tile adds entrances, roof lights and working yards.
use super::*;
mod freight;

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
        // A covered produce arcade, a short fair, a double market or a
        // single row of round pavilions. The Sound trades under cover.
        let plan = if self.id == 3 {
            0
        } else {
            (plot.variant + self.id) % 4
        };
        let long =
            ((half - (p - plot.centre).abs()).dot(along.abs()) / u).min([48., 32., 57., 41.][plan]);
        let count = ((long - 10.) / 9.).floor() as i32;
        if matches!(plan, 1 | 2) && long > 17. && edge - depth > 23. * u {
            self.bunting(
                &mut g.land,
                plot.centre + front * (depth + 16. * u),
                along * (long - 7.) * u,
                plot.variant,
            );
        }
        let narrow = (edge - depth) < 21. * u;
        let first = if narrow { 7. } else { 11. };
        let dye = [0x38827a, 0x318c85, 0xcb7631, 0x9c4237, 0x833854][self.id];
        for row in 0..if matches!(plan, 1 | 2) { 2 } else { 1 } {
            let offset = depth + (first + row as f32 * 13.) * u;
            if offset + 8. * u > edge {
                break;
            }
            for i in -count..=count {
                let v = plot.variant + (i + count) as usize + row * 3;
                if i == 0 || (plan != 0 && v.is_multiple_of(5)) {
                    continue;
                }
                let at = plot.centre + along * (i as f32 * 9. * u) + front * offset;
                let base = point(at, self.surface(at));
                let paint = [0xd39f45, dye, 0xb54b36, 0xe7d6b7][v % 4];
                let extent = (along.abs() * 3.5 + front * 2.55) * u;
                let top = base + Vec3::Y * 4.1 * u;
                if plan == 0 {
                    // A continuous pitched awning sheltering the stalls.
                    let rib = |x: f32, z: f32| {
                        let q = at + along * x * u;
                        point(
                            q + front * z * u,
                            self.surface(q) + (7. - z.abs() * 0.55) * u,
                        )
                    };
                    for sign in [-1., 1.] {
                        let x = sign * 4.5;
                        let z = sign * 3.8;
                        let tile = if self.id == 3 { 0xb6cbd2 } else { dye };
                        g.land
                            .quad(rib(-x, 0.), rib(-x, z), rib(x, z), rib(x, 0.), tile);
                        g.land.quad(
                            rib(-x, z),
                            rib(-x, z) - Vec3::Y * u,
                            rib(x, z) - Vec3::Y * u,
                            rib(x, z),
                            dye,
                        );
                    }
                    g.land.block(top, point(extent * 0.22, 5.4 * u), IRON);
                } else if plan == 3 {
                    g.land.taper(
                        top,
                        3.9 * u,
                        0.5 * u,
                        3.9 * u,
                        8,
                        if i % 2 == 0 { dye } else { 0xeac886 },
                    );
                    g.land
                        .taper(top + Vec3::Y * 3.9 * u, 0.55 * u, 0., 1.8 * u, 5, BRASS);
                } else {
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
                }
                // Sloped canopy and a separate counter let goods catch the light.
                g.land.block(
                    base + Vec3::Y * 1.28 * u,
                    point(extent * 1.60, 4.2 * u),
                    0x655451,
                );
                if !narrow {
                    let apron = at + front * 3.6 * u;
                    g.land.block(
                        point(apron, self.surface(apron) + 1.16 * u),
                        point((along.abs() * 4.8 + front * 1.55) * u, 1.95 * u),
                        tint(paint, 0.78),
                    );
                }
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
            roof: rooflines::StreetPaint::for_plot(self, plot).roof,
        };
        if detail && site.base < -8. {
            let front = match plot.kind {
                b'm' => Some(0.58),
                b's' => Some(-0.24),
                _ => None,
            };
            if let Some(factor) = front {
                site.lower_arcade(self, g, factor * site.d);
            }
        }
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

    // A high retaining wall on a sloping market or bus station becomes
    // a row of shuttered stores. Keep the lintel aligned with the upper hall.
    fn lower_arcade(&self, board: &Board, g: &mut Geometry, front: f32) {
        let bays = (self.w / 6.).floor().max(1.) as usize;
        let step = self.w / bays as f32;
        for i in 0..bays {
            let x = (2 * i + 1) as f32 * step - self.w;
            let lamp = self.at(x, 0., front + 0.3);
            let curb = (board.surface(lamp.xz()) - lamp.y) / self.metre + 1.;
            if curb > -6. {
                continue;
            }
            let width = 1.54 * step;
            let color = [0x314453, 0x793f33, 0x376260][(self.variant + i) % 3];
            self.pane(
                &mut g.land,
                self.at(x, curb + 2.2, front + 0.13),
                width,
                4.6,
                GLASS,
            );
            self.block(
                &mut g.land,
                [x - step * 0.9, curb + 4.5, front],
                [x + step * 0.9, curb + 5.4, front + 1.6],
                color,
            );
            if i % 2 == 0 {
                self.window(g, x, curb + 2.5, front + 0.21, true);
            }
            let mut y = -3.;
            while y > curb + 7. {
                self.pane(&mut g.land, self.at(x, y, front + 0.17), width, 2.5, GLASS);
                y -= 5.;
            }
        }
    }

    // Markets have symmetrical gables. Freight buildings have steep lights
    // on one face, giving the roof a sawtooth profile.
    fn gables(&self, land: &mut Batch, front: f32, bays: usize, glazed: bool) {
        let pitch = self.w / bays as f32;
        let (offset, rise, roof, side) = if glazed {
            (pitch * 0.64, 4., mix(self.roof, 0x829098, 0.40), 0x39596a)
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
        // Five size bands are set by the street plan. Use a different
        // cycle for architecture so two equal lots can trade differently.
        let style = self.variant % 6;
        if !detail {
            let facade = [MORTAR, STONE, 0xa86746, 0x887e71][(self.variant / 3) % 4];
            self.block(&mut g.land, [-w, self.base, -d], [w, h, front], facade);
            match style {
                0 => self.vault(&mut g.land, front),
                1 => {
                    // Raised clerestory above a low covered arcade.
                    self.block(&mut g.land, [-w, h, -d], [w, h + 0.85, front], self.roof);
                    self.block(
                        &mut g.land,
                        [-0.79 * w, h + 0.85, -0.64 * d],
                        [0.79 * w, h + 4.3, 0.14 * d],
                        GLASS,
                    );
                    self.block(
                        &mut g.land,
                        [-0.86 * w, h + 4.3, -0.7 * d],
                        [0.86 * w, h + 5.2, 0.2 * d],
                        mix(COPPER, self.roof, 0.6),
                    );
                }
                5 => {
                    // Upstairs shopkeeper's flat set back from the arcade.
                    self.block(
                        &mut g.land,
                        [-w, h, -d],
                        [w, h + 0.7, front],
                        tint(self.roof, 0.76),
                    );
                    let west = -w * 0.88;
                    let east = w * 0.26;
                    self.block(
                        &mut g.land,
                        [west, h + 0.7, -d * 0.81],
                        [east, h + 5.5, d * 0.33],
                        tint(facade, 1.17),
                    );
                    self.block(
                        &mut g.land,
                        [west - 0.7, h + 5.5, -d * 0.87],
                        [east + 0.7, h + 6.4, d * 0.39],
                        self.roof,
                    );
                    for i in 0..3 {
                        let x = west + (i as f32 + 0.5) * (east - west) / 3.;
                        self.pane(
                            &mut g.land,
                            self.at(x, h + 3.4, d * 0.33 + 0.12),
                            w * 0.21,
                            2.3,
                            GLASS,
                        );
                    }
                }
                n => self.gables(&mut g.land, front, n, n == 4),
            }
            return;
        }
        let n = (w / [3.5, 5., 4.4][style % 3]).floor().max(2.) as usize;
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
            // Break the frontage into individual canvas blinds on a row
            // of shops. Covered halls keep one continuous colonnade.
            let depth = match style {
                2 | 3 if i % 3 == 1 => 0.76 * d,
                4 | 5 => 0.90 * d,
                _ => d,
            };
            if i % 2 == 0 {
                g.fire.block(
                    self.at(x, 3., depth - 0.6),
                    Vec3::splat(0.95 * self.metre),
                    LIGHT,
                );
            }
            let rear = |x| self.at(x, 4.7, front);
            let edge = |x| self.at(x, 3.4, depth);
            g.land
                .quad(rear(x - r), edge(x - r), edge(x + r), rear(x + r), color);
            self.pane(&mut g.land, self.at(x, 3.12, depth), 2. * r, 0.56, color);
            self.block(
                &mut g.land,
                [x - r, self.base, depth - 0.45],
                [x - r + 0.36, 3.4, depth - 0.09],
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
            // On corners, carry each strip around the other three faces.
            // Upper tiers may be offset, so centre their side returns too.
            let radius = if y > tier { half } else { 0.82 * w };
            let band = if (floor + self.variant).is_multiple_of(4) {
                0x536777
            } else {
                GLASS
            };
            self.pane(&mut g.land, self.at(x, y, z + 0.12), span, 2.6, band);
            self.pane(&mut g.land, self.at(x, y, -z - 0.12), span, 2.6, band);
            for sign in [-1., 1.] {
                let edge = x + sign * (radius + 0.12);
                let pt = |j, dv| self.at(edge, y + dv, -sign * j * z);
                g.land.quad(
                    pt(-0.88, -1.3),
                    pt(0.88, -1.3),
                    pt(0.88, 1.3),
                    pt(-0.88, 1.3),
                    band,
                );
            }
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

    fn apron(&self, b: &Board, centre: Vec2, half: Vec2) -> [Vec3; 4] {
        [(-1., -1.), (-1., 1.), (1., 1.), (1., -1.)].map(|(dx, dz)| {
            let p = self
                .at(centre.x + dx * half.x, 0., centre.y + dz * half.y)
                .xz();
            point(p, b.surface(p) + 0.7 * self.metre)
        })
    }

    fn stack(&self, land: &mut Batch, [a, c, d, e]: [Vec3; 4], layers: &[(f32, u32)]) {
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
                    &mut g.land,
                    self.apron(b, vec2(x, d * 0.54), vec2(1.3, 5.5)),
                    &[(1.5, color), (1.1, GLASS), (0.4, STONE)],
                );
            }
        }
    }

    // Long-span shed with a barrel roof. Glazed strips and metal ribs
    // meet the cladding at the same vertices, even on the curved sections.
    fn vault(&self, land: &mut Batch, front: f32) {
        let (w, d, h) = (self.w, self.d, self.h);
        let edge = |x: f32, row: usize| {
            let t = row as f32 / 8.;
            self.at(
                x * w,
                h + 4. * t * (1. - t) * (d * 0.42).min(9.),
                t * (d + front) - d,
            )
        };
        let paint = [0x687e81, 0x7d574e, 0x77787e][(self.variant / 5) % 3];
        for row in 0..8 {
            let mut last = -1.;
            for i in 0..4 {
                let lo = i as f32 * 0.5 - 0.81;
                let hi = lo + 0.12;
                for (end, colour) in [
                    (lo, paint),
                    (hi, if (2..6).contains(&row) { GLASS } else { IRON }),
                ] {
                    land.quad(
                        edge(last, row),
                        edge(last, row + 1),
                        edge(end, row + 1),
                        edge(end, row),
                        colour,
                    );
                    last = end;
                }
            }
            land.quad(
                edge(last, row),
                edge(last, row + 1),
                edge(1., row + 1),
                edge(1., row),
                paint,
            );
            for sign in [-1., 1.] {
                let middle = self.at(sign * w, h, (front - d) * 0.5);
                let (a, b) = if sign < 0. {
                    (row + 1, row)
                } else {
                    (row, row + 1)
                };
                land.tri(middle, edge(sign, a), edge(sign, b), 0x8b7163);
            }
        }
    }

    // Each bay has its own loading sill. Step the doors down the slope
    // while keeping the roofline and upper windows level.
    fn loading_dock(&self, b: &Board, land: &mut Batch, x: f32, front: f32) -> f32 {
        let base = self.apron(b, vec2(x, front + 1.6), vec2(5.5, 1.6));
        let [a, c, d, e] = landing(land, base, self.metre, 0.65);
        land.quad(a, c, d, e, 0x918a7a);
        let sill = (a.y - self.origin.y) / self.metre;
        self.pane(
            land,
            self.at(x, sill - 0.25, front + 3.29),
            10.8,
            0.44,
            BRASS,
        );
        if sill < -6. {
            let band = self.h - 3.3;
            self.pane(land, self.at(x, band, front + 0.13), 11.5, 2.9, GLASS);
            for dx in [-3., 0., 3.] {
                self.pane(land, self.at(x + dx, band, front + 0.24), 0.46, 3., STONE);
            }
            // A downpipe ties the high eaves to the individual canopies.
            self.block(
                land,
                [x - 5.5, sill, front],
                [x - 4.9, self.h, front + 0.54],
                IRON,
            );
        }
        sill
    }

    // Tall side lights sit in the reveal below the overhanging roof.
    // A continuous transom ties the panes together under a barrel vault.
    fn depot_ends(&self, land: &mut Batch, front: f32) {
        let span = self.d + front;
        let centre = (front - self.d) * 0.5;
        let vault = matches!(self.variant % 8, 0 | 3);
        let count = if vault { 4 } else { 3 + self.variant % 2 };
        let pitch = span * 0.84 / count as f32;
        let h = self.h;
        for side in [-1., 1.] {
            let mut strip = |x: f32, y: f32, width: f32, height: f32, inset: f32, paint| {
                let p = self.at(side * (self.w - inset), y, centre - side * x);
                let dx = if self.rotated { -Vec3::X } else { -Vec3::Z }
                    * (0.5 * side * width * self.metre);
                let dy = Vec3::Y * (0.5 * height * self.metre);
                land.quad(p - dx - dy, p + dx - dy, p + dx + dy, p - dx + dy, paint);
            };
            let band = if vault { h - 4.5 } else { h - 3.5 };
            let sill = if vault { h - 7.5 } else { h - 5.5 };
            for i in 0..count {
                let x = (i as f32 + 0.5) * pitch - span * 0.42;
                let glass = [0x415565, GLASS, 0x3f5157][(self.variant + i) % 3];
                strip(x, band, pitch * 0.83, 2. * (band - sill), 0.19, glass);
                strip(x, band, 0.43, 2. * (band - sill), 0.07, IRON);
                let bottom = self.base;
                strip(
                    x - pitch * 0.5,
                    (bottom + h) * 0.5,
                    0.83,
                    h - bottom,
                    0.14,
                    0x756960,
                );
                if (i + self.variant).is_multiple_of(2) {
                    for j in 0..3 {
                        strip(
                            x,
                            sill - 2. - j as f32 * 0.86,
                            pitch * 0.58,
                            0.55,
                            0.16,
                            IRON,
                        );
                    }
                }
            }
            strip(
                span * 0.42,
                (self.base + h) * 0.5,
                0.83,
                h - self.base,
                0.14,
                0x756960,
            );
            strip(
                0.,
                sill,
                span * 0.89,
                0.56,
                0.,
                if vault { BRASS } else { STONE },
            );
            if vault {
                strip(0., band + 0.8, span * 0.84, 0.45, 0., IRON);
            }
        }
    }

    // Freight sheds mix older north-light roofs with vaulted stores
    // and low workshops with a glazed clerestory.
    fn depot(&self, b: &Board, g: &mut Geometry, detail: bool) {
        let (w, d, h) = (self.w, self.d, self.h);
        let front = 0.30 * d;
        let module = [16., 10., 12., 13., 11., 10., 15., 12.][self.variant % 8];
        let n = (w / module).ceil() as usize;
        let pitch = w / n as f32;
        // Receiving offices displace one loading bay and come forward
        // over the apron. Keep the remaining truck lanes clear.
        let office = match self.variant % 8 {
            1 | 5 if n >= 3 => Some(0),
            3 | 7 if n >= 3 => Some(n - 1),
            _ => None,
        };
        if let Some(i) = office {
            let x = (2 * i + 1) as f32 * pitch - w;
            self.receiving_office(g, x, pitch, front, detail);
        }
        if !detail {
            let wall = [0x8f654c, 0x89594c, 0x6a6866][self.variant % 3];
            // Leave a shallow reveal inside the surveyed footprint.
            self.block(
                &mut g.land,
                [0.32 - w, self.base, -d],
                [w - 0.32, h, front],
                wall,
            );
            match self.variant % 8 {
                0 | 3 => self.vault(&mut g.land, front),
                5 | 6 => self.monitor_roof(&mut g.land, front),
                7 => self.gables(&mut g.land, front, 2, false),
                2 => {
                    self.block(&mut g.land, [-w, h, -d], [w, h + 1., front], IRON);
                    self.block(
                        &mut g.land,
                        [-w * 0.85, h + 1., -d * 0.75],
                        [w * 0.85, h + 4.7, d * 0.05],
                        GLASS,
                    );
                    self.block(
                        &mut g.land,
                        [-w * 0.9, h + 4.7, -d * 0.8],
                        [w * 0.9, h + 5.6, d * 0.1],
                        mix(COPPER, self.roof, 0.62),
                    );
                }
                _ => self.gables(&mut g.land, front, n, true),
            }
            return;
        }
        self.depot_ends(&mut g.land, front);
        for i in 0..n {
            let x = (2 * i + 1) as f32 * pitch - w;
            // Raised extractor hoods on alternate bays, with the
            // flashing bedded into the shallow pitch.
            let count = match self.variant % 8 {
                1 | 4 => 1 + (self.variant + i) % 2,
                2 => {
                    self.block(
                        &mut g.land,
                        [x - 0.5, h + 1., -0.76 * d],
                        [x + 0.5, h + 4.7, 0.06 * d],
                        STONE,
                    );
                    0
                }
                _ => 0,
            };
            for vent in 0..count {
                let z = d
                    * (if count == 1 {
                        -0.36
                    } else {
                        -0.68 + 0.64 * vent as f32
                    });
                let a = x + 0.14 * pitch;
                let r = 0.21 * pitch;
                self.block(
                    &mut g.land,
                    [a - r, h + 1.9, z - 1.65],
                    [a + r, h + 4.1, z + 1.65],
                    IRON,
                );
                self.block(
                    &mut g.land,
                    [a - r - 0.23, h + 4.1, z - 1.85],
                    [a + r + 0.23, h + 4.46, z + 1.85],
                    STONE,
                );
            }
            if Some(i) == office {
                continue;
            }
            for sign in [-1., 1.] {
                let a = x + sign * pitch * 0.79;
                let at = |dx, z| self.at(a + dx, 0., z).xz();
                b.drape(
                    &mut g.land,
                    [at(-0.28, front), at(-0.28, d), at(0.28, d), at(0.28, front)],
                    1.02,
                    0xc1a161,
                );
            }
            let sill = self.loading_dock(b, &mut g.land, x, front);
            // Alternating ribbed doors and dark rolled-up bays.
            if !(self.variant + i).is_multiple_of(3) {
                for row in 0..6 {
                    self.pane(
                        &mut g.land,
                        self.at(x, sill + row as f32 + 0.6, front + 0.19),
                        8.5,
                        0.84,
                        0x626574,
                    );
                }
            }
            self.pane(
                &mut g.land,
                self.at(x, sill + 3.2, front + 0.1),
                9.,
                6.4,
                IRON,
            );
            let canopy = [COPPER, BRASS, 0x944636, 0x76828b][(self.variant / 2) % 4];
            let length = (d * 0.32).min(6.5);
            let span = if self.variant.is_multiple_of(2) {
                5.5
            } else {
                pitch - 0.6
            };
            self.block(
                &mut g.land,
                [x - span, sill + 6.5, front],
                [x + span, sill + 7.2, front + length],
                canopy,
            );
            self.window(g, x, sill + 7.8, front + 0.1, i % 2 == 0);
            let containers: [_; 3] = std::array::from_fn(|j| {
                let color = [0x986652, 0x997d4e, 0x48616e][(i + j + self.variant) % 3];
                (2.8, color)
            });
            let layers = if self.variant % 3 == 1 {
                // Leave the covered express loading lanes free.
                0
            } else {
                (i + self.variant / 3) % 4
            };
            if layers != 0 {
                let z = d * 0.72;
                let base = self.apron(b, vec2(x, z), vec2(5.7, 1.4));
                let pad = landing(&mut g.land, base, self.metre, 0.18);
                self.stack(&mut g.land, pad, &containers[..layers]);
                // Corner posts and pressed ribs stop at each stacking seam.
                let floor = (pad[0].y - self.origin.y) / self.metre;
                for (j, &(_, paint)) in containers[..layers].iter().enumerate() {
                    for rib in -3..=3 {
                        let x = x + rib as f32 * 1.78;
                        let y = floor + 1.4 + 2.8 * j as f32;
                        self.pane(
                            &mut g.land,
                            self.at(x, y, z + 1.5),
                            0.42,
                            2.53,
                            tint(paint, if rib == 3 || rib == -3 { 0.53 } else { 0.81 }),
                        );
                    }
                }
            }
        }
    }
}

// Cast a level pad on the apron. Bury its four vertical skirts into the
// slope and let the caller choose between a visible or occupied top.
pub(super) fn landing(land: &mut Batch, apron: [Vec3; 4], metre: f32, rise: f32) -> [Vec3; 4] {
    let y = apron
        .into_iter()
        .map(|p| p.y)
        .fold(f32::NEG_INFINITY, f32::max)
        + rise * metre;
    let top = apron.map(|p| p.with_y(y));
    let foot = apron.map(|p| p - Vec3::Y * metre);
    for i in 0..4 {
        let j = (i + 1) % 4;
        land.quad(foot[i], foot[j], top[j], top[i], 0x554e4b);
    }
    top
}

// The Crown's exchange. The drum, copper ribs and lantern sit on a
// continuous parapet. All dimensions here are in landmark model units.
pub(super) fn exchange(stone: &mut Batch, lights: &mut Batch, w: f32, d: f32, h: f32) {
    const LIMESTONE: u32 = 0xc3af95;
    let roof = Vec3::Y * h;
    for sign in [-1., 1.] {
        let z = sign * d * 0.5;
        let x = sign * w * 0.5;
        stone.block(vec3(0., h + 0.09, z), vec3(w, 0.11, 0.09), LIMESTONE);
        stone.block(vec3(x, h + 0.09, 0.), vec3(0.09, 0.11, d), LIMESTONE);
        for offset in [-0.44, -0.23, 0., 0.23, 0.44] {
            stone.block(
                vec3(x, 0.48 * h, d * offset),
                vec3(0.08, 0.96 * h, 0.092),
                STONE,
            );
            if offset < 0.44 {
                for y in [0.22, 0.52, 0.81] {
                    stone.block(
                        vec3(x, y * h, d * (offset + 0.108)),
                        vec3(0.04, 0.16, 0.18),
                        GLASS,
                    );
                }
            }
        }
        for side in [-1., 1.] {
            let base = vec3(side * (w * 0.5 - 0.29), h + 0.05, z - sign * 0.29);
            stone.block(base + Vec3::Y * 0.09, vec3(0.43, 0.18, 0.43), STONE);
            stone.block(base + Vec3::Y * 0.18, vec3(0.49, 0.04, 0.49), IRON);
            stone.taper(base + Vec3::Y * 0.2, 0.25, 0.11, 0.16, 8, COPPER);
            stone.taper(base + Vec3::Y * 0.34, 0.047, 0.012, 0.13, 8, BRASS);
            stone.block(
                vec3(side * (w * 0.5 - 0.12), h * 0.5, z),
                vec3(0.13, h, 0.096),
                STONE,
            );
        }
        // Paired porticos face the paths leading through the square.
        let front = vec3(0., 0., z + sign * 0.12);
        stone.block(front + Vec3::Y * 0.04, vec3(1.42, 0.12, 0.52), STONE);
        stone.block(vec3(0., 0.27, z), vec3(0.34, 0.52, 0.07), IRON);
        for n in 0..7 {
            let step = n as f32;
            stone.block(
                front + vec3(0., -0.53 - step * 0.038, sign * (0.29 + step * 0.061)),
                vec3(1.42, 1.17, 0.064),
                LIMESTONE,
            );
        }
        let lintel = h - 0.09;
        for column in [-0.58, -0.24, 0.24, 0.58] {
            let foot = front + vec3(column, 0.08, sign * 0.1);
            stone.taper(foot, 0.076, 0.06, lintel - 0.08, 8, LIMESTONE);
            for dy in [0.04, lintel - 0.12] {
                stone.block(foot + Vec3::Y * dy, vec3(0.18, 0.08, 0.18), STONE);
            }
        }
        stone.block(front + Vec3::Y * lintel, vec3(1.56, 0.14, 0.46), LIMESTONE);
        let eave = front + vec3(0., lintel + 0.07, 0.24 * sign);
        let outer = Vec3::X * 0.78 * sign;
        let peak = eave + Vec3::Y * 0.33;
        let back = Vec3::Z * 0.46 * sign;
        stone.tri(eave - outer, eave + outer, peak, STONE);
        for (a, b) in [(eave + outer, peak), (peak, eave - outer)] {
            stone.quad(a, a - back, b - back, b, COPPER);
        }
    }
    let r = w.min(d) * 0.34;
    for (base, bottom, top, height, shade) in [
        (0.06, 1.08, 1.08, 0.14, STONE),
        (0.20, 0.94, 0.94, 0.31, GLASS),
        (0.51, 1.04, 1.04, 0.08, LIMESTONE),
        (0.59, 1.06, 0.94, 0.20, COPPER),
        (0.79, 0.94, 0.66, 0.22, 0x52857a),
        (1.01, 0.66, 0.24, 0.14, 0x6a9688),
    ] {
        stone.taper(
            roof + Vec3::Y * base,
            r * bottom,
            r * top,
            height,
            16,
            shade,
        );
    }
    for i in 0..16 {
        let angle = std::f32::consts::TAU * i as f32 / 16.;
        let radial = vec3(angle.cos(), 0., -angle.sin());
        let edge = radial.cross(Vec3::Y) * 0.022;
        let rib = |y, width| roof + radial * (r * width + 0.01) + Vec3::Y * y;
        stone.taper(rib(0.19, 0.94), 0.041, 0.041, 0.33, 6, LIMESTONE);
        let path = [
            rib(0.59, 1.06),
            rib(0.79, 0.94),
            rib(1.01, 0.66),
            rib(1.15, 0.24),
        ];
        for [a, b] in path.array_windows() {
            stone.quad(*a + edge, *a - edge, *b - edge, *b + edge, 0x355d5c);
        }
    }
    lights.taper(roof + Vec3::Y * 1.15, r * 0.14, r * 0.14, 0.21, 8, 0xb68052);
    stone.taper(roof + Vec3::Y * 1.36, r * 0.24, 0.04, 0.14, 8, COPPER);
    stone.taper(roof + Vec3::Y * 1.5, 0.039, 0.001, 0.19, 6, BRASS);
}

impl Board {
    // A farm market only occupies part of a full village parcel. Use its
    // long, empty side for a local amenity. All dimensions follow the
    // actual setback, leaving the original entrance and shop intact.
    pub(super) fn fairground(&self, geo: &mut Geometry, p: Vec2, lot: Vec2, plot: Plot) {
        let u = self.scale.recip();
        let half = lot * (0.5 * self.scale);
        let offset = (plot.centre - p) * self.scale;
        let side = if offset.x > 0. { -1. } else { 1. };
        let gap = half.x + offset.x.abs() - plot.footprint.x * self.scale * 0.5;
        let span = vec2((gap - 26.) * 0.5, half.y - 13.);
        if span.min_element() < 19. || plot.footprint.x < plot.footprint.y {
            self.stalls(geo, p, lot, plot);
            return;
        }
        let c = p + Vec2::X * side * (half.x - span.x - 10.) * u;
        let at = |x, z| c + vec2(x, z) * span * u;
        let land = &mut geo.land;
        let winter = self.id == 3;
        let court = self.id == 4;
        let stock = self.id == 0 && p.y < 0.;
        let floor = if winter {
            0x7794a5
        } else if court {
            0x365e5a
        } else if stock {
            0x967048
        } else {
            0x5e733e
        };
        let centre = if winter {
            0x92b4bd
        } else if court {
            0x416965
        } else if stock {
            0xb19168
        } else {
            0x6d8045
        };
        let path = |i: usize, size: f32| {
            let v = Vec2::from_angle(i as f32 * std::f32::consts::TAU / 24.);
            let v = if winter || court {
                v / (0.19 + 0.81 * v.abs().max_element())
            } else {
                v
            };
            c + v * span * u * size
        };
        for i in 0..24 {
            for (inner, outer, shade) in [
                (0., 0.70, centre),
                (0.70, 0.84, floor),
                (0.84, 0.91, 0xb09a76),
                (0.91, 1., if winter { 0xc3d4d9 } else { 0x405836 }),
            ] {
                self.drape(
                    land,
                    [
                        path(i, inner),
                        path(i, outer),
                        path(i + 1, outer),
                        path(i + 1, inner),
                    ],
                    1.13,
                    shade,
                );
            }
            if (stock || winter) && i % 6 != 0 {
                let a = path(i, 0.88);
                let b = path(i + 1, 0.88);
                let ink = if winter { 0xac4437 } else { 0xe0cba2 };
                let x = point(a, self.surface(a));
                let y = point(b, self.surface(b));
                land.block(x + Vec3::Y * 1.8 * u, vec3(0.85, 4.6, 0.85) * u, IRON);
                for h in [2.1, 3.5] {
                    let l = x + Vec3::Y * h * u;
                    let r = y + Vec3::Y * h * u;
                    let d = Vec3::Y * 0.74 * u;
                    land.quad(l, r, r + d, l + d, ink);
                    land.quad(r, l, l + d, r + d, ink);
                }
            }
        }
        if winter {
            for z in [-0.42, 0., 0.42] {
                self.slab_at(
                    land,
                    at(0., z),
                    vec2(span.x * 1.59, 0.95) * u,
                    1.24,
                    if z == 0. { 0xa7443b } else { 0x476680 },
                );
            }
        } else if court {
            for z in [-0.55, 0., 0.55] {
                let q = at(0., z);
                let base = point(q, self.surface(q));
                land.taper(base, 5.5 * u, 5.5 * u, 2.6 * u, 8, STONE);
                land.taper(
                    base + Vec3::Y * 2.6 * u,
                    3.9 * u,
                    2.8 * u,
                    3.1 * u,
                    8,
                    0x345132,
                );
                land.taper(base + Vec3::Y * 5.7 * u, 3. * u, 0., 7. * u, 8, 0x537440);
            }
            for side in [-1., 1.] {
                for z in [-0.42, 0.42] {
                    let q = at(0.55 * side, z);
                    self.slab_at(land, q, vec2(5., span.y * 0.47) * u, 1.24, 0xb64c3e);
                }
            }
        } else if stock {
            for x in [-0.4, 0.4] {
                for z in [-0.38, 0.38] {
                    let q = at(x, z);
                    land.taper(
                        point(q, self.surface(q) + u),
                        3.1 * u,
                        3.1 * u,
                        3.5 * u,
                        8,
                        0xd4a355,
                    );
                }
            }
        } else {
            // Annual cricket match on the village green.
            self.slab_at(land, c, vec2(8., 31.) * u, 1.25, 0xc1a472);
            for sign in [-1., 1.] {
                self.slab_at(
                    land,
                    c + Vec2::Y * sign * 11. * u,
                    vec2(10., 0.65) * u,
                    1.32,
                    0xf0e1c0,
                );
                let q = c + Vec2::Y * sign * 13. * u;
                land.block(
                    point(q, self.surface(q) + u * 2.2),
                    vec3(1.9, 2.7, 0.45) * u,
                    0xede3b8,
                );
            }
        }
        if self.id == 0 {
            // The livestock fair has striped canvas galleries and carts,
            // while the cricketers use terraced wooden seats overlooking
            // the pitch. Stay in the setback between shop and kerb.
            let start = plot.centre + Vec2::Y * plot.footprint.y * 0.5;
            let space = (p.y + lot.y * 0.5 - start.y) * self.scale;
            if space > 31. {
                for side in [-1., 1.] {
                    let q = start + vec2(side * 14., 14.) * u;
                    let base = point(q, self.surface(q));
                    if stock {
                        for dx in [-6., 6.] {
                            land.block(base + vec3(dx, 3., 0.) * u, vec3(0.66, 8., 0.66) * u, IRON);
                        }
                        for i in -2..=2 {
                            let roof = base + vec3(i as f32 * 3.2, 6.3, 0.) * u;
                            let ridge = roof + Vec3::Y * 2.4 * u;
                            let ink = if i % 2 == 0 { 0xa14332 } else { 0xe7d2a9 };
                            for sign in [-1., 1.] {
                                let d = Vec3::X * (sign * 1.6 * u);
                                let eave = roof + Vec3::Z * (sign * 5. * u);
                                land.quad(ridge - d, eave - d, eave + d, ridge + d, ink);
                            }
                        }
                        land.block(base + Vec3::Y * 1.9 * u, vec3(12., 2.9, 5.) * u, 0x87674b);
                    } else {
                        for row in 0..3 {
                            let pos = q + Vec2::X * row as f32 * 2.4 * u;
                            let h = 2.7 + row as f32 * 1.3;
                            let v = point(pos, self.surface(pos));
                            land.block(v + Vec3::Y * h * 0.5 * u, vec3(2.35, h, 16.) * u, 0x7e5032);
                            land.block(v + Vec3::Y * h * u, vec3(2.4, 0.45, 16.) * u, 0xb88b62);
                        }
                    }
                }
            }
            let rear = p.y - lot.y * 0.5;
            if plot.centre.y - plot.footprint.y * 0.5 - rear > 21. * u {
                let q = vec2(plot.centre.x, rear + 11. * u);
                self.slab_at(land, q, vec2(45., 10.) * u, 1.15, 0x786e60);
                for i in 0..3 {
                    if i == 1 && !stock {
                        continue;
                    }
                    self.parked(
                        land,
                        q + Vec2::X * (i as f32 - 1.) * 14. * u,
                        true,
                        stock || i == 0,
                        plot.variant + i,
                    );
                }
            }
        }
        let entrance = vec2(plot.centre.x, p.y + lot.y * 0.5);
        if winter {
            self.ploughed_lane(
                land,
                plot.centre + Vec2::Y * plot.footprint.y * 0.5,
                entrance,
            );
        } else {
            self.bunting(
                land,
                entrance - Vec2::Y * 9. * u,
                Vec2::X * 16. * u,
                plot.variant,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freight_aprons_vary_the_count_and_spacing_of_loading_platforms() {
        let board = Board::new(1);
        let mut plans = std::collections::HashSet::new();
        for variant in 0..12 {
            let site = Site {
                origin: Vec3::ZERO,
                rotated: false,
                metre: 1.,
                base: -1.,
                w: 42.,
                d: 21.,
                h: 14.,
                variant,
                roof: IRON,
            };
            let mut g = Geometry::default();
            site.depot(&board, &mut g, true);
            // The outer lips of the loading platforms, seen in plan.
            let mut lips = std::collections::BTreeSet::new();
            for [x, _, z] in g.land.points {
                if (z - (site.d * 0.30 + 3.29)).abs() < 0.01 {
                    lips.insert(x.round() as i32);
                }
            }
            assert!(lips.len() >= 4);
            plans.insert(lips);
        }
        assert!(plans.len() >= 3, "{plans:?}");
    }

    #[test]
    fn depot_door_thresholds_follow_the_grade_down_to_each_loading_bay() {
        let b = Board::new(2);
        let p = vec2(-9.2, -2.22);
        for rotated in [false, true] {
            let site = Site {
                origin: point(p, b.surface(p) + 21. / b.scale),
                rotated,
                metre: b.scale.recip(),
                base: -50.,
                w: 36.,
                d: 21.,
                h: 13.,
                variant: 2,
                roof: IRON,
            };
            let mut g = Geometry::default();
            site.depot(&b, &mut g, true);
            // In the centre bay the pad absorbs the grade so the four
            // corners of the container lid stay level.
            let mut corners = vec![];
            for x in [-5.7, 5.7] {
                for z in [-1.4, 1.4] {
                    let pos = site.at(x, 0., 0.72 * site.d + z).xz();
                    let roof = g
                        .land
                        .points
                        .iter()
                        .copied()
                        .map(Vec3::from)
                        .filter(|v| v.xz().distance(pos) * b.scale < 0.05)
                        .map(|v| v.y)
                        .reduce(f32::max)
                        .expect("missing cargo corner");
                    corners.push(roof);
                }
            }
            assert!(
                corners
                    .iter()
                    .all(|v| (v - corners[0]).abs() * b.scale < 0.01),
                "box distorted on the hill: {corners:?}"
            );
            for x in [-24., 0., 24.] {
                let pos = site.at(x, 0., 0.3 * site.d + 0.1).xz();
                let bottom = g
                    .land
                    .points
                    .iter()
                    .copied()
                    .map(Vec3::from)
                    .filter(|v| v.xz().distance(pos) * b.scale < 4.6)
                    .map(|v| (v.y - b.surface(pos)) * b.scale)
                    .reduce(f32::min);
                assert!(
                    bottom.is_some_and(|m| (0.6..2.8).contains(&m)),
                    "{x}: {bottom:?}"
                );
            }
        }
    }

    #[test]
    fn freight_sheds_have_windows_on_both_ends_within_the_eaves() {
        let b = Board::new(2);
        for variant in 0..5 {
            let site = Site {
                origin: Vec3::ZERO,
                rotated: variant % 2 == 0,
                metre: 1.,
                base: -9.,
                w: 42.,
                d: 21.,
                h: 14.,
                variant,
                roof: IRON,
            };
            let mut g = Geometry::default();
            site.depot(&b, &mut g, true);
            for sign in [-1., 1.] {
                let out = site.at(sign, 0., 0.);
                let end = g
                    .land
                    .points
                    .iter()
                    .copied()
                    .map(Vec3::from)
                    .filter(|p| p.dot(out) > site.w - 0.3)
                    .collect::<Vec<_>>();
                assert!(
                    end.iter().any(|p| p.y > 7. && p.y < 13.),
                    "blank depot end {variant}/{sign}"
                );
                assert!(end.iter().all(|p| p.dot(out) <= site.w));
                assert!(end.len() <= 3 * 60);
            }
        }
    }

    #[test]
    fn neighbouring_freight_sheds_vary_the_roof_profile() {
        let board = Board::new(3);
        let mut profiles = std::collections::HashSet::new();
        for variant in 0..12 {
            let site = Site {
                origin: Vec3::ZERO,
                rotated: false,
                metre: 1.,
                base: -1.,
                w: 42.,
                d: 21.,
                h: 14.,
                variant,
                roof: IRON,
            };
            let mut g = Geometry::default();
            site.depot(&board, &mut g, false);
            let mut profile = [0u8; 8];
            for [x, y, _] in g.land.points {
                let i = ((x / site.w + 1.) * 4.).min(7.) as usize;
                profile[i] = profile[i].max(y as u8);
            }
            profiles.insert(profile);
        }
        assert!(profiles.len() >= 3, "{profiles:?}");
    }

    #[test]
    fn depot_roof_vents_stand_clear_of_the_sawtooth_glazing() {
        let b = Board::new(2);
        let site = Site {
            origin: Vec3::ZERO,
            rotated: false,
            metre: 1.,
            base: -2.,
            w: 32.,
            d: 17.,
            h: 12.,
            variant: 1,
            roof: IRON,
        };
        let mut g = Geometry::default();
        site.depot(&b, &mut g, true);
        assert!(g.land.points.iter().filter(|p| p[1] > site.h + 4.).count() >= 12);
    }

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
                for variant in 0..16 {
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
    fn shops_in_the_same_size_band_do_not_share_one_roof() {
        // Block::plots derives the width from variant % 5.
        let mut profiles = std::collections::HashSet::new();
        for variant in (0..40).step_by(5) {
            let site = Site {
                origin: Vec3::ZERO,
                rotated: false,
                metre: 1.,
                base: -1.,
                w: 27.5,
                d: 15.,
                h: 5.,
                variant,
                roof: IRON,
            };
            let mut g = Geometry::default();
            site.market(&mut g, false);
            let mut peaks = [0; 8];
            for [x, y, _] in g.land.points {
                let i = ((x / site.w + 1.) * 4.).min(7.) as usize;
                peaks[i] = peaks[i].max(y.round() as i32);
            }
            profiles.insert(peaks);
        }
        assert!(profiles.len() >= 4, "{profiles:?}");
    }

    #[test]
    fn village_fairs_vary_their_street_frontage() {
        let board = Board::new(0);
        let mut widths = std::collections::HashSet::new();
        for variant in 0..12 {
            let mut g = Geometry::default();
            let plot = Plot {
                kind: b'm',
                centre: Vec2::ZERO,
                footprint: vec2(36., 21.) / board.scale,
                height: 6. / board.scale,
                variant,
            };
            board.stalls(&mut g, Vec2::ZERO, vec2(158., 120.) / board.scale, plot);
            let width = g
                .land
                .points
                .iter()
                .map(|v| v[0].abs() * board.scale)
                .fold(0.0_f32, f32::max);
            widths.insert((width / 5.).round() as i32);
        }
        assert!(widths.len() >= 3, "market extents {widths:?}");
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

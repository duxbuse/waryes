//! Agricultural buildings have separate integrity, including outlying yards.
use super::*;

impl Board {
    pub(super) fn field_yards(
        &self,
        geo: &mut Geometry,
        id: usize,
        ruined: bool,
        detail: Option<IVec2>,
    ) {
        let u = self.scale.recip();
        for yard in self.farmyards(id) {
            let p = yard.centre * u;
            if let Some(tile) = detail {
                if (p * 0.5).floor().as_ivec2() != tile {
                    continue;
                }
                yard.garden(|q, h| self.street_tree(&mut geo.land, q * u, h));
                if ruined {
                    continue;
                }
            }
            let m = u * yard.scale;
            let at = |x, z| yard.at(x, z) * u;
            let base = |v| point(v, self.surface(v));
            if detail.is_none() {
                let ground = match (ruined, self.id) {
                    (true, _) => 0x483f3c,
                    (_, 3) => 0x81929b,
                    _ => [0x575138, 0x585338, 0x625941, 0x536044][yard.variant % 4],
                };
                // Give the yard, garden and crossing paths separate depths
                // below the driveway. All follow the same terrain triangles.
                let start = geo.land.points.len();
                self.slab_at(&mut geo.land, p, vec2(117., 90.) * m, 0.4, ground);
                if !ruined {
                    geo.land.pasture(start);
                    let yard_floor = mix(self.paint.road, ground, 0.46);
                    // The milk collection area runs out to the drafting pen.
                    let apron = if yard.crop == Settlement::Dairy {
                        47.
                    } else {
                        39.
                    };
                    self.slab_at(
                        &mut geo.land,
                        at(32., -23.),
                        vec2(apron, 36.) * m,
                        0.50,
                        yard_floor,
                    );
                    self.slab_at(
                        &mut geo.land,
                        at(-26., -23.),
                        vec2(53., 34.) * m,
                        0.50,
                        yard_floor,
                    );
                }
                self.slab_at(
                    &mut geo.land,
                    at(-32., 23.),
                    vec2(42., 36.) * m,
                    0.5,
                    if ruined {
                        0x403737
                    } else {
                        self.lawn(yard.variant)
                    },
                );
                self.slab_at(&mut geo.land, at(2., -4.), vec2(9., 50.) * m, 0.6, 0x92795c);
                self.slab_at(&mut geo.land, at(7., 0.), vec2(74., 13.) * m, 0.8, 0x967e62);
                // Keep the driveway between the sheds. The hook at its
                // end follows one of the original field boundaries.
                let d = yard.gate - yard.centre;
                let axis = if d.x.abs() > d.y.abs() {
                    Vec2::X
                } else {
                    Vec2::Y
                };
                let bend = p + axis * d * (u * 0.85);
                for [a, b] in [
                    [p, bend],
                    [bend, yard.gate * u],
                    [yard.gate * u, yard.verge * u],
                ] {
                    let along = (b - a).normalize() * 3.1 * m;
                    let width = along.perp();
                    self.drape(
                        &mut geo.land,
                        [
                            a - width - along,
                            a + width - along,
                            b + width + along,
                            b - width + along,
                        ],
                        0.9,
                        0x937d5f,
                    );
                }
            }
            for plot in yard.buildings() {
                self.structure(
                    geo,
                    Plot {
                        centre: plot.centre * u,
                        footprint: plot.footprint * u,
                        height: plot.height * u,
                        ..plot
                    },
                    ruined,
                    detail.is_some(),
                );
            }
            let (bins, n, r, h) = yard.bins();
            self.silos(geo, bins * u, (n, r, h), ruined, detail.is_some());
            if ruined {
                continue;
            }
            if detail.is_none() {
                if yard.crop == Settlement::Grain {
                    let leg = base(bins * u);
                    geo.land
                        .block(leg + Vec3::Y * 13. * m, vec3(4., 38., 5.) * m, 0x7e6b56);
                    geo.land
                        .block(leg + Vec3::Y * 32. * m, vec3(6., 3., 7.) * m, 0x423f46);
                    geo.fire
                        .block(leg + Vec3::Y * 34. * m, Vec3::splat(1.25) * m, LIGHT);
                }
                continue;
            }
            self.wall(&mut geo.land, at(-53., 6.), at(-53., 40.));
            self.wall(&mut geo.land, at(-53., 40.), at(-15., 40.));
            self.lamp(geo, at(-12., 8.));
            self.lamp(geo, at(9., 8.));
            match yard.crop {
                Settlement::Dairy => {
                    // Separate drafting pen behind the collecting yard.
                    for x in [45., 51., 57.] {
                        self.wall(&mut geo.land, at(x, -38.), at(x, -9.));
                    }
                    self.wall(&mut geo.land, at(45., -38.), at(57., -38.));
                }
                Settlement::Orchard => {
                    for i in 0..5 {
                        for j in 0..3 {
                            let q = base(at(40. + 5. * j as f32, -36. + 6. * i as f32));
                            geo.land.block(
                                q + Vec3::Y * 1.6 * m,
                                vec3(4., 3., 4.) * m,
                                [0x8f4e35, 0xaa7839][(i + j) % 2],
                            );
                        }
                    }
                }
                _ => {
                    // Square bales stacked in the shelter of the loft.
                    for i in 0..5 {
                        let q = base(at(-38. + 6. * i as f32, -6.));
                        geo.land
                            .block(q + Vec3::Y * 1.5 * m, vec3(4.5, 3., 3.) * m, 0xb59154);
                    }
                }
            }
        }
    }

    pub(super) fn farmstead(
        &self,
        geo: &mut Geometry,
        id: usize,
        block: &Block,
        ruined: bool,
        detail: Option<IVec2>,
    ) {
        let p = block.centre;
        if detail.is_some_and(|tile| tile != (p * 0.5).floor().as_ivec2() || ruined) {
            return;
        }
        let kind = self.map.buildings[id].settlement;
        let u = self.scale.recip();
        let at = |x, z| p + vec2(x, z) * u;
        let base = |pos| point(pos, self.surface(pos));
        let half = block.size * self.scale * 0.5;
        let seed = woods::pattern((p * self.scale).round().as_ivec2()) as usize;
        if detail.is_none() {
            // A gravel collection yard and narrow lanes to the town street.
            self.paving(
                &mut geo.land,
                block.edge,
                if ruined {
                    0x463939
                } else if self.id == 3 {
                    0x818e96
                } else {
                    self.lawn(seed)
                },
                !ruined,
            );
            self.slab(
                &mut geo.land,
                p,
                vec2(148., 118.) * u,
                if ruined {
                    0x433d3c
                } else {
                    mix(0x73614e, self.paint.road, 0.18)
                },
            );
            if !ruined {
                // Main haul route between the scale house and the silos.
                let lane = mix(self.paint.road, 0x85735d, 0.32);
                self.slab_at(&mut geo.land, p, vec2(148., 11.) * u, 0.79, lane);
                self.slab_at(&mut geo.land, at(5., -30.), vec2(8., 59.) * u, 0.86, lane);
                self.slab_at(
                    &mut geo.land,
                    at(-33., 34.),
                    vec2(47., 32.) * u,
                    0.79,
                    self.lawn(seed),
                );
                self.slab_at(
                    &mut geo.land,
                    at(35., 31.),
                    vec2(59., 43.) * u,
                    0.79,
                    if kind == Settlement::Dairy {
                        0x68634e
                    } else {
                        0x645957
                    },
                );
                if self.id == 3 {
                    self.ploughed_lane(&mut geo.land, at(-half.x + 8., 0.), at(half.x - 8., 0.));
                }
            }
            for sign in [-1., 1.] {
                for (dir, edge, start) in [(Vec2::X, half.x, 74.), (Vec2::Y, half.y, 59.)] {
                    let reach = edge - start;
                    if reach > 0. {
                        let size = dir * reach + dir.perp().abs() * 9.;
                        self.slab(
                            &mut geo.land,
                            p + dir * (start + reach * 0.5) * sign * u,
                            size * u,
                            0x90775c,
                        );
                    }
                }
            }
        }
        let shed = |g: &mut Geometry, x, z, w, d, h, variant| {
            self.structure(
                g,
                Plot {
                    kind: b'c',
                    centre: at(x, z),
                    footprint: vec2(w, d) * u,
                    height: h * u,
                    variant,
                },
                ruined,
                detail.is_some(),
            );
        };
        // Store office at the weighbridge and a long gabled barn.
        shed(geo, -33., 34., 33., 22., 7., seed % 12);
        shed(
            geo,
            -31.,
            -29.,
            if kind == Settlement::Dairy { 66. } else { 53. },
            35.,
            11.,
            if kind == Settlement::Orchard {
                2
            } else {
                seed / 7 % 12
            },
        );
        if ruined || self.ruined_at(at(36., -30.)) {
            // Unlike the individual field bins, co-op storage occupies one
            // continuous footprint in Map::visit_structures.
            let (w, d, h) = match kind {
                Settlement::Grain => (51., 39., 30.),
                Settlement::Dairy => (23., 29., 14.),
                Settlement::Orchard => (51., 38., 7.),
                _ => unreachable!(),
            };
            shed(geo, 36., -30., w, d, h, 0);
            return;
        }
        let pos = at(36., -30.);
        match kind {
            Settlement::Grain if self.map.buildings[id].name == "Barley Cross" => {
                // Whitewashed flour mill with furled canvas, its two
                // adjoining bins kept inside the surveyed storage yard.
                if detail.is_none() {
                    let root = base(pos);
                    let at = |x, y, z| root + vec3(x, y, z) * u;
                    let land = &mut geo.land;
                    land.taper(at(0., -4., 0.), 12.2 * u, 7.6 * u, 36. * u, 12, 0xd1bf93);
                    land.taper(at(0., 29., 0.), 10. * u, 9.8 * u, 3.4 * u, 12, 0x804439);
                    land.taper(at(0., 32.4, 0.), 10. * u, 1.6 * u, 10. * u, 12, 0x3b5d62);
                    land.taper(at(0., 12., 0.), 13. * u, 13. * u, 1.5 * u, 12, 0x604838);
                    for sign in [-1., 1.] {
                        land.taper(
                            at(sign * 18., -4., -6.),
                            6. * u,
                            6. * u,
                            19. * u,
                            8,
                            0x9b8365,
                        );
                        land.taper(
                            at(sign * 18., 15., -6.),
                            6.6 * u,
                            0.2 * u,
                            5. * u,
                            8,
                            0x593936,
                        );
                    }
                    land.block(at(0., 29., 10.), vec3(4., 4., 14.) * u, IRON);
                    let hub = at(0., 29., 16.);
                    for i in 0..4 {
                        let along = Vec2::from_angle(0.55 + i as f32 * std::f32::consts::FRAC_PI_2);
                        let corner =
                            |x: f32, z: f32| hub + (along * x + along.perp() * z).extend(0.) * u;
                        for (a, b, ink) in
                            [(0., 5., IRON), (5., 19., 0xebe1b9), (19., 21., 0xa34a34)]
                        {
                            let w = if a == 0. { 0.62 } else { 2.25 };
                            land.quad(
                                corner(a, -w),
                                corner(b, -w),
                                corner(b, w),
                                corner(a, w),
                                ink,
                            );
                        }
                        for x in [6., 10., 14., 18.] {
                            let d = Vec3::Z * 0.11 * u;
                            land.quad(
                                corner(x, -2.25) + d,
                                corner(x + 0.57, -2.25) + d,
                                corner(x + 0.57, 2.25) + d,
                                corner(x, 2.25) + d,
                                0x8a5d42,
                            );
                        }
                    }
                }
            }
            Settlement::Grain => {
                // Northern and southern co-ops use different elevators:
                // a boarded granary with a lantern or six open steel bins.
                let enclosed = self.map.buildings[id].pos[1] > 0.;
                if enclosed {
                    shed(geo, 36., -30., 49., 37., 21., 3);
                } else {
                    self.silos(geo, pos, (3, 7.5, 26.), false, detail.is_some());
                }
                if detail.is_none() {
                    let top = point(pos, self.surface(pos) + 47. * u);
                    geo.land
                        .block(top - Vec3::Y * 29. * u, vec3(7., 58., 8.) * u, 0x918077);
                    geo.land.block(top, vec3(11., 8., 12.) * u, 0x564e4f);
                    if enclosed {
                        let rail = top - Vec3::Y * 14. * u;
                        geo.land.block(rail, vec3(44., 7., 10.) * u, 0x814738);
                        geo.land.block(rail, vec3(40., 2.6, 10.3) * u, 0x343946);
                        geo.land
                            .block(rail + Vec3::Y * 4. * u, vec3(46., 1.5, 12.) * u, 0x4b716c);
                    }
                }
            }
            Settlement::Dairy => {
                if self.id == 4 {
                    shed(geo, 36., -30., 22., 28., 13., 4);
                } else {
                    self.silos(geo, pos, (2, 5., 13.), false, detail.is_some());
                }
                if detail.is_none() {
                    // A set of separate collecting pens adjoining the parlour.
                    for z in [15., 30., 45.] {
                        self.wall(&mut geo.land, at(8., z), at(57., z));
                    }
                    self.wall(&mut geo.land, at(57., 15.), at(57., 45.));
                    for x in [24., 42.] {
                        self.wall(&mut geo.land, at(x, 15.), at(x, 45.));
                    }
                    // Troughs and roofed hay racks, open on the long sides.
                    for x in [15., 32., 50.] {
                        let root = base(at(x, 40.));
                        geo.land
                            .block(root + Vec3::Y * 1.5 * u, vec3(10., 2.9, 3.) * u, 0x8d663b);
                        geo.land
                            .block(root + Vec3::Y * 3.4 * u, vec3(9., 2.6, 2.8) * u, 0xce9948);
                        for s in [-1., 1.] {
                            geo.land.block(
                                root + vec3(s * 5., 2., 0.) * u,
                                vec3(1., 9., 1.) * u,
                                IRON,
                            );
                        }
                        geo.land.block(
                            root + Vec3::Y * 6.3 * u,
                            vec3(13., 1.1, 6.) * u,
                            if self.id == 3 { 0xa9bbc8 } else { 0x824539 },
                        );
                    }
                }
            }
            Settlement::Orchard => {
                // Repeated narrow glazing spans over a propagation house.
                for i in 0..4 {
                    shed(geo, 16. + i as f32 * 13., -30., 12., 38., 6., 2);
                }
            }
            _ => unreachable!(),
        }
        if detail.is_none() {
            return;
        }
        for sign in [-1., 1.] {
            self.lamp(geo, at(sign * 63., 8.));
        }
        if kind == Settlement::Grain && seed.is_multiple_of(2) {
            // Load the trailer from either stack, leaving a ten-metre
            // aisle back to the weighbridge. A half row is already gone.
            let side = if seed & 4 == 0 { 1. } else { -1. };
            let stack = |x, z| at(35. + side * x, z);
            let land = &mut geo.land;
            self.slab_at(land, stack(0., 27.), vec2(10., 45.) * u, 0.86, 0x91704f);
            for sign in [-1., 1.] {
                let edge = |z| stack(sign * 2.5, z);
                self.slab_at(land, edge(26.), vec2(1.3, 43.) * u, 0.96, 0x635442);
            }
            for (i, (x, z)) in [
                (-22., 17.),
                (-14.5, 17.5),
                (-9., 23.),
                (-18., 27.),
                (-22., 35.),
                (-14.5, 35.),
                (-10., 43.),
                (-19., 44.),
                (10., 18.),
                (18., 18.),
                (24., 24.),
                (11., 27.),
                (18., 29.),
            ]
            .into_iter()
            .enumerate()
            {
                let key = woods::pattern(ivec2(seed as i32, i as i32));
                let q = base(stack(x, z + woods::byte(key, 1) - 0.5));
                let ink = tint(0xb9853b, 0.85 + 0.27 * woods::byte(key, 2));
                let radius = (2.68 + 0.39 * woods::byte(key, 3)) * u;
                land.taper(q, radius, radius, 4.1 * u, 9, ink);
                land.taper(
                    q + Vec3::Y * 4.1 * u,
                    radius,
                    0.83 * radius,
                    0.48 * u,
                    9,
                    tint(ink, 1.25),
                );
            }
            let cart = base(stack(17., 42.));
            let part = |land: &mut Batch, x, y, z, size: Vec3, paint| {
                land.block(cart + vec3(x * side, y, z) * u, size * u, paint)
            };
            part(land, 0., 2., 0., vec3(15., 1.4, 7.), 0x436361);
            part(land, -9., 1.3, 0., vec3(4., 0.8, 0.86), IRON);
            for s in [-1., 1.] {
                for x in [-5., 5.] {
                    part(land, x, 1.2, s * 3.6, vec3(2.8, 2.5, 1.15), IRON);
                }
                part(land, 0., 3., s * 3., vec3(15., 1.5, 0.65), 0x739391);
            }
            land.taper(
                cart + vec3(4. * side, 2.7, 0.) * u,
                2.6 * u,
                2.6 * u,
                4. * u,
                9,
                0xd9aa57,
            );
        } else if kind != Settlement::Dairy {
            let shade = if kind == Settlement::Orchard {
                0x875340
            } else {
                0xaa844d
            };
            for row in 0..3 {
                // Partial stacks leave a clear handling lane between batches.
                let count = 3 + (seed >> (row * 3)) % 5;
                let first = if seed & 1 == 0 { 0 } else { 7 - count };
                for col in first..first + count {
                    let pos = at(14. + col as f32 * 7., 19. + row as f32 * 11.);
                    let dye = tint(shade, 0.85 + 0.15 * (col % 3) as f32);
                    geo.land
                        .block(base(pos) + Vec3::Y * 1.7 * u, vec3(4., 3., 5.) * u, dye);
                }
            }
        }
        // A small delivery lorry pulled in beside the storage office.
        let truck = base(at(-17., 15.));
        geo.land
            .block(truck + Vec3::Y * 2.8 * u, vec3(8., 2.7, 3.) * u, 0x6d7675);
        geo.land.block(
            truck + vec3(5.3, 2.6, 0.) * u,
            vec3(2.5, 2.8, 3.) * u,
            0x874b38,
        );
        for x in [-3., 1., 5.] {
            geo.land
                .block(truck + vec3(x, 1.3, 0.) * u, vec3(1.4, 1.4, 3.2) * u, IRON);
        }
    }

    fn silos(
        &self,
        g: &mut Geometry,
        p: Vec2,
        (count, r, h): (usize, f32, f32),
        ruined: bool,
        detail: bool,
    ) {
        let unit = self.scale.recip();
        let spacing = 2. * r + 3.;
        let radius = r * unit;
        for row in [-1., 1.] {
            let span = (count - 1) as f32 * spacing;
            let centres = |i| p + vec2(i as f32 * spacing - span * 0.5, row * (r + 4.5)) * unit;
            if ruined {
                for i in 0..count {
                    self.structure(
                        g,
                        Plot {
                            centre: centres(i),
                            footprint: Vec2::splat(radius * 2.),
                            height: (h + 3.) * unit,
                            kind: b't',
                            variant: i,
                        },
                        true,
                        false,
                    );
                }
                continue;
            }
            let height = |q| self.surface(q) + h * unit;
            let a = centres(0);
            let b = centres(count - 1);
            let roof = height(a).max(height(b)) + 3. * unit;
            for i in 0..count {
                let q = centres(i);
                if self.ruined_at(q) {
                    if !detail {
                        self.rubble(&mut g.land, q, Vec2::splat(r), i);
                    }
                    continue;
                }
                let crest = point(q, roof);
                if detail {
                    for y in [6., 10.] {
                        g.land.taper(
                            crest - Vec3::Y * y * unit,
                            radius * 1.04,
                            radius * 1.04,
                            0.45 * unit,
                            10,
                            IRON,
                        );
                    }
                } else {
                    let depth = roof - self.surface(q) + 12. * unit;
                    g.land
                        .taper(crest - Vec3::Y * depth, radius, radius, depth, 10, 0xaaa197);
                    g.land.taper(
                        crest,
                        radius * 1.08,
                        radius * 0.28,
                        radius * 0.48,
                        10,
                        0x5a5051,
                    );
                }
            }
            if !detail && count > 2 && !(0..count).any(|i| self.ruined_at(centres(i))) {
                let q = point((a + b) * 0.5, roof + radius * 0.6);
                g.land.block(q, vec3(span + 4., 2., 3.) * unit, IRON);
                g.land.block(
                    q - Vec3::Z * row * 7. * unit,
                    vec3(4., 2.2, 15.) * unit,
                    0x6f6770,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbouring_villages_have_different_court_plans() {
        let board = Board::new(0);
        let mut plans = std::collections::HashSet::new();
        for site in &board.map.buildings {
            if site.settlement.is_farm() {
                let mut g = Geometry::default();
                let p = Vec2::from(site.pos) / board.scale;
                board.courtyard(&mut g, p, vec2(180., 140.) / board.scale, site.style);
                let mut width = 0.0_f32;
                for &[x, y, z] in &g.land.points {
                    let v = vec2(x, z);
                    let d = ((v - p) * board.scale).abs();
                    if ((y - board.surface(v)) * board.scale - 0.76).abs() < 0.01
                        && d.min_element() > 10.
                        && d.x < 75.
                        && d.y < 60.
                    {
                        width = width.max(d.x);
                    }
                }
                plans.insert((width / 4.).round() as i32);
            }
        }
        assert!(plans.len() >= 3, "only {} village court plans", plans.len());
    }

    #[test]
    fn farm_tracks_clear_the_ground_and_each_other_at_crossings() {
        let b = Board::new(0);
        let yard = &b.farmyards(1)[0];
        let mut geo = Geometry::default();
        b.field_yards(&mut geo, 1, false, None);
        // The main track crosses the short path and one edge of the garden.
        for sample in [yard.at(4.2, -4.2), yard.at(-21., 5.8)] {
            let p = sample / b.scale;
            let mut heights = vec![];
            for tri in geo.land.points.as_chunks::<3>().0 {
                let [a, c, d] = tri.map(|v| Vec3::from(v).xz());
                if [(a, c), (c, d), (d, a)]
                    .iter()
                    .all(|&(u, v)| (v - u).perp_dot(p - u) < 0.)
                {
                    heights.push((tri[0][1] - b.surface(a)) * b.scale);
                }
            }
            heights.sort_by(f32::total_cmp);
            assert_eq!(heights.len(), 3, "{sample}: {heights:?}");
            assert!(
                heights.windows(2).all(|h| h[1] - h[0] > 0.04),
                "{heights:?}"
            );
        }
    }

    #[test]
    fn ruined_field_yards_keep_garden_trees_and_rubble_at_each_silo() {
        let b = Board::new(0);
        let yard = &b.farmyards(1)[0];
        let tile = (yard.centre / b.scale * 0.5).floor().as_ivec2();
        let mut detail = Geometry::default();
        b.town_details(&mut detail, tile, |_| true);
        yard.garden(|p, h| {
            let top = point(p / b.scale, b.surface(p / b.scale) + h / b.scale);
            assert!(
                detail
                    .land
                    .points
                    .iter()
                    .any(|&v| Vec3::from(v).distance(top) * b.scale < 0.1),
                "missing garden tree at {p}"
            );
        });
        let mut ruins = Geometry::default();
        b.field_yards(&mut ruins, 1, true, None);
        let (bins, n, r, _) = yard.bins();
        for row in [-1., 1.] {
            for i in 0..n {
                let x = (i as f32 - (n - 1) as f32 * 0.5) * (r * 2. + 3.);
                let p = (bins + vec2(x, row * (r + 4.5))) / b.scale;
                assert!(
                    ruins.land.points.iter().any(|&[x, y, z]| {
                        vec2(x, z).distance(p) * b.scale < r && (y - b.surface(p)) * b.scale > 1.
                    }),
                    "missing silo rubble at {p}"
                );
            }
        }
    }

    #[test]
    fn co_op_yards_have_farm_equipment_and_survive_slope_changes() {
        for index in 0..maps::COUNT {
            let b = Board::new(index);
            for id in 0..b.map.buildings.len() {
                if !b.map.buildings[id].settlement.is_farm() {
                    continue;
                }
                let layout = b.layout(id);
                let custom = layout
                    .blocks
                    .iter()
                    .find(|block| block.kind == b'a')
                    .expect("farmstead");
                let mut yard = Geometry::default();
                b.farmstead(&mut yard, id, custom, false, None);
                assert!(yard.land.points.len() > 150);
                assert!(
                    yard.land
                        .points
                        .iter()
                        .any(|&[x, y, z]| (y - b.surface(vec2(x, z))) * b.scale > 9.)
                );
                let tile = (custom.centre * 0.5).floor().as_ivec2();
                let mut detail = Geometry::default();
                b.farmstead(&mut detail, id, custom, false, Some(tile));
                assert!(!detail.land.points.is_empty());
                let inside = Rect::from_center_size(custom.centre, custom.size);
                assert!(
                    detail
                        .land
                        .points
                        .iter()
                        .all(|&[x, _, z]| inside.contains(vec2(x, z))),
                    "{} co-op {id} overlaps a road",
                    b.map.name
                );
                let mut rubble = Geometry::default();
                b.farmstead(&mut rubble, id, custom, true, None);
                let storage = custom.centre + vec2(36., -30.) / b.scale;
                assert!(
                    rubble.land.points.iter().any(|&[x, y, z]| {
                        vec2(x, z).distance(storage) * b.scale < 10.
                            && (y - b.surface(storage)) * b.scale > 1.
                    }),
                    "missing co-op storage rubble at {storage}"
                );
                assert!(
                    rubble.land.points.len() < yard.land.points.len()
                        && rubble.fire.points.is_empty()
                );
            }
        }
    }
}

#[test]
fn marlfield_round_bales_leave_a_cart_lane_across_the_stack() {
    let board = Board::new(0);
    let id = board
        .map
        .buildings
        .iter()
        .position(|s| s.name == "Marlfield")
        .unwrap();
    let layout = board.layout(id);
    let block = layout.blocks.iter().find(|b| b.kind == b'a').unwrap();
    let mut g = Geometry::default();
    board.farmstead(
        &mut g,
        id,
        block,
        false,
        Some((block.centre * 0.5).floor().as_ivec2()),
    );
    let mut stacks = [false; 2];
    let mut tracked = false;
    for [x, y, z] in g.land.points {
        let p = vec2(x, z);
        let local = (p - block.centre) * board.scale;
        let height = (y - board.surface(p)) * board.scale;
        if (13.0..49.0).contains(&local.y) && (10.0..60.0).contains(&local.x) {
            if (local.x - 35.).abs() < 5. {
                assert!(height < 1.3, "blocked by a bale at {local}");
                tracked |= (height - 0.96).abs() < 0.004;
            } else if height > 4. {
                stacks[usize::from(local.x > 35.)] = true;
            }
        }
    }
    assert_eq!(stacks, [true; 2]);
    assert!(tracked);
}

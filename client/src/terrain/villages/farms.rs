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
                self.slab(&mut geo.land, p, vec2(117., 90.) * m, ground);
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
                self.slab(&mut geo.land, at(7., 0.), vec2(74., 13.) * m, 0x967e62);
                self.slab(&mut geo.land, at(2., -4.), vec2(9., 50.) * m, 0x92795c);
                self.slab(
                    &mut geo.land,
                    at(-32., 23.),
                    vec2(42., 36.) * m,
                    if ruined { 0x403737 } else { 0x4f593e },
                );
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
                    0x55553f
                },
                !ruined,
            );
            self.slab(
                &mut geo.land,
                p,
                vec2(148., 118.) * u,
                if ruined { 0x433d3c } else { 0x7c6956 },
            );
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
        shed(geo, -33., 34., 33., 22., 7., 1);
        shed(
            geo,
            -31.,
            -29.,
            if kind == Settlement::Dairy { 66. } else { 53. },
            35.,
            11.,
            if kind == Settlement::Orchard { 2 } else { 0 },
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
            Settlement::Grain => {
                // A high grain leg with a gallery over six steel silos.
                self.silos(geo, pos, (3, 7.5, 26.), false, detail.is_some());
                if detail.is_none() {
                    let top = point(pos, self.surface(pos) + 47. * u);
                    geo.land
                        .block(top - Vec3::Y * 29. * u, vec3(7., 58., 8.) * u, 0x918077);
                    geo.land.block(top, vec3(11., 8., 12.) * u, 0x564e4f);
                }
            }
            Settlement::Dairy => {
                self.silos(geo, pos, (2, 5., 13.), false, detail.is_some());
                if detail.is_none() {
                    // A set of separate collecting pens adjoining the parlour.
                    for z in [15., 30., 45.] {
                        self.wall(&mut geo.land, at(8., z), at(57., z));
                    }
                    self.wall(&mut geo.land, at(57., 15.), at(57., 45.));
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
        if kind != Settlement::Dairy {
            let shade = if kind == Settlement::Orchard {
                0x875340
            } else {
                0xaa844d
            };
            for row in 0..3 {
                for col in 0..7 {
                    let pos = at(14. + col as f32 * 7., 19. + row as f32 * 10.);
                    geo.land.block(
                        base(pos) + Vec3::Y * 1.7 * u,
                        vec3(4., 3., 5.) * u,
                        tint(shade, 0.85 + 0.15 * (col % 3) as f32),
                    );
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

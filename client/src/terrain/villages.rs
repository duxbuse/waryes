//! Each structure is rendered against its own garrison and damage slot.
//! Yard lights and streets use metre dimensions within the district.
use super::*;
mod approaches;
mod architecture;
mod district;
mod elevator;
mod farms;
mod gardens;
use district::{City, Finish};
mod metropolis;
mod plan;
mod rail;
mod rooflines;
mod streets;
mod walkouts;
use plan::*;

const MORTAR: u32 = 0x706969;
const STONE: u32 = 0x948479;
const IRON: u32 = 0x413d49;
const LIGHT: u32 = 0xff9c51;

// Emphasise the routes to other towns and the outer neighbourhoods.
// Short cul-de-sacs stay at street width.
pub(crate) fn chart_streets(map: &Map, mut mark: impl FnMut([Vec2; 2])) {
    for plan in &map.town_streets {
        let avenue = plan.avenue;
        let junction = avenue[3];
        for start in plan.cross {
            if !plan.dead_ends.contains(&start) {
                mark([start, junction]);
            }
        }
        for (start, path) in [(avenue[0], &avenue[..=3]), (avenue[7], &avenue[3..])] {
            if !plan.dead_ends.contains(&start) {
                for &pair in path.array_windows::<2>() {
                    mark(pair);
                }
            }
        }
        for &line in &plan.extensions {
            mark(line);
        }
    }
}

impl Board {
    pub(super) fn intact_roof(&self, geo: &mut Geometry, site: usize, town: usize) {
        let district = &self.map.buildings[town];
        if site == town {
            self.landmark(geo, district, town, false);
        } else {
            self.district(geo, town, false, None);
            if district.settlement.is_farm() {
                self.field_yards(geo, town, false, None);
            }
        }
    }

    #[cfg(test)]
    pub(super) fn towns(&self, destroyed: impl Fn(usize) -> bool) -> Geometry {
        let mut geo = Geometry::default();
        for id in 0..self.map.buildings.len() {
            self.town(&mut geo, id, destroyed(id));
        }
        geo
    }

    pub(super) fn town(&self, geo: &mut Geometry, id: usize, destroyed: bool) {
        let district = &self.map.buildings[id];
        let ruined = self.ruins.is_empty() && destroyed;
        let starts = [geo.land.points.len(), geo.fire.points.len()];
        self.district(geo, id, ruined, None);
        let start = geo.land.points.len();
        self.landmark(geo, district, id, destroyed);
        geo.land.architecture(start, self.id);
        if district.settlement.is_farm() {
            self.field_yards(geo, id, ruined, None);
        }
        for cut in self.cuts.iter().filter(|cut| cut.town == Some(id)) {
            cut.apply(self, geo, starts, false);
        }
    }

    pub(super) fn town_details(
        &self,
        geo: &mut Geometry,
        tile: IVec2,
        destroyed: impl Fn(usize) -> bool,
    ) {
        let starts = [geo.land.points.len(), geo.fire.points.len()];
        self.farm_detail(geo, tile);
        for (id, district) in self.map.buildings.iter().enumerate() {
            let ruined = self.ruins.is_empty() && destroyed(id);
            // Outlying farms can be several tiles beyond the co-op.
            if district.settlement.is_farm() {
                self.field_yards(geo, id, ruined, Some(tile));
            }
            let delta = Vec2::from(district.pos) / self.scale - (tile.as_vec2() * 2. + Vec2::ONE);
            let half = Vec2::from(district.clearing()) / (2. * self.scale);
            if delta.abs().cmple(half + Vec2::ONE).all() {
                self.district(geo, id, ruined, Some(tile));
            }
        }
        for cut in self.cuts.iter().filter(|cut| cut.near(tile)) {
            cut.apply(self, geo, starts, true);
        }
    }

    fn district(&self, geo: &mut Geometry, id: usize, ruined: bool, detail: Option<IVec2>) {
        let site = &self.map.buildings[id];
        let settlement = site.settlement;
        let layout = self.layout(id);
        let city = City::new(site, &layout.blocks, self.scale, id);
        if settlement.is_city() {
            self.railyard(geo, id, ruined, detail);
        }
        let in_tile = |p: Vec2| detail.is_none_or(|t| (p * 0.5).floor().as_ivec2() == t);
        if detail.is_none() {
            let streets = &self.map.town_streets[id];
            if self.id == 3 || settlement.is_farm() {
                self.settlement_edge(&mut geo.land, &layout.blocks);
            }
            if !ruined && settlement.is_farm() {
                self.collection_points(geo, id, &layout);
            }
            let [west, east] = streets.cross;
            // A fixed perpendicular at each bend keeps the two end caps
            // flush on the hillside, including the four intercity links.
            let along = (east - west).normalize();
            let junction = streets.avenue[3];
            let stop = along * (12. / self.scale);
            self.avenue(
                &mut geo.land,
                west,
                junction - stop,
                along.perp(),
                0.5,
                None,
            );
            self.avenue(
                &mut geo.land,
                junction + stop,
                east,
                along.perp(),
                0.5,
                None,
            );
            // Break the minor street centre line and turn the two verge
            // ends outwards. The upper road carries the continuous stripe.
            let at = |x: f32, y: f32| junction + (along * x + along.perp() * y) / self.scale;
            self.drape(
                &mut geo.land,
                [at(-12., -8.), at(-12., 8.), at(12., 8.), at(12., -8.)],
                0.5,
                0x44424a,
            );
            for sign in [-1., 1.] {
                let bar = |x: f32, y: f32| at(x * sign, y * sign);
                self.drape(
                    &mut geo.land,
                    [
                        bar(10.4, -5.7),
                        bar(10.4, -0.55),
                        bar(11.4, -0.55),
                        bar(11.4, -5.7),
                    ],
                    0.58,
                    0xb9b4a0,
                );
            }
            for pair in streets.avenue.windows(2) {
                let dir = (pair[1] - pair[0]).perp().dot(along).signum();
                self.avenue(
                    &mut geo.land,
                    pair[0],
                    pair[1],
                    along * dir,
                    0.54,
                    Some(junction),
                );
            }
            for &[a, b] in &streets.extensions {
                self.avenue(&mut geo.land, a, b, (b - a).normalize().perp(), 0.54, None);
            }
            for &p in &streets.dead_ends {
                self.street_end(geo, streets, p, site.settlement.is_farm());
                self.road_cap(&mut geo.land, p, 8., 0.48, 0x998875);
                self.road_cap(&mut geo.land, p, maps::STREET_WIDTH * 0.5, 0.58, 0x44424a);
            }
        }
        for (block_id, block) in layout.blocks.iter().chain(&layout.suburbs).enumerate() {
            let Block {
                kind, centre, size, ..
            } = *block;
            let seed = id * 41 + block_id;
            if detail.is_none() {
                self.side_turns(&mut geo.land, block);
            }
            if detail.is_some() && in_tile(centre) {
                block.trees(self.scale, seed, |p, h| {
                    self.street_tree(&mut geo.land, p, h)
                });
            }
            if kind == b'a' {
                self.farmstead(geo, id, block, ruined, detail);
                continue;
            }
            if detail.is_none() {
                let paint = match kind {
                    _ if ruined => 0x443c42,
                    b'p' | b'+' if self.id == 3 => 0x9fabad,
                    b'p' | b'+' => 0x455949,
                    b'h' | b'm' => 0x73645e,
                    b's' | b'f' | b't' | b'w' => 0x615659,
                    b'x' => 0x484955,
                    b'i' => 0x584944,
                    b'v' => 0x847463,
                    b'r' | b'b' | b'c' => self.lawn(seed),
                    b'o' => 0x5f636c,
                    _ => 0x514d56,
                };
                let paint = if !ruined
                    && city.finish != Finish::Inland
                    && !matches!(kind, b'p' | b'+' | b'r' | b'b' | b'c')
                {
                    let strength = if matches!(kind, b'i' | b'x') {
                        0.76
                    } else {
                        0.52
                    };
                    mix(paint, city.finish.palette()[2], strength)
                } else {
                    paint
                };
                self.paving(
                    &mut geo.land,
                    block.edge,
                    tint(paint, 0.9 + (seed % 4) as f32 * 0.048),
                    !ruined && matches!(kind, b'p' | b'+' | b'r' | b'b' | b'c'),
                );
            }
            if matches!(kind, b'x' | b'i') {
                if detail.is_none() && !ruined && seed % 4 != 1 {
                    self.service_bay(&mut geo.land, block, seed, city.finish);
                }
                self.metropolis(geo, block, city, seed, ruined, detail);
                continue;
            }
            if kind == b'+' || kind == b'p' {
                if !ruined && kind == b'p' && in_tile(centre) {
                    self.green(
                        geo,
                        centre,
                        size * 0.5 - Vec2::splat(13. / self.scale),
                        seed,
                        detail.is_some(),
                    );
                }
                if !ruined && detail.is_some() && in_tile(centre) {
                    if kind == b'+' && elevator::serves(self, site) {
                        elevator::yard(self, geo, centre, size);
                    } else if kind == b'+' {
                        self.courtyard(geo, centre, size, site.style);
                    } else {
                        self.park(geo, centre, size, seed, city.finish);
                    }
                }
                continue;
            }
            if detail.is_none() && matches!(kind, b'b' | b'c' | b'r') {
                self.residential_walks(&mut geo.land, block, seed);
            }
            block.plots(self.scale, seed, |p, lot, plot| {
                if !in_tile(plot.centre) {
                    return;
                }
                let house_ruined = ruined || self.ruined_at(plot.centre);
                if detail.is_some() {
                    // Garden trees, like street trees, remain solid after a collapse.
                    plot.garden(p, lot, self.scale, |q, h| {
                        self.street_tree(&mut geo.land, q, h)
                    });
                    if !house_ruined {
                        let drive = self.yard(geo, p, lot, plot);
                        self.cross_verge(&mut geo.land, block, p, lot, plot, drive);
                        if let Some(gate) = self.tank_gate(p, lot, plot) {
                            self.meter_entrance(&mut geo.land, block, gate);
                        }
                    }
                }
                let start = geo.land.points.len();
                plot.outbuildings(p, lot, self.scale, |support| {
                    self.structure(geo, support, ruined, detail.is_some());
                });
                if !house_ruined && matches!(plot.kind, b'm' | b'o' | b'h' | b'f' | b's') {
                    self.special(geo, plot, detail.is_some());
                } else {
                    self.structure(geo, plot, ruined, detail.is_some());
                }
                geo.land.architecture(start, self.id);
            });
        }
    }

    fn avenue(
        &self,
        land: &mut Batch,
        a: Vec2,
        b: Vec2,
        across: Vec2,
        height: f32,
        junction: Option<Vec2>,
    ) {
        // Adjoining strips share vertices at each bend. A tiny vertical
        // separation between stacked layers shimmers when seen edge-on.
        let half = maps::STREET_WIDTH * 0.5;
        let stripe = 0.225;
        for (left, right, paint) in [
            (-8., -half, 0x998875),
            (-half, -stripe, 0x44424a),
            (-stripe, stripe, 0xc5ab7b),
            (stripe, half, 0x44424a),
            (half, 8., 0x998875),
        ] {
            let l = across * (left / self.scale);
            let r = across * (right / self.scale);
            // Keep both through lanes open on a bend. Measure the cut
            // perpendicular to the cross street, not along this segment.
            let verge = right <= -half || left >= half;
            let cut = |p: Vec2, side: f32| {
                if verge && junction == Some(p) {
                    let depth = if side.abs() > half { 8. } else { half };
                    let step = (b - a) * (depth / (self.scale * (b - a).perp_dot(across).abs()));
                    if p == a { p + step } else { p - step }
                } else {
                    p
                }
            };
            self.drape(
                land,
                [
                    cut(a, left) + l,
                    cut(a, right) + r,
                    cut(b, right) + r,
                    cut(b, left) + l,
                ],
                height,
                paint,
            );
        }
    }

    fn paving(&self, land: &mut Batch, edge: [Vec2; 4], paint: u32, lawn: bool) {
        let corner = [vec2(1., 1.), vec2(1., -1.), vec2(-1., -1.), vec2(-1., 1.)];
        let apron = std::array::from_fn(|i| edge[i] + corner[i] * (11. / self.scale));
        for i in 0..4 {
            let j = (i + 1) % 4;
            self.block_edge(land, [edge[i], edge[j], apron[j], apron[i]], paint, lawn);
        }
        let start = land.points.len();
        self.drape(land, apron, 0.45, paint);
        if lawn {
            land.pasture(start);
        }
    }

    fn park(&self, geo: &mut Geometry, p: Vec2, size: Vec2, seed: usize, finish: Finish) {
        let u = self.scale.recip();
        let h = size * 0.5 - Vec2::splat(13. * u);
        if !seed.is_multiple_of(3) {
            let ring = |n: usize, radius: f32| {
                let angle = std::f32::consts::TAU * n as f32 / 20.;
                let d = vec2(angle.cos(), -angle.sin());
                // Formal parterres in the exchange and walled gardens.
                // Retain the existing shade trees and approaches.
                let contour = match (finish, seed % 5) {
                    (Finish::Slate | Finish::Harbour, _) | (_, 1) => d / d.abs().max_element(),
                    (Finish::Brick | Finish::Copper, _) | (_, 2) => {
                        d / (d.abs().element_sum() * 0.80)
                    }
                    _ => d,
                };
                p + contour * h * radius
            };
            // A promenade encircles an ornamental pool or wooded garden.
            let key = woods::pattern((p * self.scale).round().as_ivec2());
            let pool = seed % 3 == 1 && (key.is_multiple_of(3) || h.min_element() <= 23. * u);
            for i in 0..20 {
                let [a, b] = [i, i + 1].map(|j| ring(j, 0.55));
                self.drape(
                    &mut geo.land,
                    [a, ring(i, 0.62), ring(i + 1, 0.62), b],
                    0.72,
                    0xa19079,
                );
                if pool {
                    self.drape(
                        &mut geo.land,
                        [p, ring(i, 0.48), ring(i + 1, 0.48), p],
                        0.7,
                        0x324f60,
                    );
                }
                if i % 5 == 0 {
                    self.lamp(geo, ring(i, 0.63));
                }
            }
            for sign in [-1., 1.] {
                self.slab(
                    &mut geo.land,
                    p + Vec2::X * h.x * 0.81 * sign,
                    vec2(h.x * 0.38, 7. * u),
                    0xa19079,
                );
            }
            return;
        }
        let design = seed / 3 % 3;
        // Walks meet at a raised stone basin. Leave space between tree
        // crowns for the paths, and preserve both approaches to the square.
        self.slab(&mut geo.land, p, vec2(6. * u, h.y * 2.), 0x908372);
        for side in [-1., 1.] {
            self.slab(
                &mut geo.land,
                p + Vec2::X * side * (h.x + 3. * u) * 0.5,
                vec2(h.x - 3. * u, 6. * u),
                0x908372,
            );
            for corner in [-1., 1.] {
                if design != 0 && h.min_element() > 31. * u {
                    let q = p + vec2(side, corner) * h * vec2(0.52, 0.295);
                    let size = h * vec2(0.46, 0.27);
                    self.slab_at(
                        &mut geo.land,
                        q,
                        size,
                        0.76,
                        if self.id == 3 { 0x3e5364 } else { 0x364d36 },
                    );
                    let blossom = [0xba774e, 0xd6a150, 0xb45235, 0x74808b, 0xb85165][self.id];
                    self.slab_at(&mut geo.land, q, size * vec2(0.82, 0.56), 0.91, blossom);
                }
                self.lamp(geo, p + vec2(side, corner) * (13. * u));
            }
        }
        let start = geo.land.points.len();
        let base = point(p, self.surface(p));
        geo.land
            .taper(base - Vec3::Y * 7. * u, 11. * u, 11. * u, 9. * u, 8, STONE);
        if design == 1 {
            // Open-sided bandstand with a shallow cap and small cupola.
            let roof = [0x497668, 0x9c5942, 0x606b68, 0x934a3d, 0x487c7c][self.id];
            for i in 0..8 {
                let q = p + Vec2::from_angle(i as f32 * std::f32::consts::FRAC_PI_4) * 8.1 * u;
                geo.land
                    .block(point(q, base.y + 6. * u), vec3(1.2, 8., 1.2) * u, IRON);
            }
            geo.land
                .taper(base + Vec3::Y * 10. * u, 11. * u, 4. * u, 4.7 * u, 8, roof);
            geo.land
                .taper(base + Vec3::Y * 14.7 * u, 3. * u, 0., 3.6 * u, 8, 0xe1ad66);
            geo.land.root(start, p);
            return;
        }
        geo.land.taper(
            base + Vec3::Y * 2. * u,
            9. * u,
            9. * u,
            0.3 * u,
            8,
            self.paint.water,
        );
        geo.land.taper(
            base + Vec3::Y * 2. * u,
            2.5 * u,
            0.55 * u,
            if design == 0 { 14. * u } else { 6. * u },
            4,
            IRON,
        );
        if design == 2 {
            geo.land
                .taper(base + Vec3::Y * 7. * u, 2. * u, 6. * u, 2. * u, 8, STONE);
            geo.land.taper(
                base + Vec3::Y * 9. * u,
                5. * u,
                0.65 * u,
                1.7 * u,
                8,
                self.paint.water,
            );
        }
        geo.land.root(start, p);
    }
    fn slab(&self, land: &mut Batch, centre: Vec2, size: Vec2, shade: u32) {
        self.slab_at(land, centre, size, 0.70, shade);
    }

    fn slab_at(&self, land: &mut Batch, centre: Vec2, size: Vec2, lift: f32, shade: u32) {
        let corners = [vec2(-1., -1.), vec2(-1., 1.), vec2(1., 1.), vec2(1., -1.)]
            .map(|v| centre + v * size * 0.5);
        self.drape(land, corners, lift, shade);
    }

    fn lamp(&self, geo: &mut Geometry, at: Vec2) {
        let u = self.scale.recip();
        let base = point(at, self.surface(at));
        let post = geo.land.points.len();
        let light = geo.fire.points.len();
        geo.land.taper(base, 0.55 * u, 0.23 * u, 6.2 * u, 4, IRON);
        geo.land.taper(
            base + Vec3::Y * 6.1 * u,
            1.05 * u,
            0.,
            1.15 * u,
            4,
            0x3c3036,
        );
        geo.fire.block(
            base + Vec3::Y * 5.46 * u,
            vec3(1.2, 1.45, 1.2) * u,
            0xffb15b,
        );
        geo.land.root(post, at);
        geo.fire.root(light, at);
    }

    fn street_tree(&self, land: &mut Batch, at: Vec2, metres: f32) {
        let h = metres / self.scale;
        let seed = woods::pattern((at * self.scale).round().as_ivec2());
        let (species, width, shade) = match seed % 10 {
            0 => (Species::Fir, 0.32, self.paint.pine[1]),
            1 | 2 => (Species::Spruce, 0.35, self.paint.pine[1]),
            3 | 4 => (Species::Birch, 0.38, 0x8c9b51),
            5 => (Species::Poplar, 0.26, 0x92a054),
            _ => (Species::Oak, 0.52, 0x769349),
        };
        let season = [0x739653, 0x7f914e, 0xbd7436, 0x8da7ac, 0x95a651][self.id];
        let leaf = mix(shade, season, 0.20 + 0.44 * woods::byte(seed, 1));
        let leaf = mix(self.paint.pine[1], leaf, 0.45 + 0.51 * woods::byte(seed, 3));
        self.plant_tree(land, at, h, h * width, leaf, species);
    }

    // Use the slope of the actual street so short stone fences climb
    // with the land and never become level, floating horizontal bars.
    fn wall(&self, land: &mut Batch, from: Vec2, to: Vec2) {
        let u = self.scale.recip();
        let width = (to - from).normalize().perp() * 0.82 * u;
        let [a, b, c, d] = [from - width, from + width, to + width, to - width]
            .map(|v| point(v, self.surface(v) + 2.6 * u));
        let down = Vec3::Y * 3.2 * u;
        land.quad(a, b, c, d, STONE);
        land.quad(b - down, c - down, c, b, 0x564f53);
        land.quad(d - down, a - down, a, d, 0x564f53);
        for p in [from, to] {
            land.block(
                point(p, self.surface(p) + 1.64 * u),
                vec3(2.3, 3.55, 2.3) * u,
                0x867c78,
            );
        }
    }

    fn courtyard(&self, geo: &mut Geometry, centre: Vec2, cell: Vec2, style: Style) {
        let u = self.scale.recip();
        let half = cell * 0.5 - Vec2::splat(7. * u);
        let stone = &mut geo.land;
        let seed = woods::pattern((centre * self.scale).round().as_ivec2()) as usize;
        let hamlet = style == Style::Hamlet;
        let stonework = if hamlet {
            mix(
                [0x947464, 0x7e7468, 0xa19478, 0x75685d][seed % 4],
                self.paint.road,
                0.22,
            )
        } else {
            0x968374
        };
        // Four open approaches stay aligned with the gates. The paving
        // between them varies from a small clipped square to a long green.
        let path = if hamlet {
            8. + (seed % 3) as f32 * 2.
        } else {
            16.
        };
        self.slab_at(stone, centre, vec2(path * u, half.y * 2.), 0.56, stonework);
        self.slab_at(stone, centre, vec2(half.x * 2., path * u), 0.65, stonework);
        if hamlet {
            let (extent, bevel) = [
                (vec2(0.38, 0.60), 0.88),
                (vec2(0.53, 0.62), 0.40),
                (vec2(0.70, 0.44), 0.77),
                (vec2(0.62, 0.73), 0.23),
            ][(seed / 5) % 4];
            let span = (half * extent).min(Vec2::splat(60. * u));
            let edge = [
                vec2(-1., -bevel),
                vec2(-1., bevel),
                vec2(-bevel, 1.),
                vec2(bevel, 1.),
                vec2(1., bevel),
                vec2(1., -bevel),
                vec2(bevel, -1.),
                vec2(-bevel, -1.),
            ]
            .map(|v| v * span);
            for i in 0..8 {
                let a = edge[i];
                let b = edge[(i + 1) % 8];
                self.drape(
                    stone,
                    [centre, centre + a, centre + b, centre],
                    0.76,
                    stonework,
                );
                self.drape(
                    stone,
                    [a, 1.07 * a, 1.07 * b, b].map(|v| centre + v),
                    0.76,
                    tint(stonework, 1.18),
                );
            }
            if self.id == 0 && half.min_element() > 42. * u {
                // Sunburst paving on the mill parvis, a brick walk in
                // the south. Keep the whole compass clear of the gates.
                let northern = centre.y < 0.;
                let reach = if northern {
                    vec2(0.68, 0.47)
                } else {
                    vec2(0.45, 0.60)
                };
                let path = |i: usize, r: f32| {
                    let a = i as f32 * std::f32::consts::TAU / 32.;
                    centre + Vec2::from_angle(a) * reach * half * r
                };
                for i in 0..32 {
                    let ink = if northern { 0x6a7067 } else { 0x895f48 };
                    let leaf = if northern && i % 2 == 0 {
                        0xad8a60
                    } else {
                        0xb09875
                    };
                    for (inner, outer, paint) in
                        [(0.67, 0.77, ink), (0.77, 0.93, leaf), (0.93, 1., ink)]
                    {
                        self.drape(
                            stone,
                            [
                                path(i, inner),
                                path(i, outer),
                                path(i + 1, outer),
                                path(i + 1, inner),
                            ],
                            0.845,
                            paint,
                        );
                    }
                }
                for side in [-1., 1.] {
                    for end in [-1., 1.] {
                        let q = centre + vec2(half.x * side * 0.45, end * 8. * u);
                        let o = point(q, self.surface(q));
                        for x in [-3., 3.] {
                            stone.block(o + vec3(x, 1.4, 0.) * u, vec3(0.8, 2.8, 1.75) * u, IRON);
                        }
                        stone.block(o + Vec3::Y * 2.6 * u, vec3(8., 0.65, 2.2) * u, 0x906345);
                        stone.block(
                            o + vec3(0., 3.5, end) * u,
                            vec3(8., 1.68, 0.41) * u,
                            0xba8b5a,
                        );
                    }
                }
            }
            if self.id == 3 {
                self.winter_square(stone, centre, half);
                for side in [-1., 1.] {
                    let junction = self.market_turn(centre, half, side);
                    self.snow_lane(
                        stone,
                        centre + Vec2::X * side * 23. * u,
                        centre + Vec2::X * side * (half.x - 2. * u),
                        junction,
                    );
                }
            } else if half.min_element() > 40. * u {
                // Recessed pools, rose beds or a pair of clipped greens.
                // Keep the axes open to the gates and the marked garrison.
                let design = if self.id == 4 {
                    2
                } else {
                    (seed / 11 + self.id) % 3
                };
                let ink = [0x3a6770, 0x883843, 0x496132][design];
                for side in [-1., 1.] {
                    let size = vec2(half.x * 0.27, half.y * 0.31);
                    for end in [-1., 1.] {
                        let p = centre + half * vec2(0.55 * side, 0.49 * end);
                        if self.id == 4 && end < 0. {
                            // Two clipped crescents flank the upper gate.
                            let arc = |i: usize| {
                                let angle = (i as f32 / 12. - 0.5) * 4.2;
                                vec2(side * angle.cos(), angle.sin()) * size * 0.5
                            };
                            for i in 0..12 {
                                let (a, b) = (arc(i), arc(i + 1));
                                self.drape(
                                    stone,
                                    [p + a, p + b, p + b * 0.4, p + a * 0.4],
                                    0.92,
                                    0x41572f,
                                );
                                self.drape(
                                    stone,
                                    [p + a * 0.88, p + b * 0.88, p + b * 0.54, p + a * 0.54],
                                    1.05,
                                    0xb56b55,
                                );
                            }
                            let o = point(p, self.surface(p));
                            stone.taper(o, 2.8 * u, 2.8 * u, 1.6 * u, 8, STONE);
                            stone.taper(
                                o + Vec3::Y * 1.6 * u,
                                2.4 * u,
                                0.5 * u,
                                5. * u,
                                8,
                                0x3f6742,
                            );
                        } else if design == 0 {
                            let o = point(p, self.surface(p));
                            stone.taper(o - Vec3::Y * u, 8. * u, 8. * u, 2.7 * u, 10, STONE);
                            stone.taper(o + Vec3::Y * 1.7 * u, 6.6 * u, 6.6 * u, 0.3 * u, 10, ink);
                            stone.taper(o + Vec3::Y * 2. * u, 2. * u, 0.9 * u, 3. * u, 6, MORTAR);
                            stone.taper(o + Vec3::Y * 5. * u, 1. * u, 3. * u, 1.3 * u, 8, STONE);
                        } else {
                            self.slab_at(stone, p, size, 0.89, 0x3b5538);
                            self.slab_at(stone, p, size * 0.78, 0.97, ink);
                            for offset in [-0.34, 0., 0.34] {
                                let q = p + Vec2::Y * size.y * offset;
                                self.slab_at(
                                    stone,
                                    q,
                                    size * vec2(0.72, 0.09),
                                    1.06,
                                    if design == 1 { 0xe2a158 } else { 0x818946 },
                                );
                            }
                        }
                    }
                }
            }
        } else {
            self.slab_at(
                stone,
                centre,
                half.min(Vec2::splat(110. * u)),
                0.76,
                stonework,
            );
        }
        for sign in [-1., 1.] {
            let at = |x, z| centre + vec2(x * sign, z);
            let x = half.x * 0.94;
            let z = half.y * 0.94;
            for side in [-1., 1.] {
                self.wall(stone, at(x, 10. * u * side), at(x, z * side));
                self.wall(stone, at(11. * u, z * side), at(x, z * side));
                let start = at(half.x * 0.23, z * side * 0.41);
                let end = at(half.x * 0.23, z * side * 0.87);
                self.wall(stone, start, end);
                if style == Style::Shrine {
                    // Memorial rows beside the abbey path.
                    for j in 0..5 {
                        for i in 0..4 {
                            let p = at(
                                x * (0.48 + i as f32 * 0.10),
                                side * z * (0.16 + j as f32 * 0.055),
                            );
                            stone.block(
                                point(p, self.surface(p) + 1.8 * u),
                                vec3(2.4, 3.4, 1.2) * u,
                                0x99908a,
                            );
                            stone.block(
                                point(p, self.surface(p) + 2.7 * u),
                                vec3(3.8, 0.68, 1.3) * u,
                                0xb8b0aa,
                            );
                        }
                    }
                }
            }
        }
        for side in [-1., 1.] {
            for j in [-4, -3, -2, -1, 1, 2, 3, 4] {
                self.lamp(geo, centre + vec2(side * 8.4 * u, half.y * 0.21 * j as f32));
            }
            if hamlet && self.id != 3 && half.y > 42. * u && seed % 3 == 1 {
                self.bunting(
                    &mut geo.land,
                    centre + Vec2::Y * half.y * side * 0.92,
                    Vec2::X * 11. * u,
                    seed,
                );
            }
        }
    }

    // Service buildings, walks and forecourts follow the same local
    // orientation as the main building. Leave space for arriving buses.
    fn forecourt(&self, geo: &mut Geometry, centre: Vec2, lot: Vec2, plot: Plot) {
        let u = self.scale.recip();
        let orient = |x, y| {
            if lot.y > lot.x {
                vec2(y, x)
            } else {
                vec2(x, y)
            }
        };
        let at = |x, y| plot.centre + orient(x, y) * u;
        let edge = orient(lot.x, lot.y) * self.scale * 0.5;
        let half = orient(plot.footprint.x, plot.footprint.y) * self.scale * 0.5;
        let terminal = plot.kind == b's';
        let mut rect = |x, z, w: f32, d: f32, h, paint| {
            let (w, d) = (w * 0.5, d * 0.5);
            let mut corners = [
                at(x - w, z - d),
                at(x - w, z + d),
                at(x + w, z + d),
                at(x + w, z - d),
            ];
            if lot.y > lot.x {
                corners.swap(1, 3);
            }
            // The building may be set back to one side of the parcel.
            // Clip both ends against the actual kerb, not the façade centre.
            let limit = lot * 0.5 + Vec2::splat(4. * u);
            for corner in &mut corners {
                *corner = corner.clamp(centre - limit, centre + limit);
            }
            self.drape(&mut geo.land, corners, h, paint);
        };
        let side = edge.x - half.x;
        let front = edge.y - half.y;
        let curb = half.y + front * 0.39;
        if terminal && front > 22. {
            rect(0., curb, 2. * edge.x + 24., 12., 0.78, 0x403f49);
            rect(0., curb, 2. * edge.x + 24., 0.52, 0.85, 0xc0a169);
            let bays = (edge.x / 4.).floor() as i32 - 3;
            if front > 35. {
                rect(0., curb + 13., 8. * bays as f32 + 4., 13., 0.76, 0x464650);
                for n in -bays..=bays {
                    rect(n as f32 * 4., curb + 13., 0.3, 10., 0.81, 0x998f7f);
                }
            }
        } else {
            rect(0., 0., 17., edge.y * 2. + 24., 0.79, 0xa3927f);
            rect(0., 0., edge.x * 2. + 24., 12., 0.78, 0x887b73);
        }
        if side < 34. {
            return;
        }
        for sign in [-1., 1.] {
            let x = sign * (half.x + side * 0.5);
            rect(
                x,
                -edge.y * 0.14,
                side * 0.81,
                edge.y * 1.36,
                0.77,
                if terminal {
                    0x6e6560
                } else if self.id == 3 {
                    0x98a2aa
                } else {
                    0x4c6251
                },
            );
        }
        for sign in [-1., 1.] {
            let x = sign * (half.x + side * 0.5);
            if !terminal {
                for z in [-0.79, 0.79] {
                    self.lamp(geo, at(12. * sign, edge.y * z));
                }
            } else {
                for z in [-0.13, 0.11] {
                    self.lamp(geo, at(x, edge.y * z));
                }
            }
        }
    }

    fn lawn(&self, seed: usize) -> u32 {
        if self.id == 3 {
            return 0x96a5b1;
        }
        let turf = [0x6b7948, 0x536949, 0x828154, 0x61764e][seed % 4];
        mix(turf, self.paint.floor[seed % 3], 0.36)
    }

    fn back_garden(&self, land: &mut Batch, p: Vec2, lot: Vec2, plot: Plot, drive: bool) {
        let u = self.scale.recip();
        let edge = lot * 0.5;
        let side = if plot.variant.is_multiple_of(2) {
            1.
        } else {
            -1.
        };
        let at = |x, z| p + vec2(side * x, z);
        let seed = woods::pattern((p * self.scale).round().as_ivec2()) as usize;
        let cottage = matches!(self.id, 0 | 1 | 4) && plot.kind == b'c';
        // Narrow hedges link the existing garden trees along the party line.
        let hedge = edge.x - 5.5 * u;
        let end = edge.y - 5. * u;
        let front = if cottage {
            end - (end * 0.8).min([0., 9., 17., 28.][(seed >> 8) % 4] * u)
        } else {
            end
        };
        self.drape(
            land,
            [
                at(hedge, -end),
                at(hedge, front),
                at(hedge + 3. * u, front),
                at(hedge + 3. * u, -end),
            ],
            0.88,
            self.paint.pine[0],
        );
        // Place beds across the ground behind the house. Clip the inner
        // edge to the back wall and leave the shed on the opposite side.
        let near = -edge.y + 7. * u;
        let clearance = if drive {
            23.
        } else if self.id == 3 && plot.kind == b'c' {
            14.
        } else {
            3.
        };
        let far =
            (plot.centre.y - p.y - plot.footprint.y * 0.5 - clearance * u).min(near + 40. * u);
        let mut left = -edge.x + 8. * u;
        let winter = self.id == 3 && plot.kind == b'c';
        plot.outbuildings(p, lot, self.scale, |shed| {
            left = side * (shed.centre.x - p.x) + shed.footprint.x * 0.5 + 3. * u;
            // On alternate lots the plough cuts straight to the shed.
            // Set the whole bed beyond its diagonal snow bank.
            if winter && side > 0. && lot.min_element() > 60. * u {
                let rear = plot.centre - Vec2::Y * plot.footprint.y * 0.5;
                let door = shed.centre + Vec2::Y * shed.footprint.y * 0.5;
                if rear.y - door.y > 15. * u {
                    let slope = (rear.x - door.x) / (rear.y - door.y);
                    let bank = 9. * u * slope.hypot(1.);
                    let run = slope.max(0.) * (p.y + far - door.y).max(0.);
                    left = left.max(door.x - p.x + run + bank);
                }
            }
        });
        let right = edge.x - 11. * u;
        if far - near < 9. * u || right - left < 14. * u {
            return;
        }
        if cottage && (right - left) > 24. * u && (far - near) > 15. * u {
            let centre = at((left + right) * 0.5, (near + far) * 0.5);
            let size = vec2(right - left, far - near);
            // Each pair of farm cottages shares the same rotation. Give
            // opposite sides of the lane complementary uses of the land.
            let rotation = (plot.variant / 13) % 3;
            if plot.variant.is_multiple_of(2) {
                if rotation == 2 {
                    self.fruit_trees(land, centre, size, seed);
                } else {
                    self.kitchen_garden(land, centre, size, seed, rotation == 1);
                }
                return;
            } else if rotation == 1 {
                self.apiary(land, centre, size, seed);
                return;
            }
        }
        let frost_beds = winter && (far - near) > 17. * u;
        if frost_beds && (plot.variant / 7).is_multiple_of(2) {
            let centre = at((left + right) * 0.5, (near + far) * 0.5);
            self.kitchen_garden(land, centre, vec2(right - left, far - near), seed, false);
            return;
        }
        if frost_beds || ((right - left) > 30. * u && (far - near) > 19. * u && seed % 3 == 1) {
            // Enclosed berry patch with a stony walkway. Use low shrubs
            // only, leaving the surveyed garden trees as the tallest cover.
            let soil = if self.id == 3 { 0x586674 } else { 0x604c39 };
            let rows = ((right - left) / (9. * u)).floor() as usize;
            for row in 0..rows {
                let x = left + (right - left) * ((row as f32 + 0.5) / rows as f32);
                self.drape(
                    land,
                    [
                        at(x - 3. * u, near),
                        at(x - 3. * u, far),
                        at(x + 3. * u, far),
                        at(x + 3. * u, near),
                    ],
                    0.82,
                    soil,
                );
                for j in 0..3 {
                    let q = at(x, near + (far - near) * (0.18 + j as f32 * 0.31));
                    let base = point(q, self.surface(q));
                    let colour = if self.id == 3 {
                        0x526670
                    } else {
                        [0x37492b, 0x5c772e, 0x89953e][(row + j) % 3]
                    };
                    land.taper(base + Vec3::Y * u, 2.4 * u, 1.6 * u, 2.3 * u, 5, colour);
                    if self.id == 3 || (row + j) % 3 == 1 {
                        let cap = if self.id == 3 { 0xd3e2eb } else { 0xb95538 };
                        land.taper(base + Vec3::Y * 3.3 * u, 1.7 * u, 0.7 * u, 0.6 * u, 5, cap);
                    }
                }
            }
            return;
        }
        let across = seed.is_multiple_of(3) && far - near > 22. * u;
        let split = seed % 3 == 1 && right - left > 30. * u && far - near > 18. * u;
        let n = if split { 2 } else { 3 + (seed / 5) % 2 };
        let bed = |x: f32, z: f32| {
            let (x, z) = if across { (z, x) } else { (x, z) };
            at(left + (right - left) * x, near + (far - near) * z)
        };
        // Alternate kitchen gardens, transverse strips and two paired
        // allotments with a central footpath. Match neighbouring crops.
        let palette = [
            [0x53673f, 0x856548, 0x747841, 0x97834d],
            [0x516240, 0x697b48, 0x4a5833, 0x83784d],
            [0x987643, 0x9c884d, 0x766342, 0x59633b],
        ][(seed / 17) % 3];
        for i in 0..n {
            let a = i as f32 / n as f32;
            let b = (i as f32 + 0.91) / n as f32;
            for j in 0..=usize::from(split) {
                let tone = (seed + i + j * 2) % 4;
                let color = if self.id == 3 {
                    tint(0x798b90, 0.83 + 0.09 * tone as f32)
                } else {
                    palette[tone]
                };
                let z = j as f32 * 0.55;
                let end = if split {
                    z + 0.45
                } else {
                    1. - 0.085 * (tone % 3) as f32
                };
                self.drape(
                    land,
                    [bed(a, z), bed(a, end), bed(b, end), bed(b, z)],
                    0.82,
                    color,
                );
                // Beds keep their long footprint at command zoom. At the
                // kerb, pick out the rows and frost covers on a few plots.
                if self.close_detail && i == seed % n {
                    for row in 0..3 {
                        let x = a + (b - a) * (0.09 + 0.32 * row as f32);
                        let y = x + (b - a) * 0.18;
                        let ink = if self.id == 3 || seed.is_multiple_of(7) {
                            0xc0d2c3
                        } else {
                            0x3d5b35
                        };
                        self.drape(
                            land,
                            [bed(x, z), bed(x, end), bed(y, end), bed(y, z)],
                            0.92,
                            ink,
                        );
                    }
                }
            }
        }
    }

    fn yard(
        &self,
        geo: &mut Geometry,
        p: Vec2,
        lot: Vec2,
        plot: Plot,
    ) -> Option<streets::Driveway> {
        let u = self.scale.recip();
        let h = lot * 0.5;
        let v = plot.variant;
        if matches!(plot.kind, b'h' | b's' | b'o' | b'm' | b'f' | b'k') {
            let colour = match plot.kind {
                b'h' | b'm' => 0x897567,
                b'o' => 0x676875,
                _ => 0x534e54,
            };
            self.slab(
                &mut geo.land,
                p,
                lot - Vec2::splat(5. * u),
                tint(colour, 0.94 + (v % 3) as f32 * 0.06),
            );
            if matches!(plot.kind, b'h' | b's' | b'k') {
                self.forecourt(geo, p, lot, plot);
            } else {
                self.frontage(&mut geo.land, p, lot, plot);
                if plot.kind == b'm' {
                    if plot.footprint.max_element() * self.scale <= 45.
                        && lot.min_element() * self.scale > 86.
                    {
                        self.fairground(geo, p, lot, plot);
                    } else {
                        self.stalls(geo, p, lot, plot);
                    }
                }
            }
            let rotated = lot.y > lot.x;
            let orient = |x, y| if rotated { vec2(y, x) } else { vec2(x, y) };
            let edge = orient(h.x, h.y) - Vec2::splat(5. * u);
            for sign in [-1., 1.] {
                self.lamp(geo, p + orient(sign * edge.x, edge.y));
            }
            return None;
        }
        let industrial = matches!(plot.kind, b't' | b'w');
        let grade = if industrial {
            if self.id == 3 { 0x434950 } else { 0x63585c }
        } else {
            self.lawn(v)
        };
        let start = geo.land.points.len();
        let tone = 0.85 + 0.075 * ((v / 4) % 4) as f32;
        self.slab(
            &mut geo.land,
            p,
            lot - Vec2::splat(6. * u),
            tint(grade, tone),
        );
        let mut driveway = None;
        if !industrial {
            geo.land.pasture(start);
            if self.id != 3 && plot.kind == b'c' && lot.x > 64. * u && lot.y > 90. * u {
                driveway = self.cottage_lane(&mut geo.land, p, lot, plot);
            }
            let drive = driveway.is_some();
            self.back_garden(&mut geo.land, p, lot, plot, drive);
            if self.id == 3 && plot.kind == b'c' {
                self.winter_stores(&mut geo.land, p, lot, plot);
            }
            self.front_garden(&mut geo.land, p, lot, plot, drive);
            // Keep the threshold open. Narrow stone piers and a low hedge
            // join the front garden to the pavement along the tree line.
            let gap = (p.y + h.y - plot.centre.y - plot.footprint.y * 0.5) * self.scale;
            if gap > 13. && self.close_detail {
                let side = if drive {
                    if plot.centre.x < p.x { -1. } else { 1. }
                } else if v.is_multiple_of(2) {
                    1.
                } else {
                    -1.
                };
                let a = vec2(plot.centre.x + side * 5. * u, p.y + h.y - 3. * u);
                let b = vec2(p.x + side * (h.x - 6. * u), a.y);
                if side * (b.x - a.x) > 9. * u {
                    self.wall(&mut geo.land, a, b);
                }
            }
            let gate = vec2(plot.centre.x, p.y + h.y - 2. * u);
            let apron = plot.centre + Vec2::Y * plot.footprint.y * 0.5;
            let dx = Vec2::X * 2.1 * u;
            self.drape(
                &mut geo.land,
                [apron - dx, gate - dx, gate + dx, apron + dx],
                0.94,
                0x968979,
            );
        } else {
            self.frontage(&mut geo.land, p, lot, plot);
        }
        if !v.is_multiple_of(4) {
            let a = p - h + Vec2::splat(3.5 * u);
            let b = a + Vec2::X * (lot.x - 7. * u);
            if let Some(gate) = self.tank_gate(p, lot, plot) {
                let gap = vec2(gate.x, a.y);
                if gate.x > p.x {
                    self.wall(&mut geo.land, a, gap - Vec2::X * 7. * u);
                } else {
                    self.wall(&mut geo.land, gap + Vec2::X * 7. * u, b);
                }
            } else {
                self.wall(&mut geo.land, a, b);
            }
        }
        let side = if v & 1 == 0 { 1. } else { -1. };
        let corner = p + vec2(side * (h.x - 8. * u), h.y - 8. * u);
        if industrial {
            for i in 0..4 {
                let q = corner - Vec2::X * side * i as f32 * 7. * u;
                if (q - plot.centre)
                    .abs()
                    .cmple(plot.footprint * 0.5 + vec2(4., 2.) * u)
                    .all()
                {
                    continue;
                }
                let size = vec3(5.8, 3.4, 2.7) * u;
                geo.land.block(
                    point(q, self.surface(q) + u * 2.),
                    size,
                    [0x735251, 0x555764, 0x95896d][(v + i) % 3],
                );
            }
        }
        if v.is_multiple_of(4) {
            self.lamp(geo, p + vec2(h.x - 2. * u, h.y - 2. * u));
        }
        driveway
    }

    fn structure(&self, geo: &mut Geometry, plot: Plot, ruined: bool, detail: bool) {
        let ruined = ruined || self.ruined_at(plot.centre);
        if ruined && detail {
            return;
        }
        let Plot {
            centre,
            footprint,
            height,
            kind,
            ..
        } = plot;
        let u = self.scale.recip();
        let [w, d] = (footprint * 0.5).to_array();
        let corners = [vec2(-w, -d), vec2(-w, d), vec2(w, d), vec2(w, -d)];
        let ground = corners.map(|v| self.surface(centre + v));
        let highest = ground.into_iter().fold(self.surface(centre), f32::max);
        let lowest = ground.into_iter().fold(highest, f32::min);
        let eaves = highest + height;
        let foundation = lowest - u;
        let span = eaves - foundation;
        let crown = point(centre, eaves);
        if ruined {
            let base = point(centre, self.surface(centre) + u);
            for n in 0..4 {
                let next = (n + 1) % 4;
                let rim = |i: usize| point(centre + corners[i], ground[i] + u);
                geo.land.tri(
                    rim(n),
                    rim(next),
                    base + Vec3::Y * height * 0.21,
                    tint(IRON, 0.75 + 0.16 * n as f32),
                );
            }
            return;
        }
        if detail && kind != b't' && (highest - lowest > 5. * u || matches!(kind, b'b' | b'k')) {
            self.walkouts(geo, plot, highest);
        }
        if matches!(kind, b'b' | b'k') {
            self.apartments(geo, plot, foundation, crown, detail);
            return;
        }
        if kind == b't' {
            self.storage_tank(geo, plot, foundation, crown, detail);
            return;
        }
        let paint = rooflines::StreetPaint::for_plot(self, plot);
        if !detail {
            let tops = corners.map(|q| crown + point(q, 0.));
            for n in 0..4 {
                let a = tops[n];
                let b = tops[(n + 1) % 4];
                geo.land.gradient(
                    a - Vec3::Y * span,
                    b - Vec3::Y * span,
                    b,
                    a,
                    tint(paint.wall, 0.61),
                    paint.wall,
                );
            }
        }
        rooflines::PitchedRoof::new(plot, crown, u).draw(geo, plot, paint, detail);
    }

    // Landmark meshes are modelled in local units. Fit each one into
    // its plaza in metres, independent of the size of the district.
    fn landmark(&self, g: &mut Geometry, building: &maps::Building, id: usize, destroyed: bool) {
        let p = Vec2::from(building.pos) / self.scale;
        let [w, d] = (Vec2::from(building.size) / self.scale).to_array();
        let scale = building.landmark_scale() / self.scale;
        let top = [vec2(w, d), vec2(-w, d), vec2(w, -d), vec2(-w, -d)]
            .into_iter()
            .map(|corner| self.surface(p + corner * scale * 0.5))
            .fold(self.surface(p), f32::max);
        let start = g.land.points.len();
        let lit = g.fire.points.len();
        let origin = Vec3::ZERO;
        let stone = &mut g.land;
        let lights = &mut g.fire;
        let at = |x, y, z| origin + vec3(x, y, z);
        stone.block(at(0., -1.36, 0.), vec3(w + 0.21, 2.72, d + 0.21), IRON);
        stone.block(at(0., -0.03, 0.), vec3(w + 0.28, 0.09, d + 0.28), MORTAR);
        if destroyed {
            for (x, z, r) in [
                (-0.33, -0.28, 0.21),
                (0.18, -0.16, 0.29),
                (0.35, 0.26, 0.17),
                (-0.29, 0.31, 0.2),
                (-0.03, 0.18, 0.26),
            ] {
                let stonework = at(x * w, 0., z * d);
                stone.taper(
                    stonework,
                    r * w,
                    r * w * 0.73,
                    r * w * 0.49,
                    5,
                    tint(MORTAR, 0.62 + r),
                );
            }
            stone.block(
                at(-w * 0.4, 0.32, -d * 0.37),
                vec3(w * 0.21, 0.64, 0.19),
                IRON,
            );
            // Leave a jagged pair of walls and pieces of the sheet roof on
            // the old foundation. Keep them low enough to read as passable.
            for side in [-1., 1.] {
                for (n, height) in [0.11, 0.18, 0.24, 0.16, 0.06].into_iter().enumerate() {
                    let x = (0.39 - n as f32 * 0.105) * w;
                    stone.block(
                        at(x * side, height * d * 0.5, side * d * 0.43),
                        vec3(w * 0.106, d * height, d * 0.056),
                        tint(STONE, 0.63 + height),
                    );
                }
            }
            for n in 0..28 {
                let a = id as f32 + n as f32 * 2.4;
                let (s, c) = a.sin_cos();
                let radius = 0.09 + (a * 1.73).fract() * 0.42;
                let h = 0.025 + (0.51 - radius) * 0.29;
                let p = at(c * radius * w, h * d, s * radius * d);
                let size = 0.04 + (3.7 * a).fract() * 0.06;
                let beam = n % 5 == 0;
                let long = if beam { 0.24 } else { size };
                let x = vec3(c * w, d * 0.24 * s, s * d) * long;
                let z = vec3(-s * w, d * 0.29 * c, c * d) * if beam { 0.018 } else { 0.72 * size };
                let paint = if beam {
                    IRON
                } else if n % 3 == 0 {
                    self.paint.roof
                } else {
                    MORTAR
                };
                let top = tint(paint, 0.73 + (a * 1.17).fract() * 0.43);
                stone.quad(p + x + z, p + x - z, p - x - z, p - x + z, top);
                for (a, b) in [(x, z), (z, -x), (-x, -z), (-z, x)] {
                    stone.tri(
                        p + a - b,
                        p + a + b,
                        p - Vec3::Y * (h + 0.03) * d,
                        tint(top, 0.64),
                    );
                }
            }
        } else {
            let finish = Finish::new(building.name);
            let roof = if finish != Finish::Inland {
                finish.palette()[1]
            } else if self.id == 3 && id % 3 == 1 {
                0xd0d0d4
            } else if id % 4 == 1 {
                0x524b58
            } else {
                self.paint.roof
            };
            match building.style {
                Style::Keep => ruin::tower(
                    stone,
                    lights,
                    origin,
                    0.44,
                    belfries::Belfry::new(building.name, id),
                ),
                Style::Tank => {
                    for (height, offset, radius, paint) in [
                        (1.42, 0., 0.95, 0x786768),
                        (0.12, 0.34, 1.02, IRON),
                        (0.12, 1.22, 1.02, IRON),
                        (0.1, 1.4, 1., STONE),
                    ] {
                        stone.taper(at(0., offset, 0.), radius, radius, height, 12, paint);
                    }
                    stone.taper(at(0., 1.49, 0.), 0.97, 0.29, 0.26, 12, 0x75666b);
                    stone.taper(at(0., 1.7, 0.), 0.23, 0.23, 0.22, 8, IRON);
                    stone.block(at(0.34, 0.87, 0.93), vec3(0.31, 1.51, 0.09), IRON);
                    for i in 0..7 {
                        stone.block(
                            at(0.34, 0.19 + i as f32 * 0.21, 0.996),
                            vec3(0.32, 0.06, 0.04),
                            STONE,
                        );
                    }
                    lights.taper(at(0., 1.9, 0.), 0.1, 0.1, 0.14, 6, LIGHT);
                }
                Style::Foundry => {
                    stone.block(at(0., 0.68, 0.), vec3(w, 1.36, d), 0x776864);
                    stone.block(at(0., 1.43, 0.), vec3(w + 0.08, 0.22, d + 0.12), IRON);
                    for i in 0..3 {
                        let row = at(i as f32 - 1., 1.64, -0.05);
                        stone.block(row, vec3(0.84, 0.3, 1.75), tint(roof, 0.86));
                        stone.block(row + vec3(0., 0.18, 0.), vec3(0.33, 0.09, 1.5), MORTAR);
                    }
                    for (x, h) in [(-1.08, 1.72), (-0.32, 1.31)] {
                        let base = at(x, 1.7, -0.59);
                        stone.taper(base, 0.28, 0.18, h, 8, IRON);
                        stone.taper(base + Vec3::Y * (h - 0.23), 0.24, 0.24, 0.18, 8, 0xa2523b);
                        lights.taper(base + Vec3::Y * h, 0.16, 0.16, 0.04, 8, LIGHT);
                    }
                    for x in [-0.92, 0., 0.92] {
                        let base = at(x, 0.59, d * 0.5);
                        stone.block(base, vec3(0.69, 1.19, 0.15), 0x39323a);
                        for column in [-0.17, 0., 0.17] {
                            lights.block(
                                base + vec3(column, 0.43, 0.086),
                                vec3(0.13, 0.12, 0.05),
                                LIGHT,
                            );
                        }
                    }
                }
                Style::Block => {
                    let floors = if id.is_multiple_of(3) { 2 } else { 3 };
                    let h = floors as f32 * 0.67;
                    let exchange = self.id == 4 && building.settlement.is_city();
                    let bays = if exchange {
                        [-1.33, -0.96, 0.96, 1.33]
                    } else {
                        [-0.8, -0.27, 0.27, 0.8]
                    };
                    stone.block(at(0., h * 0.5, 0.), vec3(w, h, d), MORTAR);
                    for i in 0..floors {
                        let y = i as f32 * 0.67 + 0.39;
                        stone.block(at(0., y + 0.22, 0.), vec3(w + 0.08, 0.09, d + 0.08), STONE);
                        for x in bays {
                            let glass = if (x > 0.) == (i % 2 == 0) {
                                &mut *lights
                            } else {
                                &mut *stone
                            };
                            glass.block(
                                at(x, y, d * 0.5),
                                vec3(0.15, 0.18, 0.05),
                                if (x > 0.) == (i % 2 == 0) {
                                    if exchange { 0x936047 } else { LIGHT }
                                } else {
                                    IRON
                                },
                            );
                        }
                    }
                    stone.block(at(0., h, 0.), vec3(w + 0.12, 0.17, d + 0.08), IRON);
                    if exchange {
                        architecture::exchange(stone, lights, w, d, h);
                    } else {
                        stone.block(at(0., h + 0.09, 0.), vec3(w - 0.14, 0.08, d - 0.18), roof);
                        stone.block(at(-0.51, h + 0.22, -0.31), vec3(0.65, 0.32, 0.55), STONE);
                    }
                }
                Style::Hamlet if elevator::serves(self, building) => elevator::model(stone, lights),
                Style::Hamlet | Style::Shrine => {
                    let church = building.style == Style::Shrine;
                    let h = if church { 1.76 } else { 0.87 };
                    stone.block(at(0., h * 0.5, 0.), vec3(w, h, d), STONE);
                    let r = w * 0.57;
                    let l = d * 0.57;
                    let ridge = if church { h + 1.02 } else { h + 0.62 };
                    // Slate hips and clay gables alternate between hamlets.
                    // Their eaves, surveyed footprint and ridge height agree.
                    let seed = woods::pattern(Vec2::from(building.pos).round().as_ivec2()) as usize;
                    let hip = building.settlement.is_farm() && seed.is_multiple_of(2);
                    let crest = if hip { l * 0.52 } else { l };
                    let roof = if building.settlement.is_farm() && self.id != 3 {
                        mix(
                            [0x44535b, 0xa05839, 0x54736e, 0x986448][seed % 4],
                            roof,
                            0.26,
                        )
                    } else {
                        roof
                    };
                    let end = if hip { tint(roof, 0.78) } else { MORTAR };
                    for sign in [-1., 1.] {
                        let a = at(-r, h, sign * l);
                        let b = at(r, h, sign * l);
                        let c = at(0., ridge, sign * crest);
                        if sign > 0. {
                            stone.tri(a, b, c, end)
                        } else {
                            stone.tri(a, c, b, end)
                        }
                        let outer = at(sign * r, h, sign * l);
                        let inner = at(sign * r, h, -sign * l);
                        stone.quad(
                            outer,
                            inner,
                            at(0., ridge, -sign * crest),
                            at(0., ridge, sign * crest),
                            roof,
                        );
                        lights.block(
                            at(sign * w * 0.29, h * 0.54, d * 0.5),
                            vec3(0.13, 0.19, 0.05),
                            LIGHT,
                        );
                        for z in [-0.24, 0.24] {
                            lights.block(
                                at(sign * w * 0.5, h * 0.54, z * d),
                                vec3(0.03, 0.19, 0.13),
                                LIGHT,
                            );
                        }
                    }
                    stone.block(at(0., 0.34, d * 0.5), vec3(0.33, 0.68, 0.08), IRON);
                    for level in 0..3 {
                        let dy = level as f32;
                        stone.block(
                            at(0., -0.39 - dy * 0.09, d * 0.5 + 0.12 + dy * 0.13),
                            vec3(0.65, 0.77, 0.16),
                            MORTAR,
                        );
                    }
                    stone.block(at(0., ridge, 0.), vec3(0.13, 0.11, crest * 2.11), IRON);
                    for x in [-1., 1.] {
                        stone.block(
                            at(x * w * 0.49, h * 0.52, d * 0.48),
                            vec3(0.14, h * 1.07, 0.16),
                            MORTAR,
                        );
                    }
                    if church {
                        let belfry = at(0., ridge - 0.52, -0.57);
                        stone.block(belfry + Vec3::Y * 0.5, vec3(0.78, 1.1, 0.78), MORTAR);
                        stone.block(belfry + Vec3::Y * 1.02, vec3(0.94, 0.12, 0.94), STONE);
                        belfries::Belfry::new(building.name, id).install(
                            stone,
                            lights,
                            belfry + Vec3::Y * 1.08,
                            0.69,
                            1.69,
                        );
                        lights.block(belfry + vec3(0., 0.7, 0.41), vec3(0.13, 0.19, 0.04), LIGHT);
                    } else if building.settlement.is_farm() && (seed % 3 == 1 || self.id == 4) {
                        // A low lantern over the entrance, set into the
                        // roof rather than extending the building footprint.
                        let base = at(0., ridge - 0.29, 0.38 * crest);
                        stone.block(base, vec3(0.86, 0.72, 0.86), STONE);
                        stone.block(base + Vec3::Y * 0.4, vec3(0.74, 0.21, 0.74), IRON);
                        for sign in [-1., 1.] {
                            for x in [-0.21, 0., 0.21] {
                                lights.block(
                                    base + vec3(x, 0.41, sign * 0.38),
                                    vec3(0.14, 0.12, 0.04),
                                    0xffc675,
                                );
                            }
                        }
                        stone.taper(base + Vec3::Y * 0.5, 0.71, 0.12, 0.52, 8, 0x427873);
                        stone.taper(base + Vec3::Y, 0.12, 0., 0.4, 6, 0xc9904b);
                    } else {
                        stone.block(at(-0.46, h + 0.36, -0.31), vec3(0.29, 0.78, 0.29), MORTAR);
                        stone.block(at(-0.46, h + 0.75, -0.31), vec3(0.34, 0.12, 0.34), IRON);
                    }
                }
            }
        }
        let centre = point(p, top + 1.5 / self.scale);
        for vertices in [&mut g.land.points[start..], &mut g.fire.points[lit..]] {
            for v in vertices {
                *v = (centre + scale * Vec3::from(*v)).to_array();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn winter_freight_halls_receive_the_same_snow_as_the_port() {
        let board = Board::new(3);
        let id = board
            .map
            .buildings
            .iter()
            .position(|b| b.settlement.is_city())
            .unwrap();
        let mut geo = Geometry::default();
        board.railyard(&mut geo, id, false, None);
        let mesh = geo.land.mesh();
        let Some(bevy::mesh::VertexAttributeValues::Float32x2(tags)) =
            mesh.attribute(Mesh::ATTRIBUTE_UV_1)
        else {
            panic!("missing winter surface tags")
        };
        assert!(tags.contains(&[103., 3.]));
    }

    #[test]
    fn crown_civic_roof_has_a_lantern_that_collapses_with_the_hall() {
        let board = Board::new(4);
        let (id, hall) = board
            .map
            .buildings
            .iter()
            .enumerate()
            .find(|(_, b)| b.style == Style::Block && b.settlement.is_city())
            .unwrap();
        let top = |ruined| {
            let mut g = Geometry::default();
            board.landmark(&mut g, hall, id, ruined);
            let roof = g
                .land
                .points
                .iter()
                .map(|p| p[1])
                .fold(f32::NEG_INFINITY, f32::max);
            let lantern = g
                .fire
                .points
                .iter()
                .map(|p| p[1])
                .fold(f32::NEG_INFINITY, f32::max);
            (roof - lantern) * board.scale / hall.landmark_scale()
        };
        assert!(top(false) < 0.5);
        assert!(top(true).is_infinite());
    }

    #[test]
    fn winter_buildings_and_their_yards_keep_separate_surface_tags() {
        use bevy::mesh::VertexAttributeValues;
        let board = Board::new(3);
        let mesh = board.towns(|_| false).land.mesh();
        let Some(VertexAttributeValues::Float32x2(tags)) = mesh.attribute(Mesh::ATTRIBUTE_UV_1)
        else {
            panic!("missing surface information")
        };
        assert!(tags.contains(&[103., 3.]), "roofs");
        assert!(tags.contains(&[101., 3.]), "paving");
        for [a, b, c] in tags.as_chunks::<3>().0 {
            assert!(a == b && b == c, "surface changes inside a face");
        }
    }

    #[test]
    fn street_trees_vary_their_crowns_at_the_same_height() {
        let mut b = Board::new(0);
        b.close_detail = true;
        let mut profiles = std::collections::HashSet::new();
        for i in 0..48 {
            let p = vec2(i as f32 * 17., 23.) / b.scale;
            let mut tree = Batch::default();
            b.street_tree(&mut tree, p, 14.);
            let base = point(p, b.surface(p));
            let mut spread = [0; 4];
            for &v in &tree.points {
                let offset = (Vec3::from(v) - base) * b.scale;
                assert!((-0.01..=14.01).contains(&offset.y));
                let band = (offset.y / 3.5).min(3.) as usize;
                spread[band] = spread[band].max((offset.xz().length() * 2.).round() as i32);
            }
            profiles.insert(spread);
        }
        assert!(
            profiles.len() >= 12,
            "only {} crown profiles",
            profiles.len()
        );
    }

    #[test]
    fn civic_paving_ends_before_the_avenue_even_with_setbacks() {
        let b = Board::new(2);
        for id in 0..b.map.buildings.len() {
            for block in b.layout(id).blocks {
                block.plots(b.scale, id, |p, lot, plot| {
                    if !matches!(plot.kind, b'h' | b's' | b'k') {
                        return;
                    }
                    let mut g = Geometry::default();
                    b.yard(&mut g, p, lot, plot);
                    for &v in &g.land.points {
                        let overhang = ((Vec3::from(v).xz() - p).abs() - lot * 0.5) * b.scale;
                        assert!(overhang.max_element() < 5., "{overhang}");
                    }
                });
            }
        }
    }

    #[test]
    fn close_terrain_marks_park_lawns_but_keeps_paths_static() {
        use bevy::mesh::VertexAttributeValues;

        let board = Board::new(0);
        let (id, park) = (0..board.map.buildings.len())
            .find_map(|id| {
                let plan = board.layout(id);
                plan.blocks
                    .into_iter()
                    .chain(plan.suburbs)
                    .find(|b| b.kind == b'p')
                    .map(|p| (id, p))
            })
            .unwrap();
        let mut geo = Geometry::default();
        board.district(&mut geo, id, false, None);
        let mesh = geo.land.mesh();
        let Some(VertexAttributeValues::Float32x4(colours)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR)
        else {
            panic!()
        };
        let vertices = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        let mut lawn = false;
        for (&[x, _, z], colour) in vertices.iter().zip(colours) {
            let p = vec2(x, z);
            if park.edge.contains(&p) {
                assert_eq!(colour[3], 1.);
            }
            if (p - park.centre).abs().cmplt(park.size * 0.5).all() && colour[3] < 0. {
                lawn = true;
            }
        }
        assert!(lawn);
    }

    #[test]
    fn neighbouring_cottages_have_staggered_garden_boundaries() {
        for index in [0, 1, 4] {
            let board = Board::new(index);
            let u = board.scale.recip();
            let lot = vec2(84., 114.) * u;
            let mut setbacks = std::collections::BTreeSet::new();
            for variant in 0..12 {
                let p = vec2(84. * variant as f32, 0.) * u;
                let plot = Plot {
                    centre: p + vec2(-15., 17.) * u,
                    footprint: vec2(18., 26.) * u,
                    height: 8. * u,
                    kind: b'c',
                    variant,
                };
                let mut land = Batch::default();
                board.back_garden(&mut land, p, lot, plot, true);
                let mut end = f32::NEG_INFINITY;
                for &[x, y, z] in &land.points {
                    let q = vec2(x, z);
                    assert!((q - p).abs().cmplt(lot * 0.5).all());
                    if ((y - board.surface(q)) / u - 0.88).abs() < 0.01 {
                        end = end.max(z / u);
                    }
                }
                assert!(end.is_finite());
                setbacks.insert((end / 5.).round() as i32);
            }
            assert!(setbacks.len() >= 3, "map {index} only has {setbacks:?}");
        }
    }

    #[test]
    fn residential_garden_beds_stay_inside_the_lot_and_clear_of_buildings() {
        let board = Board::new(1);
        let metre = 1. / board.scale;
        let lot = vec2(95., 120.) * metre;
        for variant in [1, 2] {
            let plot = Plot {
                centre: vec2(12., 16.) * metre,
                footprint: vec2(18., 24.) * metre,
                height: 8. * metre,
                kind: b'c',
                variant,
            };
            let mut g = Geometry::default();
            board.yard(&mut g, Vec2::ZERO, lot, plot);
            let mut beds = 0;
            for &[x, y, z] in &g.land.points {
                let p = vec2(x, z);
                assert!(p.abs().cmple(lot * 0.5).all());
                if ((y - board.surface(p)) / metre - 0.82).abs() < 0.01 {
                    beds += 1;
                    let clear =
                        |b: Plot| assert!((p - b.centre).abs().cmpgt(b.footprint * 0.5).any());
                    clear(plot);
                    plot.outbuildings(Vec2::ZERO, lot, board.scale, clear);
                }
            }
            assert!(beds >= 18);
        }
    }

    #[test]
    fn apartment_forecourts_leave_space_for_the_front_path_and_building() {
        let b = Board::new(0);
        for side in [-1., 1.] {
            let lot = vec2(160., 160.) / b.scale;
            let plot = Plot {
                centre: vec2(18. * side, -15.) / b.scale,
                footprint: vec2(44., 30.) / b.scale,
                height: 28. / b.scale,
                kind: b'b',
                variant: 4,
            };
            let mut g = Geometry::default();
            b.yard(&mut g, Vec2::ZERO, lot, plot);
            let mut marked = 0;
            for &[x, y, z] in &g.land.points {
                let p = vec2(x, z);
                if ((y - b.surface(p)) * b.scale - 0.98).abs() < 0.01 {
                    assert!(p.abs().cmplt(lot * 0.5).all());
                    assert!(p.y > plot.centre.y + plot.footprint.y * 0.5);
                    assert!((p.x - plot.centre.x).abs() * b.scale > 3.);
                    marked += 1;
                }
            }
            assert!(marked > 6, "missing line markings");
        }
    }

    #[test]
    fn same_sized_neighbours_have_different_rooflines_at_command_zoom() {
        let board = Board::new(0);
        for kind in *b"cbwt" {
            let mut outlines = std::collections::BTreeSet::new();
            for variant in 0..24 {
                let plot = Plot {
                    centre: Vec2::ZERO,
                    footprint: vec2(32., 22.) / board.scale,
                    height: 14. / board.scale,
                    kind,
                    variant,
                };
                let mut geo = Geometry::default();
                board.structure(&mut geo, plot, false, false);
                let mut profile = std::collections::BTreeSet::new();
                for &v in &geo.land.points {
                    let p = Vec3::from(v) * board.scale;
                    assert!(p.xz().abs().cmple(vec2(16.01, 11.01)).all());
                    // Compare only the roof and upper walls, excluding stacks.
                    let y = p.y - board.surface(plot.centre) * board.scale;
                    if (8.0..23.0).contains(&y) {
                        profile.insert([p.x, y, p.z].map(|q| q.round() as i32));
                    }
                }
                outlines.insert(profile);
            }
            assert!(
                outlines.len() >= 3,
                "one repeated profile for {}",
                kind as char
            );
        }
    }

    #[test]
    fn warehouse_loading_doors_face_the_apron_on_both_street_axes() {
        let b = Board::new(1);
        for rotated in [false, true] {
            let orient = |p: Vec2| if rotated { p.yx() } else { p };
            let plot = Plot {
                centre: Vec2::ZERO,
                footprint: orient(vec2(70., 44.)) / b.scale,
                height: 16. / b.scale,
                kind: b'w',
                variant: 4,
            };
            let mut g = Geometry::default();
            b.structure(&mut g, plot, false, true);
            let mut doors = 0;
            for &tri in g.land.points.as_chunks::<3>().0 {
                let points = tri.map(|q| Vec3::from(q) * b.scale);
                let lo = points.into_iter().reduce(Vec3::min).unwrap();
                let hi = points.into_iter().reduce(Vec3::max).unwrap();
                if orient(lo.xz()).y > 22. && orient((hi - lo).xz()).x >= 5. && hi.y - lo.y >= 4. {
                    doors += 1;
                }
            }
            assert!(doors >= 4, "missing loading doors on rotated={rotated}");
        }
    }

    #[test]
    fn industrial_skylights_sit_on_both_roof_slopes() {
        let board = Board::new(0);
        for metres in [vec2(64., 47.), vec2(47., 64.)] {
            let plot = Plot {
                centre: Vec2::ZERO,
                footprint: metres / board.scale,
                height: 14. / board.scale,
                kind: b'w',
                variant: 1,
            };
            let mut geo = Geometry::default();
            board.structure(&mut geo, plot, false, true);
            let mut slopes = [false; 2];
            for tri in geo.land.points.as_chunks::<3>().0 {
                let [a, b, c] = tri.map(Vec3::from);
                let normal = (b - a).cross(c - a).normalize();
                if (0.4..0.999).contains(&normal.y) {
                    assert!(
                        tri.iter().all(|p| Vec3::from(*p)
                            .xz()
                            .abs()
                            .cmplt(plot.footprint * 0.5)
                            .all())
                    );
                    slopes[usize::from(normal.x + normal.z > 0.)] = true;
                }
            }
            assert_eq!(slopes, [true, true]);
        }
    }

    #[test]
    fn barn_ridges_follow_the_long_axis_of_the_footprint() {
        let board = Board::new(0);
        for metres in [vec2(66., 35.), vec2(12., 38.)] {
            let plot = Plot {
                centre: Vec2::ZERO,
                footprint: metres / board.scale,
                height: 11. / board.scale,
                kind: b'c',
                variant: 1,
            };
            let mut geo = Geometry::default();
            board.structure(&mut geo, plot, false, false);
            let top = geo
                .land
                .points
                .iter()
                .map(|p| p[1])
                .fold(f32::NEG_INFINITY, f32::max);
            let span = geo
                .land
                .points
                .iter()
                .filter(|p| p[1] == top)
                .map(|p| Vec3::from(*p).xz().abs() * board.scale * 2.)
                .fold(Vec2::ZERO, Vec2::max);
            let long = if metres.x > metres.y {
                Vec2::X
            } else {
                Vec2::Y
            };
            assert!(
                span.abs_diff_eq(metres * long, 0.001),
                "{metres} barn has {span} ridge"
            );
        }
    }

    #[test]
    fn every_map_has_mixed_use_neighbourhoods() {
        for id in 0..maps::COUNT {
            let board = Board::new(id);
            let mut uses = std::collections::BTreeSet::new();
            for n in 0..board.map.buildings.len() {
                let rows = board.plan(n);
                uses.extend(rows.into_iter().flatten().copied());
            }
            for kind in b"mhsofpc" {
                assert!(
                    uses.contains(kind),
                    "{} has no {} blocks",
                    board.map.name,
                    *kind as char
                );
            }
        }
    }

    #[test]
    fn street_stripes_and_verges_partition_the_pavement_without_depth_overlap() {
        let board = Board::new(4);
        let mut road = Batch::default();
        board.avenue(&mut road, Vec2::ZERO, Vec2::X, Vec2::Y, 0.5, None);
        let area: f32 = road
            .points
            .as_chunks::<3>()
            .0
            .iter()
            .map(|tri| {
                let [a, b, c] = tri.map(|p| Vec3::from(p).xz());
                (b - a).perp_dot(c - a).abs() * 0.5
            })
            .sum();
        assert!(
            (area * board.scale - 16.).abs() < 0.001,
            "width {}",
            area * board.scale
        );
    }

    #[test]
    fn through_streets_are_paved_to_all_four_district_entrances() {
        for index in 0..maps::COUNT {
            let board = Board::new(index);
            for (id, site) in board.map.buildings.iter().enumerate() {
                let mut g = Geometry::default();
                board.district(&mut g, id, false, None);
                let paved = |p: Vec2| {
                    g.land.points.as_chunks::<3>().0.iter().any(|tri| {
                        let [a, b, c] = tri.map(Vec3::from);
                        let lift = (a.y - board.surface(a.xz())) * board.scale;
                        if !(0.48..0.63).contains(&lift) {
                            return false;
                        }
                        let (a, b, c) = (a.xz(), b.xz(), c.xz());
                        let signs = [(a, b), (b, c), (c, a)].map(|(l, r)| (r - l).perp_dot(p - l));
                        signs.iter().all(|&s| s <= 1e-7)
                    })
                };
                for entry in site.portals() {
                    let p = Vec2::from(entry) / board.scale;
                    assert!(paved(p), "{} site {id} missing {entry:?}", board.map.name);
                }
                let plan = &board.map.town_streets[id];
                for &[a, b] in &plan.extensions {
                    for step in 1..=32 {
                        let p = a.lerp(b, step as f32 / 32.);
                        assert!(paved(p), "{} missing suburban street at {p}", site.name);
                    }
                }
                for &end in &plan.dead_ends {
                    for dir in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
                        assert!(
                            paved(end + dir * (5. / board.scale)),
                            "{} street cut off at {end}",
                            site.name
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn westhaven_avenue_continues_over_the_rail_verge_to_the_warehouse_street() {
        let map = maps::get(1);
        let town = map
            .buildings
            .iter()
            .find(|b| b.name == "Westhaven")
            .unwrap();
        let [x, z] = town.portals()[3];
        let crossing = [x, z + 85.];
        assert!(map.segment_open([x, z], crossing));
        for i in 1..=85 {
            let p = [x, z + i as f32];
            assert!(map.paved(p), "missing Westhaven pavement at {p:?}");
        }
    }

    #[test]
    fn street_bends_are_paved_in_the_shared_rules() {
        for index in 0..maps::COUNT {
            let b = Board::new(index);
            let playable = maps::get(index);
            for id in 0..b.map.buildings.len() {
                let layout = b.layout(id);
                for pair in layout.avenue.windows(2).chain(layout.cross.windows(2)) {
                    for step in 0..=12 {
                        let p = (pair[0].lerp(pair[1], step as f32 / 12.) * (playable.size / 100.))
                            .to_array();
                        assert!(
                            playable.paved(p) && playable.walkable(p),
                            "{} {} at {p:?} paved={} walkable={}",
                            b.map.name,
                            b.map.buildings[id].name,
                            playable.paved(p),
                            playable.walkable(p)
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn plots_fit_their_blocks_and_leave_the_streets_open() {
        let mut plans = std::collections::HashSet::new();
        for index in 0..maps::COUNT {
            let b = Board::new(index);
            let mut plots = 0;
            for (id, site) in b.map.buildings.iter().enumerate() {
                plans.insert(b.plan(id));
                let mut landmarks = 0;
                for (n, block) in b.layout(id).blocks.iter().enumerate() {
                    if block.kind == b'+' {
                        landmarks += 1;
                        assert!(Vec2::from(site.pos).distance(block.centre * b.scale) < 0.01);
                    } else if block.kind != b'p' {
                        block.plots(b.scale, id * 41 + n, |p, lot, plot| {
                            assert!(
                                plot.footprint.min_element() * b.scale > 10.,
                                "{} {} at {:?}: {:?}",
                                b.map.name,
                                site.name,
                                plot.centre,
                                plot.footprint * b.scale
                            );
                            let extent = (plot.centre - p).abs() + plot.footprint * 0.5;
                            assert!((extent + Vec2::splat(2. / b.scale)).cmple(lot * 0.5).all());
                            let hull = (plot.centre - block.centre).abs() + plot.footprint * 0.5;
                            assert!(
                                (hull + Vec2::splat(12. / b.scale))
                                    .cmple(block.size * 0.5)
                                    .all()
                            );
                            plots += 1;
                        });
                    }
                }
                assert_eq!(landmarks, 1);
            }
            println!("{} • {plots} plots", b.map.name);
        }
        assert_eq!(plans.len(), 24);
    }

    #[test]
    fn window_sizes_are_metres_on_every_battlefield() {
        for id in 0..maps::COUNT {
            let b = Board::new(id);
            let live = b.towns(|_| false);
            println!(
                "{} • {} triangles at overview, {} emissive triangles",
                b.map.name,
                (live.land.points.len() + live.fire.points.len()) / 3,
                live.fire.points.len() / 3
            );
            assert!(!live.fire.points.is_empty());
            // Every landmark gets a human-scale model, even when its
            // district extends for several kilometres around it.
            for (n, site) in b.map.buildings.iter().enumerate() {
                let mut g = Geometry::default();
                b.landmark(&mut g, site, n, false);
                let ext = g
                    .land
                    .points
                    .iter()
                    .map(|p| (Vec3::from(*p).xz() * b.scale - Vec2::from(site.pos)).abs())
                    .fold(Vec2::ZERO, Vec2::max);
                assert!(ext.max_element() < 42., "landmark exceeds 84 metres across");
            }
            let max_light_width = live
                .fire
                .points
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| {
                    let a = Vec3::from(t[0]);
                    let b = Vec3::from(t[1]);
                    let c = Vec3::from(t[2]);
                    a.distance(b).max(b.distance(c)).max(c.distance(a))
                })
                .fold(0., f32::max)
                * b.scale;
            assert!(
                max_light_width < 4.,
                "{} has a {max_light_width:.1} m light",
                b.map.name
            );
        }
    }

    #[test]
    fn streets_stay_on_the_hillside() {
        for id in 0..maps::COUNT {
            let b = Board::new(id);
            let mut land = Batch::default();
            for id in 0..b.map.buildings.len() {
                for block in b.layout(id).blocks {
                    b.paving(&mut land, block.edge, MORTAR, false);
                }
            }
            for &[a, c, d] in land.points.as_chunks::<3>().0 {
                let mid = (Vec3::from(a) + Vec3::from(c) + Vec3::from(d)) / 3.;
                let offset = (mid.y - b.surface(mid.xz())) * b.scale;
                assert!(
                    (0.3..0.6).contains(&offset),
                    "{} pavement is offset {offset:.2} m at {mid}",
                    b.map.name
                );
            }
        }
    }

    #[test]
    fn a_ruined_district_keeps_street_trees_without_lit_windows() {
        let b = Board::new(0);
        let tile = ivec2(-2, -2);
        let mut live = Geometry::default();
        b.town_details(&mut live, tile, |_| false);
        assert!(!live.fire.points.is_empty() && !live.land.points.is_empty());
        let mut destroyed = Geometry::default();
        b.town_details(&mut destroyed, tile, |_| true);
        assert!(destroyed.fire.points.is_empty());
        assert!(!destroyed.land.points.is_empty());
        assert!(destroyed.land.points.len() < live.land.points.len());
    }

    #[test]
    fn abbey_avenue_has_lanterns_on_both_sides() {
        let b = Board::new(0);
        let mut lit = Geometry::default();
        for x in [-3, -2] {
            for z in [-3, -2] {
                b.town_details(&mut lit, ivec2(x, z), |_| false);
            }
        }
        for sign in [-1., 1.] {
            let lights = lit
                .fire
                .points
                .iter()
                .map(|v| Vec3::from(*v).xz() * b.scale + Vec2::splat(4. * b.scale))
                .filter(|p| (0.0..15.).contains(&(p.x * sign)) && (32.0..180.).contains(&p.y))
                .count();
            assert!(lights > 0);
        }
    }
}

#[test]
fn distant_links_continue_past_the_district_boundary() {
    let b = Board::new(4);
    let mut g = Geometry::default();
    b.chart(&mut g, 10); // 32 m per pixel
    for (id, town) in b.map.buildings.iter().enumerate() {
        let plan = b.layout(id);
        for leg in [
            [plan.cross[0], plan.avenue[3]],
            [plan.cross[1], plan.avenue[3]],
            [plan.avenue[0], plan.avenue[1]],
            [plan.avenue[7], plan.avenue[6]],
        ] {
            let [a, c] = leg;
            if !b
                .map
                .secondary_roads
                .iter()
                .flatten()
                .any(|&p| Vec2::from(p).distance(a * b.scale) < 0.01)
            {
                continue;
            }
            let p = a.lerp(c, 0.5);
            assert!(
                g.land.points.as_chunks::<3>().0.iter().any(|tri| {
                    let [a, b, c] = tri.map(|v| Vec3::from(v).xz());
                    [(a, b), (b, c), (c, a)]
                        .iter()
                        .all(|&(l, r)| (r - l).perp_dot(p - l) <= 1e-7)
                }),
                "missing town link at {:?} near {:?}",
                p,
                town.pos
            );
        }
    }
}

#[test]
fn regional_centres_have_commerce_and_employment_between_village_and_city_scale() {
    for map in 0..maps::COUNT {
        let board = Board::new(map);
        let mut counts = [0; 3];
        let mut areas = [0.; 3];
        for id in 0..board.map.buildings.len() {
            let class = board.map.buildings[id].settlement;
            let layout = board.layout(id);
            let n = layout.blocks.len();
            let uses = |kinds: &[u8]| {
                layout
                    .blocks
                    .iter()
                    .filter(|b| kinds.contains(&b.kind))
                    .count()
            };
            let tier = if class.is_farm() {
                assert!(
                    (4..=9).contains(&n)
                        && uses(b"a") >= 1
                        && uses(b"v") == 1
                        && uses(b"ixof") == 0
                );
                0
            } else if class.is_city() {
                let south =
                    board.map.buildings[id].pos[1] + 2.5 * board.map.buildings[id].size[1] / 7.;
                assert!(
                    layout
                        .blocks
                        .iter()
                        .flat_map(|b| b.edge)
                        .all(|p| p.y * board.scale <= south + 0.02)
                );
                assert!(
                    uses(b"x") >= 2 && uses(b"i") >= 2 && uses(b"mo") >= 3 && n >= 34,
                    "{map} / {id} city has {n} blocks"
                );
                2
            } else {
                assert!(
                    uses(b"mwf") >= 2 && uses(b"m") >= 1 && uses(b"wf") >= 1 && uses(b"xi") == 0,
                    "{map} / {id} needs shops and industry"
                );
                assert!((12..=33).contains(&n), "{map} / {id} hub has {n} blocks");
                1
            };
            counts[tier] += 1;
            areas[tier] += layout
                .blocks
                .iter()
                .map(|b| b.size.x * b.size.y * board.scale.powi(2) / 1e6)
                .sum::<f32>();
        }
        assert!(counts.iter().all(|&n| n > 0));
        let means = [0, 1, 2].map(|i| areas[i] / counts[i] as f32);
        println!(
            "{} | villages, hubs, cities {counts:?} | mean block areas in sq km {means:?}",
            board.map.name
        );
        assert!(means[0] * 2. < means[1] && means[1] * 1.5 < means[2]);
    }
}

#[test]
fn city_neighbourhoods_fill_three_to_ten_core_areas() {
    for map in 0..maps::COUNT {
        let board = Board::new(map);
        for (id, site) in board.map.buildings.iter().enumerate() {
            if !site.settlement.is_city() {
                continue;
            }
            let layout = board.layout(id);
            for (i, b) in layout.blocks.iter().chain(&layout.suburbs).enumerate() {
                let seed = id * 41 + i;
                b.plots(board.scale, seed, |_, _, p| {
                    assert!(
                        !board.map.walkable(board.pos(p.centre)),
                        "walkable structure in {}",
                        site.name
                    )
                });
                if matches!(b.kind, b'x' | b'i') {
                    for lot in b.metropolitan_lots(board.scale, seed, site.settlement) {
                        assert!(!board.map.walkable(board.pos(lot.centre)));
                    }
                }
            }
            for block in &layout.suburbs {
                let full =
                    Rect::from_center_size(block.centre * board.scale, block.size * board.scale);
                assert!(!board.rail_intersects(full, 14.) && !board.water_lane_intersects(full));
                for p in block.edge {
                    assert!(board.shore(p) > 0.);
                    assert!(board.map.park_at(board.pos(p)).is_none());
                }
            }
            let area: f32 = layout
                .blocks
                .iter()
                .chain(&layout.suburbs)
                .map(|block| block.size.x * block.size.y * board.scale.powi(2))
                .sum();
            let multiple = area / (site.size[0] * site.size[1]);
            let core: f32 = layout
                .blocks
                .iter()
                .map(|block| block.size.x * block.size.y * board.scale.powi(2))
                .sum();
            println!(
                "{} • {:.1} km² • {:.2}x core bounds • {:.2}x original built area • {} added blocks",
                site.name,
                area / 1e6,
                multiple,
                area / core,
                layout.suburbs.len()
            );
            assert!((3.0..=10.0).contains(&(area / core)));
            assert!(
                (3.0..=10.0).contains(&multiple),
                "{} only {multiple:.2}x",
                site.name
            );
        }
    }
}

#[test]
fn street_trees_in_every_courtyard_are_solid() {
    for index in 0..maps::COUNT {
        let board = Board::new(index);
        for id in 0..board.map.buildings.len() {
            let layout = board.layout(id);
            let court = layout.blocks.iter().find(|b| b.kind == b'+').unwrap();
            let half = court.size * board.scale * 0.5 - 7.;
            let p = court.centre * board.scale + vec2(half.x * 0.94 - 7., half.y * 0.94 * 0.8);
            assert!(
                !board.map.walkable(p.into()),
                "walkable courtyard tree at {p}"
            );
        }
    }
}

#[test]
fn paired_fortresses_have_distinct_skylines_and_still_collapse() {
    for (id, pair) in [
        (0, ["Lockfast", "South Bastion"]),
        (4, ["Lantern Hold", "The Ramparts"]),
    ] {
        let board = Board::new(id);
        let counts = pair.map(|name| {
            let (i, fort) = board
                .map
                .buildings
                .iter()
                .enumerate()
                .find(|(_, b)| b.name == name)
                .unwrap();
            let roof = |destroyed| {
                let mut geo = Geometry::default();
                board.landmark(&mut geo, fort, i, destroyed);
                geo.land.points.len()
            };
            assert!(roof(true) < roof(false));
            roof(false)
        });
        assert_ne!(counts[0], counts[1]);
    }
}

#[test]
fn marlfield_elevator_bins_and_headhouse_collapse_with_the_hall() {
    let board = Board::new(0);
    let (id, site) = board
        .map
        .buildings
        .iter()
        .enumerate()
        .find(|(_, b)| b.name == "Marlfield")
        .unwrap();
    let origin = Vec2::from(site.pos) / board.scale;
    for destroyed in [false, true] {
        let mut g = Geometry::default();
        board.landmark(&mut g, site, id, destroyed);
        let mut rings = [0; 4];
        for &[x, y, z] in &g.land.points {
            let q = vec2(x, z);
            let v = (q - origin) * (board.scale / site.landmark_scale());
            if (y - board.surface(origin)) * board.scale < 9. {
                continue;
            }
            for (i, centre) in [
                vec2(-0.04, -0.5),
                vec2(-0.04, 0.5),
                vec2(0.87, -0.5),
                vec2(0.87, 0.5),
            ]
            .into_iter()
            .enumerate()
            {
                if (v.distance(centre) - 0.43).abs() < 0.035 {
                    rings[i] += 1;
                }
            }
        }
        assert_eq!(
            rings.into_iter().all(|n| n > 24),
            !destroyed,
            "missing or standing grain bins {rings:?}"
        );
        assert_eq!(g.fire.points.is_empty(), destroyed);
    }
}

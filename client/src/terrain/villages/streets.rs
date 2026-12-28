//! Small working streets, cul-de-sacs and public greens. Permanent paving
//! carries the broad shapes. Street furniture arrives with the nearby tile.
use super::*;

pub(super) struct Driveway {
    pub gate: Vec2,
    pub half: f32,
    pub paint: u32,
}

// Single cottages have a private path. The other residential plots share
// the last twelve metres between the front gardens and the kerb.
fn common_walk(block: &Block, lot: Vec2, u: f32) -> bool {
    block.kind == b'b'
        || (matches!(block.kind, b'c' | b'r')
            && lot.cmple(block.size * 0.5 - Vec2::splat(11. * u)).any())
}

fn flat_entry(block: &Block, scale: f32) -> f32 {
    let key = woods::pattern((block.centre * scale).round().as_ivec2());
    block.centre.x
        + (block.size.x * 0.5 - 12. / scale) * [-0.42, 0.14, 0.36, -0.21][key as usize % 4]
}

impl Board {
    // Each block supplies only its own half of a mouth, leaving the
    // centre stripe and the opposite verge untouched at a T-junction.
    pub(super) fn side_turns(&self, land: &mut Batch, block: &Block) {
        let u = self.scale.recip();
        let rural = matches!(block.kind, b'c' | b'r' | b'a' | b'v');
        let worn = if self.id == 3 {
            0xa2acad
        } else if rural {
            mix(self.paint.road, 0x907759, 0.51)
        } else {
            0x514d4e
        };
        for i in 0..4 {
            let a = block.edge[i];
            let b = block.edge[(i + 1) % 4];
            if self.map.paved(self.pos(a.midpoint(b))) {
                continue;
            }
            for (end, other, next) in [
                (a, b, block.edge[(i + 3) % 4]),
                (b, a, block.edge[(i + 2) % 4]),
            ] {
                if !self.map.paved(self.pos(end)) {
                    continue;
                }
                let along = (other - end).normalize();
                let across = (next - end).normalize();
                let at = |x: f32, y: f32| end + (along * x + across * y) * u;
                for ((lo, w), (hi, d)) in [((6., 9.6), (10.3, 5.3)), ((10.3, 5.3), (19., 4.1))] {
                    self.drape_surface(
                        [at(lo, 0.), at(lo, w), at(hi, d), at(hi, 0.)],
                        0.64,
                        |tri| {
                            let shade = tri.map(|v| {
                                let t = ((v.xz() - end).dot(along) / u - 6.) / 13.;
                                mix(0x44424a, worn, t.clamp(0., 1.))
                            });
                            land.colored_tri(tri[0], tri[1], tri[2], shade);
                        },
                    );
                }
                if self.id == 3 {
                    // The plough stops at the verge. Each half of the
                    // entrance carries one fading rut into the packed snow.
                    let noise = woods::pattern((at(18., 2.) * self.scale).round().as_ivec2());
                    let reach = 25. + 8. * woods::byte(noise, 1);
                    let rim = 1.45 + 0.45 * woods::byte(noise, 2);
                    self.drape_surface(
                        [
                            at(10.5, 0.95),
                            at(10.5, 2.3),
                            at(reach, rim + 0.23),
                            at(reach, rim - 0.23),
                        ],
                        0.68,
                        |tri| {
                            let shade = tri.map(|v| {
                                let t = ((v.xz() - end).dot(along) / u - 10.5) / (reach - 10.5);
                                mix(0x585960, worn, t.clamp(0., 1.))
                            });
                            land.colored_tri(tri[0], tri[1], tri[2], shade);
                        },
                    );
                }
            }
        }
    }

    // Only the surveyed through routes have sealed edges. Garden paths
    // wear a lighter track through the grass and freight yards leave grit
    // along their service roads. Both taper into the surface of the lot.
    pub(super) fn block_edge(
        &self,
        land: &mut Batch,
        [a, b, c, d]: [Vec2; 4],
        paint: u32,
        lawn: bool,
    ) {
        let sealed = self.map.paved(self.pos(a.midpoint(b)));
        let soil = [0x897453, 0x77655b, 0x8b5e46, 0x74818a, 0x988262][self.id];
        let lane = if sealed {
            0x48444b
        } else if lawn {
            mix(soil, paint, 0.42)
        } else {
            mix(0x414046, soil, 0.24)
        };
        let side = if lawn {
            mix(soil, paint, 0.62)
        } else {
            mix(soil, paint, 0.43)
        };
        let inward = -(b - a).normalize().perp();
        let start = land.points.len();
        let section = |t| {
            let p = a.lerp(b, t);
            let q = d.lerp(c, t);
            let noise = woods::pattern((p * self.scale).round().as_ivec2());
            let width = if sealed {
                0.69
            } else {
                0.29 + 0.28 * woods::byte(noise, 2)
            };
            [p, p.lerp(q, width), q]
        };
        let mut left = section(0.);
        for t in [0.21, 0.72, 1.] {
            let right = section(t);
            for i in 0..2 {
                let lo = left[i];
                let hi = left[i + 1];
                let far = right[i];
                let end = right[i + 1];
                let normal = inward / (hi - lo).dot(inward);
                self.drape_surface([lo, far, end, hi], 0.45, |tri| {
                    let shade = tri.map(|v| {
                        let p = v.xz();
                        let hash = woods::pattern((p * self.scale * 0.23).round().as_ivec2());
                        let wear = 0.82 + 0.38 * woods::byte(hash, 1);
                        let f = (p - lo).dot(normal).clamp(0., 1.);
                        if i == 0 {
                            tint(lane, wear)
                        } else {
                            mix(tint(side, wear), paint, f)
                        }
                    });
                    land.colored_tri(tri[0], tri[1], tri[2], shade);
                });
            }
            left = right;
        }
        land.gravel(start, self.id);
    }

    // The fronts all face south, including the inner rows. Keep the
    // common walks in the permanent mesh so the alleys survive zooming.
    pub(super) fn residential_walks(&self, land: &mut Batch, block: &Block, seed: usize) {
        let u = self.scale.recip();
        let half = block.size * 0.5 - Vec2::splat(12. * u);
        let [nw, sw, se, ne] = block.edge;
        let side = |a: Vec2, b: Vec2, z: f32| a.lerp(b, (z - a.y) / (b.y - a.y));
        let flats = block.kind == b'b';
        let ink = [0xac9471, 0xb8a37c, 0xb3977b, 0x6f8190, 0xc8b18a][self.id];
        let walk = tint(ink, 0.88 + 0.055 * (seed % 4) as f32);
        let mut first = true;
        block.plots(self.scale, seed, |p, lot, plot| {
            if !common_walk(block, lot, u) {
                return;
            }
            let front = p.y + lot.y * 0.5;
            let door = plot.centre + Vec2::Y * plot.footprint.y * 0.5;
            let gate = vec2(door.x, front);
            // A short landing for each stairwell meets the shared walk.
            let width = if flats {
                4.2 + (plot.variant % 3) as f32
            } else {
                3.2
            };
            self.slab_at(
                land,
                door.midpoint(gate),
                vec2(width * u, front - door.y),
                0.73,
                walk,
            );
            if p.x - lot.x * 0.5 > block.centre.x - half.x + u {
                return;
            }
            let road = |a: Vec2, b: Vec2| self.map.paved(self.pos(a.midpoint(b)));
            let west = road(nw, sw);
            let east = road(ne, se);
            if first && !west {
                // The west side of each block owns the continuous alley.
                let offset = Vec2::X * 6.8 * u;
                let a = side(nw, sw, nw.y + if road(nw, ne) { 6.25 * u } else { 0. });
                let b = side(nw, sw, sw.y - if road(sw, se) { 6.25 * u } else { 0. });
                self.drape(land, [a, b, b + offset, a + offset], 0.72, tint(walk, 0.71));
            }
            first = false;
            let w = if flats { 2.85 } else { 2.45 };
            let anchor = |a, b, sealed: bool, sign: f32, z| {
                side(a, b, z) + Vec2::X * sign * if sealed { 6.25 * u } else { 0. }
            };
            let [a, b] = [front - w * u, front + w * u];
            self.drape(
                land,
                [
                    anchor(nw, sw, west, 1., a),
                    anchor(nw, sw, west, 1., b),
                    anchor(ne, se, east, -1., b),
                    anchor(ne, se, east, -1., a),
                ],
                0.79,
                walk,
            );
            if front > block.centre.y + half.y - u {
                // One shared street entrance, offset from the centre
                // of the block, replaces the funnel at every gate.
                let x = if flats {
                    flat_entry(block, self.scale)
                } else {
                    gate.x
                };
                let street = sw.lerp(se, (x - sw.x) / (se.x - sw.x));
                let depth = street.y - front - if road(sw, se) { 6.25 * u } else { 0. };
                let shift = if !flats {
                    0.
                } else if seed.is_multiple_of(2) {
                    2.4
                } else {
                    -2.4
                };
                let start = vec2(x, front);
                let end = start + vec2(shift * u, depth);
                let span = Vec2::X * if flats { 3.3 * u } else { 2.25 * u };
                self.drape(
                    land,
                    [start - span, end - span, end + span, start + span],
                    0.77,
                    tint(walk, 0.9),
                );
            }
        });
    }

    // Plots stop twelve metres short of the shared block outline. A
    // dropped kerb joins the last row to the street even on a skew lot.
    pub(super) fn cross_verge(
        &self,
        land: &mut Batch,
        block: &Block,
        p: Vec2,
        lot: Vec2,
        plot: Plot,
        driveway: Option<Driveway>,
    ) {
        let u = self.scale.recip();
        let freight = matches!(plot.kind, b'f' | b'w' | b't');
        let shop = matches!(plot.kind, b'm' | b'o');
        let rotated = (shop || freight) && plot.footprint.y > plot.footprint.x;
        let out = if rotated { Vec2::X } else { Vec2::Y };
        let across = -out.perp();
        let edge = p + lot * out * 0.5;
        let setback = (block.centre + block.size * 0.5 - edge).dot(out);
        if setback > 12.1 * u || !(freight || shop || matches!(plot.kind, b'c' | b'b')) {
            return;
        }
        let [a, b] = if rotated {
            [block.edge[2], block.edge[3]]
        } else {
            [block.edge[1], block.edge[2]]
        };
        let along = (b - a) / (b - a).dot(across);
        let street = |v: Vec2| a + along * (v - a).dot(across);
        let gate = edge + across * (plot.centre - p).dot(across);
        let (half, ink) = if freight {
            (8., mix(0x38393e, self.paint.road, 0.12))
        } else if shop {
            (4.5, 0xb29e85)
        } else if self.id == 3 && plot.kind == b'c' && !(plot.variant / 7).is_multiple_of(2) {
            (3.7, 0x697785)
        } else {
            (2.1, 0x968979)
        };
        let common_walk = common_walk(block, lot, u);
        let entry = (!common_walk).then_some(Driveway {
            gate,
            half,
            paint: ink,
        });
        // Stagger the delivery boxes along the inner edge of the footway.
        // Leave space at the gate and stay on the side away from the drive.
        let hand = if let Some(drive) = &driveway {
            (gate - drive.gate).dot(across).signum()
        } else if plot.variant.is_multiple_of(2) {
            -1.
        } else {
            1.
        };
        let seed = woods::pattern((p * self.scale).round().as_ivec2());
        let offset = if freight { 12. } else { half + 4. };
        if !seed.is_multiple_of(4) && lot.min_element() > 36. * u {
            let q = gate
                + across * (hand * offset * u)
                + out * (if common_walk { 6. } else { 2.4 }) * u;
            if (q - p).dot(across).abs() + 4. * u < (lot * 0.5).dot(across.abs())
                && (plot.kind != b'b' || (q.x - flat_entry(block, self.scale)).abs() > 9. * u)
            {
                let paint = [0x76402e, 0x436361, 0x6b7262, 0x545866][(seed >> 7) as usize % 4];
                if freight || shop {
                    let base = point(q, self.surface(q));
                    land.block(
                        base + Vec3::Y * 1.8 * u,
                        point(across.abs() * 5.4 + out * 2.7, 2.8) * u,
                        paint,
                    );
                    land.block(
                        base + Vec3::Y * 3.31 * u,
                        point(across.abs() * 5.7 + out * 3., 0.47) * u,
                        tint(paint, 1.46),
                    );
                    for sign in [-1., 1.] {
                        land.block(
                            base + point(across * sign * 1.6, 2.1) * u,
                            point(across.abs() * 0.38 + out * 2.83, 2.5) * u,
                            IRON,
                        );
                    }
                } else {
                    let radius = (1.75 + 0.85 * woods::byte(seed, 0)) * u;
                    self.thicket(land, q, radius, seed);
                    if plot.kind == b'b' && seed.is_multiple_of(3) {
                        let end = q + across * hand * 4.6 * u;
                        if (end.x - p.x).abs() + 4. * u < lot.x * 0.5
                            && (end.x - flat_entry(block, self.scale)).abs() > 8. * u
                        {
                            self.thicket(land, end, radius * 0.79, seed.rotate_left(7));
                        }
                    }
                }
            }
        }
        for path in [entry, driveway].into_iter().flatten() {
            let centre = street(path.gate);
            let sealed = self.map.paved(self.pos(centre));
            let lip = centre - out * ((if sealed { 6.25 } else { 2.35 }) * u);
            let threshold = path.gate - out * (if path.half < 3. { 2. } else { 0.1 }) * u;
            let span = across * path.half * u;
            let flare = along * (path.half + if freight { 3.8 } else { 1.55 }) * u;
            let corners = [threshold - span, lip - flare, lip + flare, threshold + span];
            let start = land.points.len();
            self.drape_surface(corners, 0.98, |tri| {
                let shade = tri.map(|v| {
                    let t =
                        ((v.xz() - threshold).dot(out) / (lip - threshold).dot(out)).clamp(0., 1.);
                    mix(
                        path.paint,
                        if sealed { 0x44424a } else { 0x6a6359 },
                        t * t * 0.49,
                    )
                });
                land.colored_tri(tri[0], tri[1], tri[2], shade);
            });
            land.gravel(start, self.id);
            if freight || (path.half > 3. && !shop) {
                let offset = if freight { 2.7 } else { 1.3 };
                for side in [-1., 1.] {
                    let dx = side * offset;
                    self.drape(
                        land,
                        [
                            threshold + across * (dx - 0.44) * u,
                            lip + along * (dx - 0.49) * u,
                            lip + along * (dx + 0.49) * u,
                            threshold + across * (dx + 0.44) * u,
                        ],
                        1.09,
                        tint(path.paint, 0.77),
                    );
                }
            }
        }
    }
}

#[test]
fn permanent_walks_meet_all_gates_in_a_residential_row() {
    for (map, kind) in [(2, b'b'), (4, b'c')] {
        let board = Board::new(map);
        let mut checked = 0;
        for id in 0..board.map.buildings.len() {
            let layout = board.layout(id);
            let mut geometry = Geometry::default();
            for (i, block) in layout.blocks.iter().chain(&layout.suburbs).enumerate() {
                if block.kind != kind {
                    continue;
                }
                block.plots(board.scale, id * 41 + i, |p, lot, plot| {
                    if block.size.x * board.scale - 24. < lot.x * board.scale * 1.5 {
                        return;
                    }
                    if geometry.land.points.is_empty() {
                        board.district(&mut geometry, id, false, None);
                    }
                    let gate = vec2(plot.centre.x, p.y + lot.y * 0.5);
                    let connected = geometry.land.points.as_chunks::<3>().0.iter().any(|tri| {
                        let [a, b, c] = tri.map(Vec3::from);
                        let high = (a.y - board.surface(a.xz())) * board.scale;
                        (0.77..0.82).contains(&high)
                            && (b - a).xz().perp_dot((c - a).xz()).abs() > 1e-8
                            && [(a, b), (b, c), (c, a)]
                                .into_iter()
                                .all(|(l, r)| (r - l).xz().perp_dot(gate - l.xz()) <= 1e-8)
                    });
                    assert!(connected, "{} at {gate}", board.map.buildings[id].name);
                    checked += 1;
                });
                if checked > 2 {
                    break;
                }
            }
            if checked > 2 {
                break;
            }
        }
        assert!(checked > 2);
    }
}

#[test]
fn bleak_side_roads_tail_off_in_snow_beyond_the_pavement() {
    let board = Board::new(3);
    let mut count = 0;
    for id in 0..board.map.buildings.len() {
        for block in board.layout(id).blocks {
            let mut lane = Batch::default();
            board.side_turns(&mut lane, &block);
            if lane.points.is_empty() {
                continue;
            }
            count += 1;
            assert!(lane.points.iter().zip(&lane.colors).any(|(&v, shade)| {
                let q = Vec3::from(v).xz();
                shade[0] > 0.22
                    && block
                        .edge
                        .iter()
                        .all(|p| q.distance(*p) * board.scale > 21.)
            }));
        }
    }
    assert!(count > 0);
}

#[test]
fn town_junctions_leave_both_traffic_lanes_free_of_kerb_stones() {
    for map in 0..maps::COUNT {
        let board = Board::new(map);
        let u = board.scale.recip();
        for (id, streets) in board.map.town_streets.iter().enumerate() {
            let mut g = Geometry::default();
            board.district(&mut g, id, false, None);
            let along = (streets.cross[1] - streets.cross[0]).normalize();
            let junction = streets.avenue[3];
            for side in [-1., 1.] {
                for lane in [-3., 3.] {
                    let p = junction + (along * side * 7.2 + along.perp() * lane) * u;
                    let surface = g
                        .land
                        .points
                        .as_chunks::<3>()
                        .0
                        .iter()
                        .zip(g.land.colors.as_chunks::<3>().0)
                        .filter_map(|(tri, paint)| {
                            let [a, b, c] = tri.map(Vec3::from);
                            if !p.cmpge(a.min(b).min(c).xz()).all()
                                || !p.cmple(a.max(b).max(c).xz()).all()
                            {
                                return None;
                            }
                            let h = (a.y - board.surface(a.xz())) / u;
                            if !(0.46..0.71).contains(&h) {
                                return None;
                            }
                            [(a, b), (b, c), (c, a)]
                                .into_iter()
                                .all(|(l, r)| (r - l).xz().perp_dot(p - l.xz()) <= 1e-8)
                                .then_some((h, paint[0][0]))
                        })
                        .max_by(|a, b| a.0.total_cmp(&b.0));
                    assert!(
                        surface.is_some_and(|(_, red)| red < 0.1),
                        "{} at {p} has a blocked junction: {surface:?}",
                        board.map.buildings[id].name
                    );
                }
            }
        }
    }
}

#[test]
fn marlfield_side_lanes_open_through_the_avenue_kerbs() {
    let board = Board::new(0);
    let id = board
        .map
        .buildings
        .iter()
        .position(|b| b.name == "Marlfield")
        .unwrap();
    let mut g = Geometry::default();
    board.district(&mut g, id, false, None);
    let mut openings = 0;
    for block in board.layout(id).blocks {
        for i in 0..4 {
            let a = block.edge[i];
            let b = block.edge[(i + 1) % 4];
            let axis = (b - a).normalize();
            if board.map.paved(board.pos(a.midpoint(b))) {
                continue;
            }
            for (end, dir) in [(a, axis), (b, -axis)] {
                if !board.map.paved(board.pos(end)) {
                    continue;
                }
                let q = end + dir * (7.2 / board.scale) - axis.perp() * (1.6 / board.scale);
                let paved = g.land.points.as_chunks::<3>().0.iter().any(|tri| {
                    let [a, b, c] = tri.map(Vec3::from);
                    let h = (a.y - board.surface(a.xz())) * board.scale;
                    (0.60..0.70).contains(&h)
                        && [(a, b), (b, c), (c, a)]
                            .into_iter()
                            .all(|(l, r)| (r - l).xz().perp_dot(q - l.xz()) < 1e-7)
                });
                assert!(paved, "closed verge at {q}");
                openings += 1;
            }
        }
    }
    assert!(openings >= 4);
}

#[test]
fn unpaved_block_edges_blend_with_the_field_instead_of_drawing_another_street() {
    for id in 0..maps::COUNT {
        let board = Board::new(id);
        let mut checked = 0;
        for town in 0..board.map.buildings.len() {
            for block in board.layout(town).blocks {
                let mut land = Batch::default();
                board.paving(&mut land, block.edge, STONE, true);
                for i in 0..4 {
                    let a = block.edge[i];
                    let b = block.edge[(i + 1) % 4];
                    if board.map.paved(board.pos(a.midpoint(b))) {
                        continue;
                    }
                    let dir = (b - a).normalize();
                    let mut colours = Vec::new();
                    for (&point, shade) in land.points.iter().zip(&land.colors) {
                        let q = Vec3::from(point).xz();
                        if dir.perp_dot(q - a).abs() * board.scale > 0.02
                            || (q - a).dot(dir).min((b - q).dot(dir)) * board.scale < 1.
                        {
                            continue;
                        }
                        colours.push(shade[1]);
                    }
                    colours.sort_by(f32::total_cmp);
                    colours.dedup();
                    assert!(
                        colours.len() >= 2,
                        "flat perimeter on {} at {a}",
                        board.map.name
                    );
                    checked += 1;
                }
                if checked > 12 {
                    break;
                }
            }
            if checked > 12 {
                break;
            }
        }
        assert!(checked > 12);
    }
}

impl Board {
    // Short festoons share the wind of the nearby trees. The attached
    // edge has no bend weight, while each point moves with the gust.
    pub(super) fn bunting(&self, mesh: &mut Batch, centre: Vec2, along: Vec2, seed: usize) {
        let u = self.scale.recip();
        let ends = [-1., 1.].map(|sign| {
            let p = centre + along * sign;
            let base = point(p, self.surface(p));
            mesh.block(base + Vec3::Y * 4.3 * u, vec3(0.66, 10., 0.66) * u, IRON);
            base + Vec3::Y * 9. * u
        });
        let at = |t: f32| ends[0].lerp(ends[1], t) - Vec3::Y * (4. * t * (1. - t) * u);
        let dye = [0xbe5234, 0x377c85, 0xdf833a, 0xc34132, 0x8b3964][self.id];
        let n = (along.length() * self.scale / 2.7).clamp(2., 12.) as usize;
        let start = mesh.points.len();
        for i in 0..n {
            let left = at(i as f32 / n as f32);
            let right = at((i + 1) as f32 / n as f32);
            let tip = left.midpoint(right) + vec3(0.6, -3.2, 1.7) * u;
            let colour = [dye, 0xe4c27b, 0xebe4c8][(i + seed) % 3];
            mesh.tri(left, right, tip, colour);
            mesh.tri(right, left, tip, colour);
        }
        mesh.grass(start, 10. * u);
        mesh.root(start, centre);
    }

    pub(super) fn street_end(
        &self,
        geo: &mut Geometry,
        streets: &maps::TownStreets,
        p: Vec2,
        farm: bool,
    ) {
        let Some([a, b]) = streets.segments().find(|line| line.contains(&p)) else {
            return;
        };
        let u = self.scale.recip();
        let out = if a == p { a - b } else { b - a }.normalize() * u;
        let at = |x: f32, z: f32| p + out.perp() * x + out * z;
        let dye = [0xb49568, 0x857267, 0xb2774c, 0x8594a2, 0x988360][self.id];
        let works = farm || self.id == 2;
        let clear = |z: f32| {
            [-5., 0., 5.].into_iter().all(|x| {
                let q = at(x, z);
                self.shore(q) > 9. * u
                    && self.distance_to_road(q) > 20. * u
                    && self.map.structure_at(self.pos(q)).is_none()
            })
        };
        let reach = (1..=7).take_while(|n| clear(*n as f32 * 10.)).count() as f32 * 10.;
        if reach < 20. {
            return;
        }
        let end = reach.min(if works { 70. } else { 28. });
        self.drape(
            &mut geo.land,
            [at(-6., 6.), at(-4., end), at(4., end), at(6., 6.)],
            0.57,
            dye,
        );
        for side in [-1., 1.] {
            let x = side * 2.;
            self.drape(
                &mut geo.land,
                [
                    at(x - 0.7, 4.),
                    at(x - 0.6, end),
                    at(x + 0.6, end),
                    at(x + 0.7, 4.),
                ],
                0.65,
                tint(dye, 0.67),
            );
            let z = if works { 14. } else { end - 2. };
            let stake = at(4.6 * side, z);
            let base = point(stake, self.surface(stake));
            geo.land
                .block(base + Vec3::Y * 1.8 * u, vec3(1.2, 4.6, 1.2) * u, IRON);
            geo.land
                .block(base + Vec3::Y * 4. * u, vec3(1.4, 0.8, 1.4) * u, 0xe8bc71);
            if works {
                self.wall(&mut geo.land, at(5.4 * side, z), at(11. * side, z));
            }
        }
    }

    pub(super) fn green(&self, geo: &mut Geometry, p: Vec2, h: Vec2, seed: usize, detail: bool) {
        let u = self.scale.recip();
        let long = h.x > h.y;
        let align = |v: Vec2| if long { v } else { v.yx() };
        let span = align(h);
        let at = |x: f32, z: f32| p + align(span * vec2(x, z));
        let public = seed % 3 == 1;
        let key = woods::pattern((p * self.scale).round().as_ivec2()) as usize;
        let court = public && !key.is_multiple_of(3) && span.y > 23. * u;
        if !detail {
            let path = [0xad9777, 0xc39f79, 0xa58067, 0x515968, 0xbf9f73][self.id];
            if court {
                // The original survey leaves an elliptical clearing. Keep
                // corners inside the tree ring, even on the longest greens.
                self.slab_at(&mut geo.land, p, align(span * vec2(1.1, 0.76)), 0.62, path);
                let pitch = if self.id == 3 {
                    0x3c5b72
                } else if key.is_multiple_of(2) {
                    0x934838
                } else {
                    0x346257
                };
                self.slab_at(&mut geo.land, p, align(span * vec2(1., 0.66)), 0.66, pitch);
            }
            for sign in [-1., 1.] {
                // Long planted borders read at town zoom. Finer beds and
                // seats are separate below, between the avenue entrances.
                for k in [-1., 1.] {
                    let xy = at(0.58 * sign, 0.88 * k);
                    let ink = if self.id == 3 {
                        0x5d737a
                    } else {
                        self.paint.pine[key % 2]
                    };
                    self.slab_at(&mut geo.land, xy, align(span * vec2(0.58, 0.13)), 0.60, ink);
                }
            }
            return;
        }
        if court {
            let white = 0xeddcb9;
            let mut line =
                |x, z, extent| self.slab_at(&mut geo.land, at(x, z), align(extent), 0.85, white);
            for s in [-1., 1.] {
                line(s * 0.45, 0., vec2(u, span.y * 0.56));
                line(0., s * 0.28, vec2(span.x * 0.90, u));
                line(s * 0.30, 0., vec2(0.7 * u, span.y * 0.56));
            }
            line(0., 0., vec2(span.x * 0.60, 0.8 * u));
            let [a, b] = [-0.31, 0.31].map(|z| {
                let q = at(0., z);
                point(q, self.surface(q) + u)
            });
            geo.land
                .quad(a, b, b + Vec3::Y * 2. * u, a + Vec3::Y * 2. * u, IRON);
        }
        let tones = [
            [0xbc7950, 0xe7cc80],
            [0xd6a14b, 0xb84e56],
            [0xb07441, 0xd29040],
            [0xa5bcc8, 0x566872],
            [0xb95951, 0xe1a862],
        ][self.id];
        for side in [-1., 1.] {
            for i in 0..=2 {
                let q = at((i as f32 - 1.) * 0.28, side * 0.88);
                let base = point(q, self.surface(q));
                let shape = align(vec2((span.x * 0.2).min(9. * u), 2.6 * u));
                geo.land
                    .block(base + Vec3::Y * u, point(shape, 1.7 * u), STONE);
                geo.land.block(
                    base + Vec3::Y * 2. * u,
                    point(shape * 0.85, 0.7 * u),
                    tones[(key + i) % 2],
                );
            }
        }
    }
}

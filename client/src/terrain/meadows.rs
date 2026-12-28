//! Shallow grazing and tillage on open land. These only colour the soil.
//! Actual farm buildings and windbreaks come from the shared survey.
use super::*;
use woods::{byte, pattern};

type Parcel = [Vec2; 4];

// The same boundary serves both neighbours, even when the cut is oblique.
fn strips([a, b, c, d]: Parcel, n: i32, seed: u32, mut emit: impl FnMut(Parcel, u32)) {
    let mut edge = [a, b];
    for i in 1..=n {
        let key = pattern(ivec2(seed as i32, i));
        let cut = |j| (i as f32 + (byte(key, j) - 0.5) * 0.52) / n as f32;
        let next = if i == n {
            [d, c]
        } else {
            [a.lerp(d, cut(0)), b.lerp(c, cut(1))]
        };
        emit([edge[0], edge[1], next[1], next[0]], key);
        edge = next;
    }
}

// Roads, bluffs and woodland often cut just one corner. Fit smaller
// paddocks instead of leaving a whole empty field beside every bend.
fn fit_paddocks(plot: Parcel, seed: u32, mut plant: impl FnMut(Parcel, u32) -> bool) {
    if plant(plot, seed) {
        return;
    }
    strips(plot, 2, seed, |half, part| {
        if !plant(half, part) {
            let [a, b, c, d] = half;
            strips([b, c, d, a], 2, part, |quarter, k| {
                plant(quarter, k);
            });
        }
    });
}

#[derive(Clone, Copy)]
struct Meadow {
    plot: Parcel,
    paint: u32,
    seed: u32,
}

impl Board {
    // The streamed margins must follow the exact same plots as the
    // permanent field texture, regardless of camera position or zoom.
    fn paddocks(&self) -> &'static [Meadow] {
        use std::sync::OnceLock;
        static PLANS: [OnceLock<Vec<Meadow>>; maps::COUNT] =
            [const { OnceLock::new() }; maps::COUNT];
        PLANS[self.id].get_or_init(|| self.survey_paddocks())
    }

    pub(super) fn meadow_fences(&self, land: &mut Batch, tile: IVec2) {
        for &Meadow {
            plot: [a, b, c, d],
            seed,
            ..
        } in self.paddocks()
        {
            if byte(seed, 1) > 0.42 {
                continue;
            }
            let mid = a.midpoint(b);
            if (mid * 0.5).floor().as_ivec2() != tile {
                continue;
            }
            // Keep each end inside the owning tile's 0.4 unit load margin.
            let along = ((b - a) * 0.5).clamp_length_max(0.38);
            let width = (7.0 / (self.scale * a.distance(d).min(b.distance(c)))).min(0.12);
            let left = mid - along;
            let right = mid + along;
            let ends = [
                left + (d - a) * (0.5 * width),
                right + (c - b) * (0.5 * width),
            ];
            let gate = a.lerp(b, 0.164 + (seed % 8) as f32 * 0.084);
            self.fence(land, ends, Fence::SplitRail, seed, Some(gate));
        }
    }

    // Broken hedges on the sheltered side of a field. Short runs keep
    // sightlines open. Each section follows the terrain even on a slope.
    pub(super) fn field_margins(&self, land: &mut Batch) {
        let unit = water::METRES.recip();
        let colours = [0x44542e, 0x4c502a, 0x66502d, 0x76878a, 0x45532e];
        for &Meadow {
            plot: [a, b, c, d],
            seed,
            ..
        } in self.paddocks()
        {
            if byte(seed, 3) > 0.32 || a.distance(b) < 56. * unit {
                continue;
            }
            let shade = colours[self.id];
            let section = |i: i32| {
                let key = pattern(ivec2(seed as i32, i));
                let t = 0.08 + 0.084 * i as f32;
                let edge = a.lerp(b, t);
                let axis = (d.lerp(c, t) - edge).normalize_or_zero();
                let centre = edge + axis * (3.7 + byte(key, 0)) * unit;
                let offset = axis * (1.6 + byte(key, 1) * 1.35) * unit;
                let base = |p| point(p, self.surface(p) + 0.15 * unit);
                [
                    base(centre - offset),
                    base(centre) + Vec3::Y * (1. + 1.1 * byte(key, 2)) * unit,
                    base(centre + offset),
                ]
            };
            let mut row = section(0);
            let gate = 1 + (seed % 8) as i32;
            for i in 1..=10 {
                let next = section(i);
                if i != gate && i != gate + 1 {
                    for j in 0..2 {
                        let colour =
                            tint(shade, 0.86 + 0.22 * byte(pattern(ivec2(i, j as i32)), 1));
                        let mut face = [row[j], row[j + 1], next[j + 1], next[j]];
                        if (face[1] - face[0]).cross(face[2] - face[0]).y < 0. {
                            face.reverse();
                        }
                        let [a, b, c, d] = face;
                        land.quad(a, b, c, d, colour);
                    }
                }
                row = next;
            }
        }
    }

    pub(super) fn meadows(&self, land: &mut Batch) {
        for &Meadow { plot, seed, paint } in self.paddocks() {
            let start = land.points.len();
            // Dissolve the edges of isolated upland fragments into the
            // same rock and snow colours as their surrounding slopes.
            let mid = plot.into_iter().sum::<Vec2>() * 0.25;
            let rough = blend((self.surface(mid) - 1.55) / 2.1)
                .max(blend((self.gradient(mid).length() - 0.14) / 0.23));
            self.planted_surface(land, plot, 0.045, paint, rough);
            let offset = vec2(((seed >> 5) & 1) as f32, ((seed >> 6) & 1) as f32);
            // Alternate the headland, tramline direction and weathering
            // independently of crop choice. Keep the ditch at the plot edge.
            let reverse = bevy::math::BVec2::new(seed & 256 != 0, seed & 512 != 0);
            land.uv.extend(land.points[start..].iter().map(|&p| {
                let uv = coordinates(plot, Vec3::from(p).xz());
                let uv = if seed & 1024 == 0 {
                    uv
                } else {
                    vec2(uv.y, uv.x)
                };
                let uv = Vec2::select(reverse, Vec2::ONE - uv, uv);
                ((offset + uv.lerp(Vec2::splat(0.5), rough * 0.75)) * 0.5).to_array()
            }));
        }
    }

    // A parcel can straddle a crest. Carry the surrounding terrain's light
    // and normals through the field without changing its furrows or edges.
    pub(super) fn crop(&self, land: &mut Batch, plot: Parcel, lift: f32, paint: u32) {
        self.planted_surface(land, plot, lift, paint, 0.);
    }

    fn planted_surface(&self, land: &mut Batch, plot: Parcel, lift: f32, paint: u32, rough: f32) {
        let start = land.points.len();
        self.drape_surface(plot, lift, |vertices| {
            let colours = vertices.map(|v| {
                let ground = v - Vec3::Y * (lift / self.scale);
                let colour = self.hillshade(ground.xz(), ground.y, paint);
                if rough > 0. {
                    mix(colour, self.ground_shading(ground).0, rough)
                } else {
                    colour
                }
            });
            let normals = vertices.map(|v| {
                let slope = self.gradient(v.xz());
                vec3(-slope.x, 1., -slope.y).normalize()
            });
            land.shaded_tri(vertices, colours, normals);
        });
        land.crop(start);
    }

    fn survey_paddocks(&self) -> Vec<Meadow> {
        let mut plots = Vec::new();
        // Cool coastal pasture, industrial outskirts, dry stubble, frosted
        // paddocks, and the richer mixed cereal belt around the citadel.
        let (angle, palette) = match self.id {
            0 => (
                -0.27,
                [0x81924e, 0x626f39, 0x66854c, 0x8d9156, 0x574333, 0xad9052],
            ),
            1 => (
                0.12,
                [0x7f7552, 0x808356, 0x506445, 0x976f48, 0x584337, 0x998256],
            ),
            2 => (
                0.42,
                [0x93603b, 0x997042, 0x737045, 0xb88146, 0x673f32, 0xb49159],
            ),
            3 => (
                -0.16,
                [0x7d8e8d, 0xa7ada2, 0x687877, 0x849892, 0x716e66, 0x9a9a87],
            ),
            _ => (
                0.25,
                [0x82914c, 0x967e47, 0x54783b, 0xc6a657, 0x634532, 0xa48a50],
            ),
        };
        let rotation = Vec2::from_angle(angle);
        let salt = ivec2(151, -311) * (self.id as i32 + 1);
        // Offset the survey corners together along broad folds, then jitter
        // individual junctions. Adjacent groups share boundaries but divide
        // their land independently, including the direction of tillage.
        let corner = |cell: IVec2| {
            let key = pattern(cell + salt);
            let p = cell.as_vec2() * 3.8;
            let phase = self.id as f32 * 1.72;
            let warp = vec2((p.y * 0.17 + phase).sin(), (p.x * 0.13 - phase).cos());
            rotation.rotate(p + 2.4 * warp + (vec2(byte(key, 0), byte(key, 1)) - 0.5) * 1.1)
        };
        for y in -19..19 {
            for x in -19..19 {
                let cell = ivec2(x, y);
                let key = pattern(cell + salt * 2);
                let mut block =
                    [cell, cell + IVec2::Y, cell + IVec2::ONE, cell + IVec2::X].map(corner);
                if block[0].abs().max_element() > 57. {
                    continue;
                }
                block.rotate_left((key % 2) as usize);
                self.meadows_in_block(&mut plots, block, key, &palette);
            }
        }
        plots
    }

    fn meadows_in_block(&self, plots: &mut Vec<Meadow>, block: Parcel, key: u32, palette: &[u32]) {
        // Keep the much smaller surveyed farm plots, lanes and buildings
        // intact. Only compare each candidate to this block's neighbours.
        let bounds = estate::envelope(block.map(|p| p * self.scale));
        let reserved: Vec<_> = self
            .farm_reservations()
            .iter()
            .copied()
            .filter(|rect| rect.intersect(bounds).area() > 0.)
            .collect();
        let rows = 3 + ((key >> 8) % 3) as i32;
        strips(block, rows, key, |[a, b, c, d], band| {
            let columns = 3 + ((band >> 5) % 4) as i32;
            strips([b, c, d, a], columns, band, |mut plot, seed| {
                if byte(seed, 2) < 0.03 {
                    return;
                }
                plot.rotate_left((band % 2) as usize);
                // Neighbouring plots share a crop family and soil colour.
                let base = mix(
                    palette[seed as usize % palette.len()],
                    palette[band as usize % palette.len()],
                    0.55,
                );
                let shade = mix(base, self.paint.floor[0], 0.16 + 0.24 * byte(key, 3));
                fit_paddocks(plot, seed, |plot, k| {
                    self.plant(plots, plot, k, shade, &reserved)
                });
            });
        });
    }

    fn plant(
        &self,
        plots: &mut Vec<Meadow>,
        mut plot: Parcel,
        seed: u32,
        shade: u32,
        reserved: &[Rect],
    ) -> bool {
        let mid = (plot[0] + plot[1] + plot[2] + plot[3]) * 0.25;
        let slope = self.gradient(mid).length();
        if mid.abs().max_element() > 49.95
            || self.shore(mid) < 0.2
            || slope > 0.38
            || (self.id == 3 && self.surface(mid) >= 3.75)
            || self.map.cover(self.pos(mid)) > maps::WOODLAND_THRESHOLD
        {
            return false;
        }
        let gap = 0.012 + byte(seed, 0) * 0.016;
        plot = plot.map(|p| p.lerp(mid, gap));
        if !self.meadow_fits(plot, mid, reserved) {
            return false;
        }
        let paint = tint(shade, 0.95 + byte(seed, 3) * 0.11);
        plots.push(Meadow { plot, paint, seed });
        true
    }

    fn meadow_fits(&self, [a, b, c, d]: Parcel, mid: Vec2, reserved: &[Rect]) -> bool {
        let height = self.surface(mid);
        let bounds = estate::envelope([a, b, c, d].map(|p| p * self.scale));
        if reserved.iter().any(|r| r.intersect(bounds).area() > 0.)
            || self.district_near(bounds.center(), bounds.half_size().max_element())
            || self.map.park_at(self.pos(mid)).is_some()
            || [a, b, c, d, mid]
                .iter()
                .any(|&p| regions::prepared(self.id, p))
        {
            return false;
        }
        // Keep a continuous buffer beside steep faces, water and woodland.
        for i in 0..=4 {
            let t = i as f32 * 0.25;
            let (l, r) = (a.lerp(b, t), d.lerp(c, t));
            for j in 0..=4 {
                let p = l.lerp(r, j as f32 * 0.25);
                let metres = p * self.scale;
                if p.abs().max_element() > 49.9
                    || self.shore(p) < 0.2
                    || self.map.cover(metres.into()) > maps::WOODLAND_THRESHOLD
                    || (self.surface(p) - height).abs() > 0.165
                    || self.gradient(p).length_squared() > 0.38 * 0.38
                {
                    return false;
                }
            }
        }
        !self.map.field_crosses_route(bounds.min, bounds.max)
    }
}

// Invert the bilinear plot so the furrows and ditches reach the edge even
// where the draped polygon is cut into separate ground triangles.
fn coordinates([a, b, c, d]: Parcel, p: Vec2) -> Vec2 {
    let mut uv = Vec2::splat(0.5);
    for _ in 0..3 {
        let u = (d - a).lerp(c - b, uv.y);
        let v = (b - a).lerp(c - d, uv.x);
        let error = p - a.lerp(b, uv.y).lerp(d.lerp(c, uv.y), uv.x);
        uv += vec2(error.perp_dot(v), u.perp_dot(error)) / u.perp_dot(v);
    }
    uv.clamp(Vec2::ZERO, Vec2::ONE)
}

// Four field treatments share one mipmapped atlas. Put the dark ditch at
// the boundary so it survives the transition to the next parcel at a distance.
pub(super) fn texture() -> Image {
    use grain::pigment;
    grain::tile::<1024>(|p| {
        let local = (p * 2.).fract();
        let weather = pigment(p, 16, 16);
        let rough = pigment(p, 128, 128);
        let edge = local.min(1. - local).min_element();
        let u = local.x + weather * 0.009;
        let rows = if p.x < 0.5 {
            let pitch = if p.y < 0.5 { 36. } else { 20. };
            let r = (u * pitch).fract();
            let tramline = (u * 5.).fract();
            0.073 * (r * std::f32::consts::TAU).cos()
                - 0.12 * blend(1. - ((tramline - 0.5).abs() - 0.035).abs() * 55.)
        } else {
            let bands = if p.y < 0.5 { 32 } else { 8 };
            0.19 * pigment(p, bands, 4) + 0.11 * pigment(p, 64, 16)
        };
        let headland = 0.055 * blend(1. - (edge - 0.038).abs() * 86.);
        let ditch = blend(1. - edge * 44. + 0.6 * rough);
        0.75 + rows * blend(edge * 21.) + headland - 0.115 * ditch
            + 0.27 * weather
            + 0.19 * pigment(p, 64, 32)
            + 0.12 * rough
            + 0.05 * pigment(p, 512, 512)
    })
}

#[test]
fn field_shading_follows_the_relief_inside_a_single_plot() {
    use bevy::mesh::VertexAttributeValues;

    let mut fields = Batch::default();
    Board::new(0).meadows(&mut fields);
    let mesh = fields.mesh();
    let vertices = mesh
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap();
    let Some(VertexAttributeValues::Float32x4(colours)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR)
    else {
        panic!("Missing meadow colours")
    };
    // Each triangle belongs to a single crop. Changes in light within it
    // reveal the slope independently of the colours of adjacent crops.
    let mut slopes = 0;
    let mut shaded = 0;
    let (triangles, _) = vertices.as_chunks::<3>();
    let (colours, _) = colours.as_chunks::<3>();
    for (triangle, [first, second, third]) in triangles.iter().zip(colours) {
        let [a, b, c] = triangle.map(|v| v[1]);
        if a.max(b).max(c) - a.min(b).min(c) > 0.08 {
            slopes += 1;
            shaded += usize::from(first != second || first != third);
        }
    }
    assert!(
        slopes > 0 && shaded * 2 > slopes,
        "{shaded} of {slopes} sloping triangles show relief"
    );
}

#[test]
fn meadows_follow_open_land_without_blanketing_the_whole_map() {
    for id in 0..maps::COUNT {
        let b = Board::new(id);
        let mut mesh = Batch::default();
        b.meadows(&mut mesh);
        assert_eq!(mesh.points.len(), mesh.uv.len());
        assert!(mesh.uv.iter().flatten().all(|v| (0. ..=1.).contains(v)));
        let mut area = 0.;
        for &[a, b1, c] in mesh.points.as_chunks::<3>().0 {
            let [p, q, r] = [a, b1, c].map(|v| Vec3::from(v).xz());
            let mid = (p + q + r) / 3.;
            assert!(
                b.shore(mid) > 0. && b.map.cover(b.pos(mid)) < 0.24,
                "{} {mid}",
                b.map.name
            );
            assert!(
                !near_lane(b.map, mid * b.scale, false, 0.),
                "{} {mid}",
                b.map.name
            );
            assert!(!near_lane(b.map, mid * b.scale, true, 0.));
            area += (q - p).perp_dot(r - p).abs() * 0.5;
            for [x, y, z] in [a, b1, c] {
                let h = (y - b.surface(vec2(x, z))) * b.scale;
                assert!((0.0..0.1).contains(&h), "lift {h}");
            }
        }
        println!(
            "{}: {:.2}% meadow, {} triangles",
            b.map.name,
            area / 100.,
            mesh.points.len() / 3
        );
        assert!((1400.0..3300.).contains(&area));
        assert!(mesh.points.len() / 3 < 130_000);
    }
}

#[test]
fn grazing_and_tillage_extend_beyond_the_immediate_road_frontage() {
    for id in 0..maps::COUNT {
        let board = Board::new(id);
        let mut land = Batch::default();
        board.meadows(&mut land);
        let mut inland = [0.; 4];
        for &[a, b, c] in land.points.as_chunks::<3>().0 {
            let [a, b, c] = [a, b, c].map(|p| Vec3::from(p).xz());
            let p = (a + b + c) / 3.;
            if board.distance_to_road(p) > 2.
                && board.map.secondary_distance(board.pos(p)) > 2. * board.scale
            {
                let sector = usize::from(p.x > 0.) + 2 * usize::from(p.y > 0.);
                inland[sector] += 0.5 * (b - a).perp_dot(c - a).abs();
            }
        }
        println!("{}: inland area by quadrant {inland:?}", board.map.name);
        assert!(
            inland.into_iter().all(|area| area > 120.),
            "{} {inland:?}",
            board.map.name
        );
    }
}

#[test]
fn meadow_paint_leaves_the_surveyed_cropland_clear() {
    for id in 0..maps::COUNT {
        let b = Board::new(id);
        for field in b.paddocks() {
            let bounds = estate::envelope(field.plot.map(|p| p * b.scale));
            assert!(
                b.farm_reservations()
                    .iter()
                    .all(|r| r.intersect(bounds).area() == 0.),
                "{} overlaps {bounds:?}",
                b.map.name
            );
        }
    }
}

#[test]
fn rough_uplands_are_left_open_above_the_cultivated_valleys() {
    for id in 0..maps::COUNT {
        let b = Board::new(id);
        for field in b.paddocks() {
            let mid = field.plot.into_iter().sum::<Vec2>() * 0.25;
            assert!(
                field
                    .plot
                    .into_iter()
                    .chain([mid])
                    .all(|p| b.gradient(p).length() <= 0.38),
                "{} planted on steep rock at {mid}",
                b.map.name
            );
        }
    }
}

#[test]
fn fences_stay_in_the_streaming_margin_and_below_tree_height() {
    let b = Board::new(0);
    let mut count = 0;
    for x in -20..-16 {
        for y in -12..-9 {
            let tile = ivec2(x, y);
            let mut land = Batch::default();
            b.meadow_fences(&mut land, tile);
            count += land.points.len();
            for [x, y, z] in land.points {
                let p = vec2(x, z);
                assert!((p - (tile.as_vec2() * 2. + 1.)).abs().max_element() <= 1.4);
                assert!(((y - b.surface(p)) * b.scale - 1.7).abs() < 1.7);
            }
        }
    }
    assert!(count > 100);
}

#[test]
fn snowy_summits_have_no_artificial_meadows() {
    let b = Board::new(3);
    assert!(b.paddocks().iter().all(|field| {
        let p = field.plot.into_iter().sum::<Vec2>() * 0.25;
        b.surface(p) < 3.75
    }));
}

#[test]
fn field_margins_leave_roads_clear_without_suggesting_forest_cover() {
    for id in 0..maps::COUNT {
        let board = Board::new(id);
        let mut mesh = Batch::default();
        board.field_margins(&mut mesh);
        assert!(!mesh.points.is_empty());
        for [x, y, z] in mesh.points {
            let p = vec2(x, z);
            let h = (y - board.surface(p)) * water::METRES;
            assert!((0.0..2.5).contains(&h), "{id} {p}: {h}");
            assert!(board.shore(p) > 0.);
            assert!(!board.map.paved(board.pos(p)));
        }
    }
}

#[test]
fn working_meadows_have_low_broken_field_margins_up_close() {
    let mut b = Board::new(0);
    b.close_detail = true;
    let mut land = Batch::default();
    b.headlands(&mut land, ivec2(-23, -1));
    assert!(land.points.len() > 200);
    for v in land.points {
        let p = Vec3::from(v).xz();
        assert!(!b.map.paved(b.pos(p)));
    }
}

impl Board {
    /// The field survey is shared with the distant land colour. Follow its
    /// true boundaries, including the breaks through the hedge for machinery.
    pub(super) fn headlands(&self, mesh: &mut Batch, tile: IVec2) {
        let u = water::METRES.recip();
        let centre = tile.as_vec2() * 2. + 1.;
        let is_here = |p: Vec2| (p * 0.5).floor().as_ivec2() == tile;
        for &Meadow {
            plot: [a, b, c, d],
            seed,
            ..
        } in self.paddocks()
        {
            let mid = a.midpoint(b);
            if (mid - centre).abs().max_element() > 1.3 + a.distance(b) * 0.5 {
                continue;
            }
            let n = (a.distance(b) / (7. * u)).ceil() as i32;
            let gate = 0.164 + (seed % 8) as f32 * 0.084;
            let hedge = byte(seed, 3) <= 0.32 && a.distance(b) > 56. * u;
            for i in 0..n {
                let hash = pattern(ivec2(seed as i32, i + 316));
                let t = (i as f32 + 0.12 + 0.76 * byte(hash, 0)) / n as f32;
                let edge = a.lerp(b, t);
                if !is_here(edge) || (gate - t).abs() < 0.094 || !self.open_scrub_site(edge) {
                    continue;
                }
                let inward = (d.lerp(c, t) - edge).normalize_or_zero();
                let p = edge + inward * (2.5 + byte(hash, 1) * 3.) * u;
                if !self.open_scrub_site(p) || regions::prepared(self.id, p) {
                    continue;
                }
                if hedge || (hash % 6 == 1 && self.id != 2) {
                    self.thicket(mesh, p, (1.6 + 1.4 * byte(hash, 2)) * u, hash);
                    if hash % 7 == 1 {
                        let snow = self.id == 3;
                        self.plant_tree(
                            mesh,
                            p,
                            (6.5 + byte(hash, 2) * 5.) * u,
                            (2.5 + byte(hash, 0) * 1.7) * u,
                            [0x53723a, 0x6f7f44, 0x968145, 0x455566, 0x7f8939][self.id],
                            if snow {
                                Species::Fir
                            } else if self.id == 0 {
                                Species::Apple
                            } else {
                                Species::Birch
                            },
                        );
                    }
                }
                let blades = if self.close_detail { 9 } else { 2 };
                for blade in 0..blades {
                    let h = pattern(ivec2(hash as i32, blade));
                    let stem = p + vec2(byte(h, 1) - 0.5, byte(h, 2) - 0.5) * 8. * u;
                    self.sedge(mesh, stem, h);
                }
            }
            // Join the tractor ruts to a real opening rather than painting
            // parallel lines through the bushes.
            let p = a.lerp(b, gate);
            if !is_here(p)
                || !hedge
                || self.id == 3
                || !self.open_scrub_site(p)
                || regions::prepared(self.id, p)
            {
                continue;
            }
            // Follow the parcel's own rows, turning into the wider half.
            // Keep the cart and its bales on the outside of the turn.
            let far = d.lerp(c, gate);
            let inward = (far - p).normalize_or_zero();
            let hash = pattern(ivec2(seed as i32, 482));
            let depth = ((25. + 21. * byte(hash, 0)) * u / far.distance(p)).min(0.63);
            let row = |t: f32| a.lerp(b, t).lerp(d.lerp(c, t), depth);
            let hand = if gate < 0.5 { 1. } else { -1. };
            let run = (14. + 24. * byte(hash, 1)) * u / row(0.).distance(row(1.));
            let stop = row((gate + hand * run).clamp(0.14, 0.86));
            let bend = p.lerp(row(gate), 0.54 + 0.46 * byte(hash, 2));
            if [stop, bend]
                .into_iter()
                .any(|q| !self.open_scrub_site(q) || regions::prepared(self.id, q))
            {
                continue;
            }
            let heading = (stop - bend).normalize_or_zero();
            self.wheel_ruts(mesh, [p, bend, stop], 0x91784f);
            // Gate position already uses the low bits of the plot seed.
            // Draw equipment and harvest state independently of that cut.
            let work = pattern(ivec2(seed as i32, 653));
            let wagon_chance = match self.id {
                0 => 0.37,
                2 => 0.,
                _ => 0.21,
            };
            if byte(work, 0) < wagon_chance {
                self.hay_cart(mesh, stop, heading);
            }
            if self.id == 0 || self.id == 4 {
                // A gap in a hedge can have an old stone pier, a timber
                // gate or just a return rail on the latch side.
                let style = match (work >> 8) % 3 {
                    0 => Fence::SplitRail,
                    1 => Fence::Paddock,
                    _ => Fence::Braced,
                };
                for sign in [-1., 1.] {
                    let edge = inward.perp() * sign;
                    let post = p + (edge * 4.3 + inward * 1.8) * u;
                    let cap = point(post, self.surface(post));
                    if style == Fence::Braced {
                        mesh.taper(cap, 0.8 * u, 0.68 * u, 2.14 * u, 5, 0x978366);
                        mesh.taper(
                            cap + Vec3::Y * 2.14 * u,
                            0.87 * u,
                            0.4 * u,
                            0.53 * u,
                            5,
                            0xc8b28f,
                        );
                    } else if style == Fence::SplitRail && sign == hand {
                        // The open leaf folds against the field boundary.
                        let to = post + (edge * 1.2 + inward * 7.) * u;
                        if self.open_scrub_site(to) && !regions::prepared(self.id, to) {
                            self.fence(mesh, [post, to], Fence::Braced, work, None);
                        }
                        continue;
                    }
                    let reach = 6. + 7. * byte(hash, u32::from(sign > 0.));
                    let last = post + (edge * reach + inward * 1.4) * u;
                    if self.open_scrub_site(last) && !regions::prepared(self.id, last) {
                        self.fence(mesh, [post, last], style, seed, None);
                    }
                }
            }
            // Leave a cleared headland after collection. In the other
            // plots, alternate single rolls, paired stacks and bound straw.
            let harvest = (work >> 16) % 5;
            if harvest == 0 {
                continue;
            }
            let outside = heading.perp() * heading.perp_dot(inward).signum();
            for j in 0..2 + (hash % 5) {
                let key = pattern(ivec2(j as i32, seed as i32));
                let (spread, along) = match harvest {
                    1 => (3.7 * (j % 2) as f32, 4.1 * (j / 2) as f32),
                    2 => (byte(key, 2) * 4., j as f32 * 6.8),
                    3 => (0.2 * byte(key, 0), j as f32 * 5.1),
                    _ => (byte(key, 2) * 2.1, j as f32 * 3.8),
                };
                let bale = stop + (outside * (6. + spread) - heading * along) * u;
                let uv = coordinates([a, b, c, d], bale);
                if uv.min_element() < 0.06 || uv.max_element() > 0.94 {
                    break;
                }
                if !self.open_scrub_site(bale) || regions::prepared(self.id, bale) {
                    continue;
                }
                let base = point(bale, self.surface(bale));
                if harvest == 3 {
                    let axis = point(heading, 0.);
                    let centre = base * water::METRES + Vec3::Y * 1.07;
                    industry::beam(
                        mesh,
                        centre - axis * 1.96,
                        centre + axis * 1.96,
                        2.35,
                        2.23,
                        tint(0xbf934c, 0.85 + 0.24 * byte(key, 1)),
                    );
                    for tie in [-1., 1.] {
                        let p = centre + axis * tie;
                        industry::beam(mesh, p - axis * 0.1, p + axis * 0.1, 2.44, 2.32, 0x775b38);
                    }
                    continue;
                }
                mesh.taper(base, 1.5 * u, 1.48 * u, 2.46 * u, 9, 0xaf8247);
                mesh.taper(
                    base + Vec3::Y * 2.46 * u,
                    1.47 * u,
                    1.26 * u,
                    0.12 * u,
                    9,
                    tint(0xcbb071, 0.87 + byte(key, 0) * 0.22),
                );
                mesh.taper(
                    base + Vec3::Y * 1.15 * u,
                    1.51 * u,
                    1.51 * u,
                    0.14 * u,
                    9,
                    0x775b38,
                );
            }
        }
    }
}

impl Board {
    // Sample both tyre paths from one curved centre line. Use the tangent
    // at each control section so the ruts remain parallel through the turn.
    pub(super) fn wheel_ruts(&self, mesh: &mut Batch, [a, corner, b]: [Vec2; 3], earth: u32) {
        self.track_ruts(
            mesh,
            |t| {
                let m = a.lerp(corner, t);
                let n = corner.lerp(b, t);
                (m.lerp(n, t), n - m)
            },
            earth,
        );
    }

    pub(super) fn track_ruts(
        &self,
        mesh: &mut Batch,
        path: impl Fn(f32) -> (Vec2, Vec2),
        earth: u32,
    ) {
        let u = water::METRES.recip();
        let steps = (path(0.).0.distance(path(1.).0) / (4. * u))
            .ceil()
            .clamp(12., 24.) as i32;
        let section = |i: i32| {
            let t = i as f32 / steps as f32;
            let (p, tangent) = path(t);
            let cross = tangent.normalize_or_zero().perp() * u;
            let soil = self.rim_colour(p);
            let seed = pattern((p / u).round().as_ivec2());
            // Match the short track across the road shoulder at the mouth.
            // In the field the two tyres pick up different amounts of soil.
            let field = blend(t * 8.);
            [-1.55, 1.55].map(|d| {
                let key = pattern(ivec2(seed as i32, (d * 10.) as i32));
                let fade = blend((1. - t) * (3.5 + byte(key, 0) * 2.));
                let wear = 1. - field * 0.8 * blend((byte(key, 1) - 0.65) * 3.);
                let width = (0.38 + field * (byte(key, 2) - 0.48) * 0.29)
                    * (0.3 + 0.7 * wear)
                    * (0.34 + 0.66 * fade);
                let axis = d + field * (byte(key, 3) - 0.5) * 0.23;
                let outer = width + 0.03 + field * (0.19 + 0.21 * byte(seed, 2));
                let lane = tint(earth, 0.78 + 0.2 * byte(seed, 1));
                let core = mix(soil, mix(earth, lane, field), wear * fade);
                let edge = mix(soil, core, 1. - field);
                let at = |x, c| (p + cross * (axis + x), c);
                [
                    at(-outer, edge),
                    at(-width * 0.63, tint(core, 1. - 0.1 * fade * field)),
                    at(width * 0.59, core),
                    at(outer, edge),
                ]
            })
        };
        let start = mesh.points.len();
        let mut prev = section(0);
        for i in 1..=steps {
            let curr = section(i);
            for (a, b) in prev.into_iter().zip(curr) {
                for j in 0..3 {
                    let (l, c) = a[j];
                    let (r, d) = a[j + 1];
                    let (x, e) = b[j];
                    let (y, f) = b[j + 1];
                    // Keep the cross-track gradient continuous where the
                    // ground clips a strip at a fold in the terrain.
                    let axis = (x + y - l - r) * 0.5;
                    self.drape_surface([l, r, y, x], 0.174, |tri| {
                        let paint = tri.map(|v| {
                            let p = v.xz();
                            let t = ((p - l).dot(axis) / axis.length_squared().max(1e-10))
                                .clamp(0., 1.);
                            let left = l.lerp(x, t);
                            let across = r.lerp(y, t) - left;
                            let s = ((p - left).dot(across) / across.length_squared().max(1e-10))
                                .clamp(0., 1.);
                            mix(mix(c, e, t), mix(d, f, t), s)
                        });
                        let [a, b, c] = tri;
                        mesh.colored_tri(a, b, c, paint);
                    });
                }
            }
            prev = curr;
        }
        mesh.pasture(start);
    }

    pub(super) fn hay_cart(&self, mesh: &mut Batch, at: Vec2, dir: Vec2) {
        let u = water::METRES.recip();
        let base = point(at, self.surface(at));
        let x = point(dir, 0.) * u;
        let z = point(dir.perp(), 0.) * u;
        let y = Vec3::Y * u;
        let mut plank = |p: Vec3, size: Vec3, ink| {
            let [l, h, w] = (size * 0.5).to_array();
            let corners = [-x * l - z * w, -x * l + z * w, x * l + z * w, x * l - z * w];
            let top = corners.map(|v| p + v + y * h);
            mesh.quad(top[0], top[1], top[2], top[3], ink);
            for i in 0..4 {
                let a = top[i];
                let b = top[(i + 1) % 4];
                mesh.quad(b, a, a - y * 2. * h, b - y * 2. * h, tint(ink, 0.81));
            }
        };
        let key = pattern((at * water::METRES).round().as_ivec2());
        let paint = [0x996437, 0x8d4532, 0x506751, 0x546268][(key % 4) as usize];
        plank(base + y * 1.1, vec3(8.2, 0.5, 3.8), tint(paint, 0.77));
        for d in [-1., 1.] {
            for e in [-1., 1.] {
                plank(
                    base + y * 0.64 + z * d * 1.67 + x * e * 2.64,
                    vec3(1.31, 1.26, 0.58),
                    0x3d372c,
                );
            }
            plank(base + y * 2.0 + z * d * 1.74, vec3(8.2, 1.4, 0.25), paint);
        }
        let loads = (key >> 10) % 5;
        if loads < 3 {
            // Slats are visible on the bare part of the deck.
            for i in 0..9 {
                plank(
                    base + y * 1.37 + x * ((i as f32 - 4.) * 0.88),
                    vec3(0.8, 0.08, 3.2),
                    tint(0xa87e51, 0.86 + 0.04 * (i % 4) as f32),
                );
            }
        }
        let height = if loads == 1 { 1.72 } else { 2.13 };
        for i in 0..loads.min(3) {
            let centre = base + x * ((1. - i as f32) * 2.52);
            plank(
                centre + y * (1.35 + height * 0.5),
                vec3(2.45, height, 3.),
                tint(0xd8ac55, 0.81 + 0.2 * byte(key, i)),
            );
            plank(centre + y * (1.39 + height), vec3(0.23, 0.08, 3.), 0x8a6434);
        }
    }
}

#[test]
fn farm_ruts_grade_into_the_grass_without_losing_the_gate_contact() {
    let board = Board::new(0);
    let u = water::METRES.recip();
    let a = vec2(-24.31, 17.12);
    let mut land = Batch::default();
    board.track_ruts(
        &mut land,
        |t| (a + Vec2::X * (64. * t * u), Vec2::X),
        0xab8045,
    );
    let position = |v: [f32; 3]| (Vec3::from(v).xz() - a) / u;
    for sign in [-1., 1.] {
        let reaches = |distance: f32| {
            land.points
                .iter()
                .copied()
                .map(position)
                .any(|p| (p.x - distance).abs() < 0.01 && p.y * sign > 0.5)
        };
        assert!(reaches(0.) && reaches(64.));
    }
    assert!(
        land.colors
            .as_chunks::<3>()
            .0
            .iter()
            .filter(|tri| tri[0] != tri[1] || tri[1] != tri[2])
            .count()
            > 40,
        "flat painted strips"
    );
    for &[x, y, z] in &land.points {
        let lift = (y - board.surface(vec2(x, z))) * board.scale;
        assert!((0.16..0.19).contains(&lift));
    }
}

#[test]
fn wagons_on_different_drives_show_partial_loads_and_empty_decks() {
    let board = Board::new(0);
    let mut heights = std::collections::BTreeSet::new();
    for i in 1..=48 {
        let at = vec2(i as f32 - 24., 5.4);
        let mut mesh = Batch::default();
        board.hay_cart(&mut mesh, at, Vec2::X);
        let mut height = 0.0_f32;
        for [x, y, z] in mesh.points {
            let delta = (vec2(x, z) - at).abs() * water::METRES;
            assert!(delta.x < 4.2 && delta.y < 2.);
            height = height.max((y - board.surface(at)) * water::METRES);
        }
        heights.insert((height * 10.).round() as u32);
    }
    assert!(
        heights.len() >= 3 && heights.first().unwrap() < &30,
        "{heights:?}"
    );
}

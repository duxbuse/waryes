//! Roadside scenery. One plan supplies both the continuous large-scale verge
//! and its small streamed fixtures. Distances here are playable metres.
mod farms;
mod power;

use super::*;
use std::sync::OnceLock;
use water::METRES;
use woods::{byte, pattern};

const U: f32 = 1. / METRES;
const IRON: u32 = 0x46444a;
const TIMBER: u32 = 0x795334;

#[derive(Clone, Copy)]
struct Verge {
    centre: Vec2,
    along: Vec2,
    out: Vec2,
    half: f32,
    key: u32,
    role: Role,
    frontage: u32,
    neighbours: [Option<Role>; 2],
}

#[derive(Clone, Copy, PartialEq)]
enum Role {
    Cable,
    Hedge,
    Layby,
    Pasture,
    Pump,
    Cutting,
}

pub(in crate::terrain) struct Mill {
    pivot: Vec3,
    angle: f32,
}

impl Mill {
    pub(in crate::terrain) fn pose(&self, t: f32) -> Transform {
        let phase = self.pivot.x + t * 0.9;
        Transform::from_translation(self.pivot)
            .with_rotation(
                Quat::from_rotation_y(self.angle)
                    * Quat::from_rotation_z(t * 1.56 + phase.sin() * 0.31 + self.pivot.z),
            )
            .with_scale(Vec3::splat(U))
    }
}

impl Board {
    fn roadside_plan(&self) -> &'static [Vec<Verge>] {
        static PLANS: [OnceLock<Vec<Vec<Verge>>>; maps::COUNT] =
            [const { OnceLock::new() }; maps::COUNT];
        PLANS[self.id].get_or_init(|| {
            let mut tiles = vec![Vec::<Verge>::new(); 2500];
            let scale = METRES / self.scale;
            for (local, lines) in [(false, &self.map.roads), (true, &self.map.secondary_roads)] {
                for &line in lines {
                    let [a, b] = line.map(|p| Vec2::from(p) * scale);
                    let axis = (b - a).normalize_or_zero();
                    let edge = if local {
                        LOCAL_PAVEMENT * scale * 0.5
                    } else {
                        PAVEMENT * 0.5
                    };
                    let seed =
                        pattern((a + b * 0.3).round().as_ivec2() + IVec2::splat(self.id as i32));
                    let length = a.distance(b);
                    if length < 63. {
                        continue;
                    }
                    let spans = (length / (88. + 37. * byte(seed, 1))).ceil() as i32;
                    let half = length * 0.5 / spans as f32;
                    // Link only contiguous spans of this road. A rejected
                    // section breaks the power line and both bank crests.
                    let mut previous: [Option<(usize, usize)>; 2] = [None; 2];
                    for i in 0..spans {
                        let mid = a.lerp(b, (i as f32 + 0.5) / spans as f32);
                        for (side, last) in [-1., 1.].into_iter().zip(&mut previous) {
                            let out = axis.perp() * side;
                            let centre = mid + out * edge;
                            let key = pattern(ivec2(seed as i32, (i + 1) * side as i32));
                            let p = centre + out * 11.;
                            let flat = self.gradient(p * U).length() < 0.145;
                            // Carry one utility line along a run instead of
                            // starting a new random alignment at each post.
                            let cable = (!seed.is_multiple_of(3) || !local)
                                && (side > 0.) == (seed & 2 == 0);
                            let role = if cable {
                                Role::Cable
                            } else if self.id == 3 || !flat {
                                Role::Cutting
                            } else if key.is_multiple_of(21) {
                                Role::Pump
                            } else if key % 9 < 2 {
                                Role::Layby
                            } else if key % 5 < 2 {
                                Role::Hedge
                            } else {
                                Role::Pasture
                            };
                            let mut v = Verge {
                                centre,
                                along: axis,
                                out,
                                half,
                                key,
                                role,
                                // Vary adjacent plots even if their random keys agree.
                                frontage: seed.wrapping_add(i as u32 + u32::from(side > 0.)) % 4,
                                neighbours: [None; 2],
                            };
                            if !v.clear(self) {
                                *last = None;
                                continue;
                            }
                            let tile = (centre * (U * 0.5)).floor().as_ivec2();
                            let tile = (tile.x + 25 + (tile.y + 25) * 50) as usize;
                            if let Some((t, index)) = *last {
                                let prior = &mut tiles[t][index];
                                prior.neighbours[1] = Some(role);
                                v.neighbours[0] = Some(prior.role);
                            }
                            *last = Some((tile, tiles[tile].len()));
                            tiles[tile].push(v);
                        }
                    }
                }
            }
            tiles
        })
    }

    pub(in crate::terrain) fn verges(&self, geo: &mut Geometry) {
        for v in self.roadside_plan().iter().flatten() {
            v.draw(self, geo);
        }
    }

    pub(in crate::terrain) fn roadside_details(&self, geo: &mut Geometry, tile: IVec2) {
        if tile.min_element() < -25 || tile.max_element() >= 25 {
            return;
        }
        for v in &self.roadside_plan()[(tile.x + 25 + (tile.y + 25) * 50) as usize] {
            v.field_edge(self, &mut geo.land);
            v.detail(self, geo);
        }
    }
}

impl Verge {
    fn at(&self, x: f32, z: f32) -> Vec2 {
        (self.centre + self.along * x + self.out * z) * U
    }

    fn clear(&self, b: &Board) -> bool {
        for x in [-self.half * 0.77, 0., self.half * 0.77] {
            let p = self.at(x, 11.);
            let world = p * b.scale;
            if p.abs().max_element() > 49.54
                || b.shore(p) < 0.17
                || regions::prepared(b.id, p)
                || b.district_near(world, 10.)
                || b.rail_intersects(Rect::from_center_size(world, Vec2::ZERO), 13.)
                || near_lane(b.map, world, true, 13.)
                || near_lane(b.map, world, false, 13.)
                || b.map.structure_at(world.into()).is_some()
                || b.map
                    .entries
                    .iter()
                    .flatten()
                    .any(|&g| (world - Vec2::from(g)).abs().max_element() < 530.)
            {
                return false;
            }
        }
        true
    }

    // The permanent bank, the fence opening and the streamed tracks
    // share a survey point. Leave at least one full bay to either side.
    fn gate(&self) -> f32 {
        if self.role != Role::Pasture {
            return 0.;
        }
        let shift = [-0.29, 0.03, 0.29, -0.06][self.frontage as usize];
        self.half * (shift + (byte(self.key, 1) - 0.5) * 0.18)
    }

    fn draw(&self, b: &Board, geo: &mut Geometry) {
        let land = &mut geo.land;
        let half = self.half;
        let snow = b.id == 3;
        let bank = [0x566036, 0x786e50, 0x875a3a, 0xb2bcc1, 0x7e773e][b.id];
        let grit = [0xa59974, 0x93826f, 0xad7953, 0x7b7f83, 0xa28d6a][b.id];
        let dirt = tint(grit, 0.91 + byte(self.key, 2) * 0.17);
        let base = |x, z, h| {
            let p = self.at(x, z);
            point(p, b.surface(p) + h * U)
        };
        let shaded = tint(bank, 0.73 + byte(self.key, 1) * 0.27);
        let teeth = self.role == Role::Hedge && !matches!(b.id, maps::airfield::BOARD | 2);
        let turnout = matches!(self.role, Role::Layby | Role::Pump);
        let gap = match self.role {
            Role::Layby | Role::Pump => 19. + half * 0.125,
            Role::Pasture => 3. + byte(self.key, 2) * 4. + half * 0.125,
            _ => 0.,
        };
        // Grade a continuous ditch, thinning out at accesses and merges.
        // Sharing the cross sections keeps both the colour and the slope
        // continuous along the shoulder, even on the steeper winter roads.
        let pieces = std::array::from_fn::<_, 8, _>(|i| {
            let mid = ((i as f32 + 0.5) * 0.25 - 1.) * half;
            (mid - self.gate()).abs() >= gap
                && [-0.125, 0., 0.125].into_iter().all(|delta| {
                    let p = self.at(mid + half * delta, if teeth { 10. } else { 5. }) * b.scale;
                    let margin = 4.35 * U * b.scale;
                    !near_lane(b.map, p, true, margin) && !near_lane(b.map, p, false, margin)
                })
        });
        let section = |k: usize| {
            let x = (k as f32 * 0.25 - 1.) * half;
            let hash = pattern(ivec2(self.key as i32, k as i32));
            let peak = byte(hash, 1);
            let height = if snow {
                0.6 + peak * 1.65
            } else if teeth {
                1.9 + peak * 1.8
            } else {
                0.25 + peak * 0.52
            };
            // Both spans use the same full-width section at a join.
            // Fade height and pigment into the soil at a cut, without
            // pinching the mesh into two opposing triangles.
            let joint = k == 0 || k == 8;
            let cut = match k {
                0 => self.neighbours[0].is_none(),
                8 => self.neighbours[1].is_none(),
                _ => !pieces[k - 1] || !pieces[k],
            };
            let span = if cut {
                0.
            } else if joint {
                0.36
            } else {
                1.
            };
            let z = if teeth && !joint { 8. } else { 3.8 };
            let crest = if joint { 4.7 } else { z + 1.8 * byte(hash, 2) };
            let toe = if joint {
                8.95
            } else {
                crest + 2.4 + 3.65 * byte(hash, 3)
            };
            let soil = b.rim_colour(self.at(x, toe));
            let tone = if teeth {
                mix(b.paint.pine[0], bank, 0.5)
            } else {
                shaded
            };
            let accent = if b.id == 2 {
                mix(soil, tone, 0.26 + 0.22 * peak)
            } else if joint {
                bank
            } else {
                tint(tone, 0.94 + 0.25 * peak)
            };
            let height = if joint { 0.5 } else { height };
            let dirt = if joint { grit } else { dirt };
            // Blend the lighting at the brow and toes as well as the
            // pigments. Adjacent triangles share each section's normals.
            let grade = b.gradient(self.at(x, crest));
            let up = vec3(-grade.x, 1., -grade.y);
            let slope = point(self.out, 0.) * (height * span * 0.14);
            let lay = |d, h, c, normal: Vec3| {
                let p = base(x, d, h);
                (
                    p,
                    mix(soil, c, span),
                    normal.normalize(),
                    if d == toe { 0. } else { 1. },
                )
            };
            [
                lay(
                    if teeth { z - 2.1 } else { 0.15 },
                    0.08,
                    mix(soil, dirt, if b.id == 2 { 0.48 } else { 0.29 }),
                    up - slope,
                ),
                lay(crest, 0.08 + height * span, accent, up),
                lay(toe, 0.04, soil, up),
            ]
        };
        let bank_start = land.points.len();
        let mut s = section(0);
        for (i, &active) in pieces.iter().enumerate() {
            let t = section(i + 1);
            if active {
                for j in 0..2 {
                    let mut face = [s[j], t[j], t[j + 1], s[j + 1]];
                    if (face[1].0 - face[0].0).cross(face[2].0 - face[0].0).y < 0. {
                        face.reverse()
                    }
                    let [
                        (a, ca, na, wa),
                        (b, cb, nb, wb),
                        (c, cc, nc, wc),
                        (d, cd, nd, wd),
                    ] = face;
                    land.shaded_tri_alpha([a, b, c], [ca, cb, cc], [na, nb, nc], [wa, wb, wc]);
                    land.shaded_tri_alpha([a, c, d], [ca, cc, cd], [na, nc, nd], [wa, wc, wd]);
                }
            }
            s = t;
        }
        // Cut snowbanks and mineral faces use a broken outer margin.
        // Preserve the grass texture on the cultivated roadside strips.
        if (b.id == 2 || snow && matches!(self.role, Role::Cutting | Role::Cable))
            && bank_start < land.points.len()
        {
            land.gravel(bank_start, b.id);
        } else {
            land.pasture(bank_start);
        }
        // Wheel-worn lay-bys flare at the road, then wrap around the
        // shelter. The outer strip fades into the colour of the local soil.
        if turnout {
            let wear = if self.role == Role::Pump { 0.37 } else { 0.68 };
            self.apron(
                b,
                land,
                0.,
                dirt,
                &[
                    (0., 21., 0.84),
                    (5., 17.8, wear),
                    (15., 17.3, wear),
                    (18.3, 15.2, 0.34),
                    (20., 10., 0.),
                ],
            );
            if self.role == Role::Pump {
                self.wind_pump(b, geo);
            }
        }
    }

    // A shoulder crossing has a compacted centre and loose edges. Give
    // each its own vertices even in the middle of a large terrain triangle.
    // Each section describes distance, half width and exposed soil fraction.
    fn apron(
        &self,
        b: &Board,
        land: &mut Batch,
        centre: f32,
        dirt: u32,
        profile: &[(f32, f32, f32)],
    ) {
        let start = land.points.len();
        let soil = b.rim_colour(self.at(centre, 10.));
        for &[(z, w, first), (end, width, last)] in profile.array_windows() {
            for &[l, r] in [-1., -0.55, 0.55, 1.].array_windows() {
                let outline = [
                    self.at(centre + l * w, z),
                    self.at(centre + r * w, z),
                    self.at(centre + r * width, end),
                    self.at(centre + l * width, end),
                ];
                b.drape_surface(outline, 0.153, |tri| {
                    let shades = tri.map(|v| {
                        let d = v.xz() * METRES - self.centre;
                        let t = ((d.dot(self.out) - z) / (end - z)).clamp(0., 1.);
                        let x = (d.dot(self.along) - centre).abs() / (w + (width - w) * t);
                        mix(
                            soil,
                            dirt,
                            blend((1. - x) / 0.45) * (first + (last - first) * t),
                        )
                    });
                    let [p, q, r] = tri;
                    land.colored_tri(p, q, r, shades);
                });
            }
        }
        land.pasture(start);
    }

    fn wind_pump(&self, b: &Board, geo: &mut Geometry) {
        let p = self.at(0., 12.);
        let base = point(p, b.surface(p));
        let steel = 0x676667;
        let pivot = base + Vec3::Y * 21. * U;
        let mut fan = Batch::default();
        for i in 0..10 {
            let ray = Vec2::from_angle(std::f32::consts::TAU * i as f32 / 10.);
            let edge = ray.perp();
            let blade = |r: f32, f: f32, h: f32| (ray * r + edge * f).extend(h);
            fan.quad(
                blade(1., -0.2, 0.),
                blade(8., -1.7, 0.5),
                blade(8., 1.25, 0.),
                blade(1., 0.1, -0.25),
                if i % 5 == 0 { 0xb9502d } else { 0xf0dfbd },
            );
        }
        fan.block(Vec3::ZERO, Vec3::splat(1.9), IRON);
        geo.land
            .taper(base - Vec3::Y * U, 2.7 * U, 0.65 * U, 22. * U, 5, steel);
        geo.land.taper(
            base + Vec3::X * 7. * U,
            3.8 * U,
            3.8 * U,
            2.3 * U,
            9,
            0x907e69,
        );
        geo.land.taper(
            base + vec3(7., 2.3, 0.) * U,
            3.35 * U,
            3.35 * U,
            0.13 * U,
            9,
            0x425b63,
        );
        geo.moving.push((
            fan,
            Motion::Mill(Mill {
                pivot: pivot + Vec3::Z * 1.75 * U,
                angle: 0.38,
            }),
        ));
    }
}

impl Verge {
    fn detail(&self, b: &Board, geo: &mut Geometry) {
        let half = self.half;
        let at = |x, z, h| {
            let p = self.at(x, z);
            point(p, b.surface(p) + h * U)
        };
        let snow = b.id == 3;
        // Wind catches small bunches of grass on the outer lip. Restrict
        // these to streamed cells so no extra blades reach the overview.
        if !snow {
            for i in 0..9 {
                let hash = pattern(ivec2(self.key as i32, i + 200));
                let x = (byte(hash, 0) - 0.5) * half * 1.75;
                if (x - self.gate()).abs() < 7.
                    || matches!(self.role, Role::Pump | Role::Layby) && x.abs() < 20.
                {
                    continue;
                }
                let p = self.at(x, 10. + byte(hash, 1) * 4.);
                let q = p * b.scale;
                if !near_lane(b.map, q, true, 3.) && !near_lane(b.map, q, false, 3.) {
                    b.sedge(&mut geo.land, p, hash);
                }
            }
        }
        let mark = if snow { 0xea6d26 } else { 0xe6dfc1 };
        let mesh = &mut geo.land;
        // Bleak Sound has tall orange depth gauges along the ploughed edge.
        let post = at(half * 0.69, 1.95, 0.);
        let high = if snow { 3.4 } else { 1.45 };
        mesh.taper(post, 0.19 * U, 0.13 * U, high * U, 4, mark);
        mesh.block(
            post + Vec3::Y * (high - 0.4) * U,
            vec3(0.42, 0.32, 0.42) * U,
            IRON,
        );
        let start = mesh.points.len();
        match self.role {
            Role::Cable => self.power_line(b, mesh),
            Role::Layby => {
                // The parked maintenance van, pallet stacks and shelter sit
                // outside the playable shoulder, facing the carriageway.
                let paint = [0xcc9759, 0x618592, 0xbb572b, 0xcb753b, 0x999260][b.id];
                let van = at(-6., 7., 0.);
                for (y, size, colour) in [
                    (0.48, vec3(3., 1., 6.8), 0x2b2c32),
                    (1.3, vec3(3.3, 1.2, 7.3), paint),
                    (2.36, vec3(3., 1., 6.9), 0x343f4c),
                    (3., vec3(3.3, 0.42, 7.4), 0xe2d6bc),
                ] {
                    mesh.block(van + Vec3::Y * y * U, size * U, colour);
                }
                let shed = at(8., 13., 0.);
                for x in [-4., 4.] {
                    for z in [-1.8, 1.8] {
                        mesh.block(shed + vec3(x, 1.85, z) * U, vec3(0.42, 5.6, 0.42) * U, IRON);
                    }
                }
                mesh.block(
                    shed + vec3(0., 4.55, 0.) * U,
                    vec3(10.7, 0.54, 5.8) * U,
                    paint,
                );
                mesh.block(shed + Vec3::Y * 0.8 * U, vec3(7., 1.5, 1.6) * U, TIMBER);
                for i in 0..=self.key % 3 {
                    let pallet = at(7. - i as f32 * 2.7, 5., 0.84);
                    mesh.block(pallet, vec3(2.2, 1.8, 2.2) * U, 0x976633);
                    mesh.block(
                        pallet + Vec3::Y * 0.92 * U,
                        vec3(2.4, 0.24, 2.4) * U,
                        0xc09c6b,
                    );
                }
            }
            Role::Hedge | Role::Pasture => {
                let span = half * 0.86;
                let style = match (b.id, self.frontage) {
                    (4, _) | (_, 2) => Fence::Braced,
                    (_, 0) => Fence::SplitRail,
                    _ => Fence::Paddock,
                };
                if self.role == Role::Pasture {
                    self.field_fence(b, mesh, span, style);
                } else {
                    let ends = [self.at(-span, 13.), self.at(span, 13.)];
                    b.fence(mesh, ends, style, self.key, Some(self.at(0., 13.)));
                }
                if self.role == Role::Pasture && b.id != 2 && self.key >> 30 == 0 {
                    let side = -self.gate().signum();
                    for i in 0..=self.key % 4 {
                        let offset = pattern(ivec2(i as i32, self.key as i32));
                        let x = (span * 0.82 - i as f32 * 3.8) * side;
                        if (x - self.gate()).abs() < 9. {
                            break;
                        }
                        let p = at(x, 17. + byte(offset, 0) * 3., 0.);
                        mesh.taper(p, 1.72 * U, 1.58 * U, 2.5 * U, 7, 0xc49d51);
                        mesh.taper(
                            p + Vec3::Y * 2.5 * U,
                            1.56 * U,
                            0.6 * U,
                            0.26 * U,
                            7,
                            0xe0bf71,
                        );
                    }
                }
            }
            Role::Cutting => {
                for j in 0..10 {
                    let key = pattern(ivec2(self.key as i32, j));
                    let x = (byte(key, 0) - 0.5) * half * 1.6;
                    let works = matches!(b.id, maps::airfield::BOARD | 2);
                    let height = 0.7 + byte(key, 2) * if works { 1.35 } else { 2.3 };
                    let offset = if b.id == 2 {
                        7. + byte(key, 3).powi(2) * 19.
                    } else if works {
                        21.
                    } else {
                        8.
                    };
                    let p = at(x, offset + byte(key, 1) * 5., -0.42);
                    if !b.clear_roadside(p.xz(), height * U)
                        || b.shore(p.xz()) < 0.07
                        || regions::prepared(b.id, p.xz())
                    {
                        continue;
                    }
                    if b.id == 2 {
                        let axis = Vec2::from_angle(byte(key, 1) * 3.1);
                        regions::ironstone(b, mesh, p.xz(), axis, 1.14 * height, key);
                        if key.is_multiple_of(3) {
                            let q = p.xz() + self.along * (height * 1.28 * U);
                            if b.clear_roadside(q, height * U) && !regions::prepared(b.id, q) {
                                regions::ironstone(
                                    b,
                                    mesh,
                                    q,
                                    axis.perp(),
                                    0.59 * height,
                                    key.rotate_left(7),
                                );
                            }
                        }
                        continue;
                    }
                    mesh.taper(
                        p,
                        height * U,
                        height * 0.55 * U,
                        height * U,
                        5,
                        tint(
                            if snow { 0x929ca6 } else { b.paint.cliff },
                            0.68 + byte(key, 3) * 0.46,
                        ),
                    );
                    if snow {
                        mesh.taper(
                            p + Vec3::Y * height * U,
                            height * 0.6 * U,
                            0.,
                            0.68 * U,
                            5,
                            0xdce2e4,
                        );
                    }
                }
            }
            Role::Pump => {}
        }
        mesh.root(start, self.at(0., 8.));
    }
}

impl Verge {
    // The outer part of the property is intentionally independent of
    // the shape of the verge. Turn farm tracks across the crop headlands.
    fn field_edge(&self, b: &Board, mesh: &mut Batch) {
        let key = self.key.rotate_left(13);
        let side = if key & 2 == 0 { 1. } else { -1. };
        let snow = b.id == 3;
        let hedge = self.role == Role::Hedge;
        let outcrop = matches!(self.role, Role::Cutting);
        let palette = [0x475b36, 0x4e633e, 0x6e5534, 0x435968, 0x556537];
        let n = if snow {
            7
        } else if hedge {
            11
        } else {
            4
        };
        if hedge || snow || key % 5 < 3 {
            let centre = (byte(key, 3) * 1.45 - 0.72) * self.half;
            for i in 0..n {
                let h = pattern(ivec2(key as i32, i));
                let x = if hedge {
                    (i as f32 * 0.16 - 0.8) * self.half
                } else {
                    centre + 21. * (byte(h, 0) - 0.5)
                };
                let d = if hedge {
                    9. + byte(h, 1) * 5.
                } else if snow {
                    5. + byte(h, 1) * 4.
                } else {
                    13. + byte(h, 1) * 7.
                };
                if self.role == Role::Layby && x.abs() < 21.
                    || self.role == Role::Pasture && (x - self.gate()).abs() < 11.
                {
                    continue;
                }
                let r = if snow {
                    0.8 + byte(h, 3) * 1.6
                } else {
                    1.6 + byte(h, 3) * 2.7
                };
                b.thicket(mesh, self.at(x, d), r * U, h);
            }
        }
        let long = self.role == Role::Pasture;
        if !long && key % 7 >= 4 {
            return;
        }
        let gate = self.gate();
        let (depth, bend, finish) = if long {
            let jitter = (byte(key, 2) - 0.5) * 12.;
            let (distance, turn, stop) = match self.frontage {
                0 => (58., -0.08, 0.49),               // broad sweep across the headland
                1 => (43., 0., 0.09 * side),           // direct access
                2 => (72., -0.51, -0.37),              // straighten at the headland
                _ => (63., 0.56 * side, -0.14 * side), // dogleg around the hedge
            };
            (
                distance + jitter,
                turn * self.half,
                stop * self.half + jitter,
            )
        } else {
            (
                35. + byte(key, 2) * 26.,
                0.,
                side * (byte(key, 0) - 0.4) * self.half * 1.1,
            )
        };
        let a = self.at(gate, 22.);
        let m = self.at(bend, depth * 0.71);
        let end = self.at(finish, depth);
        let track = |t: f32| {
            // A straight approach through the fence is tangent to the
            // first span. The final tangent also sets the wagon heading.
            let low = a.lerp(m, t);
            let from = self.at(gate, 13.).lerp(a, t).lerp(low, t);
            let to = low.lerp(m.lerp(end, t), t);
            (from.lerp(to, t), to - from)
        };
        let safe = |p: Vec2| {
            let world = p * b.scale;
            p.abs().max_element() < 49.8
                && b.shore(p) > 0.11
                && !regions::prepared(b.id, p)
                && !b.district_near(world, 22.)
                && !b.rail_intersects(Rect::from_center_size(world, Vec2::ZERO), 23.)
                && !near_lane(b.map, world, true, 22.)
                && !near_lane(b.map, world, false, 22.)
                && b.map.structure_at(world.into()).is_none()
                && b.map.cover(world.into()) < 0.28
        };
        if !safe(m)
            || !safe(end)
            || !safe(a.lerp(m, 0.33))
            || long && [0.4, 0.6, 0.8].into_iter().any(|t| !safe(track(t).0))
        {
            return;
        }
        if long {
            let earth = [0xb6a475, 0xb69c77, 0x8c5433, 0x929b9f, 0xb9a170][b.id];
            let earth = tint(earth, 0.81 + 0.18 * byte(key, 0));
            let mouth = 6.5 + 2.1 * byte(key, 1);
            self.apron(
                b,
                mesh,
                gate,
                earth,
                &[
                    (0., mouth, 0.63),
                    (3., 5.2, 0.44),
                    (8., 3.7, 0.19),
                    (14., 3.2, 0.),
                ],
            );
            // One pair of ruts all the way from the shoulder to the load.
            // Turn gently off the carriageway, square up through the gate
            // and follow the surveyed curve from the posts to the field.
            let threshold = 13. / depth;
            let shift = (byte(key, 3) - 0.5) * 2.2;
            b.track_ruts(
                mesh,
                |t| {
                    if t >= threshold {
                        return track((t - threshold) / (1. - threshold));
                    }
                    let s = t / threshold;
                    let p = self.at(gate + shift * (1. - blend(s)), 13. * s);
                    (p, self.out * 13. - self.along * (shift * 6. * s * (1. - s)))
                },
                earth,
            );
            self.entrance(b, mesh, bend);
            self.destination(b, mesh, end, (end - m).normalize());
        }
        let count = if long { 8 } else { 4 };
        for i in 0..count {
            let h = pattern(ivec2(key as i32, i + 29));
            let t = (i as f32 + byte(h, 1)) / (count as f32);
            let p = if long {
                track(0.28 + t * 0.72).0
            } else if t < 0.5 {
                a.lerp(m, t * 2.)
            } else {
                m.lerp(end, 2. * t - 1.)
            };
            let p = p + self.along * (6. + byte(h, 2) * 8.) * side * U;
            if byte(h, 0) < 0.2 || !safe(p) || (long && p.distance(end) < 11.5 * U) {
                continue;
            }
            let r = 2.2 + byte(h, 2) * 3.8;
            b.thicket(mesh, p, r * U, h);
            if byte(h, 3) > 0.64 {
                let species = match b.id {
                    2 => Species::ScotsPine,
                    3 => Species::Spruce,
                    4 => Species::Poplar,
                    _ if key & 64 == 0 => Species::Apple,
                    _ => Species::Birch,
                };
                let height = if outcrop { 8. } else { 11. };
                b.plant_tree(
                    mesh,
                    p,
                    (height + byte(h, 1) * 8.) * U,
                    (3. + byte(h, 3) * 3.) * U,
                    palette[b.id],
                    species,
                );
            }
        }
        // A pocket orchard, dry-laid stone or pines at the far end. Break
        // the line of the property with a returning cross hedge.
        for i in -3..=3 {
            let h = pattern(ivec2(key as i32, i + 113));
            let stagger = if long { 3. * (byte(h, 0) - 0.5) } else { 0. };
            let p = end + (self.along * (i as f32 * 7. + stagger) + self.out * byte(h, 1) * 6.) * U;
            if !safe(p) || byte(h, 2) < 0.14 || (long && p.distance(end) < 11.5 * U) {
                continue;
            }
            let r = 3. + byte(h, 2) * 2.6;
            b.thicket(mesh, p, r * U, h);
            let tall = if long { byte(h, 3) < 0.54 } else { i % 2 == 0 };
            if tall {
                b.plant_tree(
                    mesh,
                    p,
                    (12. + byte(h, 1) * 7.) * U,
                    r * U,
                    palette[b.id],
                    if snow {
                        Species::Fir
                    } else if b.id == 4 {
                        Species::Poplar
                    } else {
                        Species::Oak
                    },
                );
            }
        }
    }
}
#[test]
fn country_routes_have_varied_scenery_on_both_flanks() {
    for id in 0..maps::COUNT {
        let b = Board::new(id);
        let mut counts = [0; 4];
        let mut plan = Geometry::default();
        b.verges(&mut plan);
        for v in b.roadside_plan().iter().flatten() {
            counts[usize::from(v.centre.x > 0.) + 2 * usize::from(v.centre.y > 0.)] += 1;
            assert!(v.clear(&b));
        }
        assert!(
            counts.into_iter().all(|n| n >= 60),
            "{} {counts:?}",
            b.map.name
        );
        assert!(plan.land.points.len() < 1_200_000, "{}", b.map.name);
        for (_, motion) in plan.moving {
            let pose = motion.pose(73.);
            assert_ne!(pose.rotation, motion.pose(76.).rotation);
            assert_eq!(pose, motion.pose(73.));
        }
    }
}

#[test]
fn wires_face_up_and_reach_the_next_span_on_both_verges() {
    let b = Board::new(0);
    for sign in [-1., 1.] {
        let mut through = false;
        for v in b
            .roadside_plan()
            .iter()
            .flatten()
            .filter(|v| v.role == Role::Cable && v.along.perp_dot(v.out) * sign > 0.)
            .take(60)
        {
            let mut geo = Geometry::default();
            v.detail(&b, &mut geo);
            for tri in geo.land.points.as_chunks::<3>().0 {
                let [p, q, r] = tri.map(Vec3::from);
                // Stays descend from the outer arms to a ground anchor.
                if [p, q, r]
                    .iter()
                    .any(|p| (p.y - b.surface(p.xz())) * METRES < 10.)
                    || (r - p).xz().dot(v.along).abs() * METRES < 2.
                {
                    continue;
                }
                assert!((q - p).cross(r - p).y > 0., "hidden wire on side {sign}");
                let x = [p, q, r].map(|p| (p.xz() * METRES - v.centre).dot(v.along));
                through |= x.iter().any(|&a| a < -v.half) && x.iter().any(|&a| a > -v.half);
            }
            if through {
                break;
            }
        }
        assert!(through, "gap in power line on side {sign}");
    }
}

#[test]
fn banks_carry_the_pasture_texture_to_the_field_edge() {
    for id in [0, 1, 4] {
        let b = Board::new(id);
        let verge = b
            .roadside_plan()
            .iter()
            .flatten()
            .find(|v| v.role == Role::Cable)
            .unwrap();
        let mut geo = Geometry::default();
        verge.draw(&b, &mut geo);
        assert!(!geo.land.colors.is_empty());
        assert!(
            geo.land.colors.iter().all(|c| c[3] == -1.),
            "smooth strip on {}",
            b.map.name
        );
    }
}

#[test]
fn ditch_faces_blend_across_sections_instead_of_ending_in_colour_blocks() {
    for id in 0..maps::COUNT {
        let b = Board::new(id);
        let v = b
            .roadside_plan()
            .iter()
            .flatten()
            .find(|v| v.role == Role::Cable)
            .unwrap();
        let mut geo = Geometry::default();
        v.draw(&b, &mut geo);
        let colors = &geo.land.colors;
        assert!(
            colors
                .as_chunks::<3>()
                .0
                .iter()
                .filter(|tri| tri[0] != tri[1] || tri[1] != tri[2])
                .count()
                > 8,
            "{}",
            b.map.name
        );
    }
}

#[test]
fn industrial_road_shoulders_leave_no_tall_hedge_under_the_service_lane() {
    for id in [1, 2] {
        let board = Board::new(id);
        let mut checked = 0;
        for v in board
            .roadside_plan()
            .iter()
            .flatten()
            .filter(|v| v.role == Role::Hedge)
            .take(12)
        {
            let mut geo = Geometry::default();
            v.draw(&board, &mut geo);
            for [x, y, z] in geo.land.points {
                let h = (y - board.surface(vec2(x, z))) * METRES;
                assert!(h < 1.1, "{} bank rises {h}m", board.map.name);
                checked += 1;
            }
        }
        assert!(checked > 0);
    }
}

#[test]
fn a_field_drive_is_only_drawn_when_the_far_end_is_reachable() {
    let b = Board::new(0);
    let v = b
        .roadside_plan()
        .iter()
        .flatten()
        .find(|v| v.role == Role::Pasture)
        .unwrap();
    let mut geo = Geometry::default();
    v.draw(&b, &mut geo);
    // Never bake a short pair of tracks into the permanent mesh.
    // Gate, onward track and destination should stream together.
    assert!(
        geo.land
            .points
            .iter()
            .all(|&p| (Vec3::from(p).xz() * METRES - v.centre).dot(v.out) < 18.)
    );
}

#[test]
fn adjoining_verges_keep_a_continuous_width_at_the_joint() {
    let b = Board::new(2);
    let mut samples = 0;
    for v in b
        .roadside_plan()
        .iter()
        .flatten()
        .filter(|v| v.role == Role::Cable)
        .take(24)
    {
        let mut geo = Geometry::default();
        v.draw(&b, &mut geo);
        for end in [-v.half, v.half] {
            let mut cross = Vec::new();
            for vertex in &geo.land.points {
                let local = Vec3::from(*vertex).xz() * METRES - v.centre;
                if (local.dot(v.along) - end).abs() < 0.03 {
                    cross.push(local.dot(v.out));
                }
            }
            if !cross.is_empty() {
                cross.sort_by(f32::total_cmp);
                assert!(
                    cross.last().unwrap() - cross[0] >= 4.,
                    "joint tapers into a point {cross:?}"
                );
                samples += 1;
            }
        }
    }
    assert!(samples >= 16);
}

#[test]
fn ruts_weather_continuously_from_the_field_through_the_gate() {
    let b = Board::new(0);
    let mut drives = 0;
    for v in b
        .roadside_plan()
        .iter()
        .flatten()
        .filter(|v| v.role == Role::Pasture)
        .take(48)
    {
        let mut mesh = Batch::default();
        v.field_edge(&b, &mut mesh);
        let mut mouth = 0;
        for (p, c) in mesh.points.iter().zip(&mesh.colors) {
            let p = Vec3::from(*p);
            let d = p.xz() * METRES - v.centre;
            if (d.dot(v.along) - v.gate()).abs() < 2.9 && (-0.01..10.).contains(&d.dot(v.out)) {
                assert_eq!(c[3], -1., "hard edge across the verge");
                mouth += 1;
            }
        }
        if mouth > 0 {
            assert!(mouth > 20, "no intermediate wear between road and gate");
            drives += 1;
        }
    }
    assert!(drives > 5);
}

#[test]
fn farm_entrances_break_the_regular_spacing_of_the_roadside_plots() {
    let board = Board::new(0);
    let mut gates = [0; 3];
    for verge in board
        .roadside_plan()
        .iter()
        .flatten()
        .filter(|v| v.role == Role::Pasture)
        .take(90)
    {
        let mut land = Batch::default();
        verge.field_edge(&board, &mut land);
        let mut left = f32::INFINITY;
        let mut right = f32::NEG_INFINITY;
        for vertex in land.points {
            let local = Vec3::from(vertex).xz() * METRES - verge.centre;
            if local.dot(verge.out).abs() < 0.05 {
                let x = local.dot(verge.along);
                left = left.min(x);
                right = right.max(x);
            }
        }
        if left.is_finite() {
            let mouth = (left + right) * 0.5;
            gates[usize::from(mouth > -4.) + usize::from(mouth > 4.)] += 1;
        }
    }
    assert!(gates.into_iter().all(|n| n >= 2), "{gates:?}");
}

#[test]
fn red_hill_sand_gets_the_local_gravel_finish() {
    use bevy::mesh::VertexAttributeValues;
    let b = Board::new(2);
    let mut geo = Geometry::default();
    b.roadside_plan()
        .iter()
        .flatten()
        .find(|v| v.role == Role::Cable)
        .unwrap()
        .draw(&b, &mut geo);
    let mesh = geo.land.mesh();
    let Some(VertexAttributeValues::Float32x2(tags)) = mesh.attribute(Mesh::ATTRIBUTE_UV_1) else {
        panic!("untextured sand")
    };
    assert!(tags.iter().all(|&tag| tag == [104., 2.]));
}

#[test]
fn black_isle_farm_drives_mix_entrances_and_destinations() {
    use std::collections::BTreeSet;
    let board = Board::new(0);
    let mut gates = BTreeSet::new();
    let mut stops = BTreeSet::new();
    let mut pairs = BTreeSet::new();
    for verge in board
        .roadside_plan()
        .iter()
        .flatten()
        .filter(|v| v.role == Role::Pasture)
        .take(150)
    {
        let mut land = Batch::default();
        verge.field_edge(&board, &mut land);
        // Compare solid fixtures only. Changing the grass, soil colour or
        // route length must not disguise repeated farm equipment.
        let mut parts = [0, 0];
        for (tri, colors) in land
            .points
            .as_chunks::<3>()
            .0
            .iter()
            .zip(land.colors.as_chunks::<3>().0)
        {
            if colors.iter().any(|c| c[3] != 1.) {
                continue;
            }
            let [x, y, z] = tri[0];
            let p = vec2(x, z);
            let local = p * METRES - verge.centre;
            let destination = local.dot(verge.out) > 25.;
            if !destination {
                if (y - board.surface(p)) * METRES < 0.35 {
                    continue;
                }
                assert!((local.dot(verge.along) - verge.gate()).abs() > 2.8);
            }
            parts[usize::from(destination)] += 1;
        }
        if parts[0] > 0 && parts[1] > 0 {
            gates.insert(parts[0]);
            stops.insert(parts[1]);
            pairs.insert(parts);
        }
    }
    assert!(gates.len() >= 3, "gate profiles {gates:?}");
    assert!(stops.len() >= 5, "destination profiles {stops:?}");
    assert!(pairs.len() >= 12, "combinations {pairs:?}");
}

#[test]
fn basin_cuttings_show_exposed_mineral_faces() {
    let board = Board::new(2);
    let mut geo = Geometry::default();
    for v in board
        .roadside_plan()
        .iter()
        .flatten()
        .filter(|v| v.role == Role::Cutting)
        .take(16)
    {
        v.detail(&board, &mut geo);
    }
    assert!(geo.land.colors.iter().filter(|c| c[3] == -2.5).count() > 120);
}

#[test]
fn ploughed_snow_meets_the_gravel_at_the_pass() {
    let board = Board::new(3);
    let verge = board
        .roadside_plan()
        .iter()
        .flatten()
        .find(|v| v.role == Role::Cutting)
        .unwrap();
    let mut geo = Geometry::default();
    verge.draw(&board, &mut geo);
    let touches = geo.land.points.iter().any(|&v| {
        let d = (Vec3::from(v).xz() * METRES - verge.centre).dot(verge.out);
        d > 0. && d < 0.8
    });
    assert!(touches, "open ground between winter gravel and snow");
    assert!(
        geo.land.colors.iter().any(|c| c[3] == 0.),
        "snow runs to a hard edge"
    );
}

#[test]
fn the_winter_utility_verge_fades_under_the_first_row_of_pines() {
    let board = Board::new(3);
    let v = board
        .roadside_plan()
        .iter()
        .flatten()
        .find(|v| v.role == Role::Cable)
        .unwrap();
    let mut geo = Geometry::default();
    v.draw(&board, &mut geo);
    let edge = geo.land.colors.iter().filter(|c| c[3] == 0.).count();
    assert!(
        edge >= 4,
        "{edge} feathered edge vertices on the cable side"
    );
    assert!(geo.land.colors.iter().any(|c| c[3] == 1.));
}

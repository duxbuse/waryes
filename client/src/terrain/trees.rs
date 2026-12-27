//! Crowns are built around surveyed trunks. Each branch supports a clump
//! of leaves or a tier of needles, with its own height, spread and light.
use super::*;
use std::f32::consts::TAU;
use woods::{byte, pattern};

#[derive(Clone, Copy)]
pub(super) enum Species {
    Oak,
    Birch,
    Poplar,
    Apple,
    Fir,
    Spruce,
    ScotsPine,
}

// Maximum projected radius of a distant crown in playable metres.
pub(super) const MAX_RADIUS: f32 = (7.1 + 5.1) * (0.73 + 0.38);

impl Batch {
    pub(super) fn treetop(&mut self, ground: Vec3, up: Vec3, seed: u32, rim: u32, tip: u32) {
        // The raised crown includes the boughs of its lower neighbours.
        // Its summit remains on the very same tree when zooming in.
        let start = self.points.len();
        let spread = byte(seed, 1);
        let width = (7.1 + 5.1 * spread) / water::METRES;
        let sweep = byte(seed, 0) * TAU;
        let tier = |mesh: &mut Batch, sides: u32, shelf: f32, reach: f32, peak: f32| {
            let edge = |i| {
                let branch = pattern(ivec2(seed as i32, (i + sides) as i32));
                let turn = sweep + shelf * 2. - i as f32 * TAU / sides as f32;
                let ray = direction(turn);
                let radius = width * reach * (0.73 + 0.38 * byte(branch, 1));
                let level = shelf + 0.26 * byte(branch, 2);
                let pos = ground + up * level + ray * radius;
                let normal = (ray + Vec3::Y * (0.71 + 0.38 * spread)).normalize();
                (pos, normal, tint(rim, 0.77 + 0.28 * byte(branch, 0)))
            };
            fan(mesh, sides, edge, ground + up * peak, tint(tip, 1.11));
        };
        tier(self, 4, 0.38, 0.48 + 0.30 * spread, 1.);
        tier(self, 5, 0.03 + 0.10 * spread, 1., 0.76);
        // Reserve 10 + height for the distant level in both passes.
        for (c, v) in self.colors[start..].iter_mut().zip(&self.points[start..]) {
            c[3] = 10. + (v[1] - ground.y);
        }
        self.root(start, ground.xz());
    }

    // Keep the ordinary wind and branch data in the low part of alpha.
    // wind.wesl resolves these trees against the permanent canopy/verge.
    pub(super) fn stand(&mut self, start: usize) {
        for colour in &mut self.colors[start..] {
            colour[3] += 4.;
        }
    }
}

impl Board {
    // Windbreaks are part of the always-resident landscape. Give each
    // its own outline and light without streaming a stand of full trees.
    pub(super) fn windbreak(&self, land: &mut Batch, p: Vec2, height: f32, shade: usize) {
        let seed = pattern((p * self.scale).round().as_ivec2());
        let base = point(p, self.surface(p));
        let colour = self.paint.pine[shade];
        let width = (height * (0.32 + byte(seed, 1) * 0.2)).min(7. / self.scale);
        let start = land.points.len();
        let edge = |i| {
            let key = pattern(ivec2(seed as i32, i as i32));
            let dir = direction(TAU * (byte(seed, 0) - i as f32 / 7.));
            let v = base
                + dir * width * (0.75 + byte(key, 0) * 0.25)
                + Vec3::Y * height * byte(key, 1) * 0.2;
            (v, (dir + Vec3::Y * 0.43).normalize(), colour)
        };
        fan(land, 7, edge, base + Vec3::Y * height, tint(colour, 1.52));
        land.crown(start, base.y);
        land.root(start, p);
        land.stand(start);
    }

    pub(super) fn plant_tree(
        &self,
        mesh: &mut Batch,
        p: Vec2,
        height: f32,
        radius: f32,
        shade: u32,
        species: Species,
    ) {
        use Species::*;
        let seed = pattern((p * self.scale).round().as_ivec2());
        let base = point(p, self.surface(p));
        let start = mesh.points.len();
        let trunk = if matches!(species, Birch) {
            0xb2a48c
        } else {
            0x544136
        };
        let stem = (height * 0.046).min(0.76 / self.scale);
        // Thousands of orchard trees can share a single tile.
        let compact = !self.close_detail || matches!(species, Apple);
        mesh.taper(base, stem, 0., height * 0.8, 3, trunk);
        if !compact {
            // Flare into four uneven roots. Each toe meets its own patch
            // of ground, even when a tree grows across the slope.
            let bark = mix(trunk, 0x31271f, 0.65);
            let edge = |i| {
                let dir = direction(TAU * (byte(seed, 0) - i as f32 / 8.));
                let length = if i % 2 == 0 {
                    1.46 + 0.53 * byte(seed, i / 2)
                } else {
                    1.04
                };
                let q = p + dir.xz() * stem * length;
                let foot = point(q, self.surface(q));
                (foot, (dir + Vec3::Y).normalize(), tint(bark, 0.78))
            };
            fan(mesh, 8, edge, base + Vec3::Y * stem * 1.55, bark);
        }
        mesh.tree(start, base.y);
        let foliage = mesh.points.len();
        let size = byte(seed, 2);
        let sun = if self.id == 3 {
            mix(shade, 0xc9dce3, 0.64 + 0.24 * size)
        } else {
            tint(mix(shade, 0xb5bd66, 0.12), 1.25)
        };
        let crown = Crown {
            base,
            up: Vec3::Y * height,
            width: radius * (0.84 + size * 0.16),
            phase: TAU * byte(seed, 0),
            seed,
            shade,
            sun,
            compact,
        };
        match species {
            Fir | Spruce => crown.tiers(mesh, matches!(species, Fir)),
            // Height of first fork, side branches, cluster width and depth.
            Oak => crown.clusters(mesh, 0.53, 5, 0.60, 0.44),
            Apple => crown.clusters(mesh, 0.55, 3, 0.68, 0.51),
            Birch => crown.clusters(mesh, 0.48, 4, 0.55, 0.49),
            Poplar => crown.clusters(mesh, 0.35, 5, 0.72, 0.50),
            ScotsPine => crown.clusters(mesh, 0.53 + size * 0.16, 5, 0.57, 0.37),
        }
        mesh.crown(foliage, base.y);
        mesh.root(start, p);
    }
}

struct Crown {
    base: Vec3,
    up: Vec3,
    width: f32,
    phase: f32,
    seed: u32,
    shade: u32,
    sun: u32,
    compact: bool,
}

impl Crown {
    fn tiers(&self, mesh: &mut Batch, fir: bool) {
        let &Self {
            base,
            up,
            width,
            phase,
            seed,
            shade,
            sun,
            ..
        } = self;
        let layers = if fir { 4 } else { 3 };
        let skirt = if fir { 0.16 } else { 0.27 };
        for i in 0..layers {
            let t = i as f32 / layers as f32;
            let level = skirt + t * (1. - skirt);
            let top = (level + (1. - level) * 0.54 + 0.12).min(1.);
            let spread = width * (1. - t * if fir { 0.83 } else { 0.69 });
            let key = pattern(ivec2(seed as i32, i));
            let light = mix(shade, sun, 0.5 + 0.5 * t);
            let dark = tint(shade, 0.74 + t * 0.35);
            let apex = if i + 1 == layers { 1. } else { top };
            let centre = base + up * level;
            let count = if self.compact { 8 } else { 12 + 2 * (key % 3) };
            let edge = |j| {
                let k = pattern(ivec2(key as i32, j as i32));
                let bough = j % 2 == 0;
                let r = if bough {
                    0.88 + 0.12 * byte(k, 1)
                } else {
                    0.56 + 0.18 * byte(k, 1)
                };
                let ray = direction(phase + 2.4 * i as f32 - TAU * j as f32 / count as f32);
                let lift = if bough { -0.046 } else { 0.035 } + 0.056 * byte(k, 0);
                let normal = (ray + Vec3::Y * if bough { 0.93 } else { 0.49 }).normalize();
                let paint = if bough {
                    mix(dark, light, 0.28 + 0.28 * byte(k, 2))
                } else {
                    dark
                };
                (centre + ray * spread * r + up * lift, normal, paint)
            };
            fan(mesh, count, edge, base + up * apex, light);
        }
    }

    fn clusters(&self, mesh: &mut Batch, fork: f32, branches: i32, span: f32, depth: f32) {
        let &Self {
            base,
            up,
            width,
            phase,
            seed,
            shade,
            sun,
            compact,
        } = self;
        let sides = if compact { 6 } else { 11 };
        let branches = if compact { branches.min(3) } else { branches };
        // The shaded interior joins the outer leaf clusters to the trunk.
        if !compact {
            let edge = |i| {
                let dir = direction(phase - TAU * i as f32 / 7.);
                let lift = byte(pattern(ivec2(seed as i32, i as i32)), 0);
                let rim = base + up * (fork - 0.19 + lift * 0.11) + dir * width * 0.66;
                (rim, (dir + Vec3::Y * 0.4).normalize(), tint(shade, 0.58))
            };
            fan(mesh, 7, edge, base + up * 0.94, shade);
        }
        for i in 0..=branches {
            let key = pattern(ivec2(seed as i32, i + 15));
            let t = i as f32 / branches as f32;
            let ray = direction(phase + i as f32 * 2.4 + byte(key, 1) * 0.38);
            let leader = i == branches;
            let r = if leader {
                span + 0.04
            } else {
                span * (0.83 + byte(key, 2) * 0.17)
            };
            let reach = if leader {
                0.
            } else {
                1. - r - byte(key, 3) * 0.13
            };
            let level = if leader {
                1.
            } else {
                fork + (0.93 - fork) * t + byte(key, 0) * 0.08
            };
            let tip = base + up * level + ray * (reach * width);
            let drop = depth
                * (if leader {
                    0.6
                } else {
                    0.37 + byte(key, 1) * 0.16
                });
            let light = mix(shade, sun, 0.38 + t * 0.62);
            let dark = tint(shade, 0.64 + t * 0.24);
            let edge = |j| {
                let k = pattern(ivec2(key as i32, j as i32));
                let dir = direction(phase + 1.3 * i as f32 - TAU * j as f32 / sides as f32);
                let reach = width * r * (0.85 + 0.15 * byte(k, 0));
                let p = tip + dir * reach - up * drop * (0.72 + byte(k, 1) * 0.54);
                let normal = (dir + Vec3::Y * (0.23 + byte(k, 2) * 0.48)).normalize();
                (p, normal, mix(dark, light, byte(k, 3) * 0.36))
            };
            fan(mesh, sides, edge, tip, light);
        }
    }
}

fn direction(angle: f32) -> Vec3 {
    point(Vec2::from_angle(angle), 0.)
}

#[test]
fn close_trunks_flare_into_roots_that_follow_the_ground() {
    let mut board = Board::new(0);
    board.close_detail = true;
    let p = vec2(-20.42, 1.035);
    let mut tree = Batch::default();
    board.plant_tree(
        &mut tree,
        p,
        20. / board.scale,
        7. / board.scale,
        0x3c6254,
        Species::ScotsPine,
    );
    let mut roots = 0;
    for [x, y, z] in tree.points {
        let q = vec2(x, z);
        let h = (y - board.surface(q)) * board.scale;
        let r = q.distance(p) * board.scale;
        if h.abs() < 0.01 && r > 1. {
            roots += 1;
        }
    }
    assert_eq!(roots, 8, "four exposed roots, each shared by two faces");
}

fn fan(
    mesh: &mut Batch,
    sides: u32,
    edge: impl Fn(u32) -> (Vec3, Vec3, u32),
    tip: Vec3,
    light: u32,
) {
    let first = edge(0);
    let mut a = first;
    for i in 1..=sides {
        let b = if i == sides { first } else { edge(i) };
        mesh.shaded_tri([a.0, b.0, tip], [a.2, b.2, light], [a.1, b.1, Vec3::Y]);
        a = b;
    }
}

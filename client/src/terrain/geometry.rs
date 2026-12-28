use bevy::{asset::RenderAssetUsages, prelude::*, render::render_resource::PrimitiveTopology};
use std::f32::consts::TAU;
#[derive(Default)]
pub(super) struct Batch {
    pub(super) points: Vec<[f32; 3]>,
    pub(super) uv: Vec<[f32; 2]>,
    pub(super) windy: bool,
    roots: Vec<(std::ops::Range<usize>, Vec2)>,
    pub(super) normals: Vec<[f32; 3]>,
    pub(super) colors: Vec<[f32; 4]>,
}
impl Batch {
    // Opaque batches have a spare f32 in vertex colour. Store the bend
    // distance in scene units relative to the default alpha of one.
    // Positive values are woody stems, negative ones are flexible blades.
    pub(super) fn tree(&mut self, start: usize, ground: f32) {
        self.windy = true;
        for (p, colour) in self.points[start..].iter().zip(&mut self.colors[start..]) {
            colour[3] = 1. + (p[1] - ground).max(0.);
        }
    }

    // Crown fans run from two outer leaves to a sheltered centre. Store
    // the edge mask above the bend distance (always less than one unit).
    pub(super) fn crown(&mut self, start: usize, ground: f32) {
        self.tree(start, ground);
        for [a, b, tip] in self.colors[start..].as_chunks_mut::<3>().0 {
            a[3] += 1.;
            b[3] += 1.;
            tip[3] += 2.;
        }
    }

    pub(super) fn grass(&mut self, start: usize, height: f32) {
        self.windy = true;
        for tri in self.colors[start..].as_chunks_mut::<3>().0 {
            tri[2][3] = 1. - height;
        }
    }

    // A field has no individual stalks. Mark its fixed triangles for the
    // shifting highlight of grain turning in the same wind as the trees.
    pub(super) fn crop(&mut self, start: usize) {
        self.windy = true;
        for colour in &mut self.colors[start..] {
            colour[3] = 0.;
        }
    }

    // Exposed facets use the wet rock material on walls and loose slabs.
    pub(super) fn rock(&mut self, start: usize) {
        for colour in &mut self.colors[start..] {
            colour[3] = -2.5;
        }
    }

    // Negative alpha marks the turf below the separate tufts. Soil, rock
    // and snow lack the grass pigment and are masked out in the shader.
    pub(super) fn pasture(&mut self, start: usize) {
        self.windy = true;
        for colour in &mut self.colors[start..] {
            colour[3] = -1.;
        }
    }

    // The board spans -50..50. The second UV stores a plant or prop
    // anchor, 100 for an intact structure, 101 for draped paving or 102
    // for the waterworks. For paving and buildings the second component
    // selects the local finish, including winter snow on Bleak Sound.
    pub(super) fn weathered(&mut self, start: usize) {
        self.root(start, Vec2::splat(102.));
    }

    pub(super) fn paving(&mut self, start: usize, board: usize) {
        self.root(start, vec2(101., board as f32));
    }

    // Loose material shares the ground noise without the slab joints.
    pub(super) fn gravel(&mut self, start: usize, board: usize) {
        self.root(start, vec2(104., board as f32));
    }

    pub(super) fn architecture(&mut self, start: usize, board: usize) {
        if board != 0 && start < self.points.len() {
            self.root(start, vec2(103., board as f32));
        }
    }

    pub(super) fn root(&mut self, start: usize, root: Vec2) {
        self.windy = true;
        self.roots.push((start..self.points.len(), root));
    }

    pub(super) fn mesh(self) -> Mesh {
        debug_assert!(self.uv.is_empty() || self.uv.len() == self.points.len());
        let mut mesh = Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::RENDER_WORLD,
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.points)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors);
        if !self.roots.is_empty() {
            let mut roots = vec![[100.; 2]; mesh.count_vertices()];
            for (range, root) in self.roots {
                roots[range].fill(root.to_array());
            }
            mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, roots);
        }
        if !self.uv.is_empty() {
            mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, self.uv);
        }
        mesh
    }
    pub(super) fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, rgb: u32) {
        self.colored_tri(a, b, c, [rgb; 3]);
    }
    pub(super) fn colored_tri(&mut self, a: Vec3, b: Vec3, c: Vec3, colors: [u32; 3]) {
        let normal = (b - a).cross(c - a).normalize_or_zero();
        if normal == Vec3::ZERO {
            return;
        }
        self.shaded_tri([a, b, c], colors, [normal; 3]);
    }
    pub(super) fn shaded_tri(&mut self, points: [Vec3; 3], colors: [u32; 3], normals: [Vec3; 3]) {
        self.shaded_tri_alpha(points, colors, normals, [1.; 3]);
    }
    pub(super) fn shaded_tri_alpha(
        &mut self,
        points: [Vec3; 3],
        colors: [u32; 3],
        normals: [Vec3; 3],
        alpha: [f32; 3],
    ) {
        self.points.extend(points.map(|v| v.to_array()));
        self.normals.extend(normals.map(|v| v.to_array()));
        self.colors.extend([0, 1, 2].map(|i| {
            let rgb = colors[i];
            static CHANNEL: std::sync::OnceLock<[f32; 256]> = std::sync::OnceLock::new();
            let lut = CHANNEL.get_or_init(|| {
                std::array::from_fn(|n| Color::srgb_u8(n as u8, 0, 0).to_linear().red)
            });
            [
                lut[(rgb >> 16) as u8 as usize],
                lut[(rgb >> 8) as u8 as usize],
                lut[rgb as u8 as usize],
                alpha[i],
            ]
        }));
    }
    pub(super) fn gradient(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, start: u32, end: u32) {
        self.colored_tri(a, b, c, [start, start, end]);
        self.colored_tri(c, d, a, [end, end, start]);
    }
    pub(super) fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, color: u32) {
        self.tri(a, b, c, color);
        self.tri(c, d, a, color);
    }
    pub(super) fn block(&mut self, p: Vec3, size: Vec3, color: u32) {
        let s = size * 0.5;
        let [a, b, c, d] = [(1., 1.), (1., -1.), (-1., -1.), (-1., 1.)]
            .map(|(x, z)| p + Vec3::new(x * s.x, -s.y, z * s.z));
        let h = Vec3::Y * size.y;
        self.quad(a + h, b + h, c + h, d + h, color);
        self.quad(a, d, c, b, color);
        for (l, r) in [(a, b), (b, c), (c, d), (d, a)] {
            self.quad(l, r, r + h, l + h, color);
        }
    }
    // A pair of concentric rings forms the trunk, crown or rock. Radius zero
    // at the top makes a pointed spire without an extra horizontal cap.
    pub(super) fn taper(
        &mut self,
        base: Vec3,
        bottom: f32,
        top: f32,
        h: f32,
        n: usize,
        color: u32,
    ) {
        let end = base + Vec3::Y * h;
        let ring = |i: usize| {
            let theta = TAU * (i % n) as f32 / n as f32;
            let radial = Vec3::new(theta.cos(), 0., -theta.sin());
            (base + radial * bottom, end + radial * top)
        };
        let (mut l, mut upper_l) = ring(0);
        for i in 1..=n {
            let (r, upper_r) = ring(i);
            if h > 0. {
                self.tri(l, r, upper_l, color);
                if top > 0. {
                    self.tri(upper_l, r, upper_r, color);
                }
            }
            if top > 0. {
                self.tri(end, upper_l, upper_r, color);
            }
            (l, upper_l) = (r, upper_r);
        }
    }
}

#[test]
fn adjacent_faces_share_light_at_an_inland_crest() {
    let board = super::Board::new(0);
    let mut mesh = super::Geometry::default();
    board.ground(&mut mesh);
    let mut normals = mesh
        .land
        .points
        .iter()
        .zip(&mesh.land.normals)
        .filter(|(p, _)| p[0] == -43. && p[2] == -37.)
        .map(|(_, n)| Vec3::from(*n));
    let first = normals.next().unwrap();
    assert!(first.is_normalized() && first.y > 0.);
    assert_eq!(normals.filter(|n| n.abs_diff_eq(first, 1e-5)).count(), 5);
}

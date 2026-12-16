//! Fixed ridge lines in atlas units. Each knot gives x, z, crest height
//! and horizontal reach of its flanks, in hundredths of the map width.
use super::{MID, SIDE, STEP, smooth};
use glam::{Vec2, vec2};

type Ridge = &'static [(i16, i16, f32, f32)];

/// Author the paired high ground once. Fold both sides of a range together
/// *before* the local rivers and reservoirs cut through it.
#[derive(Clone, Copy)]
pub(super) enum Relief {
    HalfTurn(&'static [Ridge]),
    EastWest(&'static [Ridge]),
}

impl Relief {
    /// Low-pass the crests on the same lattice used for sight and rendering.
    /// Do this before the shore taper, so it can't raise a lake or a bridge.
    pub fn bake(&self) -> Vec<f32> {
        let mut heights = Vec::with_capacity(SIDE * SIDE);
        let coordinate = |i| (i as f32 - MID) / STEP as f32;
        for j in 0..SIDE {
            for i in 0..SIDE {
                heights.push(self.height(vec2(coordinate(i), coordinate(j))));
            }
        }
        // A separable binomial filter with a one-cell standard deviation.
        let mut pass = vec![0.; heights.len()];
        for stride in [1, SIDE] {
            for (index, value) in pass.iter_mut().enumerate() {
                let n = index / stride % SIDE;
                let at = |offset: isize| {
                    let i = n.saturating_add_signed(offset).min(SIDE - 1);
                    heights[index - n * stride + i * stride]
                };
                *value = (at(-2) + at(2) + 4. * (at(-1) + at(1)) + 6. * at(0)) / 16.;
            }
            std::mem::swap(&mut pass, &mut heights);
        }
        heights
    }

    fn height(&self, p: Vec2) -> f32 {
        // Bend the contours at successively smaller scales. All mountains and
        // their tributary ridges share this distortion so their spurs meet.
        let mut q = p;
        for (frequency, amplitude) in [(0.26, 1.12), (0.61, 0.48), (1.28, 0.2), (2.35, 0.08)] {
            let a = (q.x * 0.86 + q.y * 0.51) * frequency;
            let b = (q.y * 0.86 - q.x * 0.51) * frequency;
            q += vec2((a + b.sin()).sin(), (b - a.cos()).cos()) * amplitude;
        }

        // Pair the major ranges, leaving smaller gullies unique to each side.
        let (ridges, opposite) = match self {
            Self::HalfTurn(lines) => (lines, -q),
            Self::EastWest(lines) => (lines, vec2(-q.x, q.y)),
        };
        high_ground(ridges, q).max(high_ground(ridges, opposite))
    }
}

fn high_ground(ridges: &[Ridge], q: Vec2) -> f32 {
    let mut height: f32 = 0.;
    for line in ridges {
        for pair in line.windows(2) {
            let [(x, z, h, r), (end_x, end_z, end_h, end_r)] = [pair[0], pair[1]];
            let delta = q - vec2(x as f32, z as f32);
            let axis = vec2((end_x - x) as f32, (end_z - z) as f32);
            let t = (delta.dot(axis) / axis.length_squared()).clamp(0., 1.);
            let along = smooth(t);
            let radius = r + (end_r - r) * along;
            let distance_sq = (delta - axis * t).length_squared();
            if distance_sq < radius * radius {
                let crest = h + (end_h - h) * along;
                // A distinct spine, easing into low ground at the toes.
                let u = 1. - distance_sq.sqrt() / radius;
                height = height.max(crest * u * u * (2. - u));
            }
        }
    }
    height
}

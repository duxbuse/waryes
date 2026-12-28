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

/// Grade the work sites on the same grid that drives fire, movement and
/// the rendered surface. Local dimensions and levels are in playable metres.
pub(super) fn grade(board: usize, p: Vec2, y: f32, unit: f32, cover: &mut f32) -> f32 {
    let (level, outside, transition) = match board {
        1 => {
            // A broad processional terrace below the cathedral crest.
            let d = (p - vec2(0., -300.)).abs() - vec2(400., 200.);
            (348., d.max_element(), 550.)
        }
        2 => {
            // Work back into the hillside. The exposed rock steps down
            // toward the machinery while the haul lane exits to the south
            // (north at the limestone pit).
            let north = p.y < 0.;
            let centre = if north {
                vec2(88., -6660.)
            } else {
                vec2(-249., 6640.)
            };
            let q = (p - centre)
                / if north {
                    vec2(380., 180.)
                } else {
                    vec2(440., 195.)
                };
            let radius = q.length();
            let floor = if north { 209. } else { 330. };
            let bench = 24. * smooth((radius - 0.46) / 0.23) + 29. * smooth((radius - 0.82) / 0.22);
            *cover *= smooth((radius - 1.24) / 0.65);
            // Limit the cut where the hill continues to rise above the
            // final bench. A fixed blend width makes this face too steep.
            let allowed = (radius - 1.24).max(0.) * 160. * unit;
            let lip = unit * (floor + bench);
            return y.clamp(lip - allowed, lip + allowed);
        }
        3 => {
            // Step the ferry landings down towards the narrows.
            let d = (vec2(p.x.abs(), p.y) - vec2(1880., -800.)).abs() - vec2(270., 180.);
            (139. + (p.x.abs() - 1800.) * 0.114, d.max_element(), 410.)
        }
        _ => return y,
    };
    y + (unit * level - y) * (1. - smooth(outside / transition))
}

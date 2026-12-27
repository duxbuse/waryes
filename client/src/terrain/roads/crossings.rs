//! Stop paint at the actual edges of intersecting roads and railways.
//! Distances along the current road are measured in design metres.
use super::*;

struct Crossing {
    distance: f32,
    clearance: f32,
    rail: bool,
}

fn crossing(
    [a, b]: [Vec2; 2],
    [c, d]: [Vec2; 2],
    width: f32,
    other_width: f32,
    rail: bool,
) -> Option<Crossing> {
    let u = (b - a).normalize();
    let v = (d - c).normalize();
    let sine = u.perp_dot(v);
    if sine.abs() < 0.001 {
        return None;
    }
    let distance = (c - a).perp_dot(v) / sine;
    let along = (c - a).perp_dot(u) / sine;
    if distance < -0.05
        || distance > a.distance(b) + 0.05
        || along < -0.05
        || along > c.distance(d) + 0.05
    {
        return None;
    }
    // Two streets touching end to end make a shallow bend. Their
    // infinite lines would overlap for hundreds of metres beyond the bend.
    let bend = (a.distance(c).min(b.distance(d)) < 0.05 && u.dot(v) < -0.8)
        || (a.distance(d).min(b.distance(c)) < 0.05 && u.dot(v) > 0.8);
    if bend && !rail {
        return None;
    }
    // Allow for the outside edge line on oblique approaches.
    let extent = 0.5 * (other_width + width * u.dot(v).abs()) / sine.abs();
    Some(Crossing {
        distance,
        clearance: extent + 4.,
        rail,
    })
}

impl Board {
    pub(super) fn lane_paint(&self, land: &mut Batch, lane: [Vec2; 2], width: f32) {
        let [a, b] = lane.map(|p| p * self.scale);
        let mut cuts = Vec::new();
        for (edges, other_width) in [
            (&self.map.roads, highway_width(self.map)),
            (&self.map.secondary_roads, LOCAL_PAVEMENT),
        ] {
            for &edge in edges {
                if let Some(gap) = crossing([a, b], edge.map(Vec2::from), width, other_width, false)
                {
                    cuts.push(gap);
                }
            }
        }
        let railway = self.map.railway();
        for edge in railway
            .paths()
            .flat_map(|path| path.array_windows::<2>().copied())
            .chain(railway.stops.iter().map(maps::Stop::span))
        {
            if let Some(gap) = crossing([a, b], edge, width, 32., true) {
                cuts.push(gap);
            }
        }
        cuts.sort_unstable_by(|l, r| {
            (l.distance - l.clearance).total_cmp(&(r.distance - r.clearance))
        });
        let dir = (b - a).normalize() / self.scale;
        let side = dir.perp();
        let at = |distance: f32, offset: f32| lane[0] + dir * distance + side * offset;
        let length = a.distance(b);
        let mut strip = |from: f32, to: f32, offset: f32, w: f32, h, paint| {
            let l = offset - w * 0.5;
            let r = offset + w * 0.5;
            self.drape(
                land,
                [at(from, l), at(from, r), at(to, r), at(to, l)],
                h,
                paint,
            );
        };
        let mut start: f32 = 0.;
        let mut rail_exit = false;
        for gap in cuts.into_iter().chain([Crossing {
            distance: length,
            clearance: 0.,
            rail: false,
        }]) {
            let end = (gap.distance - gap.clearance).min(length);
            if end - start > 2. {
                if width == highway_width(self.map) {
                    strip(start, end, 0., 0.65, 0.57, 0xc9a96b);
                    for side in [-1., 1.] {
                        strip(start, end, side * width * 0.43, 0.66, 0.58, 0xbbb7aa);
                    }
                } else {
                    strip(start, end, 0., 0.35, 0.50, 0xc5ab77);
                }
                // Stop bars are confined to the approaching half of the road.
                if end - start > 8. {
                    let paint = 0xd6c9aa;
                    if rail_exit {
                        strip(
                            start + 1.,
                            start + 2.,
                            -width * 0.25,
                            width * 0.39,
                            0.59,
                            paint,
                        );
                    }
                    if gap.rail {
                        strip(end - 2., end - 1., width * 0.25, width * 0.39, 0.59, paint);
                    }
                }
            }
            let exit = gap.distance + gap.clearance;
            if gap.rail {
                // A concrete crossing pan under the rails and above the asphalt.
                strip(
                    (end + 3.).max(0.),
                    (exit - 3.).min(length),
                    0.,
                    width + 4.,
                    0.42,
                    0x88817a,
                );
            }
            if exit > start {
                start = exit;
                rail_exit = gap.rail;
            }
        }
    }
}

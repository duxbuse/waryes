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
        // The Crown's flush stone courts replace the asphalt at the
        // four gateways. Keep the stop bars clear of the inlaid ring.
        let court = |p: Vec2| self.id == 4 && matches!(p.abs().to_array(), [18., 0.] | [6., 5.]);
        let length = a.distance(b);
        let unit = self.scale / water::METRES;
        for (p, distance) in [(lane[0], 0.), (lane[1], length)] {
            if court(p) {
                cuts.push(Crossing {
                    distance,
                    clearance: 29. * unit,
                    rail: false,
                });
            }
        }
        cuts.sort_unstable_by(|l, r| {
            (l.distance - l.clearance).total_cmp(&(r.distance - r.clearance))
        });
        let dir = (b - a).normalize() / self.scale;
        let side = dir.perp();
        let at = |distance: f32, offset: f32| lane[0] + dir * distance + side * offset;
        let strip = |land: &mut Batch, from: f32, to: f32, offset: f32, w: f32, h, paint| {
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
                    // Tyres fan out and the dark wheel polish dissolves as
                    // cars take different lines through the turning area.
                    let tracks = land.points.len();
                    let asphalt = 0x49494c;
                    let worn = if self.id == 3 { 0x34373c } else { 0x414145 };
                    for offset in [-0.31, -0.17, 0.17, 0.31] {
                        let l = width * offset - 0.775 * unit;
                        let r = width * offset + 0.775 * unit;
                        let fade = ((11. + 13. * offset) * unit).min((end - start) * 0.45);
                        let line = [start, start + fade, end - fade, end];
                        for &[from, to] in line.array_windows() {
                            let corners = [at(from, l), at(from, r), at(to, r), at(to, l)];
                            self.drape_surface(corners, 0.414, |tri| {
                                let paint = tri.map(|p| {
                                    let t = (p.xz() - lane[0]).dot(dir) * self.scale * self.scale;
                                    mix(
                                        asphalt,
                                        worn,
                                        ((t - start).min(end - t) / fade).clamp(0., 1.),
                                    )
                                });
                                let [p, q, r] = tri;
                                land.colored_tri(p, q, r, paint);
                            });
                        }
                    }
                    land.paving(tracks, self.id);
                    if end - start > 18. * unit {
                        for (p, edge, sign) in [(lane[0], start, 1.), (lane[1], end, -1.)] {
                            if !court(p)
                                || (if sign > 0. { edge } else { length - edge }) > 78. * unit
                            {
                                continue;
                            }
                            let offset = -sign * width * 0.225;
                            let at = |d: f32| edge + sign * d * unit;
                            strip(land, at(0.), at(1.2), offset, width * 0.37, 0.62, 0xe6d7b9);
                            for d in [6., 10., 14.] {
                                strip(
                                    land,
                                    at(d),
                                    at(d + 0.75),
                                    offset,
                                    width * 0.31,
                                    0.62,
                                    0xbfa772,
                                );
                            }
                        }
                    }
                    strip(land, start, end, 0., 0.65, 0.57, 0xc9a96b);
                    // Stagger the white edges on the way into a crossing.
                    // Leave the outbound half open. Rails and the fort courts
                    // already carry their own stop bars.
                    for sign in [-1., 1.] {
                        let offset = sign * width * 0.43;
                        let approach = if sign > 0. {
                            end < length && !gap.rail && !court(lane[1])
                        } else {
                            start > 0. && !rail_exit && !court(lane[0])
                        };
                        if !approach || end - start < 24. * unit {
                            strip(land, start, end, offset, 0.66, 0.58, 0xbbb7aa);
                            continue;
                        }
                        let edge = if sign > 0. { end } else { start };
                        let d = |back: f32| edge - sign * back * unit;
                        let run = |land: &mut Batch, a: f32, b: f32| {
                            strip(land, a.min(b), a.max(b), offset, 0.66, 0.58, 0xbbb7aa)
                        };
                        run(land, if sign > 0. { start } else { end }, d(14.));
                        for back in [3., 7., 11.] {
                            run(land, d(back), d(back + 2.2));
                        }
                        for i in 0..4 {
                            let across = (0.093 + 0.098 * i as f32) * width;
                            strip(
                                land,
                                d(1.).min(d(1.94)),
                                d(1.).max(d(1.94)),
                                sign * across,
                                0.069 * width,
                                0.61,
                                0xd4cbbb,
                            );
                        }
                    }
                } else {
                    strip(land, start, end, 0., 0.35, 0.50, 0xc5ab77);
                }
                // Stop bars are confined to the approaching half of the road.
                if end - start > 8. {
                    let paint = 0xd6c9aa;
                    if rail_exit {
                        strip(
                            land,
                            start + 1.,
                            start + 2.,
                            -width * 0.25,
                            width * 0.39,
                            0.59,
                            paint,
                        );
                    }
                    if gap.rail {
                        strip(
                            land,
                            end - 2.,
                            end - 1.,
                            width * 0.25,
                            width * 0.39,
                            0.59,
                            paint,
                        );
                    }
                }
            }
            let exit = gap.distance + gap.clearance;
            if gap.rail {
                // Keep the running surface continuous under the rails. A light
                // pan over the length of an oblique crossing reads as a gap.
                // Side streets must stay below a crossing on the highway.
                let highway = width == highway_width(self.map);
                let from = (end + 3.).max(0.);
                let to = (exit - 3.).min(length);
                strip(
                    land,
                    from,
                    to,
                    0.,
                    width,
                    if highway { 0.42 } else { 0.385 },
                    0x46464a,
                );
                if highway {
                    for sign in [-1., 1.] {
                        strip(land, from, to, width * 0.47 * sign, 1.2, 0.438, 0x6a6661);
                    }
                }
            }
            if exit > start {
                start = exit;
                rail_exit = gap.rail;
            }
        }
    }
}

#[test]
fn crown_crossing_has_continuous_asphalt_beneath_the_rails() {
    let board = Board::new(4);
    let mut pan = Batch::default();
    board.lane_paint(
        &mut pan,
        [vec2(-6., -5.), vec2(6., 5.)],
        highway_width(board.map),
    );
    // At a shallow angle the rectangular concrete pad used to blank out
    // nearly an entire block of asphalt instead of just the rail bed.
    let mut observed = false;
    for (p, colour) in pan.points.iter().zip(&pan.colors) {
        let p = Vec3::from(*p);
        if ((p.y - board.surface(p.xz())) * board.scale - 0.42).abs() < 0.006 {
            observed = true;
            assert!(colour[0] < 0.11, "light pan breaks the road at {p}");
        }
    }
    assert!(observed);
}

#[test]
fn each_fort_highway_has_an_inbound_stop_bar_outside_the_court() {
    let board = Board::new(4);
    for fort in [vec2(-18., 0.), vec2(18., 0.)] {
        for &road in &board.map.roads {
            let lane = road.map(|p| Vec2::from(p) / board.scale);
            if !lane.contains(&fort) {
                continue;
            }
            let mut paint = Batch::default();
            board.lane_paint(&mut paint, lane, highway_width(board.map));
            assert!(
                paint.points.iter().any(|&[x, y, z]| {
                    let p = vec2(x, z);
                    let lift = (y - board.surface(p)) * board.scale;
                    let distance = fort.distance(p) * water::METRES;
                    (0.6..0.64).contains(&lift) && (25.0..80.).contains(&distance)
                }),
                "missing gate stop bar on {lane:?}"
            );
        }
    }
}

#[test]
fn island_junctions_have_fading_tracks_and_an_inbound_give_way_line() {
    let board = Board::new(0);
    let mut paint = Batch::default();
    for &road in &board.map.roads {
        let lane = road.map(|p| Vec2::from(p) / board.scale);
        board.lane_paint(&mut paint, lane, highway_width(board.map));
    }
    let mut fades = 0;
    let mut bars = 0;
    for (tri, tint) in paint
        .points
        .as_chunks::<3>()
        .0
        .iter()
        .zip(paint.colors.as_chunks::<3>().0)
    {
        let [x, y, z] = tri[0];
        let lift = (y - board.surface(vec2(x, z))) * board.scale;
        if (0.41..0.419).contains(&lift) && tint.iter().any(|t| *t != tint[0]) {
            fades += 1;
        }
        if (0.605..0.615).contains(&lift) {
            bars += 1;
        }
    }
    assert!(
        fades > 24 && bars > 12,
        "{fades} tapered triangles, {bars} pieces of approach paint"
    );
}

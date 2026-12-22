//! Fixed freight corridors. Each entry connects running lines at the west
//! or east end of two stations. Intermediate points are bends in atlas units.
//! Railway decks are scenery and never grant road access across water.
use super::{COUNT, Map};
use glam::{Vec2, vec2};
#[derive(Clone, Copy)]
enum End {
    W(usize),
    E(usize),
}
use End::*;
impl End {
    fn id(self) -> usize {
        match self {
            W(n) | E(n) => n,
        }
    }
    fn dir(self) -> f32 {
        if matches!(self, W(_)) { -1. } else { 1. }
    }
}

type Link = (End, End, &'static str, &'static [(f32, f32)]);
const CORRIDORS: [&[Link]; COUNT] = [
    // Black Isle. The grain train shares the steel line over both channels.
    &[
        (W(1), W(22), "Grain", &[(-32.2, -19.), (-32.2, 4.87)]),
        (
            E(22),
            W(23),
            "Steel",
            &[(-22., 4.87), (-16.5, -1.7), (15., -1.7), (21., -3.13)],
        ),
        (
            E(23),
            E(7),
            "Market goods",
            &[(34., -3.13), (35.7, -16.), (35.7, -26.)],
        ),
        (W(7), W(8), "Grain", &[(21., -25.66), (20.7, -21.78)]),
    ],
    // Cinder Ward. Glass, food and manufactured goods circulate via the
    // north exchange. Return freight crosses the canals below the depots.
    &[
        (
            W(52),
            W(27),
            "Metalwork",
            &[(-25.6, 37.87), (-25.6, 27.), (-30.5, 23.), (-30.5, 17.3)],
        ),
        (E(27), W(25), "Machinery", &[(-23., 17.3), (-20., 16.)]),
        (
            E(25),
            E(13),
            "Grain",
            &[
                (-12.5, 16.78),
                (-12.5, 4.),
                (-18., 1.6),
                (-25.8, 1.6),
                (-25.8, -2.58),
            ],
        ),
        (
            W(13),
            W(1),
            "Sheet steel",
            &[(-33.8, -3.23), (-33.8, -27.13)],
        ),
        (
            E(1),
            W(38),
            "Steel",
            &[
                (-25.5, -27.13),
                (-23.7, -26.2),
                (-21.5, -26.2),
                (-14., -19.23),
            ],
        ),
        (E(38), W(41), "City freight", &[(0., -19.23), (0., -15.23)]),
        (E(41), W(31), "Grain", &[(8., -15.23), (12., -14.)]),
        (E(31), W(57), "Grain", &[(23., -14.), (28., -10.13)]),
        (
            E(57),
            E(18),
            "Imports",
            &[(39.7, -10.13), (39.7, 1.6), (36., 1.6), (33., 4.77)],
        ),
        (
            W(18),
            W(7),
            "Steel",
            &[(25.85, 5.42), (25.85, 20.), (24.85, 24.), (24.85, 29.42)],
        ),
        (
            E(7),
            E(53),
            "Exports",
            &[(31., 28.87), (31., 34.8), (25.6, 34.8), (25.6, 37.87)],
        ),
        (
            W(53),
            E(52),
            "Port freight",
            &[(17., 37.87), (11., 41.6), (-11., 41.6), (-17., 37.87)],
        ),
    ],
    // Iron Basin. The two smelters serve the central city and export port.
    &[
        (E(10), E(4), "Grain", &[(-20., 17.), (-20., 10.35)]),
        (W(4), W(2), "Machinery", &[(-33.95, 10.35), (-33.95, -4.13)]),
        (E(2), W(0), "Ore", &[(-27., -4.13), (-26., -8.6)]),
        (E(0), W(12), "Ore", &[(-20., -8.6), (-15., -2.13)]),
        (
            E(12),
            W(17),
            "Steel",
            &[(-1., -2.13), (1., -1.1), (5.35, -1.1), (5.35, -2.58)],
        ),
        (
            E(17),
            W(13),
            "Steel",
            &[(11.6, -3.23), (11.6, 0.75), (5.35, 0.75), (5.35, 3.87)],
        ),
        (E(13), W(1), "Steel", &[(15., 3.87), (20., 11.4)]),
        (E(1), W(3), "Exports", &[(27., 11.4), (29., 5.87)]),
    ],
    // Bleak Sound. Timber goes to the west pier, grain crosses the pass
    // above the head of the fjord, and the steelworks ship via Breakwater.
    &[
        (E(27), W(10), "Timber", &[(-33., 9.22), (-30., 22.2)]),
        (
            E(10),
            W(21),
            "Milled timber",
            &[(-24., 22.2), (-24., 10.87)],
        ),
        (E(21), E(17), "Grain", &[(-11.1, 10.87), (-11.1, -11.)]),
        (
            W(17),
            W(13),
            "Grain",
            &[(-19.6, -11.), (-19.6, -26.), (-14., -32.)],
        ),
        (E(13), W(14), "Grain", &[]),
        (
            E(14),
            E(18),
            "Grain",
            &[(16., -32.), (20., -27.), (20., -15.), (18., -9.)],
        ),
        (W(18), W(22), "Exports", &[(11.1, -9.), (11.1, 10.87)]),
        (E(22), W(28), "Steel", &[(27., 10.87), (33., 8.87)]),
        (
            E(28),
            E(11),
            "Mill supplies",
            &[(41., 8.87), (41., 18.), (36., 22.2)],
        ),
    ],
    // The Crown. Two farming belts feed the capitals between the lakes.
    &[
        (E(10), W(6), "Grain", &[(-33., 18.87), (-31., 16.)]),
        (
            E(6),
            W(16),
            "Grain",
            &[(-25.8, 15.22), (-26.3, 10.), (-24.6, 4.), (-19., 2.)],
        ),
        (E(16), W(22), "Grain", &[(-9., 2.), (-6., 3.77)]),
        (E(22), W(23), "City freight", &[(0., 3.77), (0., -2.23)]),
        (E(23), W(17), "Grain", &[]),
        (
            E(17),
            W(7),
            "Grain",
            &[(18., -2.), (25.7, -5.), (25.7, -16.)],
        ),
        (E(7), W(11), "Steel", &[(31., -16.), (34., -17.13)]),
    ],
];

// The two exits on each board continue past the brass boundary, into
// the apron beyond play. Cinder Ward has a complete loop with two turnouts.
type Exit = (End, &'static str, &'static [(f32, f32)]);
const EXITS: [[Exit; 2]; COUNT] = [
    [
        (
            E(1),
            "North line",
            &[(-19., -19.), (-16.6, -23.), (-16.6, -50.12)],
        ),
        (
            E(8),
            "East line",
            &[(33., -21.), (38., -22.5), (50.12, -22.5)],
        ),
    ],
    [
        (
            W(1),
            "West line",
            &[(-32., -27.13), (-35., -24.5), (-50.12, -24.5)],
        ),
        (
            E(57),
            "East line",
            &[(39., -10.13), (42., -13.), (50.12, -13.)],
        ),
    ],
    [
        (
            W(10),
            "West line",
            &[(-31., 17.), (-36., 13.), (-50.12, 13.)],
        ),
        (E(3), "East line", &[(39., 5.87), (45., 11.), (50.12, 11.)]),
    ],
    [
        (
            W(27),
            "West line",
            &[(-42., 9.22), (-46., 6.), (-50.12, 6.)],
        ),
        (
            W(11),
            "East line",
            &[
                (20., 22.2),
                (19., 25.),
                (21., 27.),
                (27., 27.),
                (35., 25.),
                (50.12, 25.),
            ],
        ),
    ],
    [
        (
            W(10),
            "West line",
            &[(-42., 18.87), (-46., 22.), (-50.12, 22.)],
        ),
        (
            E(11),
            "East line",
            &[(43., -17.13), (46., -20.), (50.12, -20.)],
        ),
    ],
];

#[derive(Debug)]
pub struct Extension {
    pub from: usize,
    pub line: &'static str,
    pub path: Vec<Vec2>,
}

#[derive(Debug)]
pub struct Route {
    pub from: usize,
    pub to: usize,
    pub goods: &'static str,
    pub path: Vec<Vec2>,
}
#[derive(Debug)]
pub struct Stop {
    pub id: usize,
    pub at: Vec2,
    half: f32,
    pub linked: [bool; 2],
    access: Option<Vec2>,
}
impl Stop {
    pub fn contains(&self, p: Vec2) -> bool {
        (self.at - p).abs().cmple(vec2(self.half, 120.)).all()
    }
    pub fn span(&self) -> [Vec2; 2] {
        [self.point(-1.), self.point(1.)]
    }
    fn point(&self, dir: f32) -> Vec2 {
        self.at + Vec2::X * dir * self.half
    }
}
#[derive(Debug, Default)]
pub struct Railway {
    pub routes: Vec<Route>,
    pub extensions: Vec<Extension>,
    pub stops: Vec<Stop>,
}

impl Railway {
    pub(super) fn resize(&mut self, factor: f32) {
        for stop in &mut self.stops {
            stop.at *= factor;
            stop.half *= factor;
            stop.access = stop.access.map(|v| v * factor);
        }
        for path in self
            .routes
            .iter_mut()
            .map(|r| &mut r.path)
            .chain(self.extensions.iter_mut().map(|e| &mut e.path))
        {
            for p in path {
                *p *= factor;
            }
        }
    }
}
impl Map {
    pub fn railway(&self) -> &Railway {
        &self.railway
    }
}

// Ease each turn into the next tangent with a quadratic arc. Keep a short
// straight on each end so both rails meet their counterparts in the yard.
fn rounded(knots: &[Vec2]) -> Vec<Vec2> {
    let mut path = vec![knots[0]];
    for &[a, b, c] in knots.array_windows::<3>() {
        let trim = (a.distance(b).min(c.distance(b)) * 0.43).min(1700.);
        let u = b + (a - b).normalize() * trim;
        let v = b + (c - b).normalize() * trim;
        let angle = (b - a).angle_to(c - b).abs();
        if angle < 0.01 {
            continue;
        }
        let n = (angle * 10.).ceil() as usize;
        for i in 0..=n {
            let t = i as f32 / n as f32;
            path.push(u.lerp(b, t).lerp(b.lerp(v, t), t));
        }
    }
    path.push(*knots.last().unwrap());
    path
}

impl Railway {
    pub(super) fn read(map: &Map, index: usize) -> Self {
        let scale = map.size / 100.;
        let mut rail = Self::default();
        for &(start, end, goods, via) in CORRIDORS[index] {
            let mut portal = |edge: End| {
                let id = edge.id();
                let site = &map.buildings[id];
                let [w, d] = site.size;
                let pos = Vec2::from(site.pos);
                let stop = if let Some(i) = rail.stops.iter().position(|s| s.id == id) {
                    &mut rail.stops[i]
                } else {
                    // City tracks already exist 16 m north and 4 m south of
                    // the yard centre. Country stations have a loading apron
                    // just off the end of the north or south town street.
                    let (at, half) = if site.settlement.is_city() {
                        (pos + vec2(0., 3. * d / 7. - 6.), w * 0.5 - 30.)
                    } else {
                        let north = matches!(
                            (index, id),
                            (0, 8) | (2, 10) | (3, 13 | 14 | 17) | (4, 6 | 17)
                        );
                        let side = if north { -1. } else { 1. };
                        (pos + vec2(-w / 14., side * (d * 0.5 + 300.)), 330.)
                    };
                    let access = (!site.settlement.is_city()).then(|| {
                        let end = vec2(at.x, at.y + (pos.y - at.y).signum() * 300.);
                        at.midpoint(end)
                    });
                    rail.stops.push(Stop {
                        id,
                        at,
                        half,
                        linked: [false; 2],
                        access,
                    });
                    rail.stops.last_mut().unwrap()
                };
                stop.linked[usize::from(edge.dir() > 0.)] = true;
                stop.point(edge.dir())
            };
            let (a, z) = (portal(start), portal(end));
            let lead = ((a - z).length() * 0.15).clamp(160., 310.);
            let mut knots = vec![a, a + Vec2::X * start.dir() * lead];
            knots.extend(via.iter().map(|&(x, y)| vec2(x, y) * scale));
            knots.extend([z + Vec2::X * end.dir() * lead, z]);
            rail.routes.push(Route {
                from: start.id(),
                to: end.id(),
                goods,
                path: rounded(&knots),
            });
        }
        for (end, line, via) in EXITS[index] {
            let stop = rail
                .stops
                .iter_mut()
                .find(|s| s.id == end.id())
                .expect("off-map station");
            let mut start = stop.point(end.dir());
            let connected = &mut stop.linked[usize::from(end.dir() > 0.)];
            let along = Vec2::X * end.dir();
            if *connected {
                // Take the branch on the straight tangent beyond the shed.
                start += along * 100.;
            }
            *connected = true;
            let mut knots = vec![start, start + along * 250.];
            knots.extend(via.iter().map(|&(x, y)| vec2(x, y) * scale));
            rail.extensions.push(Extension {
                from: stop.id,
                line,
                path: rounded(&knots),
            });
        }
        rail
    }

    pub fn paths(&self) -> impl Iterator<Item = &[Vec2]> {
        self.routes
            .iter()
            .map(|r| r.path.as_slice())
            .chain(self.extensions.iter().map(|r| r.path.as_slice()))
    }

    // Exact segment vs axis-aligned rectangle. The broad phase also
    // excludes long diagonals whose bounding boxes contain an entire farm.
    pub fn intersects(&self, centre: Vec2, half_size: Vec2, margin: f32) -> bool {
        let pad = half_size + Vec2::splat(margin);
        if self.stops.iter().any(|s| {
            (s.at - centre).abs().cmple(pad + vec2(s.half, 120.)).all()
                || s.access
                    .is_some_and(|r| (r - centre).abs().cmple(pad + vec2(12., 162.)).all())
        }) {
            return true;
        }
        let half = pad + Vec2::splat(17.);
        self.paths().any(|path| {
            path.array_windows::<2>().any(|&[a, b]| {
                if a.min(b).cmpgt(centre + half).any() || a.max(b).cmplt(centre - half).any() {
                    return false;
                }
                let n = (b - a).perp();
                n.dot(centre - a).abs() <= n.abs().dot(half)
            })
        })
    }
}

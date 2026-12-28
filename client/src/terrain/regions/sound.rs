//! Salt, ploughed snow and worn approaches around the Sound.
use super::*;
mod waterfront;
pub(super) fn gateways(board: &Board, geo: &mut Geometry) {
    waterfront::ferry(board, geo);
    for side in [-1., 1.] {
        ramp_bank(board, &mut geo.land, side);
    }
}

// Wind breaks the ploughed bank into shallow ridges on the outside of
// each return sweep. Follow the same arc as the gravel beneath the snow.
fn ramp_bank(board: &Board, land: &mut Batch, side: f32) {
    let ramp = vec2(side * 6400., -4600.);
    let fork = vec2(side * 3600., -6800.);
    let a = ramp.lerp(fork, 0.09);
    let b = ramp.lerp(fork, 0.006);
    let axis = (b - a).normalize();
    let section = |i| {
        let t = i as f32 / 46.;
        let p = a.lerp(b, t);
        let edge = 48. * turnout_arc(t);
        let hash = woods::pattern(p.round().as_ivec2());
        let wave = woods::byte(hash, 1);
        let at = |d: f32, h| {
            let q = (p + axis.perp() * d) / METRES;
            point(q, board.surface(q) + h / METRES)
        };
        let lift = (edge - 27.).clamp(0., 10.) * 0.1;
        [
            at(edge - 11. + wave * 5., 0.),
            at(
                edge - 6. + wave * 4.,
                lift * (0.8 + 1.7 * woods::byte(hash, 2)),
            ),
            at(edge + 4. + wave * 6., 0.),
        ]
    };
    for i in 0..46 {
        let [a, b, c] = section(i);
        let [x, y, z] = section(i + 1);
        if [b, y]
            .iter()
            .all(|v| (v.y - board.surface(v.xz())) * METRES < 0.1)
        {
            continue;
        }
        land.gradient(x, a, b, y, 0x899caa, 0xe8f2f6);
        land.gradient(c, z, y, b, 0xadbcc3, 0xe8f2f6);
    }
}

fn turnout_arc(t: f32) -> f32 {
    blend(t * 4.3) * blend((1. - t) * 3.65)
}

const GRIT: u32 = 0x62636a;
const SALT: u32 = 0xabb5b6;
const OCHRE: u32 = 0xd3a35d;
const SHALE: u32 = 0x59606a;
const TIMBER: u32 = 0x786053;
const GATES: [f32; 3] = [-5200., 0., 4600.];

// Salt and packed snow have the same lighting and grain as the ground.
// Applying the concrete finish here would frost the entire shoulder white.
fn drift(art: &mut Inlay<'_>, corners: [Vec2; 4], lift: f32, paint: impl Fn(Vec2) -> u32) {
    let board = art.board;
    board.drape_surface(corners.map(|v| v / METRES), lift, |tri| {
        if tri
            .iter()
            .any(|v| v.xz().abs().max_element() > 50. || board.shore(v.xz()) <= 0.08)
        {
            return;
        }
        let normals = tri.map(|v| {
            let g = board.gradient(v.xz());
            vec3(-g.x, 1., -g.y).normalize()
        });
        art.land
            .shaded_tri(tri, tri.map(|v| paint(v.xz() * METRES)), normals);
    });
}

impl Board {
    // Twin wheel ruts through compacted slush. Short wedges on either
    // side follow the grade with their own irregular lip of pushed snow.
    pub(in crate::terrain) fn ploughed_lane(&self, land: &mut Batch, a: Vec2, b: Vec2) {
        self.snow_lane(land, a, b, None);
    }

    pub(in crate::terrain) fn snow_lane(
        &self,
        land: &mut Batch,
        a: Vec2,
        b: Vec2,
        junction: Option<Vec2>,
    ) {
        let u = self.scale.recip();
        let length = a.distance(b);
        if length < 10. * u {
            return;
        }
        let axis = (b - a).normalize();
        let width = axis.perp() * u;
        let metres = length * self.scale;
        let n = (metres / 5.).ceil().max(4.) as usize;
        let seed = woods::pattern((a.midpoint(b) * self.scale).round().as_ivec2());
        let phase = woods::byte(seed, 0) * std::f32::consts::TAU;
        let hand = if seed & 1 == 0 { 1. } else { -1. };
        // Keep the surveyed entrances and market turns fixed. Between
        // them both wheels and the pushed banks follow a single sweep.
        let section = |i: usize| {
            let t = i as f32 / n as f32;
            let run = t * metres;
            let edge = run.min(metres - run);
            let straight = a.lerp(b, t);
            let crossing = junction.map_or(f32::INFINITY, |q| q.distance(straight) * self.scale);
            let gap = blend((crossing - 8.) / 8.);
            let arc = (t * std::f32::consts::PI).sin() * blend(crossing / 16.);
            let drift = (metres * 0.039).min(2.6)
                * arc
                * (0.61 * hand + 0.51 * (phase + run * 0.071).sin());
            let centre = straight + width * drift;
            let fade = blend(edge / (metres * 0.32).min(14.));
            let shoulder =
                2.65 + fade * (1.23 + 0.36 * (phase + run * 0.15).cos()) + 0.54 * (1. - gap);
            let gauge = 1.5 + 0.16 * (phase + run * 0.11).sin();
            let rut = |side: f32| {
                let wave = (phase * side + run * 0.21).sin();
                let radius = 0.16 + fade * (0.33 + 0.16 * wave);
                let ink = mix(0x45515a, 0x6c7a84, 0.36 + 0.32 * wave);
                (radius, ink)
            };
            let (l, left) = rut(-1.);
            let (r, right) = rut(1.);
            let transverse = [
                -shoulder,
                -gauge - l,
                -gauge + l,
                gauge - r,
                gauge + r,
                shoulder,
            ]
            .map(|x| centre + width * x);
            let tone = fade * (0.56 + 0.44 * gap);
            let colours =
                [0x89979d, left, 0x788691, right, 0x89979d].map(|ink| mix(0xa2adb1, ink, tone));
            // Drop the windrow below the compacted layer as the plough
            // lifts, with a clear gap for the cross aisle.
            let bank = |side: f32| {
                let offset = phase + side * 1.6;
                let taper = blend((edge - 1.5) / (10. + side * 2.)) * gap;
                let wave = (0.47
                    + 0.28 * (offset + run * 0.14).sin()
                    + 0.15 * (offset * 2. + run * 0.27).cos())
                    * taper;
                let at = |x: f32, h: f32| {
                    let q = centre + width * side * (shoulder + x);
                    point(q, self.surface(q) + h * u)
                };
                [
                    at(-0.06, 0.53 + 0.52 * taper),
                    at(
                        0.04 + 0.42 * taper + wave,
                        0.53 + 0.52 * taper + 2.15 * wave,
                    ),
                    at(0.15 + 1.46 * taper + 2.55 * wave, 0.48),
                ]
            };
            (transverse, colours, [bank(-1.), bank(1.)])
        };
        let mut last = section(0);
        for i in 1..=n {
            let next = section(i);
            let (lo, near, banks) = last;
            let (hi, far, ends) = next;
            for j in 0..5 {
                self.drape_surface([lo[j], hi[j], hi[j + 1], lo[j + 1]], 1.06, |tri| {
                    let shades = tri.map(|v| {
                        let t = (v.xz() - lo[j]).dot(axis) * n as f32 / length;
                        mix(near[j], far[j], t.clamp(0., 1.))
                    });
                    land.colored_tri(tri[0], tri[1], tri[2], shades);
                });
            }
            for side in 0..2 {
                let [p, q, r] = banks[side];
                let [x, y, z] = ends[side];
                if [q, y]
                    .into_iter()
                    .all(|v| v.y - self.surface(v.xz()) < 0.55 * u)
                {
                    continue;
                }
                let mut face = |a, b, c, d, ink| {
                    if side == 1 {
                        land.gradient(a, b, c, d, ink, 0xd3e3ed);
                    } else {
                        land.gradient(b, a, d, c, ink, 0xd3e3ed);
                    }
                };
                face(x, p, q, y, 0x8495a1);
                face(r, z, y, q, 0xa1b4c1);
            }
            last = next;
        }
    }
}

// Feather each shoulder into the terrain. A dark wet lip catches the grit
// closest to the road. Wind thickens the pale bank on the leeward side.
fn verge(art: &mut Inlay<'_>, a: Vec2, b: Vec2, width: f32, colour: u32) {
    let count = (a.distance(b) / 59.).ceil() as u32;
    let across = (b - a).normalize().perp();
    let start = art.land.points.len();
    let board = art.board;
    for side in [-1., 1.] {
        let offset = across * side;
        let section = |i: u32| {
            let t = i as f32 / count as f32;
            let p = a.lerp(b, t);
            let snow = grain::pigment(p / 3800. + side * 0.13, 32, 32);
            let depth = width * (0.41 + 0.47 * snow + 0.07 * side);
            let span = 5. + depth * blend(t.min(1. - t) * 9.);
            [p, p + offset * span]
        };
        for i in 0..count {
            let [l, m] = section(i);
            let [x, y] = section(i + 1);
            let d = x - l;
            drift(art, [l, m, y, x], 0.062, |p| {
                let t = ((p - l).dot(d) / d.length_squared()).clamp(0., 1.);
                let radius = (m - l).lerp(y - x, t).length();
                let f = (p - l).dot(offset) / radius;
                let wet = grain::pigment(p / 5950., 64, 64);
                let snow = blend(f * 1.42 + wet + 0.11 * side);
                let ink = mix(colour, SALT, 0.78 * snow);
                let q = p / METRES;
                let shade = board.hillshade(q, board.surface(q), ink);
                mix(
                    board.rim_colour(q),
                    shade,
                    (1. - blend((f - 0.38) / 0.62)) * 0.89,
                )
            });
        }
    }
    art.land.pasture(start);
}

// A plough pulls off the road in a long arc, leaving a damp track in the
// swept surface and a low bank of churned snow at the far edge.
fn turnout(art: &mut Inlay<'_>, a: Vec2, b: Vec2, depth: f32, paint: u32) {
    let axis = (b - a).normalize();
    let n = axis.perp();
    let board = art.board;
    let count = (a.distance(b) / 11.).ceil().max(10.) as u32;
    let section = |i: u32| {
        let t = i as f32 / count as f32;
        let p = a.lerp(b, t);
        let sweep = turnout_arc(t);
        let far = (depth + 3.5 * grain::pigment(p / 1110., 64, 64)) * sweep;
        let drift = 0.24 + 0.19 * grain::pigment(p / 2870., 64, 64);
        [p, p + n * far, p + n * far * (1. + drift)]
    };
    let start = art.land.points.len();
    for i in 0..count {
        let [l, m, r] = section(i);
        let [x, y, z] = section(i + 1);
        let at = |p: Vec2| ((p - l).dot(axis) / (x - l).length()).clamp(0., 1.);
        drift(art, [l, m, y, x], 0.085, |p| {
            let edge = (m - l).lerp(y - x, at(p)).length();
            let wet = (p - l).dot(n) / edge.max(0.1);
            let scuff = grain::pigment(p / 2010., 64, 64);
            let ash = tint(paint, 0.98 + scuff * 0.38 - 0.07 * wet);
            mix(ash, SALT, 0.83 * blend(3.8 * (wet - 0.6) + scuff * 0.7))
        });
        drift(art, [m, r, z, y], 0.085, |p| {
            let edge = (r - m).lerp(z - y, at(p)).length();
            let f = (p - m.lerp(y, at(p))).dot(n) / edge.max(0.1);
            let slush = mix(SALT, paint, 0.24 + 0.46 * grain::pigment(p / 3600., 64, 64));
            mix(slush, board.rim_colour(p / METRES), blend(f))
        });
    }
    art.land.pasture(start);
    // Follow the curve through both throats and let the road hide the ends.
    for i in 0..count {
        let [l, m, _] = section(i);
        let [x, y, _] = section(i + 1);
        for offset in [-1.75, 1.75] {
            art.strip(
                l.lerp(m, 0.49) + n * offset,
                x.lerp(y, 0.49) + n * offset,
                1.4,
                0.099,
                mix(0x282b33, paint, 0.24),
            );
        }
    }
}

fn pass(art: &mut Inlay<'_>) {
    // Frostgate and the two stations on the sheltered side of the saddle.
    verge(
        art,
        vec2(-1350., -6800.),
        vec2(1400., -6800.),
        58.,
        0x96a1a8,
    );
    turnout(art, vec2(0., -6800.), vec2(0., -7120.), 39., 0x4e5358);
    turnout(art, vec2(-256., -6800.), vec2(-16., -6800.), 25., 0x75868e);
    // The dark Icefalls bend and windward eastern fork.
    for (x, shade) in [(-1., 0x83919a), (1., 0x4d5359)] {
        let fork = vec2(x * 3600., -6800.);
        let slope = vec2(x * 4800., -3600.);
        let ramp = vec2(x * 6400., -4600.);
        verge(art, fork, slope, 52., shade);
        turnout(art, fork, fork.lerp(slope, 0.09), 31., shade);
        // The return plough pulls off on the opposite side at Glacier.
        // A shorter sweep leads into the Sound road at the foot of the ramp.
        verge(art, ramp, ramp.lerp(fork, 0.17), 73., SHALE);
        turnout(
            art,
            ramp.lerp(fork, 0.09),
            ramp.lerp(fork, 0.006),
            48.,
            0x727c84,
        );
        turnout(
            art,
            ramp,
            ramp.lerp(vec2(6600. * x, 1000.), 0.035),
            37.,
            0x5f6974,
        );
        turnout(art, ramp, ramp.lerp(fork, 0.08), 36., shade);
        let gate = vec2(x * 9600., -5200.);
        verge(art, ramp, gate, 42., shade);
        let coast = vec2(x * 5600., 5200.);
        verge(
            art,
            coast,
            vec2(x * 9600., 4600.),
            48.,
            if x < 0. { GRIT } else { SALT },
        );
        turnout(
            art,
            coast,
            coast.lerp(vec2(x * 6600., 1000.), 0.067),
            29.,
            shade,
        );
    }
    verge(art, vec2(-4800., -3600.), vec2(-4200., -2900.), 69., GRIT);
}

// The northern terminals have a queue in the west and signal paint on
// Beacon Rock's side. Freight traffic uses the larger southern bridgeheads.
fn terminals(art: &mut Inlay<'_>) {
    let ferry = vec2(-2400., -800.);
    let beacon = vec2(2400., -800.);
    let west = vec2(-3000., 3600.);
    let east = vec2(3000., 3600.);
    for (p, spacing, ink) in [
        (ferry, 825., SALT),
        (beacon, 885., GRIT),
        (west, 910., TIMBER),
        (east, 725., SHALE),
    ] {
        let end = p - Vec2::X * spacing * p.x.signum();
        verge(art, p, end, 46., ink);
    }

    // The rail line crosses the road 180 m from Ferry. The queue opens
    // beyond the rails and leaves room to merge before the abutment.
    let queue = ferry + vec2(214., 0.);
    turnout(art, queue, queue + vec2(332., 0.), 47., 0x494c53);
    waterfront::marshalling(art);

    // A short signal refuge faces the opposite direction at Beacon.
    let landing = beacon - vec2(215., 0.);
    turnout(art, landing, landing - vec2(238., 0.), 36., 0x414c52);
    for i in 0..6 {
        let mark = landing - vec2(64. + i as f32 * 16., 11.);
        art.strip(
            mark,
            mark + vec2(-11., -17.),
            2.7,
            0.116,
            if i % 3 == 0 { SALT } else { OCHRE },
        );
    }
    verge(art, vec2(1800., -840.), vec2(1800., -1350.), 24., 0x6c757a);
    turnout(art, vec2(1800., -840.), vec2(1800., -1020.), 23., 0x46515d);

    // The west yard has a wide timber bunk and a smaller overflow bay.
    // Stagger the ends of the paired skids, with wet bark between them.
    let bunk = west + vec2(82., 0.);
    turnout(art, bunk, bunk + vec2(323., 0.), 62., 0x775e4d);
    turnout(
        art,
        bunk + vec2(536., 0.),
        bunk + vec2(333., 0.),
        33.,
        0x64584c,
    );
    for (start, end, y, angle) in [
        (87., 223., 14., 3.),
        (104., 238., 32., -4.),
        (73., 221., 44., 2.),
    ] {
        let a = bunk + vec2(start, y);
        let b = bunk + vec2(end, y + angle);
        art.strip(a, b, 10., 0.105, 0x645044);
        for side in [-1., 1.] {
            let dy = Vec2::Y * 3.4 * side;
            art.strip(a + dy, b + dy, 1.9, 0.116, 0x3c3938);
        }
        for t in [0.09, 0.88] {
            let p = a.lerp(b, t);
            art.strip(p - Vec2::Y * 5., p + Vec2::Y * 5., 3.2, 0.122, 0xa58360);
        }
    }

    // The east crane's steel rails bracket a series of rust-stained bays.
    let gantry = east - vec2(46., 0.);
    turnout(art, gantry, gantry - vec2(359., 0.), 65., 0x505860);
    for h in [15., 54.] {
        let start = gantry - vec2(83., h);
        let end = gantry - vec2(262., h);
        art.strip(start, end, 6., 0.11, 0x985c42);
        art.strip(start, end, 2.3, 0.126, 0x343842);
    }
    for i in 0..5 {
        let p = gantry - vec2(98. + i as f32 * 32., 21.);
        if i == 1 || i == 3 {
            art.rect(p - vec2(15., 13.), vec2(25., 22.), 0.108, 0x74584a);
        }
        art.strip(p, p - vec2(0., 26.), 1.4, 0.114, OCHRE);
        art.strip(p, p - vec2(9., 0.), 1.4, 0.127, OCHRE);
    }
}

fn sidings(art: &mut Inlay<'_>) {
    let scale = METRES / art.board.scale;
    for stop in &art.board.map.railway().stops {
        let district = &art.board.map.buildings[stop.id];
        let ink = match district.name {
            "Timberhook" | "Sawbridge" => TIMBER,
            "Stormforge" => 0x393b44,
            "Spruce Mill" => 0x535660,
            "Winter Rye" | "North Acre" => 0x818c97,
            _ => continue,
        };
        let p = stop.at * scale;
        let town = Vec2::from(district.pos) * scale;
        let to = p.lerp(town, 0.81);
        verge(art, p, to, 86., ink);
        art.rect(p, vec2(290., 108.), 0.074, tint(ink, 0.83));
        turnout(art, p, to, 29., ink);
    }
    verge(art, vec2(6700., 966.), vec2(8690., 304.), 62., 0x8b989e);
    verge(art, vec2(-6720., 960.), vec2(-8280., 440.), 36., GRIT);
    // Approach to Tar Wharf runs across the narrow shingle south of the tanks.
    let wharf = vec2(-4600., 6550.);
    let beach = vec2(-4350., 6880.);
    verge(art, wharf, beach, 39., SHALE);
    art.strip(wharf, beach, 9., 0.087, 0x4f4b4b);
    turnout(art, wharf.lerp(beach, 0.41), beach, 24., TIMBER);
}

pub(super) fn draw(art: &mut Inlay<'_>) {
    pass(art);
    terminals(art);
    sidings(art);
}

// Leave the ploughed ground clear of purely decorative crops and rail fences.
// Working farms, garrison footprints and movement costs are independent.
pub(super) fn prepared(p: Vec2) -> bool {
    let x = p.x.abs();
    let north = (p.y + 800.).abs() < 215. && (1660.0..2490.0).contains(&x);
    let south = (p.y - 3600.).abs() < 244. && (2240.0..3140.0).contains(&x);
    let gate = x > 9560. && GATES.into_iter().any(|y| (p.y - y).abs() < 250.);
    provinces::winter_stop(p)
        || north
        || south
        || gate
        || (x > 3400. && p.y > 6900.)
        || p.y < -8200.
}

pub(super) fn heath(p: Vec2, colour: u32) -> u32 {
    if p.y < 6500. {
        return colour;
    }
    let drift = grain::pigment(p / 15000., 32, 128);
    let wash = blend((p.y - 6560.) / 1150. + drift * 0.43);
    let paint = mix(0x59645f, 0xabb8c1, blend(drift * 1.8 + 0.4));
    mix(colour, paint, 0.68 * wash)
}

// Glacial deposits follow the contours and the water survey. Painting them
// into the ground keeps their edges continuous on steep faces and fine banks.
pub(super) fn mineral(p: Vec2, shore: f32, height: f32, colour: u32) -> u32 {
    let mut ground = heath(p, colour);
    let wind = grain::pigment(vec2(0.8, 0.6).rotate(p) / 21500., 16, 64);
    let seam = grain::pigment(p / 17200., 64, 32);
    // Long ribbons of packed snow cross the dairy pastures. The same
    // ground vertices are shared by the approach, open fields and town.
    let local = vec2(p.x.abs(), p.y);
    for centre in [
        vec2(7000., -4000.),
        vec2(5670., 5800.),
        vec2(2800., -2000.),
        vec2(800., -6200.),
    ] {
        let delta = local - centre;
        let reach = (delta / vec2(1640., 890.)).length();
        if reach < 1.35 {
            let exposure = blend((1.35 - reach) * 1.65);
            let sweep = grain::pigment(vec2(p.x + p.y * 0.39, p.y - p.x * 0.33) / 14900., 32, 128);
            let load = blend(0.53 + sweep * 1.42 + seam * 0.63);
            ground = mix(ground, 0xb0c1cc, exposure * (0.21 + load * 0.62));
        }
    }
    if p.x.abs() > 9000. {
        // Ploughed salt on the high road, soot and bark at the freight
        // gate, washed shingle under the lower depot. Blend through the
        // entrances to leave the shed platforms and road markings clear.
        let freight = if p.x > 0. { 0x343c49 } else { 0x564941 };
        let coastal = if p.x > 0. { 0x73655a } else { 0x576863 };
        for (z, ink) in GATES.into_iter().zip([0x667789, freight, coastal]) {
            let inner = blend((p.x.abs() - 9000.) / 640.);
            let snow = blend(((p.y - z).abs() - 176.) / 250. + 0.54 * wind);
            let worn = tint(ink, 0.90 + 0.35 * seam);
            ground = mix(ground, worn, 0.77 * inner * (1. - snow));
        }
    }
    let crest = blend((height + 134. * wind - 400.) / 360.);
    if crest > 0. {
        // Strata tilt eastward through the two high saddles. Discontinuous
        // bands of exposed rock give way to wind-packed snow in the gullies.
        let strata = height + 0.088 * p.x + 207. * seam + 93. * wind;
        let ledge = blend((strata / 56.).sin() + 0.78 * wind - 0.12);
        let slate = mix(0x3d4857, 0x787f83, blend(0.52 + 1.34 * seam));
        let face = mix(0xc6d2d8, slate, ledge);
        ground = mix(ground, face, crest * (0.19 + 0.27 * ledge));
    }
    // The branching snow chute narrows behind Frostgate. Its two flanks
    // collect different amounts of snow under the prevailing wind.
    if p.y < -7610. && p.x.abs() < 1500. {
        let rise = (-p.y - 7610.) / 2260.;
        let x = p.x + 290. * wind + 137. * seam;
        let fork = (x + 120. * rise).abs() - 690. * rise;
        let chute = blend(1. - fork.abs() / (178. + 192. * rise));
        let load = blend(rise * 4.) * blend((1. - rise) * 4.);
        ground = mix(ground, 0xc0cdd2, chute * load * (0.52 + 0.58 * wind));
    }
    if (0. ..320.).contains(&shore) {
        let reach = blend(1. - shore / 248. + wind * 0.67 + seam * 0.54);
        let drift = grain::pigment(p / 11500., 128, 128);
        let timber = blend((-p.x - 2950.) / 1470.);
        let shale = mix(SHALE, 0x776755, timber);
        let beach = mix(shale, 0x98a7ab, blend(0.43 + 1.22 * drift + wind));
        ground = mix(ground, beach, 0.68 * reach);
    }
    ground
}

#[test]
fn the_three_supply_routes_have_distinct_ground_under_the_sheds() {
    let base = 0x829299;
    for side in [-1., 1.] {
        let stains =
            [-5200., 0., 4600.].map(|y| mineral(vec2(side * 9800., y + 100.), 1200., 100., base));
        assert!(!stains.contains(&base));
        assert_ne!(stains[0], stains[1]);
        assert_ne!(stains[1], stains[2]);
        assert_ne!(stains[2], stains[0]);
    }
}

#[test]
fn keep_traffic_yards_clear_of_fields_and_off_the_crossings() {
    let board = Board::new(3);
    let mut land = Batch::default();
    terminals(&mut Inlay {
        board: &board,
        land: &mut land,
    });
    let to_metres = METRES / board.scale;
    for &[x, _, z] in &land.points {
        let p = vec2(x, z);
        assert!(
            board.shore(p) * METRES >= 105.,
            "on approach toe {}",
            p * METRES
        );
        let q = p * METRES;
        let width = if q.y < 0. {
            (q.y + 800.).abs()
        } else {
            (q.y - 3600.).abs()
        };
        if (q.x - 1800.).abs() > 40. {
            assert!(width < 88., "oversize turnout at {q}");
        }
    }
    for &entry in board.map.entries.iter().flatten() {
        let p = Vec2::from(entry) * to_metres;
        for side in [-1., 1.] {
            assert!(
                prepared(p + vec2(p.x.signum() * 280., side * 190.)),
                "crops at gate {p}"
            );
        }
    }
}

#[test]
fn frostgate_gull_fold_and_sound_dam_have_no_detached_paving() {
    let board = Board::new(3);
    let mut land = Batch::default();
    draw(&mut Inlay {
        board: &board,
        land: &mut land,
    });
    for (place, centre, radius) in [
        ("Frostgate chute", vec2(-300., -8660.), 360.),
        ("Gull Fold pasture", vec2(6490., 5650.), 95.),
        ("Sound Dam shore", vec2(5080., 1240.), 172.),
    ] {
        assert!(
            land.points
                .iter()
                .all(|&[x, _, z]| (vec2(x, z) * METRES).distance(centre) > radius),
            "detached paving in {place}"
        );
    }
}

#[test]
fn every_bleak_sound_objective_has_a_dressed_approach() {
    let board = Board::new(3);
    let mut land = Batch::default();
    draw(&mut Inlay {
        board: &board,
        land: &mut land,
    });
    let ramp = vec2(-6400., -4600.);
    let road = (vec2(-3600., -6800.) - ramp).normalize();
    let far_shoulder = ramp + road * 180. - road.perp() * 37.;
    assert!(
        land.points
            .iter()
            .any(|&[x, _, z]| (vec2(x, z) * METRES).distance(far_shoulder) < 16.)
    );
    for site in board.map.zones.iter() {
        let centre = Vec2::from(site.pos) * METRES / board.scale;
        let close = land
            .points
            .iter()
            .filter(|&&[x, _, z]| (vec2(x, z) * METRES).distance(centre) < 130.)
            .count();
        assert!(close > 6, "undressed approach at {}", site.name);
    }
}

#[test]
fn ferry_has_low_fixtures_beside_both_waiting_areas_clear_of_the_roads() {
    let board = Board::new(3);
    let mut geo = Geometry::default();
    gateways(&board, &mut geo);
    let mut occupied = [false; 2];
    for [x, y, z] in geo.land.points {
        let p = vec2(x, z);
        let height = (y - board.surface(p)) * METRES;
        if height > 0.5 {
            let q = p * METRES;
            assert!(height < 4.5, "oversized fixture at {q}");
            for local in [true, false] {
                assert!(
                    !near_lane(board.map, p * board.scale, local, 2.),
                    "fixture on road at {q}"
                );
            }
            assert!((q.y + 800.).abs() > 18.);
            occupied[usize::from(q.y > -800.)] = true;
        }
    }
    assert_eq!(occupied, [true; 2]);
}

#[test]
fn glacier_turnout_has_a_low_scalloped_snowbank_beyond_the_wheel_tracks() {
    let board = Board::new(3);
    let ramp = vec2(-6400., -4600.);
    let fork = vec2(-3600., -6800.);
    let axis = (ramp - fork).normalize();
    let mut land = Batch::default();
    ramp_bank(&board, &mut land, -1.);
    let mut banks = [false; 5];
    for [x, y, z] in land.points {
        let q = vec2(x, z);
        let h = (y - board.surface(q)) * METRES;
        let delta = q * METRES - ramp;
        let along = -delta.dot(axis);
        if h > 0.6 && (80.0..230.0).contains(&along) {
            assert!(h < 3. && delta.dot(axis.perp()) > 30.);
            banks[((along - 80.) / 30.) as usize] = true;
        }
    }
    assert_eq!(banks, [true; 5]);
}

#[test]
fn ploughed_market_turnings_have_no_snow_ridge_across_the_entrance() {
    let board = Board::new(3);
    let u = board.scale.recip();
    let mut land = Batch::default();
    let a = Vec2::X * 23. * u;
    let b = Vec2::X * 106. * u;
    board.snow_lane(&mut land, a, b, Some(Vec2::X * 61.56 * u));
    for [x, y, z] in land.points {
        let depth = (y - board.surface(vec2(x, z))) / u;
        if (x / u - 61.56).abs() < 5. {
            assert!(
                depth < 1.12,
                "bank blocks approach at {}m, height {depth}",
                x / u
            );
        }
    }
}

#[test]
fn delivery_ruts_fade_at_both_doors_and_curve_between_them() {
    let board = Board::new(3);
    let mut land = Batch::default();
    board.ploughed_lane(&mut land, Vec2::ZERO, Vec2::X * 90. / board.scale);
    let mut lines = std::collections::BTreeSet::new();
    let mut ends = [false; 2];
    for (&[x, y, z], shade) in land.points.iter().zip(&land.colors) {
        let p = vec2(x, z) * board.scale;
        if ((y - board.surface(vec2(x, z))) * board.scale - 1.06).abs() > 0.004 {
            continue;
        }
        if p.x < 0.1 || p.x > 89.9 {
            assert!(shade[0] > 0.21, "hard tyre edge at {p}");
            ends[usize::from(p.x > 45.)] = true;
        } else if shade[0] < 0.13 {
            lines.insert((p.y * 5.).round() as i32);
        }
    }
    assert_eq!(ends, [true; 2]);
    assert!(lines.len() > 8, "uniform paths: {lines:?}");
}

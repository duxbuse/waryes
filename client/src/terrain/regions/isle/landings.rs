//! Each crossing has two channels. Anchor the works at the four banks,
//! facing out toward the water. All measurements are in playable metres.
use super::*;
use industry::beam;

const IRON: u32 = 0x334047;
const BRASS: u32 = 0xde9f3c;
const COPPER: u32 = 0x387670;
const BONE: u32 = 0xd5c4a5;
const BANKS: [(f32, [f32; 4]); 3] = [
    (-5200., [-3100., -1620., 1358., 3140.]),
    (0., [-2940., -1380., 1190., 2770.]),
    (5200., [-3090., -1320., 1690., 3160.]),
];

pub(super) fn reserved(p: Vec2) -> bool {
    BANKS
        .iter()
        .any(|(z, xs)| (p.y - z).abs() < 177. && xs.iter().any(|x| (p.x - x).abs() < 330.))
}

pub(in crate::terrain::regions) fn draw(board: &Board, geo: &mut Geometry) {
    shoals(&mut geo.water);
    coldwatch_stones(board, &mut geo.land);
    for (z, xs) in BANKS {
        for (i, x) in xs.into_iter().enumerate() {
            let outward = if i.is_multiple_of(2) { 1. } else { -1. };
            let side = if i < 2 { -1. } else { 1. };
            let bank = vec2(x, z);
            let at = |d, t| bank + vec2(d * outward, t * side);
            let ink = if z < 0. {
                0x918777
            } else if z == 0. {
                0xb19a76
            } else {
                0x75655d
            };
            turnout(board, &mut geo.land, at, ink);
            let start = geo.land.points.len();
            if z == 0. {
                abbey_gate(board, &mut geo.land, at, i);
            } else {
                docks(&mut geo.land, at, ink, i, z < 0.);
            }
            geo.land.weathered(start);
            orchard(board, &mut geo.land, at);
        }
    }
}

fn turnout(board: &Board, land: &mut Batch, at: impl Fn(f32, f32) -> Vec2, ink: u32) {
    let mut art = Inlay { board, land };
    // Taper the turnout into the road. A service lane skirts the
    // work yard and comes back to the bridge under the lamps.
    for sign in [-1., 1.] {
        let p = |d, t: f32| at(d, t * sign);
        let far = if sign > 0. { 130. } else { 58. };
        art.quad(
            [p(-211., 9.), p(-125., far), p(0., far), p(0., 9.)],
            0.146,
            tint(ink, 0.82),
        );
        art.strip(p(-202., 9.), p(-125., far - 14.), 13., 0.158, ink);
        art.strip(p(-128., far - 14.), p(-10., far - 14.), 13., 0.162, ink);
        art.strip(p(-166., 18.), p(0., 18.), 7., 0.164, tint(ink, 1.25));
        for k in 0..5 {
            let d = -119. + k as f32 * 18.;
            art.strip(p(d, 24.), p(d, far - 26.), 1.35, 0.17, tint(ink, 1.45));
        }
    }
}

// Pollarded trees and irregular hedges follow the two sides of the
// approach. Keep clear of the tracks, nearby yards and the tidal cut.
fn orchard(board: &Board, land: &mut Batch, at: impl Fn(f32, f32) -> Vec2) {
    for j in 0..22 {
        let n = j as f32;
        let k = pattern(at(-10. * n, 0.).as_ivec2());
        let p = if j < 10 {
            at(-117. - 18. * n, -80. + byte(k, 1) * 14.)
        } else {
            at(
                -110. - (n - 10.) * 18.,
                156. - (n - 10.) * 10. + byte(k, 0) * 9.,
            )
        };
        let q = p * (board.scale / METRES);
        if board.shore(p / METRES) < 0.12
            || board.map.structure_at(q.into()).is_some()
            || near_lane(board.map, q, true, 25.)
            || near_lane(board.map, q, false, 25.)
            || board.rail_intersects(Rect::from_center_size(q, Vec2::splat(60.)), 0.)
        {
            continue;
        }
        board.thicket(land, p / METRES, 7. / METRES, k);
        if byte(k, 2) > 0.26 {
            board.plant_tree(
                land,
                p / METRES,
                (15. + 11. * byte(k, 1)) / METRES,
                8. / METRES,
                mix(0x394f38, 0x798343, byte(k, 0)),
                Species::Oak,
            );
        }
    }
}

fn abbey_gate(board: &Board, land: &mut Batch, at: impl Fn(f32, f32) -> Vec2, i: usize) {
    // The old river gate. Pair a high, roofed watch turret
    // with the short surviving drum of its opposite number.
    for s in [-1., 1.] {
        let foot = at(-83., s * 38.);
        let base = point(foot, board.surface(foot / METRES) * METRES);
        let tall = s == 1.;
        let h = if tall { 32. + i as f32 * 4. } else { 13. };
        for (y, r, top, height, paint) in [
            (-7., 18., 14., 13., MORTAR),
            (6., 14., 12., h - 6., LIMESTONE),
            (h, 12., 15., 3., MORTAR),
            (h + 3., 15., 15., 2., BONE),
        ] {
            land.taper(
                (base + Vec3::Y * y) / METRES,
                r / METRES,
                top / METRES,
                height / METRES,
                10,
                paint,
            );
        }
        for j in 0..10 {
            let delta = Vec2::from_angle(j as f32 * std::f32::consts::TAU / 10.);
            land.block(
                (base + point(delta * 13., h - 4.)) / METRES,
                vec3(2., 6., 2.) / METRES,
                IRON,
            );
            if !tall {
                land.block(
                    (base + point(delta * 13., h + 6.)) / METRES,
                    vec3(4., 3., 4.) / METRES,
                    BONE,
                );
            }
        }
        if tall {
            let roof = if i == 0 || i == 3 { SLATE } else { COPPER };
            land.taper(
                (base + Vec3::Y * (h + 5.)) / METRES,
                17. / METRES,
                0.7 / METRES,
                22. / METRES,
                10,
                roof,
            );
            land.taper(
                (base + Vec3::Y * (h + 26.)) / METRES,
                1.8 / METRES,
                0. / METRES,
                7. / METRES,
                6,
                BRASS,
            );
        }
    }
    for k in 0..4 {
        let foot = at(-84., 61. + k as f32 * 16.);
        let base = point(foot, board.surface(foot / METRES) * METRES);
        land.block(base / METRES, vec3(9., 13., 16.) / METRES, MORTAR);
        land.block(
            (base + Vec3::Y * 7.) / METRES,
            vec3(10., 2., 15.8) / METRES,
            BONE,
        );
    }

    // A half-round water stair descends from the pilgrims' landing.
    // Each tier has a bright nosing and darker, recessed masonry below.
    let centre = at(12., -103.);
    for (depth, radius) in [(0., 65.), (1., 57.), (2., 49.), (3., 41.)] {
        let base = point(centre, -6.) / METRES;
        land.taper(
            base,
            radius / METRES,
            radius / METRES,
            (8. + depth * 2.) / METRES,
            16,
            MORTAR,
        );
        land.taper(
            base + Vec3::Y * ((8. + depth * 2.) / METRES),
            radius / METRES,
            radius / METRES,
            1. / METRES,
            16,
            LIMESTONE,
        );
    }
    if i == 1 || i == 2 {
        // On the island the pilgrims wait under a copper canopy.
        // Keep the entrance on the causeway axis clear between columns.
        let base = point(centre, 0.);
        for j in 0..8 {
            let ray = Vec2::from_angle((j as f32 + 0.5) * std::f32::consts::FRAC_PI_4);
            let foot = base + point(ray * 32., 9.);
            for (h, r, top, rise, ink) in [
                (0., 4.8, 4.2, 3., MORTAR),
                (3., 3., 2.5, 21., LIMESTONE),
                (24., 3., 5., 3., BONE),
            ] {
                land.taper(
                    (foot + Vec3::Y * h) / METRES,
                    r / METRES,
                    top / METRES,
                    rise / METRES,
                    8,
                    ink,
                );
            }
        }
        for (h, r, top, rise, ink) in [
            (27., 37., 40., 3., MORTAR),
            (30., 42., 42., 2., BRASS),
            (32., 42., 14., 14., COPPER),
            (46., 14., 12., 6., IRON),
            (52., 15., 1., 12., COPPER),
            (64., 2., 0., 7., BRASS),
        ] {
            land.taper(
                (base + Vec3::Y * h) / METRES,
                r / METRES,
                top / METRES,
                rise / METRES,
                8,
                ink,
            );
        }
    }
    for t in [-112., -94.] {
        land.block(
            point(at(-45., t), 2.) / METRES,
            vec3(122., 11., 7.) / METRES,
            MORTAR,
        );
        land.block(
            point(at(-45., t), 8.) / METRES,
            vec3(122., 1.5, 8.) / METRES,
            BONE,
        );
    }
    for k in 0..6 {
        let p = at(-111. + k as f32 * 19., -105.);
        land.taper(
            point(p, 5.) / METRES,
            5. / METRES,
            4. / METRES,
            12. / METRES,
            8,
            LIMESTONE,
        );
        land.block(point(p, 18.) / METRES, vec3(11., 2.5, 11.) / METRES, BONE);
    }
}

fn docks(land: &mut Batch, at: impl Fn(f32, f32) -> Vec2, ink: u32, i: usize, weir: bool) {
    let p = |d, h, t| point(at(d, t), h);

    let mut block = |d, h, t, w, height, l, ink| {
        land.block(p(d, h, t) / METRES, vec3(w, height, l) / METRES, ink)
    };
    // The stone toes run back into the bank. Timber skids
    // and painted rubbing strips face the channel.
    let reach = 142. + (i % 3) as f32 * 26.;
    block((reach - 102.) * 0.5, -1., 84., reach + 102., 8., 111., IRON);
    for j in 0..14 {
        block(
            (reach - 102.) * 0.5,
            3.3,
            32. + j as f32 * 8.,
            reach + 102.,
            0.8,
            7.75,
            tint(ink, 1.16 + (j % 3) as f32 * 0.05),
        );
    }
    for j in 0..8 {
        let t = 32. + j as f32 * 15.;
        block(reach, 0., t, 5., 11., 6., IRON);
        block(reach, 6., t, 5.4, 1.5, 6.4, BRASS);
    }
    if weir {
        // Sluice racks with exposed lift rods. The water-side
        // pier continues the crossbeam past the last gate.
        let bays = if i == 1 || i == 2 { 3 } else { 2 };
        for j in 0..=bays {
            let d = reach - j as f32 * 47.;
            block(d, 9., 69., 13., 29., 56., LIMESTONE);
            block(d, 25., 69., 15., 4., 58., BONE);
            for t in [50., 88.] {
                block(d, 34., t, 6., 17., 7., COPPER);
                block(d, 43., t, 12., 3., 9., BRASS);
                if j < bays {
                    block(d - 23.5, 37., t, 47., 5., 4., COPPER);
                    block(d - 23.5, 19., t, 2., 34., 2., IRON);
                    block(d - 23.5, 11., t, 35., 14., 3., 0x52636a);
                    for h in [6., 12., 17.] {
                        block(d - 23.5, h, t, 35., 1.3, 4., IRON);
                    }
                }
            }
        }
    } else {
        for row in 0..3 {
            for col in 0..4 {
                let d = reach - 74. - 17. * col as f32;
                let t = 51. + 33. * row as f32;
                let paint = [0xa54c34, 0x476679, 0xc59a50, 0x388279][(row + col + i) % 4];
                let h = if (row + col + i).is_multiple_of(3) {
                    13.
                } else {
                    7.
                };
                block(d, 3.7 + h * 0.5, t, 14., h, 30., paint);
                block(d, h + 4., t, 12., 0.8, 28., tint(paint, 1.26));
            }
        }
        // Lattice derrick with a counterweight and suspended hook.
        let d = reach - 34.;
        let t = if i.is_multiple_of(2) { 60. } else { 107. };
        block(d, 11., t, 26., 16., 25., IRON);
        block(d, 29., t, 13., 21., 14., BRASS);
        block(d, 40., t, 24., 9., 21., IRON);
        block(d, 45., t, 25., 2., 22., BRASS);
        block(d - 28., 34., t, 19., 14., 20., 0x95472c);
        block(d + 82., 46., t, 1.4, 40., 1.4, IRON);
        block(d + 82., 26., t, 6., 6., 6., BRASS);
        for s in [-6., 6.] {
            for (a, b, w, paint) in [
                (p(d, 41., t + s), p(d + 82., 66., t + s), 4., BRASS),
                (p(d, 42., t + s), p(d, 72., t + s), 3., BRASS),
                (p(d, 72., t + s), p(d + 82., 66., t + s), 1., IRON),
                (p(d - 28., 40., t + s), p(d, 72., t + s), 1.5, IRON),
            ] {
                beam(land, a, b, w, w, paint);
            }
        }
        beam(
            land,
            p(d + 82., 66., t - 8.),
            p(d + 82., 66., t + 8.),
            4.,
            5.,
            BRASS,
        );
    }
}

#[test]
fn distant_crossings_have_different_profiles_beyond_the_road_casing() {
    let board = Board::new(0);
    let mut geo = Geometry::default();
    board.chart(&mut geo, roads::chart_key(32.).unwrap());
    let profiles = BANKS.map(|(z, [x, _, _, _])| {
        geo.land
            .points
            .iter()
            .map(|&v| Vec3::from(v).xz() * METRES - vec2(x, z))
            .filter(|p| p.x.abs() < 190. && p.y.abs() < 220.)
            .map(|p| p.y.abs())
            .fold(0_f32, f32::max)
    });
    assert!(
        profiles[0] > 80. && profiles[1] > profiles[0] + 10. && profiles[2] > profiles[1] + 10.,
        "{profiles:?}"
    );
}

// A pale shelf upstream at the weir, a narrow stony ledge under the
// pilgrim stairs and sand tails trailing from the southern piers.
// The shore coordinate drives wash and clipping. Only the second UV,
// the optical depth used for refraction, changes over these bars.
fn shoals(water: &mut Batch) {
    for ((&[x, _, z], uv), rgb) in water
        .points
        .iter()
        .zip(&mut water.uv)
        .zip(&mut water.colors)
    {
        let p = vec2(x, z) * METRES;
        if !(800. ..3900.).contains(&p.x.abs()) || uv[0] < 0. {
            continue;
        }
        let row = if p.y < -2600. {
            0
        } else if p.y > 2600. {
            2
        } else {
            1
        };
        let (y, xs) = BANKS[row];
        let offset = p.y - y;
        if offset.abs() > 810. {
            continue;
        }
        let bank = xs
            .into_iter()
            .map(|x| (p.x - x).abs())
            .fold(f32::MAX, f32::min);
        let grain = grain::pigment(p / 8400., 32, 32);
        let (length, width, bend, colour) = match row {
            0 => (690., 630., -100., [0.071, 0.34, 0.30]),
            1 => (390., 355., 50., [0.090, 0.245, 0.32]),
            _ => (610., 475., 180., [0.125, 0.305, 0.22]),
        };
        let delta = vec2(
            (bank - 80. - grain * 120.) / width,
            (offset - bend - 0.23 * bank) / length,
        );
        let w = blend(1.17 - delta.length_squared() + grain * 0.23);
        uv[1] *= 1. - 0.89 * w;
        for i in 0..3 {
            rgb[i] += (colour[i] - rgb[i]) * w * 0.78;
        }
    }
}

// At full zoom keep the three actual waterfront plans legible as
// separate shapes. The highway remains a continuous gold stroke above
// the gate aprons. None of these strokes changes the passable width.
impl Board {
    pub(in crate::terrain) fn crossing_chart(&self, land: &mut Batch, pixel: f32) {
        if pixel < 6. {
            return;
        }
        let stroke = pixel.clamp(8., 19.);
        for (z, xs) in BANKS {
            // Double-channel crossings are the only continuous routes
            // to the island. Keep the deck distinct from its dark casing
            // even through fog and the water reflections at full extent.
            for banks in xs.as_chunks::<2>().0 {
                let deck = pixel.clamp(6., 26.);
                for (half, lift, ink) in [(2.18, 2.33, 0x26333d), (1.26, 2.55, 0xffdf9f)] {
                    let half = deck * half;
                    let [a, b] = [banks[0] - deck, banks[1] + deck];
                    self.drape(
                        land,
                        [
                            vec2(a, z - half),
                            vec2(a, z + half),
                            vec2(b, z + half),
                            vec2(b, z - half),
                        ]
                        .map(|p| p / METRES),
                        lift,
                        ink,
                    );
                }
            }
            for (i, x) in xs.into_iter().enumerate() {
                let face = if i.is_multiple_of(2) { 1. } else { -1. };
                let side = if i < 2 { -1. } else { 1. };
                let p = |a: f32, b: f32| vec2(x + face * a, z + side * b) / METRES;
                let mut rect = |a: f32, b: f32, w: f32, h: f32, lift, ink| {
                    let [l, r] = [a - w * 0.5, a + w * 0.5];
                    let [t, d] = [b - h * 0.5, b + h * 0.5];
                    self.drape(land, [p(l, t), p(l, d), p(r, d), p(r, t)], lift, ink);
                };
                if z < 0. {
                    // The three parallel lift gates project on the upstream side.
                    // Keep the gate ends clear of the deck casing, even
                    // when the entire channel fits in a seventy-pixel span.
                    let span = 204. + 4.5 * stroke;
                    rect(54., -4., 302., 156., 1.37, 0x344953);
                    for a in [-55., 54., 163.] {
                        rect(a, 0., stroke * 3.8, span, 1.5, 0x293c45);
                        rect(a, 0., stroke * 2.7, span - 11., 1.65, 0xc1ddca);
                        rect(a, 0., stroke * 1.05, span - 50., 1.73, 0x376862);
                    }
                } else if z > 0. {
                    // Timber quay with a return, two berths and a breakwater.
                    rect(44., 76., 337., 141., 1.3, 0x443536);
                    rect(44., 80., 315., 107., 1.35, 0x935739);
                    rect(168., 136., 85., 222., 1.43, 0x463636);
                    rect(168., 145., 54., 197., 1.52, 0xf4cc8d);
                    rect(114., 228., 147., 38., 1.61, 0xd89a54);
                    for a in [-72., 29.] {
                        rect(a, 113., stroke * 3.1, 166., 1.55, 0xf0b065);
                        rect(a, 90., stroke * 1.7, 93., 1.66, 0x9e4833);
                    }
                } else {
                    // Twin round bastions flank the old stair and causeway.
                    for s in [-1., 1.] {
                        for j in 0..16 {
                            let at = |k: i32, r: f32| {
                                let v =
                                    Vec2::from_angle(k as f32 * std::f32::consts::TAU / 16.) * r;
                                p(-38. + v.x, s * 109. + v.y)
                            };
                            for (r, h, ink) in
                                [(84., 1.3, IRON), (69., 1.4, BONE), (38., 1.56, 0x505861)]
                            {
                                let c = at(j, 0.);
                                self.drape(land, [c, c, at(j, r), at(j + 1, r)], h, ink);
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn tactical_crossings_have_an_unbroken_deck_on_both_channels() {
    let board = Board::new(0);
    let mut land = Batch::default();
    board.crossing_chart(&mut land, 18.);
    for (z, xs) in BANKS {
        for pair in xs.as_chunks::<2>().0 {
            for step in 1..10 {
                let mid = vec2(pair[0] + (pair[1] - pair[0]) * step as f32 * 0.1, z);
                assert!(
                    land.points.iter().any(|&[x, _, y]| {
                        let d = (vec2(x, y) * METRES - mid).abs();
                        d.x < 64. && d.y > 12. && d.y < 41.
                    }),
                    "thin crossing near {mid}"
                );
            }
        }
    }
}

#[test]
fn the_weir_bastions_and_piers_project_beyond_the_deck_at_full_extent() {
    let board = Board::new(0);
    let mut land = Batch::default();
    board.crossing_chart(&mut land, 18.);
    for ((z, banks), depth) in BANKS.into_iter().zip([136., 172., 234.]) {
        for x in banks {
            let length = land
                .points
                .iter()
                .map(|&v| Vec3::from(v).xz() * METRES - vec2(x, z))
                .filter(|v| v.x.abs() < 245. && v.y.abs() < 320.)
                .map(|v| v.y.abs())
                .fold(0., f32::max);
            assert!(
                length >= depth,
                "landing {x} at {z} only projects {length}m"
            );
        }
    }
}

#[test]
fn island_water_stairs_have_a_shelter_opposite_the_open_outer_steps() {
    let board = Board::new(0);
    for (i, x) in BANKS[1].1.into_iter().enumerate() {
        let at = |d: f32, t: f32| {
            vec2(
                x + if i.is_multiple_of(2) { d } else { -d },
                if i < 2 { -t } else { t },
            )
        };
        let mut land = Batch::default();
        abbey_gate(&board, &mut land, at, i);
        let covered = land.points.iter().any(|&p| {
            let v = Vec3::from(p) * METRES;
            v.xz().distance(at(12., -103.)) < 37. && v.y > 36.
        });
        assert_eq!(covered, i == 1 || i == 2, "bank {i}");
    }
}

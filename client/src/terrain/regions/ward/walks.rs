//! The long walks meet four different housing and freight courts. Lay
//! out each verge independently, leaving the drives between them open.
use super::*;

#[derive(Clone, Copy, Debug, Hash, Eq, PartialEq)]
enum Bed {
    Birch,
    Grove,
    Rose,
    Seat,
    Pool,
    Border,
    Poplar,
}
use Bed::*;

struct Walk {
    a: f32,
    b: f32,
    side: f32,
    beds: &'static [(Bed, f32, f32)],
}

impl Walk {
    const fn new(a: f32, b: f32, side: f32, beds: &'static [(Bed, f32, f32)]) -> Self {
        Self { a, b, side, beds }
    }

    fn sites(&self) -> impl Iterator<Item = (Vec2, Bed)> {
        self.beds
            .iter()
            .map(move |&(bed, x, z)| (vec2(self.a + x, self.side * z), bed))
    }
}

// Distances from each driveway and the highway centre in playable metres.
// The loading loop has a shade garden on its north side and a drinking
// fountain on its south side. The housing court has a longer rose walk.
const WALKS: [Walk; 8] = [
    Walk::new(
        -6079.,
        -5875.,
        -1.,
        &[
            (Poplar, 15., 25.),
            (Grove, 43., 28.),
            (Seat, 76., 28.),
            (Rose, 109., 28.),
            (Birch, 136., 32.),
            (Border, 165., 25.),
            (Poplar, 191., 26.),
        ],
    ),
    Walk::new(
        -6079.,
        -5875.,
        1.,
        &[
            (Rose, 18., 28.),
            (Birch, 47., 31.),
            (Birch, 62., 25.),
            (Pool, 93., 28.),
            (Poplar, 125., 24.),
            (Seat, 158., 28.),
            (Grove, 189., 28.),
        ],
    ),
    Walk::new(
        -5835.,
        -5758.,
        -1.,
        &[(Grove, 13., 28.), (Rose, 43., 28.), (Birch, 64., 31.)],
    ),
    Walk::new(
        -5835.,
        -5758.,
        1.,
        &[(Seat, 15., 28.), (Border, 43., 25.), (Poplar, 65., 32.)],
    ),
    Walk::new(
        -5747.,
        -5680.,
        -1.,
        &[(Birch, 11., 24.), (Seat, 30., 28.), (Grove, 54., 28.)],
    ),
    Walk::new(
        -5747.,
        -5680.,
        1.,
        &[(Poplar, 10., 31.), (Pool, 33., 28.), (Poplar, 57., 25.)],
    ),
    Walk::new(
        -5659.,
        -5490.,
        -1.,
        &[
            (Border, 15., 31.),
            (Birch, 39., 25.),
            (Poplar, 58., 32.),
            (Seat, 91., 28.),
            (Grove, 124., 28.),
            (Rose, 153., 28.),
        ],
    ),
    Walk::new(
        -5659.,
        -5490.,
        1.,
        &[
            (Grove, 14., 28.),
            (Poplar, 39., 25.),
            (Rose, 68., 28.),
            (Border, 98., 25.),
            (Birch, 123., 32.),
            (Seat, 150., 28.),
        ],
    ),
];

#[test]
fn each_west_bank_garden_has_its_own_planting_sequence() {
    let mut plans = std::collections::HashSet::new();
    for walk in WALKS {
        let design = walk
            .sites()
            .map(|(p, kind)| {
                assert!((walk.a + 5.0..walk.b - 5.0).contains(&p.x));
                assert!((23.0..34.0).contains(&(p.y * walk.side)));
                kind
            })
            .collect::<Vec<_>>();
        assert!(
            plans.insert(design),
            "repeated planting at {} side {}",
            walk.a,
            walk.side
        );
    }
}

fn bench(board: &Board, land: &mut Batch, p: Vec2, facing: f32) {
    let base = point(p, board.surface(p));
    for x in [-1.9, 1.9] {
        land.block(
            base + vec3(x, 0.53, 0.) / METRES,
            vec3(0.6, 1.25, 1.8) / METRES,
            0x403834,
        );
    }
    land.block(
        base + Vec3::Y * (1.32 / METRES),
        vec3(5.6, 0.45, 1.9) / METRES,
        0xa5734a,
    );
    land.block(
        base + vec3(0., 2., -facing * 0.85) / METRES,
        vec3(5.6, 1.28, 0.31) / METRES,
        0x835538,
    );
}

impl Board {
    pub(in crate::terrain) fn west_bank_trees(&self, land: &mut Batch) {
        let u = METRES.recip();
        for walk in WALKS {
            for (site, bed) in walk.sites() {
                let p = site * u;
                let centre = p * self.scale;
                if near_lane(self.map, centre, true, 8.) || near_lane(self.map, centre, false, 8.) {
                    continue;
                }
                let mut tree = |x, z, height, width, shade, species| {
                    let at = p + vec2(x, z * walk.side) * u;
                    self.plant_tree(land, at, height * u, width * u, shade, species);
                };
                let key = woods::pattern(site.as_ivec2());
                let shade = mix(0x586537, 0x939b41, woods::byte(key, 2));
                match bed {
                    Grove => {
                        tree(-6., -2., 8., 3.7, 0x899745, Species::Birch);
                        tree(0., 2., 11., 4.9, shade, Species::Oak);
                        tree(6.5, -1., 6., 3., 0x657f40, Species::Apple);
                    }
                    Poplar => tree(
                        0.,
                        0.,
                        10. + 3. * woods::byte(key, 1),
                        3.4,
                        shade,
                        Species::Poplar,
                    ),
                    Birch => tree(
                        0.,
                        0.,
                        9. + 2. * woods::byte(key, 1),
                        4.2,
                        shade,
                        Species::Birch,
                    ),
                    Seat => {
                        tree(2., 0., 10., 4., shade, Species::Birch);
                        for sign in [-1., 1.] {
                            bench(self, land, p + vec2(-3.5, sign * 4.6) * u, -sign);
                        }
                    }
                    Rose => {
                        for i in 0..9 {
                            let d = Vec2::from_angle(i as f32 * std::f32::consts::TAU / 9.);
                            let q = p + d * vec2(7.5, 4.3) * u;
                            self.plant_tree(land, q, 2.7 * u, 1.9 * u, 0x58682d, Species::Apple);
                            let petal = [0xcd5d48, 0xd59d4c, 0xc95546][i % 3];
                            land.taper(
                                point(q, self.surface(q) + 2.1 * u),
                                u,
                                0.6 * u,
                                0.8 * u,
                                6,
                                petal,
                            );
                        }
                    }
                    Pool => {
                        let o = point(p, self.surface(p));
                        land.taper(o, 5.1 * u, 5.4 * u, 1.1 * u, 12, 0xb9a68a);
                        land.taper(
                            o + Vec3::Y * 1.1 * u,
                            4.4 * u,
                            4.4 * u,
                            0.1 * u,
                            12,
                            0x426c70,
                        );
                        land.taper(
                            o + Vec3::Y * 1.2 * u,
                            1.4 * u,
                            0.7 * u,
                            2.2 * u,
                            8,
                            0x706552,
                        );
                        land.taper(
                            o + Vec3::Y * 3.4 * u,
                            0.7 * u,
                            2.4 * u,
                            1.1 * u,
                            8,
                            0x578476,
                        );
                        bench(self, land, p + vec2(-8., 4.) * u, -1.);
                    }
                    Border => {
                        for i in -2..=2 {
                            tree(
                                i as f32 * 4.,
                                i as f32 * 0.48,
                                2.8,
                                2.,
                                shade,
                                Species::Apple,
                            );
                        }
                    }
                }
            }
        }
    }
}

pub(super) fn western_walks(art: &mut Inlay<'_>) {
    for walk in WALKS {
        let (a, b) = (walk.a, walk.b);
        let at = |x, z: f32| vec2(x, z * walk.side);
        art.strip(at(a, 26.), at(b, 26.), 26., 0.145, 0x756750);
        art.strip(at(a + 1., 26.), at(b - 1., 26.), 23., 0.154, 0x606543);
        art.strip(at(a, 15.5), at(b, 15.5), 7., 0.157, 0x948776);
        art.strip(at(a, 18.), at(b, 18.), 5.6, 0.163, 0x9f9077);
        art.strip(at(a, 19.8), at(b, 19.8), 0.85, 0.171, 0xc1ab86);
        art.strip(at(a, 39.), at(b, 39.), 5., 0.168, 0x806e59);
        art.strip(at(a, 39.), at(b, 39.), 3.7, 0.173, 0xa28e73);
        for (p, bed) in walk.sites() {
            let x = p.x;
            match bed {
                Seat => {
                    art.rect(p, vec2(16., 20.), 0.179, 0xa9967c);
                    art.rect(p + Vec2::X * 2., Vec2::splat(5.5), 0.184, 0x514337);
                }
                Border => {
                    let d = vec2(10., 1.2 * walk.side);
                    art.strip(p - d, p + d, 5., 0.179, 0x3a4a31);
                    art.strip(at(x - 13., 18.), at(x - 11., 39.), 3., 0.193, 0xa59077);
                }
                Rose | Pool | Grove => {
                    let (r, fill) = match bed {
                        Rose => (vec2(10., 6.9), 0x4c5d34),
                        Pool => (vec2(13., 8.5), 0xb1987b),
                        _ => (vec2(10., 5.8), 0x445333),
                    };
                    let arc =
                        |i: usize| Vec2::from_angle(i as f32 * std::f32::consts::TAU / 16.) * r;
                    for i in 0..16 {
                        let (l, r) = (arc(i), arc(i + 1));
                        art.quad([p, p + l, p + r, p], 0.18, fill);
                        if bed == Rose {
                            art.quad(
                                [p + l * 0.45, p + l * 0.79, p + r * 0.79, p + r * 0.45],
                                0.188,
                                0xbd694c,
                            );
                        }
                    }
                    if bed == Rose {
                        art.strip(at(x - 15., 18.), at(x - 12., 39.), 3.6, 0.193, 0xb1987b);
                    }
                }
                _ => art.rect(p, vec2(6., 5.), 0.167, 0x443a30),
            }
        }
    }
}

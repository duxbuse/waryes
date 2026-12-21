//! White mask shared by command buttons and unit stats. Each glyph is
//! drawn once and tinted by the HUD.
use super::*;
use bevy::{
    asset::RenderAssetUsages,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Icon {
    Move,
    Fast,
    Attack,
    Reverse,
    Stop,
    Dig,
    Evac,
    Unload,
    Occupy,
    Exit,
    Sell,
    Hold,
    Fire,
    Clear,
    Rank,
    Suppression,
    Ammo,
    Kills,
    Speed,
    Armour,
    Optics,
    Range,
}

const CELL: usize = 112;
const COMMANDS: &[Icon] = &[
    Icon::Move,
    Icon::Fast,
    Icon::Attack,
    Icon::Reverse,
    Icon::Stop,
    Icon::Dig,
    Icon::Evac,
    Icon::Unload,
    Icon::Occupy,
    Icon::Exit,
    Icon::Sell,
    Icon::Hold,
    Icon::Fire,
    Icon::Clear,
];
const STATS: &[Icon] = &[
    Icon::Rank,
    Icon::Suppression,
    Icon::Ammo,
    Icon::Kills,
    Icon::Speed,
    Icon::Armour,
    Icon::Optics,
    Icon::Range,
];

impl Icon {
    pub(super) fn rect(self) -> Rect {
        let x = (self as usize * CELL) as f32;
        if STATS.contains(&self) {
            // A stat value sits beside the glyph. Omit the button caption area.
            Rect::new(x + 28., 8., x + 84., 64.)
        } else {
            Rect::new(x, 0., x + CELL as f32, CELL as f32)
        }
    }

    fn strokes(self) -> &'static [&'static [(i8, i8)]] {
        use Icon::*;
        match self {
            Move => &[&[(4, 20), (20, 4), (20, 16)], &[(8, 4), (20, 4)]],
            Fast => &[&[(3, 4), (11, 12), (3, 20)], &[(12, 4), (20, 12), (12, 20)]],
            Attack | Fire => &[
                &[(12, 1), (12, 7)],
                &[(12, 17), (12, 23)],
                &[(1, 12), (7, 12)],
                &[(17, 12), (23, 12)],
                &[(12, 12), (12, 12)],
            ],
            Reverse => &[
                &[(12, 5), (4, 12), (12, 19)],
                &[(4, 12), (21, 12)],
                &[(21, 6), (21, 18)],
            ],
            Stop => &[&[(5, 5), (19, 5), (19, 19), (5, 19), (5, 5)]],
            Dig => &[
                &[(2, 17), (7, 17), (10, 21), (15, 21), (18, 17), (22, 17)],
                &[(5, 5), (8, 2), (12, 6), (9, 9), (5, 5)],
                &[(11, 8), (18, 14)],
                &[(14, 17), (20, 11), (22, 18), (14, 17)],
            ],
            Evac => &[&[
                (12, 2),
                (14, 10),
                (22, 15),
                (22, 17),
                (14, 15),
                (14, 19),
                (17, 22),
                (7, 22),
                (10, 19),
                (10, 15),
                (2, 17),
                (2, 15),
                (10, 10),
                (12, 2),
            ]],
            Unload => &[
                &[(3, 13), (3, 20), (21, 20), (21, 13)],
                &[(12, 2), (12, 15)],
                &[(6, 9), (12, 15), (18, 9)],
            ],
            Occupy => &[
                &[(2, 10), (12, 2), (22, 10)],
                &[(5, 8), (5, 21), (19, 21), (19, 8)],
                &[(10, 21), (10, 14), (14, 14), (14, 21)],
            ],
            Exit => &[
                &[(12, 4), (4, 4), (4, 20), (12, 20)],
                &[(10, 12), (22, 12)],
                &[(16, 6), (22, 12), (16, 18)],
            ],
            Sell => &[
                &[(4, 7), (20, 7), (17, 4)],
                &[(20, 17), (4, 17), (7, 20)],
                &[(4, 7), (4, 12)],
                &[(20, 12), (20, 17)],
            ],
            Hold => &[&[(6, 6), (18, 18)]],
            Clear => &[&[(5, 5), (19, 19)], &[(5, 19), (19, 5)]],
            Rank => &[
                &[(3, 11), (12, 4), (21, 11)],
                &[(3, 20), (12, 13), (21, 20)],
            ],
            Suppression => &[
                &[(12, 2), (12, 16)],
                &[(5, 9), (12, 16), (19, 9)],
                &[(3, 21), (21, 21)],
            ],
            Ammo => &[
                &[(3, 17), (3, 8), (6, 3), (9, 8), (9, 17), (3, 17)],
                &[(15, 17), (15, 8), (18, 3), (21, 8), (21, 17), (15, 17)],
                &[(3, 21), (9, 21)],
                &[(15, 21), (21, 21)],
            ],
            Kills => &[
                &[
                    (7, 16),
                    (2, 14),
                    (2, 8),
                    (6, 4),
                    (9, 3),
                    (15, 3),
                    (18, 4),
                    (22, 8),
                    (22, 14),
                    (17, 16),
                    (17, 21),
                    (7, 21),
                    (7, 16),
                ],
                &[(7, 10), (9, 11), (7, 12), (7, 10)],
                &[(17, 10), (15, 11), (17, 12), (17, 10)],
                &[(12, 17), (12, 21)],
            ],
            Speed => &[
                &[
                    (4, 20),
                    (2, 16),
                    (2, 12),
                    (4, 8),
                    (8, 5),
                    (12, 4),
                    (16, 5),
                    (20, 8),
                    (22, 12),
                    (22, 16),
                    (20, 20),
                ],
                &[(12, 15), (17, 10)],
                &[(11, 15), (13, 15)],
                &[(12, 4), (12, 7)],
                &[(4, 8), (6, 10)],
            ],
            Armour => &[&[
                (12, 2),
                (21, 5),
                (20, 14),
                (17, 19),
                (12, 22),
                (7, 19),
                (4, 14),
                (3, 5),
                (12, 2),
            ]],
            Optics => &[&[
                (2, 12),
                (6, 7),
                (9, 5),
                (15, 5),
                (18, 7),
                (22, 12),
                (18, 17),
                (15, 19),
                (9, 19),
                (6, 17),
                (2, 12),
            ]],
            Range => &[
                &[(12, 2), (12, 8)],
                &[(12, 16), (12, 22)],
                &[(2, 12), (8, 12)],
                &[(16, 12), (22, 12)],
            ],
        }
    }

    fn distance(self, p: Vec2) -> f32 {
        let radius = match self {
            Self::Attack | Self::Fire | Self::Range => 8.,
            Self::Hold => 9.,
            Self::Optics => 2.5,
            _ => 0.,
        };
        let mut distance = if radius > 0. {
            (p.distance(Vec2::splat(12.)) - radius).abs()
        } else {
            f32::INFINITY
        };
        for stroke in self.strokes() {
            for line in stroke.windows(2) {
                let [a, b] = [line[0], line[1]].map(|(x, y)| vec2(x as f32, y as f32));
                let d = b - a;
                let t = ((p - a).dot(d) / d.length_squared().max(1.)).clamp(0., 1.);
                distance = distance.min(p.distance(a + t * d));
            }
        }
        distance
    }
}

pub(super) fn sheet() -> Image {
    // 24-unit drawing grid above a free baseline for the caption. The
    // transparent padding also prevents sampling a neighbouring symbol.
    let width = CELL * (COMMANDS.len() + STATS.len());
    let mut pixels = vec![[255, 255, 255, 0]; width * CELL];
    for &icon in COMMANDS.iter().chain(STATS) {
        let weight = if STATS.contains(&icon) { 2.9 } else { 2.5 };
        for y in 0..64 {
            for x in 30..82 {
                let point = (vec2(x as f32, y as f32) + Vec2::splat(0.5)) * 0.5 - vec2(16., 6.);
                let alpha = (weight - 2. * icon.distance(point)).clamp(0., 1.);
                pixels[y * width + icon as usize * CELL + x][3] = (alpha * 255.) as u8;
            }
        }
    }
    Image::new(
        Extent3d {
            width: width as u32,
            height: CELL as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels.into_flattened(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

#[test]
fn every_command_symbol_is_inside_its_own_cell_with_a_clear_caption() {
    let image = sheet();
    let data = image.data.unwrap();
    let width = image.texture_descriptor.size.width as usize;
    for &icon in COMMANDS {
        let left = icon.rect().min.x as usize;
        let alpha = |x, y| data[4 * (y * width + left + x) + 3];
        assert!(
            (0..64).any(|y: usize| (0..CELL).any(|x| alpha(x, y) > 200)),
            "{icon:?}"
        );
        assert!((64..CELL).all(|y| (0..CELL).all(|x| alpha(x, y) == 0)));
    }
}

#[test]
fn unit_stats_fill_their_square_crops_without_touching_the_edges() {
    let image = sheet();
    let data = image.data.unwrap();
    let width = image.texture_descriptor.size.width as usize;
    for &icon in STATS {
        let crop = icon.rect();
        assert_eq!(crop.size(), Vec2::splat(56.));
        let mut min = crop.max;
        let mut max = crop.min;
        let left = icon as usize * CELL;
        for y in 0..CELL {
            for x in left..left + CELL {
                if data[(y * width + x) * 4 + 3] > 0 {
                    let p = vec2(x as f32, y as f32);
                    min = min.min(p);
                    max = max.max(p);
                }
            }
        }
        assert!(
            min.cmpgt(crop.min).all() && max.cmplt(crop.max - 1.).all(),
            "{icon:?}"
        );
        assert!((max - min).min_element() >= 32., "{icon:?}");
    }
}

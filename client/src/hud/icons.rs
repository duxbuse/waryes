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
    FireGround,
    Reverse,
    Stop,
    Dig,
    Evac,
    Unload,
    UnloadAt,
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
    Category,
    Cost,
    Health,
    Deploys,
    Command,
    Sight,
    Stealth,
    Turn,
    Morale,
    RearArmour,
    Capacity,
    Fuel,
    Forward,
    Weapon,
    Range,
    AimTime,
    FireRate,
    Accuracy,
    Damage,
    Penetration,
    Direct,
    Indirect,
    Turret,
    Ground,
    Air,
    GroundAir,
    Reload,
    Resupply,
    NatoInfantry,
    NatoEngineer,
    NatoArmour,
    NatoRecon,
    NatoArtillery,
    NatoAirDefence,
    NatoAviation,
    NatoAirForce,
    NatoTransport,
    NatoCommand,
    NatoSupply,
    NatoSupplyBase,
    NatoSupplyLift,
    Warning,
}

const CELL: usize = 112;
const COLUMNS: usize = 16;
const COMMANDS: &[Icon] = &[
    Icon::Move,
    Icon::Fast,
    Icon::FireGround,
    Icon::Reverse,
    Icon::Stop,
    Icon::Dig,
    Icon::Evac,
    Icon::Unload,
    Icon::UnloadAt,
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
    Icon::Category,
    Icon::Cost,
    Icon::Health,
    Icon::Deploys,
    Icon::Command,
    Icon::Sight,
    Icon::Stealth,
    Icon::Turn,
    Icon::Morale,
    Icon::RearArmour,
    Icon::Capacity,
    Icon::Fuel,
    Icon::Forward,
    Icon::Weapon,
    Icon::Range,
    Icon::AimTime,
    Icon::FireRate,
    Icon::Accuracy,
    Icon::Damage,
    Icon::Penetration,
    Icon::Direct,
    Icon::Indirect,
    Icon::Turret,
    Icon::Ground,
    Icon::Air,
    Icon::GroundAir,
    Icon::Reload,
    Icon::Resupply,
    Icon::NatoInfantry,
    Icon::NatoEngineer,
    Icon::NatoArmour,
    Icon::NatoRecon,
    Icon::NatoArtillery,
    Icon::NatoAirDefence,
    Icon::NatoAviation,
    Icon::NatoAirForce,
    Icon::NatoTransport,
    Icon::NatoCommand,
    Icon::NatoSupply,
    Icon::NatoSupplyBase,
    Icon::NatoSupplyLift,
    Icon::Warning,
];

impl Icon {
    // APP-6 role indicators. Team colour and the existing warning text
    // carry allegiance and status independently of the unit's role.
    pub(super) fn tactical(unit: &isle_rules::catalog::UnitType) -> Self {
        match unit.category.as_str() {
            _ if unit.id == "support_fob" => Self::NatoSupplyBase,
            _ if unit.supply_radius() > 0. && unit.helicopter => Self::NatoSupplyLift,
            _ if unit.supply_radius() > 0. => Self::NatoSupply,
            _ if unit.commander => Self::NatoCommand,
            "HEL" => Self::NatoAviation,
            "AIR" => Self::NatoAirForce,
            "AA" => Self::NatoAirDefence,
            "ART" => Self::NatoArtillery,
            "REC" => Self::NatoRecon,
            "TNK" => Self::NatoArmour,
            "LOG" | "RAIL" => Self::NatoTransport,
            "INF" if unit.capacity > 0 => Self::NatoTransport,
            "INF" if unit.tags.iter().any(|t| t == "engineer") => Self::NatoEngineer,
            _ => Self::NatoInfantry,
        }
    }

    pub(super) fn is_tactical(self) -> bool {
        (Self::NatoInfantry as usize..=Self::NatoSupplyLift as usize).contains(&(self as usize))
    }

    fn cell(self) -> (usize, usize) {
        (
            self as usize % COLUMNS * CELL,
            self as usize / COLUMNS * CELL,
        )
    }

    pub(super) fn rect(self) -> Rect {
        let (x, y) = self.cell();
        let (x, y) = (x as f32, y as f32);
        if STATS.contains(&self) {
            // A stat value sits beside the glyph. Omit the button caption area.
            Rect::new(x + 28., y + 8., x + 84., y + 64.)
        } else {
            Rect::new(x, y, x + CELL as f32, y + CELL as f32)
        }
    }

    fn strokes(self) -> &'static [&'static [(i8, i8)]] {
        use Icon::*;
        match self {
            Warning => &[
                &[(12, 2), (22, 21), (2, 21), (12, 2)],
                &[(12, 9), (12, 13)],
                &[(12, 17), (12, 17)],
            ],
            Move => &[&[(4, 20), (20, 4), (20, 16)], &[(8, 4), (20, 4)]],
            Fast => &[&[(3, 4), (11, 12), (3, 20)], &[(12, 4), (20, 12), (12, 20)]],
            Fire => &[
                &[(12, 1), (12, 7)],
                &[(12, 17), (12, 23)],
                &[(1, 12), (7, 12)],
                &[(17, 12), (23, 12)],
                &[(12, 12), (12, 12)],
            ],
            // A shell descending onto the impact line.
            FireGround => &[
                &[(3, 7), (8, 3), (12, 3), (16, 6), (18, 12), (18, 17)],
                &[(13, 12), (18, 17), (23, 12)],
                &[(9, 21), (23, 21)],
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
            Evac | Air => &[&[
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
            // Combine fast-move chevrons with the unload tray.
            UnloadAt => &[
                &[(1, 3), (5, 8), (1, 13)],
                &[(6, 3), (10, 8), (6, 13)],
                &[(16, 2), (16, 15)],
                &[(12, 11), (16, 15), (20, 11)],
                &[(9, 17), (9, 21), (23, 21), (23, 17)],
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
            Category => &[
                &[(3, 3), (10, 3), (10, 10), (3, 10), (3, 3)],
                &[(15, 3), (21, 3), (21, 10), (15, 10), (15, 3)],
                &[(3, 15), (10, 15), (10, 21), (3, 21), (3, 15)],
                &[(15, 15), (21, 15), (21, 21), (15, 21), (15, 15)],
            ],
            Cost => &[
                &[
                    (8, 2),
                    (16, 2),
                    (22, 8),
                    (22, 16),
                    (16, 22),
                    (8, 22),
                    (2, 16),
                    (2, 8),
                    (8, 2),
                ],
                &[(15, 8), (11, 8), (9, 10), (9, 14), (11, 16), (15, 16)],
            ],
            Health => &[&[
                (9, 2),
                (15, 2),
                (15, 9),
                (22, 9),
                (22, 15),
                (15, 15),
                (15, 22),
                (9, 22),
                (9, 15),
                (2, 15),
                (2, 9),
                (9, 9),
                (9, 2),
            ]],
            Deploys => &[
                &[
                    (8, 5),
                    (10, 3),
                    (14, 3),
                    (16, 5),
                    (16, 9),
                    (12, 12),
                    (8, 9),
                    (8, 5),
                ],
                &[(3, 21), (3, 18), (8, 15), (16, 15), (21, 18), (21, 21)],
            ],
            Command => &[&[
                (4, 22),
                (4, 3),
                (12, 3),
                (14, 5),
                (21, 5),
                (21, 14),
                (14, 14),
                (12, 12),
                (4, 12),
            ]],
            Sight => &[
                &[
                    (2, 12),
                    (3, 7),
                    (7, 3),
                    (12, 2),
                    (17, 3),
                    (21, 7),
                    (22, 12),
                    (21, 17),
                    (17, 21),
                    (12, 22),
                    (7, 21),
                    (3, 17),
                    (2, 12),
                ],
                &[(12, 12), (20, 5)],
                &[(10, 11), (12, 14), (14, 12)],
            ],
            Stealth => &[
                &[(3, 21), (21, 3)],
                &[(2, 12), (7, 6), (13, 5)],
                &[(11, 19), (17, 18), (22, 12)],
                &[(3, 13), (5, 15)],
                &[(19, 9), (21, 11)],
            ],
            Turn => &[
                &[
                    (3, 13),
                    (4, 8),
                    (8, 4),
                    (14, 3),
                    (19, 6),
                    (21, 11),
                    (20, 16),
                    (16, 20),
                    (10, 21),
                ],
                &[(2, 6), (3, 13), (10, 11)],
            ],
            Morale => &[
                &[(3, 20), (3, 15)],
                &[(9, 20), (9, 12)],
                &[(17, 20), (17, 3)],
                &[(11, 9), (17, 3), (22, 9)],
            ],
            RearArmour => &[
                &[
                    (3, 5),
                    (12, 2),
                    (21, 5),
                    (21, 14),
                    (18, 18),
                    (12, 22),
                    (6, 18),
                    (3, 14),
                    (3, 5),
                ],
                &[(7, 11), (12, 15), (17, 11)],
            ],
            Capacity => &[
                &[(2, 10), (2, 21), (22, 21), (22, 10)],
                &[(6, 3), (6, 14), (10, 14)],
                &[(14, 3), (14, 14), (18, 14)],
            ],
            Fuel => &[
                &[(2, 21), (16, 21)],
                &[(4, 21), (4, 3), (14, 3), (14, 21)],
                &[(4, 10), (14, 10)],
                &[(14, 12), (18, 12), (18, 18), (22, 18), (22, 8), (19, 5)],
            ],
            Forward => &[
                &[(3, 4), (3, 20)],
                &[(8, 12), (22, 12)],
                &[(14, 4), (22, 12), (14, 20)],
            ],
            Weapon => &[
                &[(2, 16), (12, 6), (17, 11), (7, 21), (2, 16)],
                &[(14, 8), (21, 2)],
                &[(8, 12), (3, 7)],
                &[(10, 17), (15, 22)],
            ],
            Range => &[
                &[(12, 2), (12, 8)],
                &[(12, 16), (12, 22)],
                &[(2, 12), (8, 12)],
                &[(16, 12), (22, 12)],
            ],
            AimTime => &[
                &[(9, 2), (15, 2)],
                &[(12, 2), (12, 5)],
                &[(12, 8), (12, 14), (16, 16)],
                &[(19, 7), (21, 5)],
            ],
            FireRate => &[
                &[(2, 4), (13, 4)],
                &[(2, 20), (13, 20)],
                &[(2, 12), (5, 12)],
                &[(9, 8), (17, 8), (22, 12), (17, 16), (9, 16), (9, 8)],
            ],
            Accuracy => &[&[(11, 13), (21, 3)], &[(16, 3), (16, 8), (21, 8)]],
            Damage => &[&[
                (14, 2),
                (4, 14),
                (11, 14),
                (9, 22),
                (20, 9),
                (13, 9),
                (14, 2),
            ]],
            Penetration => &[
                &[(6, 2), (3, 10), (3, 14), (6, 22)],
                &[(11, 2), (8, 10), (8, 14), (11, 22)],
                &[(2, 12), (22, 12)],
                &[(17, 7), (22, 12), (17, 17)],
            ],
            Direct => &[
                &[(2, 4), (2, 20)],
                &[(2, 12), (22, 12)],
                &[(15, 5), (22, 12), (15, 19)],
            ],
            Indirect => &[
                &[
                    (2, 20),
                    (4, 12),
                    (8, 6),
                    (12, 4),
                    (16, 6),
                    (19, 11),
                    (21, 19),
                ],
                &[(14, 15), (21, 19), (22, 12)],
            ],
            Turret => &[
                &[
                    (2, 17),
                    (2, 10),
                    (6, 6),
                    (12, 6),
                    (15, 10),
                    (15, 17),
                    (2, 17),
                ],
                &[(15, 10), (22, 4)],
                &[(5, 21), (16, 21)],
            ],
            Ground => &[&[(2, 20), (9, 4), (14, 14), (18, 8), (22, 20), (2, 20)]],
            GroundAir => &[
                &[(3, 7), (8, 12), (17, 8), (22, 3)],
                &[(10, 2), (15, 9)],
                &[(2, 21), (8, 16), (14, 21), (22, 21)],
            ],
            Reload => &[
                &[
                    (21, 13),
                    (19, 18),
                    (15, 21),
                    (9, 21),
                    (5, 18),
                    (3, 13),
                    (4, 8),
                    (8, 4),
                    (14, 3),
                    (20, 8),
                ],
                &[(14, 9), (21, 9), (21, 2)],
            ],
            NatoInfantry => &[&[(1, 3), (23, 21)], &[(1, 21), (23, 3)]],
            NatoEngineer => &[&[(5, 21), (5, 9), (19, 9), (19, 21)], &[(12, 9), (12, 21)]],
            NatoRecon => &[&[(1, 21), (23, 3)]],
            NatoAirDefence => &[&[
                (1, 21),
                (3, 15),
                (7, 11),
                (12, 10),
                (17, 11),
                (21, 15),
                (23, 21),
            ]],
            NatoAviation => &[&[(5, 7), (5, 17), (19, 7), (19, 17), (5, 7)]],
            NatoAirForce => &[&[
                (7, 8),
                (17, 16),
                (20, 14),
                (20, 10),
                (17, 8),
                (7, 16),
                (4, 14),
                (4, 10),
                (7, 8),
            ]],
            NatoTransport => &[
                &[(12, 6), (12, 18)],
                &[(6, 9), (18, 15)],
                &[(6, 15), (18, 9)],
            ],
            NatoCommand => &[&[(2, 22), (2, 2), (22, 2), (22, 15), (2, 15)]],
            NatoSupplyLift => &[&[(5, 6), (5, 14), (19, 6), (19, 14), (5, 6)]],
            NatoArmour | NatoArtillery | NatoSupply | NatoSupplyBase => &[],
            Resupply => &[
                &[(2, 6), (22, 6), (22, 21), (2, 21), (2, 6)],
                &[(8, 6), (8, 2), (16, 2), (16, 6)],
                &[(12, 10), (12, 17)],
                &[(8, 13), (16, 13)],
            ],
        }
    }

    pub(super) fn distance(self, p: Vec2) -> f32 {
        let radius = match self {
            Self::Fire | Self::Range => 8.,
            Self::Hold => 9.,
            Self::Optics => 2.5,
            _ => 0.,
        };
        let mut distance = if radius > 0. {
            (p.distance(Vec2::splat(12.)) - radius).abs()
        } else {
            f32::INFINITY
        };
        match self {
            Self::NatoArmour => {
                let nearest = vec2(p.x.clamp(8., 16.), 12.);
                distance = (p.distance(nearest) - 4.5).abs();
            }
            Self::NatoArtillery => distance = p.distance(Vec2::splat(12.)) - 2.8,
            Self::NatoTransport => distance = (p.distance(Vec2::splat(12.)) - 6.).abs(),
            Self::NatoSupplyBase => {
                let r = p.distance(Vec2::splat(12.));
                distance = (r - 10.).abs().min((r - 10.).max(16. - p.y));
            }
            Self::NatoSupply | Self::NatoSupplyLift => {
                distance = (p.x - 12.).abs() - 11.;
                distance = distance.max((p.y - 19.).abs() - 2.);
            }
            Self::AimTime => distance = (p.distance(vec2(12., 14.)) - 8.5).abs(),
            Self::Accuracy => {
                let d = p.distance(vec2(11., 13.));
                distance = (d - 9.).abs().min((d - 4.).abs());
            }
            _ => {}
        }
        if self.is_tactical() && !matches!(self, Self::NatoSupplyBase | Self::NatoCommand) {
            let frame = (p - Vec2::splat(12.)).abs() - vec2(11., 9.);
            distance = distance.min(frame.max_element().abs());
        }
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
    let width = CELL * COLUMNS;
    let height = CELL * (COMMANDS.len() + STATS.len()).div_ceil(COLUMNS);
    let mut pixels = vec![[255, 255, 255, 0]; width * height];
    for &icon in COMMANDS.iter().chain(STATS) {
        let (left, top) = icon.cell();
        let weight = if icon.is_tactical() {
            2.35
        } else if STATS.contains(&icon) {
            2.9
        } else {
            2.5
        };
        for y in 0..64 {
            for x in 30..82 {
                let point = (vec2(x as f32, y as f32) + Vec2::splat(0.5)) * 0.5 - vec2(16., 6.);
                let alpha = (weight - 2. * icon.distance(point)).clamp(0., 1.);
                pixels[(top + y) * width + left + x][3] = (alpha * 255.) as u8;
            }
        }
    }
    Image::new(
        Extent3d {
            width: width as u32,
            height: height as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels.into_flattened(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

#[test]
fn tactical_roles_distinguish_arms_transport_and_command() {
    for (id, icon) in [
        ("sdf_engineer", Icon::NatoEngineer),
        ("sdf_scout_walker", Icon::NatoRecon),
        ("sdf_barrage_launcher", Icon::NatoArtillery),
        ("sdf_cloudguard", Icon::NatoAirDefence),
        ("sdf_falcon_aa", Icon::NatoAviation),
        ("sdf_nova_aa", Icon::NatoAirForce),
        ("sdf_command_squad", Icon::NatoCommand),
        ("sdf_centurion_apc", Icon::NatoTransport),
        ("works_armoured_train", Icon::NatoTransport),
    ] {
        let unit = catalog().units.iter().find(|u| u.id == id).unwrap();
        assert_eq!(Icon::tactical(unit), icon, "{id}");
    }
}

#[test]
fn every_command_symbol_is_inside_its_own_cell_with_a_clear_caption() {
    let image = sheet();
    let data = image.data.unwrap();
    let width = image.texture_descriptor.size.width as usize;
    for &icon in COMMANDS {
        let (left, top) = icon.cell();
        let alpha = |x, y| data[4 * ((top + y) * width + left + x) + 3];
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
        let (left, top) = icon.cell();
        for y in top..top + CELL {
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

#[test]
fn shared_icon_sheet_fits_small_textures_and_has_unique_cells() {
    let image = sheet();
    assert!(image.width() <= 2048 && image.height() <= 2048);
    let mut cells = Vec::new();
    for &icon in COMMANDS.iter().chain(STATS) {
        let cell = icon.rect();
        assert!(cell.min.min_element() >= 0.);
        assert!(
            cell.max
                .cmple(vec2(image.width() as f32, image.height() as f32))
                .all()
        );
        assert!(
            cells
                .iter()
                .all(|&other| cell.intersect(other).area() == 0.)
        );
        cells.push(cell);
    }
}

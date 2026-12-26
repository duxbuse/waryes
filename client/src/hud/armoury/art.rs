//! Side views built once at startup. Each atlas cell uses a 128×48 artboard.
use super::*;
use bevy::{
    asset::RenderAssetUsages,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WeaponArt {
    Rifle,
    Carbine,
    HeavyRifle,
    Sniper,
    Pistol,
    Flamer,
    Launcher,
    Pod,
    Seeker,
    Bomb,
    Mortar,
    Cannon,
    Howitzer,
    Rotary,
    Auto,
    Laser,
    Pulse,
    Fusion,
    Ion,
    Battery,
    Fist,
    Blade,
    Hammer,
    Unknown,
}

const COLS: usize = 6;
const SCALE: usize = 2;
const WIDTH: usize = SCALE * 128;
const HEIGHT: usize = SCALE * 48;
const STRIDE: usize = WIDTH * COLS;
const ALL: &[WeaponArt] = {
    use WeaponArt::*;
    &[
        Rifle, Carbine, HeavyRifle, Sniper, Pistol, Flamer, Launcher, Pod, Seeker, Bomb, Mortar,
        Cannon, Howitzer, Rotary, Auto, Laser, Pulse, Fusion, Ion, Battery, Fist, Blade, Hammer,
        Unknown,
    ]
};

impl WeaponArt {
    pub(crate) fn from_id(id: &str) -> Self {
        use WeaponArt::*;
        match id {
            "sdf_laser_rifle"
            | "sdf_laser_rifle_militia"
            | "vanguard_kinetic_rifle"
            | "sdf_heavy_laser_rifle" => Rifle,
            "command_carbine" | "vanguard_kinetic_carbine" | "sdf_laser_rifle_pintle" => Carbine,
            "sdf_heavy_auto_cannon_hull"
            | "sdf_heavy_auto_cannon_tripod"
            | "vanguard_heavy_bolter_pintle"
            | "vanguard_twin_kinetic_rifle"
            | "vanguard_heavy_auto_cannon" => HeavyRifle,
            "sdf_sniper_rifle" | "vanguard_sniper_rifle" => Sniper,
            "vanguard_kinetic_pistol" => Pistol,
            "sdf_flamer" => Flamer,
            "aa_manpads" | "sdf_manpad_missile" | "sdf_at_launcher" | "vanguard_at_launcher" => {
                Launcher
            }
            "sdf_vortex_missile_launcher"
            | "vanguard_typhoon_missile"
            | "vanguard_rotary_missile"
            | "sdf_aa_rocket"
            | "vanguard_skyhammer_missile" => Pod,
            "sdf_barrage_missile"
            | "sdf_hellstrike_missile"
            | "sdf_skystrike_missile"
            | "vanguard_skystrike_missile"
            | "vanguard_skyguard_missile"
            | "aa_radar"
            | "aa_airborne"
            | "aa_heat" => Seeker,
            "sdf_tactical_bomb"
            | "sdf_heavy_bomb_payload"
            | "vanguard_hellstorm_bomb"
            | "vanguard_sticky" => Bomb,
            "sdf_infantry_mortar" | "vanguard_plasma_mortar_weapon" => Mortar,
            "sdf_cannon_120mm"
            | "sdf_long_barrel_cannon"
            | "sdf_siege_mortar"
            | "sdf_behemoth_cannon" => Cannon,
            "sdf_howitzer_155mm"
            | "sdf_bombast_cannon"
            | "sdf_howitzer_105mm"
            | "vanguard_howitzer_100mm"
            | "vanguard_howitzer_152mm" => Howitzer,
            "sdf_rotary_cannon_tank"
            | "sdf_rotary_cannon_air"
            | "vanguard_rotary_assault_cannon" => Rotary,
            "sdf_auto_cannon_30mm_air"
            | "sdf_skysweeper_cannon"
            | "vanguard_hunter_kinetic_cannon"
            | "vanguard_twin_heavy_auto_cannon" => Auto,
            "sdf_heavy_laser_cannon_tripod"
            | "sdf_tank_hunter_laser"
            | "sdf_rapid_laser_cannon"
            | "sdf_orbital_lance"
            | "vanguard_twin_heavy_laser_cannon"
            | "vanguard_heavy_laser_cannon"
            | "vanguard_hunter_laser_cannon"
            | "vanguard_air_laser_cannon"
            | "vanguard_turbo_laser" => Laser,
            "sdf_centurion_pulse" | "vanguard_light_pulse_turret" => Pulse,
            "vanguard_fusion_gun" | "vanguard_heavy_fusion_cannon" => Fusion,
            "vanguard_ion_rifle" | "vanguard_ion_cannon_heavy" | "vanguard_ion_cannon" => Ion,
            "vanguard_hurricane_kinetic_array" => Battery,
            "vanguard_walker_fist" => Fist,
            "vanguard_saw_blade" => Blade,
            "vanguard_shock_hammer" => Hammer,
            _ => Unknown,
        }
    }
    pub(crate) fn rect(self) -> Rect {
        let x = (self as usize % COLS * WIDTH) as f32;
        let y = (self as usize / COLS * HEIGHT) as f32;
        Rect::new(x, y, x + WIDTH as f32, y + HEIGHT as f32)
    }
}

pub(crate) fn sheet() -> Image {
    let rows = HEIGHT * ALL.len().div_ceil(COLS);
    let mut pixels = vec![[0u8; 4]; STRIDE * rows];
    for &kind in ALL {
        let r = kind.rect();
        let start = r.min.y as usize * STRIDE + r.min.x as usize;
        Canvas(&mut pixels[start..]).draw(kind);
    }
    Image::new(
        Extent3d {
            width: STRIDE as u32,
            height: rows as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels.into_flattened(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

#[test]
fn all_catalogue_mounts_have_a_recognisable_illustration() {
    for weapon in catalog().units.iter().flat_map(|u| &u.weapons) {
        assert_ne!(
            WeaponArt::from_id(&weapon.id),
            WeaponArt::Unknown,
            "{}",
            weapon.id
        );
    }
    let data = sheet().data.unwrap();
    let mut silhouettes = std::collections::HashSet::new();
    for &kind in ALL {
        let r = kind.rect();
        let start = r.min.y as usize * STRIDE + r.min.x as usize;
        let mut mask = Vec::new();
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                if data[4 * (start + y * STRIDE + x) + 3] != 0 {
                    assert!(x > 0 && y > 0 && x + 1 < WIDTH && y + 1 < HEIGHT);
                    mask.push((x, y));
                }
            }
        }
        assert!(mask.len() > WIDTH * HEIGHT / 10, "{kind:?}");
        if kind != WeaponArt::Unknown {
            assert!(
                silhouettes.insert(mask),
                "Duplicate silhouette for {kind:?}"
            );
        }
    }
}

struct Canvas<'a>(&'a mut [[u8; 4]]);
const SHADE: u32 = 0x091923;
const IRON: u32 = 0x587789;
const STEEL: u32 = 0x95b2be;
const LIGHT: u32 = 0xe1eff3;
const BRASS: u32 = 0xfac176;
const GLOW: u32 = 0x6befe0;

impl Canvas<'_> {
    // Scan each trapezoid in double resolution. X extents are exclusive.
    fn panel(
        &mut self,
        colour: u32,
        (y0, l0, r0): (usize, usize, usize),
        (y1, l1, r1): (usize, usize, usize),
    ) {
        let rgba = [(colour >> 16) as u8, (colour >> 8) as u8, colour as u8, 255];
        for y in y0 * SCALE..y1 * SCALE {
            let span = 2 * SCALE * (y1 - y0);
            let t = 2 * (y - y0 * SCALE) + 1;
            let x = |a, b| y * STRIDE + (SCALE * (a * (span - t) + b * t) + span / 2) / span;
            self.0[x(l0, l1)..x(r0, r1)].fill(rgba);
        }
    }

    fn bar(&mut self, colour: u32, x: usize, y: usize, w: usize, h: usize) {
        self.panel(colour, (y, x, x + w), (y + h, x, x + w));
    }
    fn plate(&mut self, x: usize, y: usize, w: usize, h: usize) {
        self.bar(IRON, x, y, w, h);
        self.bar(STEEL, x, y, w, h - 3);
        self.bar(LIGHT, x, y, w, 2);
    }
    fn vents(&mut self, x: usize, y: usize, n: usize) {
        for i in 0..n {
            self.bar(SHADE, x + 5 * i, y, 3, 5);
        }
    }
    fn grip(&mut self, x: usize) {
        self.panel(SHADE, (23, x, x + 12), (43, x - 7, x + 3));
        self.panel(IRON, (26, x, x + 9), (41, x - 6, x + 1));
        self.bar(STEEL, x + 6, 27, 2, 5);
        self.bar(STEEL, x + 4, 32, 12, 2);
        self.bar(STEEL, x + 15, 26, 2, 7);
    }
    fn scope(&mut self, x: usize) {
        self.bar(IRON, x + 7, 11, 9, 6);
        self.plate(x, 6, 24, 7);
        self.plate(x + 18, 4, 8, 11);
        self.bar(GLOW, x + 25, 5, 2, 8);
        self.bar(SHADE, x + 5, 7, 2, 6);
    }

    fn draw(&mut self, kind: WeaponArt) {
        use WeaponArt::*;
        match kind {
            Rifle | Carbine | Sniper | Flamer | HeavyRifle | Pistol | Unknown => {
                if kind == Pistol {
                    self.panel(IRON, (19, 39, 59), (44, 30, 46));
                    self.panel(SHADE, (25, 40, 53), (41, 34, 45));
                    self.bar(BRASS, 30, 41, 17, 3);
                    self.bar(IRON, 51, 28, 20, 3);
                    self.bar(IRON, 68, 17, 3, 13);
                    self.bar(STEEL, 55, 22, 3, 5);
                    self.plate(32, 10, 60, 13);
                    self.bar(IRON, 35, 6, 9, 5);
                    self.bar(LIGHT, 86, 6, 4, 4);
                    self.bar(IRON, 92, 12, 6, 8);
                    self.bar(BRASS, 88, 10, 4, 13);
                    self.vents(37, 13, 3);
                    return;
                }
                // Skeleton stock, receiver and trigger.
                self.panel(IRON, (17, 6, 38), (31, 6, 14));
                self.panel(STEEL, (17, 7, 37), (23, 7, 31));
                self.bar(LIGHT, 6, 17, 30, 2);
                self.bar(IRON, 5, 16, 4, 17);
                self.grip(38);
                self.plate(30, 15, 36, 13);
                self.bar(SHADE, 37, 18, 16, 4);
                self.bar(GLOW, 38, 19, 9, 2);
                self.bar(BRASS, 30, 15, 3, 13);
                if kind == Sniper {
                    self.scope(33);
                    self.plate(65, 17, 20, 8);
                    self.plate(83, 18, 36, 5);
                    self.bar(BRASS, 111, 17, 3, 7);
                    self.plate(114, 16, 10, 9);
                    self.panel(STEEL, (24, 76, 80), (42, 66, 69));
                    self.panel(STEEL, (24, 78, 81), (42, 91, 94));
                    self.bar(IRON, 54, 28, 10, 8);
                } else {
                    self.bar(IRON, 34, 11, 29, 4);
                    self.bar(LIGHT, 38, 8, 22, 3);
                    self.bar(BRASS, 58, 8, 3, 4);
                    if kind == Flamer {
                        self.plate(55, 25, 20, 15);
                        self.bar(BRASS, 55, 32, 20, 4);
                        self.plate(65, 17, 32, 10);
                        self.panel(BRASS, (14, 104, 118), (20, 92, 118));
                        self.panel(BRASS, (20, 92, 118), (29, 104, 118));
                        self.vents(102, 19, 3);
                        self.bar(LIGHT, 116, 14, 4, 15);
                    } else {
                        let end = match kind {
                            Carbine => 81,
                            HeavyRifle => 97,
                            _ => 89,
                        };
                        self.panel(IRON, (27, 56, 68), (42, 61, 74));
                        self.panel(STEEL, (28, 58, 67), (37, 61, 70));
                        self.bar(BRASS, 61, 40, 14, 3);
                        self.plate(66, 15, end - 66, 12);
                        self.vents(69, 18, (end - 69) / 5);
                        self.bar(IRON, end - 5, 10, 3, 6);
                        self.plate(end, 18, 17, 6);
                        self.plate(end + 14, 16, 10, 9);
                        self.bar(BRASS, end + 14, 16, 3, 9);
                        if kind == HeavyRifle {
                            self.plate(40, 24, 24, 16);
                            self.bar(IRON, 44, 28, 15, 10);
                            self.vents(45, 30, 3);
                            self.panel(STEEL, (26, 78, 83), (44, 71, 74));
                            self.panel(STEEL, (26, 82, 86), (44, 96, 99));
                        }
                    }
                }
            }
            Launcher => {
                self.grip(61);
                self.scope(50);
                self.plate(9, 14, 105, 14);
                self.panel(IRON, (12, 5, 18), (32, 5, 18));
                self.bar(BRASS, 9, 12, 4, 20);
                self.plate(104, 11, 16, 20);
                self.bar(BRASS, 109, 11, 4, 20);
                self.bar(SHADE, 25, 18, 67, 4);
                self.bar(STEEL, 27, 18, 44, 2);
                self.bar(GLOW, 83, 18, 8, 3);
                self.plate(34, 26, 24, 7);
                self.bar(IRON, 83, 26, 6, 13);
            }
            Seeker | Bomb => {
                self.panel(STEEL, (5, 12, 20), (21, 9, 42));
                self.panel(IRON, (27, 9, 42), (43, 12, 20));
                self.plate(7, 18, 92, 12);
                if kind == Bomb {
                    self.panel(STEEL, (12, 45, 95), (21, 21, 114));
                    self.bar(STEEL, 21, 21, 96, 6);
                    self.panel(IRON, (26, 21, 114), (35, 45, 95));
                    self.bar(BRASS, 85, 12, 6, 23);
                    self.bar(LIGHT, 45, 13, 40, 3);
                } else {
                    self.panel(STEEL, (8, 47, 53), (20, 44, 72));
                    self.panel(IRON, (27, 44, 72), (40, 47, 53));
                    self.panel(LIGHT, (18, 99, 106), (24, 99, 124));
                    self.panel(IRON, (24, 99, 124), (30, 99, 106));
                    self.bar(BRASS, 92, 18, 5, 12);
                    self.bar(IRON, 12, 22, 42, 3);
                }
                self.bar(SHADE, 24, 21, 22, 5);
                self.bar(BRASS, 24, 21, 15, 2);
            }
            Mortar | Howitzer => {
                self.panel(IRON, (20, 61, 66), (42, 73, 78));
                self.panel(STEEL, (20, 60, 64), (42, 47, 50));
                self.bar(IRON, 23, 40, 25, 5);
                self.panel(IRON, (5, 78, 101), (41, 25, 45));
                self.panel(STEEL, (5, 80, 94), (39, 29, 41));
                self.panel(LIGHT, (5, 80, 84), (39, 29, 33));
                self.panel(BRASS, (9, 73, 93), (12, 69, 90));
                self.plate(52, 20, 17, 9);
                if kind == Howitzer {
                    self.plate(24, 26, 42, 11);
                    self.plate(55, 14, 32, 8);
                    self.bar(SHADE, 44, 31, 11, 14);
                    self.bar(STEEL, 47, 34, 6, 8);
                }
            }
            Hammer => {
                self.plate(15, 21, 81, 7);
                self.vents(18, 22, 8);
                self.plate(75, 10, 37, 28);
                for x in [70, 109] {
                    self.plate(x, 5, 9, 38);
                }
                self.bar(BRASS, 82, 11, 4, 24);
                self.bar(SHADE, 89, 18, 15, 11);
                self.bar(GLOW, 92, 21, 9, 5);
            }
            Blade => {
                self.plate(6, 20, 27, 8);
                self.bar(BRASS, 32, 10, 6, 28);
                self.panel(STEEL, (15, 38, 108), (24, 38, 122));
                self.panel(IRON, (24, 38, 122), (33, 38, 108));
                self.bar(SHADE, 43, 21, 64, 5);
                self.bar(BRASS, 45, 22, 55, 2);
                for x in (39..110).step_by(7) {
                    self.panel(LIGHT, (33, x, x + 7), (39, x + 1, x + 2));
                }
            }
            Fist => {
                self.plate(23, 10, 36, 29);
                self.plate(48, 6, 30, 36);
                self.bar(BRASS, 34, 10, 6, 29);
                for y in [6, 16, 26, 36] {
                    self.plate(79, y, 19, 9);
                    self.plate(99, y + 1, 8, 8);
                }
                self.plate(57, 20, 30, 12);
                self.bar(IRON, 55, 15, 17, 3);
            }
            // Common traverse ring and breech. Each mount has its own barrel group.
            _ => {
                self.bar(IRON, 14, 34, 43, 7);
                self.bar(STEEL, 20, 34, 9, 6);
                self.plate(10, 14, 46, 21);
                self.plate(17, 8, 25, 8);
                self.bar(BRASS, 25, 8, 4, 6);
                self.vents(15, 19, 4);
                self.bar(SHADE, 15, 27, 21, 4);
                self.bar(GLOW, 16, 28, 14, 2);
                match kind {
                    Cannon => {
                        self.plate(52, 18, 64, 9);
                        self.plate(47, 15, 22, 15);
                        self.plate(108, 15, 15, 14);
                        self.bar(BRASS, 72, 18, 5, 9);
                        self.bar(SHADE, 112, 19, 7, 7);
                    }
                    Rotary | Auto | Battery => {
                        let barrels = if kind == Rotary { 4 } else { 2 };
                        let spacing = if barrels == 4 { 6 } else { 13 };
                        for i in 0..barrels {
                            let y = 14 + spacing * i;
                            self.plate(52, y, 68, 5);
                            self.bar(BRASS, 113, y, 3, 5);
                        }
                        if kind != Auto {
                            for x in [65, 96] {
                                self.plate(x, 12, 6, 26);
                            }
                        }
                        if kind == Battery {
                            self.plate(48, 8, 39, 31);
                            self.vents(54, 19, 5);
                        }
                    }
                    Pulse | Pod => {
                        self.plate(45, 10, 40, 28);
                        self.bar(BRASS, 49, 10, 4, 28);
                        self.vents(57, 15, 4);
                        for y in [12, 25] {
                            self.plate(83, y, 26, 11);
                            self.bar(IRON, 106, y, 9, 11);
                            if kind == Pulse {
                                self.bar(GLOW, 110, y + 1, 3, 9);
                            } else {
                                self.panel(BRASS, (y + 1, 106, 113), (y + 5, 106, 124));
                                self.panel(STEEL, (y + 5, 106, 124), (y + 10, 106, 113));
                            }
                        }
                        self.bar(SHADE, 56, 25, 21, 7);
                        self.bar(STEEL, 58, 26, 11, 2);
                    }
                    Fusion | Laser | Ion => {
                        self.plate(52, 16, 66, 14);
                        self.bar(SHADE, 55, 19, 60, 7);
                        self.bar(if kind == Fusion { BRASS } else { GLOW }, 55, 20, 60, 4);
                        let pitch = if kind == Ion { 9 } else { 17 };
                        for x in (55..102).step_by(pitch) {
                            self.plate(x, 12, 5, 22);
                        }
                        self.plate(109, 13, 9, 20);
                        if kind == Laser {
                            self.bar(GLOW, 118, 19, 6, 6);
                        }
                    }
                    _ => unreachable!(),
                }
            }
        }
    }
}

//! Active mounts share a single dynamic texture. One HUD item per vehicle
//! keeps the entity count independent of weapon count and firing rate.
use super::*;
use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use isle_rules::{Unit, WeaponPhase};
use std::{f32::consts::TAU, sync::LazyLock};

const AIM: u32 = 0x52baff;
const RELOAD: u32 = 0x56ed98;
const BURST: u32 = 0xffcc78;
const TRACK: u32 = 0x354451;
const BACK: u32 = 0x06131d;

// Angle is a fraction of a turn, clockwise from twelve o'clock.
fn ink(phase: WeaponPhase, angle: f32) -> u32 {
    use WeaponPhase::*;
    match phase {
        Ready => AIM,
        Turning if (angle * 8.).fract() < 0.5 => AIM,
        Aiming(f) if angle < f => AIM,
        Reloading(f) if angle < f => RELOAD,
        Firing { left, total } => {
            let shot = angle * total as f32;
            if !(0.15..0.85).contains(&shot.fract()) {
                BACK
            } else if shot >= total.saturating_sub(left) as f32 {
                BURST
            } else {
                TRACK
            }
        }
        Held if (angle * 8.).fract() < 0.5 => 0x889baa,
        Held => BACK,
        _ => TRACK,
    }
}

// Each clock uses an inset square sampled at twice the HUD resolution.
// Keep the polar coordinates constant across every unit and frame.
const CELL: usize = 44;
const COLUMNS: usize = 16;
const WIDTH: usize = CELL * COLUMNS;
static SAMPLES: LazyLock<Vec<(f32, f32)>> = LazyLock::new(|| {
    (0..CELL * CELL)
        .map(|i| {
            let axis = |v: usize| (v as f32 + 0.5 - CELL as f32 / 2.) * 0.5;
            let p = vec2(axis(i % CELL), axis(i / CELL));
            (p.length(), (p.x.atan2(-p.y) / TAU).rem_euclid(1.))
        })
        .collect()
});

#[derive(PartialEq)]
pub(super) struct Dial {
    index: usize,
    selected: bool,
    pub(super) diameter: f32,
    phases: Vec<WeaponPhase>,
}

impl Dial {
    pub(super) fn active(u: &Unit, selected: bool, index: usize, width: f32) -> Option<Self> {
        use WeaponPhase::*;
        if !u
            .weapons
            .iter()
            .enumerate()
            .any(|(slot, _)| match u.weapon_phase(slot) {
                Idle => false,
                Held => selected,
                _ => true,
            })
        {
            return None;
        }
        let guns = &catalog().units[u.kind].weapons;
        let mut slots: Vec<_> = (0..guns.len()).collect();
        slots.sort_by(|&a, &b| guns[b].penetration.total_cmp(&guns[a].penetration));
        let phases = slots.into_iter().map(|slot| u.weapon_phase(slot)).collect();
        // Adaptive UI fits small windows into a 1280 px logical viewport.
        let diameter = match (selected, guns.len()) {
            (false, _) if width <= 1280. => 10.,
            (false, _) => 12.,
            (true, 1..=2) => 17.,
            (true, 3) => 19.,
            (true, _) => 22.,
        };
        Some(Self {
            index,
            selected,
            diameter,
            phases,
        })
    }

    pub(super) fn rect(&self) -> Rect {
        let center = vec2((self.index % COLUMNS) as f32, (self.index / COLUMNS) as f32);
        Rect::from_center_half_size((center + 0.5) * CELL as f32, Vec2::splat(self.diameter))
    }

    fn draw(&self, pixels: &mut [u8]) {
        let side = self.diameter;
        let radius = side / 2.;
        let n = self.phases.len() as f32;
        let pitch = (radius - 0.65) / (n + 0.99);
        let outer = pitch * (n + 0.65);
        let half_line = (pitch * 0.34).clamp(0.48, 1.1);
        let dot = if self.selected {
            (pitch * 0.55).min(0.95)
        } else {
            0.
        };
        let x = self.index % COLUMNS * CELL;
        let y = self.index / COLUMNS * CELL;
        let inset = CELL / 2 - side as usize;
        for row in inset..CELL - inset {
            let base = (y + row) * WIDTH + x;
            for col in inset..CELL - inset {
                let (d, angle) = SAMPLES[row * CELL + col];
                let i = ((outer - d) / pitch).round() as usize;
                let color = if d < dot {
                    BURST
                } else if i < self.phases.len() && (outer - i as f32 * pitch - d).abs() <= half_line
                {
                    ink(self.phases[i], angle)
                } else {
                    BACK
                };
                let [_, r, g, b] = color.to_be_bytes();
                let alpha = ((radius - d + 0.25).clamp(0., 0.5) * 510.) as u8;
                let offset = (base + col) * 4;
                pixels[offset..offset + 4].copy_from_slice(&[r, g, b, alpha]);
            }
        }
    }
}

pub(super) fn sheet() -> Image {
    let mut sheet = Image::new_fill(
        Extent3d {
            width: WIDTH as u32,
            height: CELL as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        &[0; 4],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::all(),
    );
    sheet.sampler = ImageSampler::linear();
    sheet
}

pub(super) fn update(
    items: &[Item],
    slots: &Panels,
    images: &mut Assets<Image>,
    sheet: &Handle<Image>,
) {
    let clocks = items.iter().filter_map(|item| item.dial.as_ref());
    let Some(last) = clocks.clone().next_back() else {
        return;
    };
    if clocks
        .clone()
        .eq(slots.0.iter().filter_map(|(_, _, item)| item.dial.as_ref()))
    {
        return;
    }
    let mut image = images.get_mut(sheet).unwrap();
    let height = ((last.index / COLUMNS + 1) * CELL) as u32;
    if height > image.height() {
        image.resize(Extent3d {
            width: WIDTH as u32,
            height,
            depth_or_array_layers: 1,
        });
    }
    let pixels = image.data.as_mut().unwrap();
    for dial in clocks {
        dial.draw(pixels);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use isle_rules::WeaponState;

    fn engaging(id: u32, pos: [f32; 2], name: &str) -> Unit {
        let kind = catalog().units.iter().position(|u| u.id == name).unwrap();
        let n = catalog().units[kind].weapons.len();
        Unit {
            id,
            pos,
            kind,
            hp: 8.,
            ammo: vec![10; n],
            weapons: (0..n)
                .map(|slot| WeaponState {
                    aim: slot as u32 + 1,
                    required: 10,
                    ..default()
                })
                .collect(),
            ..default()
        }
    }

    #[test]
    fn overhead_clocks_keep_the_heaviest_mount_outside_and_clear_of_badges() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.perform(Action::Vote);
        g.selected = vec![1];
        let center = [-8100., 0.];
        for (width, viewport, nearby) in [
            (150., 1280., 10.),
            (1500., 1440., 12.),
            (12000., 1920., 12.),
        ] {
            g.size.x = viewport;
            g.zoom = g.zoom_for_width(width);
            g.focus_point(center);
            let p = |dx| g.ground(g.field_rect().center() + Vec2::X * dx);
            let mut ally = engaging(3, p(-240.), "sdf_bastion_mbt");
            ally.owner = 2;
            let mut idle = engaging(4, p(240.), "sdf_bastion_mbt");
            idle.weapons.clear();
            g.view.state.units = vec![
                engaging(1, p(0.), "sdf_behemoth"),
                engaging(2, p(145.), "sdf_bastion_mbt"),
                ally,
                idle,
            ];
            let items = layout(&g);
            let dials: Vec<_> = items.iter().filter(|i| i.dial.is_some()).collect();
            assert_eq!(dials.len(), 2);
            assert_eq!(dials[0].rect.width(), 22.);
            assert_eq!(dials[1].rect.width(), nearby);
            assert_eq!(
                dials[0].dial.as_ref().unwrap().phases,
                [0.1, 0.4, 0.2, 0.3, 0.5].map(WeaponPhase::Aiming)
            );
            for dial in dials {
                assert!(dial.action.is_none());
                assert!(dial.rect.max.y < g.field_rect().center().y);
                assert!(
                    items
                        .iter()
                        .filter(|i| i.action.is_some())
                        .all(|i| i.rect.intersect(dial.rect).is_empty())
                );
            }
        }
        g.history.cursor = Some(0);
        assert!(layout(&g).iter().all(|i| i.dial.is_none()));
    }

    #[test]
    fn a_full_column_set_does_not_crop_or_reuse_other_units_pixels() {
        let mut images = Assets::default();
        let texture = images.add(sheet());
        let mut hud = Layout::default();
        let unit = engaging(1, [0.; 2], "sdf_bastion_mbt");
        for index in 0..=COLUMNS {
            let mut dial = Dial::active(&unit, true, index, 1280.).unwrap();
            dial.phases[0] = if index == COLUMNS {
                WeaponPhase::Reloading(1.)
            } else {
                WeaponPhase::Aiming(1.)
            };
            hud.text([0.; 4], "", 1., CLEAR, CLEAR).dial = Some(dial);
        }
        update(&hud.0, &Panels::default(), &mut images, &texture);
        let image = images.get(&texture).unwrap();
        assert_eq!(image.height(), CELL as u32 * 2);
        for (index, item) in hud.0.iter().enumerate() {
            let dial = item.dial.as_ref().unwrap();
            assert_eq!(dial.diameter, 17.);
            let uv = dial.rect();
            let pixel = |p: Vec2| {
                let i = (p.y as usize * WIDTH + p.x as usize) * 4;
                &image.data.as_ref().unwrap()[i..i + 4]
            };
            assert_eq!(pixel(uv.min)[3], 0);
            let rim = pixel(uv.center() - Vec2::Y * 14.);
            let color = if index == COLUMNS { RELOAD } else { AIM };
            assert_eq!(&rim[..3], &color.to_be_bytes()[1..]);
        }
    }

    #[test]
    fn clockwise_from_twelve_with_one_gold_segment_per_remaining_round() {
        use isle_rules::WeaponPhase::*;
        for (phase, color) in [(Aiming(0.25), AIM), (Reloading(0.25), RELOAD)] {
            assert_eq!(ink(phase, 0.0), color);
            assert_eq!(ink(phase, 0.249), color);
            assert_eq!(ink(phase, 0.251), TRACK);
            assert_eq!(ink(phase, 0.99), TRACK);
        }
        assert_eq!(ink(Aiming(0.), 0.), TRACK);
        assert_eq!(ink(Reloading(1.), 0.999), RELOAD);
        for left in 0..=10 {
            for n in 0..10 {
                let angle = (n as f32 + 0.5) / 10.;
                assert_eq!(
                    ink(Firing { left, total: 10 }, angle) == BURST,
                    n >= 10 - left
                );
            }
        }
    }
}

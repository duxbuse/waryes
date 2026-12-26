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
        // Leave a narrow gap at every tenth, including on the unfilled track.
        Aiming(_) | Reloading(_) if !(0.16..0.84).contains(&(angle * 10.).fract()) => BACK,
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
        _ => TRACK,
    }
}

// Each clock uses an inset square sampled at twice the HUD resolution.
// Keep the polar coordinates constant across every unit and frame.
const MAX_DIAMETER: usize = 36;
const CELL: usize = 2 * MAX_DIAMETER;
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
    unit: u32,
    index: usize,
    selected: bool,
    highlighted: Option<usize>,
    pub(super) diameter: f32,
    phases: Vec<WeaponPhase>,
}

struct Tracks {
    pitch: f32,
    outer: f32,
}

impl Tracks {
    fn nearest(&self, distance: f32) -> usize {
        ((self.outer - distance) / self.pitch).round() as usize
    }
}

impl Layout {
    // Use the actual marker position, including any offset to clear a badge.
    // The whole track is hoverable, including gaps between segments.
    pub(super) fn ring_at(&self, unit: u32, point: Vec2) -> Option<usize> {
        self.0.iter().find_map(|item| {
            let dial = item.dial.as_ref()?;
            if dial.unit != unit {
                return None;
            }
            let distance = point.distance(item.rect.center());
            let ring = dial.tracks().nearest(distance);
            (distance <= dial.diameter / 2. && ring < dial.phases.len()).then_some(ring)
        })
    }

    // Map markers have already been placed. Change only their texture, so
    // hovering a row cannot displace a badge or another vehicle's dial.
    pub(super) fn highlight_ring(&mut self, unit: u32, ring: usize) {
        if let Some(dial) = self
            .0
            .iter_mut()
            .filter_map(|i| i.dial.as_mut())
            .find(|d| d.unit == unit)
        {
            dial.highlighted = Some(ring);
        }
    }
}

/// The inspector keeps inactive mounts in this order even when the dial skips them.
pub(super) fn weapon_slots(u: &Unit) -> Vec<usize> {
    let guns = &catalog().units[u.kind].weapons;
    let mut slots: Vec<_> = (0..guns.len()).collect();
    slots.sort_by(|&a, &b| guns[b].penetration.total_cmp(&guns[a].penetration));
    slots
}

pub(super) fn active_color(phase: WeaponPhase) -> Option<u32> {
    use WeaponPhase::*;
    match phase {
        Idle | Held => None,
        Aiming(_) | Turning | Ready => Some(AIM),
        Reloading(_) => Some(RELOAD),
        Firing { .. } => Some(BURST),
    }
}

impl Dial {
    pub(super) fn active(u: &Unit, selected: bool, index: usize, width: f32) -> Option<Self> {
        // Avoid allocating a dial for each idle unit on the map.
        if !(0..u.weapons.len()).any(|slot| active_color(u.weapon_phase(slot)).is_some()) {
            return None;
        }
        let phases: Vec<_> = weapon_slots(u)
            .into_iter()
            .map(|slot| u.weapon_phase(slot))
            .filter(|&phase| active_color(phase).is_some())
            .collect();
        // Give each extra track room while keeping unselected formations compact.
        let extra = (phases.len() - 1) as f32;
        let base_diameter = if selected {
            20. + 3. * extra
        } else {
            let base = if width <= 1280. { 12. } else { 14. };
            base + 2. * extra
        };
        // Allow a pixel for heavier strokes and another 5% per track beyond three.
        let diameter = if phases.len() > 1 {
            let bonus = 0.05 * phases.len().saturating_sub(3) as f32;
            base_diameter + 1. + (base_diameter * bonus).round()
        } else {
            base_diameter
        };
        Some(Self {
            unit: u.id,
            index,
            selected,
            highlighted: None,
            diameter: diameter.min(MAX_DIAMETER as f32),
            phases,
        })
    }

    pub(super) fn rect(&self) -> Rect {
        let center = vec2((self.index % COLUMNS) as f32, (self.index / COLUMNS) as f32);
        Rect::from_center_half_size((center + 0.5) * CELL as f32, Vec2::splat(self.diameter))
    }

    fn tracks(&self) -> Tracks {
        let n = self.phases.len() as f32;
        // With several weapons, trade some centre space for wider gaps.
        let centre_space = if n > 1. { 0.10 } else { 0.65 };
        let pitch = (self.diameter / 2. - 0.65) / (n + centre_space + 0.34);
        Tracks {
            pitch,
            outer: pitch * (n + centre_space),
        }
    }

    fn draw(&self, pixels: &mut [u8]) {
        let side = self.diameter;
        let radius = side / 2.;
        let tracks = self.tracks();
        let Tracks { pitch, outer } = tracks;
        let stroke = if self.phases.len() > 1 { 0.28 } else { 0.38 };
        let half_line = (pitch * stroke).clamp(0.45, 1.35);
        let highlighted_width = (pitch * (stroke + 0.10)).clamp(0.55, 1.8);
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
                let i = tracks.nearest(d);
                let highlighted = self.highlighted == Some(i);
                let width = if highlighted {
                    highlighted_width
                } else {
                    half_line
                };
                let color = if d < dot {
                    BURST
                } else if i < self.phases.len() && (outer - i as f32 * pitch - d).abs() <= width {
                    match ink(self.phases[i], angle) {
                        BACK => BACK,
                        TRACK if highlighted => 0x91adc2,
                        _ if highlighted => 0xffffff,
                        color if self.highlighted.is_some() => (color >> 1) & 0x7f7f7f,
                        color => color,
                    }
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
    fn each_active_weapon_gets_more_room_on_the_dial() {
        let mut gun = engaging(1, [0.; 2], "sdf_behemoth");
        for count in (1..=5).rev() {
            gun.weapons[count..].fill(WeaponState::default());
            for (selected, width, sizes) in [
                (true, 1280., [20., 24., 27., 31., 36.]),
                (false, 1280., [12., 15., 17., 20., 23.]),
                (false, 1440., [14., 17., 19., 22., 25.]),
            ] {
                let dial = Dial::active(&gun, selected, 0, width).unwrap();
                assert_eq!(dial.diameter, sizes[count - 1]);
                assert!(dial.rect().width() <= CELL as f32);
            }
        }
    }

    #[test]
    fn selected_weapon_rings_keep_thick_strokes_and_dark_gaps() {
        let mut gun = engaging(1, [0.; 2], "sdf_behemoth");
        let mut pixels = vec![0; WIDTH * CELL * 4];
        for count in (2..=5).rev() {
            gun.weapons[count..].fill(WeaponState::default());
            let mut dial = Dial::active(&gun, true, 0, 1440.).unwrap();
            dial.phases.fill(WeaponPhase::Ready);
            dial.draw(&mut pixels);
            // Read from the centre to three o'clock at two samples per HUD pixel.
            let start = CELL / 2 * WIDTH + CELL / 2;
            let (rgba, _) = pixels.as_chunks::<4>();
            let widths = |color: u32| {
                rgba[start..start + dial.diameter as usize]
                    .chunk_by(|a, b| a[..3] == b[..3])
                    .filter(|run| run[0][..3] == color.to_be_bytes()[1..])
                    .map(|run| run.len())
                    .collect::<Vec<_>>()
            };
            let strokes = widths(AIM);
            assert_eq!(strokes.len(), count);
            assert!(strokes.iter().all(|&width| width >= 3));
            // Exclude the space around the selection dot and the outer border.
            let gaps = widths(BACK);
            assert_eq!(gaps.len(), count + 1);
            assert!(gaps[1..count].iter().all(|&width| width >= 2));
        }
    }

    #[test]
    fn tremor_dial_only_shows_mounts_in_use() {
        use WeaponPhase::*;
        let mut gun = engaging(1, [0.; 2], "sdf_tremor_cannon");
        let dial = |gun: &Unit| Dial::active(gun, true, 0, 1280.).map(|d| d.phases);
        assert_eq!(dial(&gun), Some(vec![Aiming(0.1), Aiming(0.2)]));
        gun.weapons[1] = WeaponState::default();
        assert_eq!(dial(&gun), Some(vec![Aiming(0.1)]));
        gun.weapons[0] = WeaponState::default();
        gun.timers = vec![15., 0.];
        assert_eq!(dial(&gun), Some(vec![Reloading(0.5)]));
        gun.timers = vec![0., 1.];
        assert_eq!(dial(&gun), Some(vec![Reloading(0.75)]));
        gun.timers.clear();
        gun.weapons[1].held = true;
        assert_eq!(dial(&gun), None);
    }

    #[test]
    fn hovering_a_weapon_lights_its_ring_even_when_an_outer_mount_is_idle() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.perform(Action::Vote);
        let center = [-8100., 0.];
        g.zoom = g.zoom_for_width(150.);
        g.focus_point(center);
        g.selected = vec![1];
        g.view.state.units = vec![engaging(1, center, "sdf_tremor_cannon")];
        let plain = layout(&g);
        let point = |text| {
            plain
                .iter()
                .find(|i| i.content == text)
                .unwrap()
                .rect
                .center()
        };
        let rings = |g: &Game| {
            let ui = layout(g);
            let dial = ui.iter().find_map(|i| i.dial.as_ref()).unwrap();
            let mut pixels = vec![0; WIDTH * CELL * 4];
            dial.draw(&mut pixels);
            // Sample the first wedge at the centre of each active track.
            let Tracks { outer, pitch } = dial.tracks();
            [0, 1].map(|i| {
                if i >= dial.phases.len() {
                    return false;
                }
                let radius = (outer - i as f32 * pitch) * 2.;
                let pos = dial.rect().center() + Vec2::from_angle(-0.2 * TAU) * radius;
                let p = 4 * (pos.y as usize * WIDTH + pos.x as usize);
                pixels[p..p + 3] == [255; 3]
            })
        };
        assert_eq!(rings(&g), [false, false]);
        g.cursor = Some(point("Earthshaker Cannon"));
        assert_eq!(rings(&g), [true, false]);
        g.cursor = Some(point("400 rpm"));
        assert_eq!(rings(&g), [false, true]);
        assert!(layout(&g).iter().any(|i| i.content == "Rate of fire"));
        g.view.state.units[0].weapons[0] = default();
        assert_eq!(rings(&g), [true, false]);
        g.cursor = Some(point("Earthshaker Cannon"));
        assert_eq!(rings(&g), [false, false]);
    }

    #[test]
    fn hovering_a_ring_highlights_its_weapon_without_capturing_clicks() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.perform(Action::Vote);
        g.selected = vec![1];
        let center = [-8100., 0.];
        g.view.state.units = vec![engaging(1, center, "sdf_tremor_cannon")];
        for size in [vec2(1280., 720.), vec2(1440., 810.), vec2(1265., 1545.)] {
            g.size = size;
            g.zoom = g.zoom_for_width(150.);
            g.focus_point(center);
            let ui = layout(&g);
            let dial = ui.iter().find(|i| i.dial.is_some()).unwrap().rect;
            for (offset, expected) in [
                (vec2(10., 0.), Some("Earthshaker Cannon")),
                (vec2(0., -6.), Some("Heavy Kinetic Rifle (Hull)")),
                (Vec2::ZERO, None),
                (vec2(9., 9.), None),
            ] {
                let p = dial.center() + offset;
                g.cursor = Some(p);
                let items = layout(&g);
                let names = ["Earthshaker Cannon", "Heavy Kinetic Rifle (Hull)"];
                for name in names {
                    let row = items.iter().find(|i| i.content == name).unwrap();
                    assert_eq!(
                        row.ink == GOLD,
                        expected == Some(name),
                        "{name} at {offset}"
                    );
                }
                assert!(hit(&g, p).is_none() && !panel_at(&g, p));
            }
        }
        // The rifle moves to the only ring while its row stays second.
        g.view.state.units[0].weapons[0] = default();
        let ui = layout(&g);
        let dial = ui.iter().find(|i| i.dial.is_some()).unwrap().rect;
        g.cursor = Some(dial.center() + Vec2::X * 8.);
        assert!(
            layout(&g)
                .iter()
                .any(|i| i.content == "Heavy Kinetic Rifle (Hull)" && i.ink == GOLD)
        );
    }

    #[test]
    fn only_the_displayed_unit_highlights_in_a_group_selection() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.perform(Action::Vote);
        g.zoom = g.zoom_for_width(150.);
        g.focus_point([-8100., 0.]);
        g.selected = vec![2, 1];
        g.view.state.units = vec![
            engaging(1, [-8120., 0.], "sdf_behemoth"),
            engaging(2, [-8080., 0.], "sdf_behemoth"),
        ];
        let highlights = |g: &Game| {
            layout(g)
                .into_iter()
                .filter_map(|i| i.dial)
                .map(|d| (d.unit, d.highlighted))
                .collect::<Vec<_>>()
        };
        // Both vehicles have the same firing phases. The second row is slot 3.
        let items = layout(&g);
        let laser = items.iter().find(|i| i.content == "220 pen").unwrap();
        g.cursor = Some(laser.rect.center());
        assert_eq!(highlights(&g), [(1, None), (2, Some(1))]);
        for item in &items {
            if let Some(dial) = &item.dial {
                g.cursor = Some(item.rect.center() + Vec2::X * 13.);
                let expected = (dial.unit == 2).then_some(1);
                assert_eq!(highlights(&g), [(1, None), (2, expected)]);
            }
        }
        g.cursor = Some(laser.rect.center());
        g.weapons_folded = true;
        assert_eq!(highlights(&g), [(1, None), (2, None)]);
        g.weapons_folded = false;
        g.cursor = None;
        assert_eq!(highlights(&g), [(1, None), (2, None)]);
    }

    #[test]
    fn overhead_clocks_keep_the_heaviest_mount_outside_and_clear_of_badges() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.perform(Action::Vote);
        g.selected = vec![1];
        let center = [-8100., 0.];
        for (width, viewport, nearby) in [
            (150., 1280., 15.),
            (1500., 1440., 17.),
            (12000., 1920., 17.),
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
            assert_eq!(dials[0].rect.width(), 36.);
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
        let unit = engaging(1, [0.; 2], "sdf_behemoth");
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
            assert_eq!(dial.diameter, MAX_DIAMETER as f32);
            let uv = dial.rect();
            let pixel = |p: Vec2| {
                let i = (p.y as usize * WIDTH + p.x as usize) * 4;
                &image.data.as_ref().unwrap()[i..i + 4]
            };
            assert_eq!(pixel(uv.min)[3], 0);
            let rim = pixel(uv.center() + vec2(10., -31.));
            let color = if index == COLUMNS { RELOAD } else { AIM };
            assert_eq!(&rim[..3], &color.to_be_bytes()[1..]);
        }
    }

    #[test]
    fn aim_and_reload_fill_ten_wedges_clockwise_from_twelve() {
        use isle_rules::WeaponPhase::*;
        for (phase, color) in [(Aiming(0.25), AIM), (Reloading(0.25), RELOAD)] {
            for i in 0..10 {
                assert_eq!(ink(phase, i as f32 / 10.), BACK);
                let middle = (i as f32 + 0.5) / 10.;
                assert_eq!(ink(phase, middle), if i < 2 { color } else { TRACK });
            }
            // Progress is continuous within the third wedge.
            assert_eq!(ink(phase, 0.249), color);
            assert_eq!(ink(phase, 0.251), TRACK);
        }
        assert_eq!(ink(Aiming(0.), 0.05), TRACK);
        assert_eq!(ink(Reloading(1.), 0.95), RELOAD);
    }

    #[test]
    fn one_gold_segment_per_remaining_round() {
        use isle_rules::WeaponPhase::*;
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

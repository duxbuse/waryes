//! Native OS cursors share the toolbar's line art. The bright centre marks the
//! exact order point and a separate glyph leaves the terrain under it visible.
use super::*;
use bevy::{
    asset::RenderAssetUsages,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
    window::{CustomCursor, CustomCursorImage},
};
use icons::Icon;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Glyph {
    Move,
    Fast,
    Reverse,
    Attack,
    FireGround,
    Board,
    Resupply,
    Garrison,
    Smoke,
    Unload,
    Sell,
    Blocked,
}

const SIZE: u32 = 32;

impl Glyph {
    const ALL: [Self; 12] = [
        Self::Move,
        Self::Fast,
        Self::Reverse,
        Self::Attack,
        Self::FireGround,
        Self::Board,
        Self::Resupply,
        Self::Garrison,
        Self::Smoke,
        Self::Unload,
        Self::Sell,
        Self::Blocked,
    ];

    pub(super) fn for_order(command: Command) -> Self {
        match command {
            Command::Move(_) | Command::Reposition(_) => Self::Move,
            Command::Fast(_) => Self::Fast,
            Command::Reverse(_) => Self::Reverse,
            Command::Attack(_) => Self::Attack,
            Command::AttackGround(_) | Command::AttackBuilding(_) => Self::FireGround,
            Command::Mount(_) => Self::Board,
            Command::Resupply(_) => Self::Resupply,
            Command::Garrison(_) => Self::Garrison,
            Command::SmokeShell(_) | Command::SmokeGrenade(_) => Self::Smoke,
            Command::UnloadAt(_) => Self::Unload,
            _ => Self::Blocked,
        }
    }

    fn hotspot(self) -> u16 {
        // The attack reticle is itself the aim point. Every other action
        // has a small white sight and a separate badge below it.
        if self == Self::Attack { 15 } else { 7 }
    }

    fn color(self) -> u32 {
        match self {
            Self::Attack | Self::FireGround | Self::Blocked => TEAM[1],
            Self::Move | Self::Fast | Self::Reverse | Self::Sell => GOLD,
            Self::Smoke => IVORY,
            _ => GREEN,
        }
    }

    fn distance(self, p: Vec2) -> f32 {
        match self {
            Self::Move => Icon::Move,
            Self::Fast => Icon::Fast,
            Self::Reverse => Icon::Reverse,
            Self::Attack => Icon::Fire,
            Self::FireGround => Icon::FireGround,
            Self::Board => return Icon::Unload.distance(vec2(24. - p.y, p.x)),
            Self::Resupply => Icon::Resupply,
            Self::Garrison => {
                // A gabled roof with an open doorway.
                let x = (p.x - 12.).abs();
                let roof = ((p.y - 3. - x * 0.8).abs() * 0.78).max(x - 11.);
                let wall = (x - 8.).abs().max(9. - p.y).max(p.y - 21.);
                let floor = (p.y - 21.).abs().max(4. - x).max(x - 8.);
                return roof.min(wall).min(floor);
            }
            Self::Smoke => {
                let cloud = p.distance(vec2(6., 13.)) - 5.;
                let cloud = cloud.min(p.distance(vec2(12., 9.)) - 6.);
                let cloud = cloud.min(p.distance(vec2(18., 13.)) - 5.);
                return cloud
                    .abs()
                    .min((p.y - 22.).abs().max((p.x - 12.).abs() - 7.));
            }
            Self::Unload => Icon::UnloadAt,
            Self::Sell => Icon::Sell,
            Self::Blocked => Icon::Hold,
        }
        .distance(p)
    }

    fn image(self) -> Image {
        let mut pixels = Vec::with_capacity((SIZE * SIZE * 4) as usize);
        let ink = color(INK).to_srgba();
        let tint = color(self.color()).to_srgba();
        let white = color(IVORY).to_srgba();
        for y in 0..SIZE {
            for x in 0..SIZE {
                let p = vec2(x as f32, y as f32);
                let offset = p - Vec2::splat(self.hotspot() as f32);
                let (distance, tint) = if self == Self::Attack {
                    (self.distance(offset + Vec2::splat(12.)), tint)
                } else {
                    let mark = offset.abs();
                    let arm = mark.max_element();
                    let cross = mark.min_element().max(4. - arm).max(arm - 5.5).min(arm);
                    let badge =
                        self.distance((p - Vec2::splat(20.5)) / 0.78 + Vec2::splat(12.)) * 0.78;
                    if cross < badge {
                        (cross, white)
                    } else {
                        (badge, tint)
                    }
                };
                let fill = (1.55 - distance).clamp(0., 1.);
                let alpha = (2.85 - distance).clamp(0., 1.);
                pixels.extend(ink.mix(&tint, fill).with_alpha(alpha).to_u8_array());
            }
        }
        // Winit reads the original RGBA image from the main world.
        Image::new(
            Extent3d {
                width: SIZE,
                height: SIZE,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            pixels,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::MAIN_WORLD,
        )
    }
}

pub(in crate::hud) struct OrderCursors(HashMap<Glyph, CursorIcon>);

impl OrderCursors {
    pub(in crate::hud) fn new(images: &mut Assets<Image>) -> Self {
        Self(
            Glyph::ALL
                .into_iter()
                .map(|glyph| {
                    let cursor = CustomCursor::Image(CustomCursorImage {
                        handle: images.add(glyph.image()),
                        hotspot: (glyph.hotspot(), glyph.hotspot()),
                        ..default()
                    });
                    (glyph, CursorIcon::from(cursor))
                })
                .collect(),
        )
    }

    pub(super) fn icon(&self, glyph: Glyph) -> CursorIcon {
        self.0[&glyph].clone()
    }
}

#[test]
fn order_cursors_have_distinct_glyphs_and_visible_hotspots() {
    let mut shapes = std::collections::HashSet::new();
    for glyph in Glyph::ALL {
        let pixels = glyph.image().data.unwrap();
        let alpha: Vec<_> = pixels
            .as_chunks::<4>()
            .0
            .iter()
            .map(|rgba| rgba[3])
            .collect();
        assert_eq!(alpha[glyph.hotspot() as usize * (SIZE as usize + 1)], 255);
        assert!(shapes.insert(alpha), "{glyph:?}");
    }
}

//! Bend rooted plants in the vertex and shadow passes without updating
//! terrain meshes or spawning per-tree entities.
use super::*;
use bevy::{
    asset::{AssetPath, embedded_asset, embedded_path},
    pbr::{ExtendedMaterial, MaterialExtension},
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};

pub(super) type Surface = ExtendedMaterial<StandardMaterial, Wind>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub(super) struct Wind {
    #[uniform(100)]
    metres: f32,
    #[texture(101)]
    #[sampler(102)]
    turf: Handle<Image>,
    #[texture(103, sample_type = "u_int")]
    pub(super) damage: Handle<Image>,
    #[uniform(104)]
    layer: u32,
    #[texture(105)]
    shingle: Handle<Image>,
    #[texture(106)]
    soil: Handle<Image>,
    #[texture(107)]
    crowns: Handle<Image>,
    #[texture(108, sample_type = "u_int")]
    trampling: Handle<Image>,
}

impl MaterialExtension for Wind {
    fn vertex_shader() -> ShaderRef {
        ShaderRef::Path(
            AssetPath::from_path_buf(embedded_path!("wind.wesl")).with_source("embedded"),
        )
    }

    fn prepass_vertex_shader() -> ShaderRef {
        Self::vertex_shader()
    }

    fn prepass_fragment_shader() -> ShaderRef {
        Self::vertex_shader()
    }

    fn fragment_shader() -> ShaderRef {
        Self::vertex_shader()
    }
}

pub(super) fn install(app: &mut App) {
    embedded_asset!(app, "wind.wesl");
    app.add_plugins(MaterialPlugin::<Surface>::default());
}

pub(super) fn surface(
    base: StandardMaterial,
    grain: &grain::Grain,
    ground: bool,
    woodland: bool,
) -> Surface {
    let layer = if base.unlit {
        3
    } else {
        u32::from(ground) + u32::from(woodland)
    };
    Surface {
        base,
        extension: Wind {
            metres: water::METRES,
            turf: grain.turf.clone(),
            damage: grain.damage.clone(),
            layer,
            shingle: grain.shingle.clone(),
            soil: grain.ground.clone(),
            crowns: grain.crowns.clone(),
            trampling: grain.trampling.clone(),
        },
    }
}

// Pack wind and crown weights separately so low-wind modes retain trees.
// The remaining 20 bits hold the clock in 1/256 seconds.
pub(super) fn tag(game: &Game, seconds: f32) -> u32 {
    let low = game.settings.quality == crate::settings::Quality::Low;
    let limit = if low { 0.85 } else { 2.4 };
    let pixel = game.metres_per_pixel();
    let weight = blend((1. - pixel / limit) * 1.5);
    // Wind reaches full strength before individual blades are visible,
    // even on Low. Use the upper half of its range for the grass fade.
    // Both the camera and the shadow pass then see identical silhouettes.
    let width = pixel * game.field_rect().width();
    let blades = blend((0.28 - pixel) / 0.12).min(blend((420. - width) / 240.));
    let strength = (31. * weight + 32. * blades).round() as u32;
    // 0..32 raises distant treetops above the resident canopy. 32..63
    // transfers their silhouettes to the full trees. End the wide fade
    // before streaming shuts off, even on high-resolution displays.
    let distant =
        blend((woods::CROWN_LIMIT - pixel) / 2.7).min(blend((woods::CROWN_SPAN - width) / 3_000.));
    let crown = (32. * distant + 31. * blend((1.04 - pixel) / 0.64)).round() as u32;
    let clock = if strength == 0 {
        0
    } else {
        (seconds * 256.) as u32 & 0x000f_ffff
    };
    (strength << 26) | (crown << 20) | clock
}

#[test]
fn blades_fade_before_the_close_tiles_retire_even_on_wide_screens() {
    let mut game = Game::default();
    game.launch(crate::Room::Practice);
    for width in [1280., 3840.] {
        game.size = vec2(width, width * 0.5625);
        let mut weight = |metres| {
            game.zoom = game.zoom_for_width(metres);
            (tag(&game, 0.) >> 26).saturating_sub(31)
        };
        assert_eq!(weight(120.), 32);
        assert!((1..32).contains(&weight(215.)));
        assert_eq!(weight(440.), 0);
        assert_eq!(weight(1_200.), 0);
    }
}

#[test]
fn canopy_to_crown_blend_depends_on_pixel_size_even_with_low_wind() {
    let mut game = Game::default();
    game.launch(crate::Room::Practice);
    for quality in [
        crate::settings::Quality::Low,
        crate::settings::Quality::Ultra,
    ] {
        game.settings.quality = quality;
        let mut crown = |mpp| {
            game.zoom = game.zoom_for_width(game.field_rect().width() * mpp);
            (tag(&game, 0.) >> 20) & 63
        };
        // At first only the filtered stands are visible, then the raised
        // crowns. Only the final half of the range exposes the full trees.
        assert_eq!(crown(7.), 0);
        assert!((1..32).contains(&crown(4.5)));
        assert_eq!(crown(3.1), 32);
        assert_eq!(crown(1.2), 32);
        assert!((33..=42).contains(&crown(0.8)));
        assert_eq!(crown(0.4), 63);
    }
}

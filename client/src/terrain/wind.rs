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
        },
    }
}

// One byte of amplitude and a 24-bit clock in 1/256 seconds. Fade motion
// before it becomes shimmer at strategic zoom, then leave tiles untouched.
pub(super) fn tag(game: &Game, seconds: f32) -> u32 {
    let low = game.settings.quality == crate::settings::Quality::Low;
    let limit = if low { 0.85 } else { 2.4 };
    let weight = blend((1. - game.metres_per_pixel() / limit) * 1.5);
    let strength = (255. * weight).round() as u32;
    if strength == 0 {
        return 0;
    }
    (strength << 24) | ((seconds * 256.) as u32 & 0x00ff_ffff)
}

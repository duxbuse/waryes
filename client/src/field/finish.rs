//! A single forward material for all shared rigs and the armoury turntable.
use crate::terrain::grain::{pigment, rgba};
use bevy::{
    asset::{AssetPath, embedded_asset, embedded_path},
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};

pub(crate) type Surface = ExtendedMaterial<StandardMaterial, Finish>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub(crate) struct Finish {
    #[texture(100)]
    #[sampler(101)]
    wear: Handle<Image>,
    #[texture(102, dimension = "3d")]
    #[sampler(103)]
    volume: Handle<Image>,
    /// Normalised viewport bounds. Only the outdoor Armoury scene clips to these.
    #[uniform(104)]
    pub(super) yard: Vec4,
}

impl MaterialExtension for Finish {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(
            AssetPath::from_path_buf(embedded_path!("finish.wesl")).with_source("embedded"),
        )
    }
}

pub(crate) fn install(app: &mut App) {
    embedded_asset!(app, "finish.wesl");
    app.add_plugins(MaterialPlugin::<Surface>::default());
}

pub(super) fn paint(images: &mut Assets<Image>, volume: Image) -> Surface {
    Surface {
        // Models are replaced by counters at map scale. The distance fog
        // is for the scenery, and would lift the blacks even at street zoom.
        base: StandardMaterial {
            fog_enabled: false,
            ..default()
        },
        extension: Finish {
            wear: images.add(weathering()),
            volume: images.add(volume),
            yard: Vec4::ZERO,
        },
    }
}

// Bake the broken edges of the scuffs before building mipmaps. Thresholding
// the noise after filtering would pop the chips on and off as the view turns.
fn weathering() -> Image {
    rgba::<512>(|p| {
        let stain = pigment(p, 8, 8) + 0.65 * pigment(p, 32, 32);
        let speck = pigment(p, 512, 512);
        let run = pigment(p + 0.27, 128, 8);
        let abrasion = pigment(p, 64, 64) + 0.65 * speck;
        let scratch = pigment(p + 0.13, 8, 512) + 0.33 * speck;
        let chips = (abrasion + 0.3 * stain - 0.38).max(scratch - 0.47);
        // Offset, hard-edged swatches break up the larger painted panels.
        // A sheared lattice gives the field colours a common diagonal.
        let q = vec2(p.x * 8. - p.y * 8., p.y * 8.).floor();
        let swatch = pigment(vec2(q.x / 8., q.y / 8.), 8, 8);
        [
            0.52 + 0.44 * stain + 0.25 * speck + 0.17 * run,
            0.45 + 0.57 * stain + 0.38 * run + 0.34 * speck,
            6. * chips,
            if swatch < -0.24 {
                0.
            } else if swatch > 0.31 {
                1.
            } else {
                0.61
            },
        ]
        .map(|n| (255. * n.clamp(0., 1.)) as u8)
    })
}

//! One opaque surface under the clipped banks. Bake the flow field when the
//! map changes and animate the waves in world space, independently of camera zoom.
use super::*;
use bevy::{
    asset::{AssetPath, embedded_asset, embedded_path},
    pbr::{ExtendedMaterial, MaterialExtension},
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};

pub(crate) type Surface = ExtendedMaterial<StandardMaterial, Water>;
// The scenery is authored at a different scale. Use playable metres for
// shore distances, wave lengths and motion so they match the HUD ruler.
pub(super) const METRES: f32 = maps::PLAYABLE_SIZE as f32 / 100.;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub(crate) struct Water {
    #[texture(100)]
    #[sampler(101)]
    waves: Handle<Image>,
    #[uniform(102)]
    metres: f32,
}

impl MaterialExtension for Water {
    fn fragment_shader() -> ShaderRef {
        ShaderRef::Path(
            AssetPath::from_path_buf(embedded_path!("water.wesl")).with_source("embedded"),
        )
    }
}

pub(crate) fn install(app: &mut App) {
    embedded_asset!(app, "water.wesl");
    app.add_plugins(MaterialPlugin::<Surface>::default());
}

impl Board {
    pub(super) fn water_surface(
        &self,
        water: Batch,
        commands: &mut Commands,
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<Surface>,
        waves: Handle<Image>,
    ) -> Entity {
        let flow: Vec<_> = water
            .points
            .iter()
            .map(|&[x, _, z]| current(self.id, vec2(x, z)).to_array())
            .collect();
        let mut mesh = water.mesh();
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, flow);
        let surface = Surface {
            base: StandardMaterial {
                perceptual_roughness: 0.38,
                reflectance: 0.24,
                ..default()
            },
            extension: Water {
                waves,
                metres: METRES,
            },
        };
        commands
            .spawn((
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(materials.add(surface)),
                MeshTag::default(),
                SurfaceMotion::Water,
                bevy::light::NotShadowCaster,
            ))
            .id()
    }
}

// Speeds are visual metres per second. Closed lakes and reservoirs only
// get wind waves. Blend nearby tangents to follow the channel around bends.
fn current(id: usize, p: Vec2) -> Vec2 {
    let speed = match id {
        0 => 3.6, // Black Isle
        1 => 2.4, // Cinder Ward
        3 => 1.1, // Bleak Sound
        _ => return Vec2::ZERO,
    };
    let mut flow = Vec2::ZERO;
    let mut weight = 0.;
    for (radius, [a, b]) in maps::watercourses(id) {
        let [a, b] = [a, b].map(Vec2::from);
        let line = b - a;
        let t = ((p - a).dot(line) / line.length_squared()).clamp(0., 1.);
        let d = p.distance(a + line * t) / radius;
        if d >= 1.1 {
            continue;
        }
        let w = blend(1.1 - d);
        flow += line.normalize() * w;
        weight += w;
    }
    flow * (speed / weight.max(0.4))
}

#[test]
fn both_black_isle_channels_flow_south_through_their_outer_bends() {
    let west = current(0, vec2(-3., 43.));
    let east = current(0, vec2(3., -43.));
    assert!(
        west.y > 0. && west.abs_diff_eq(east, 0.001),
        "{west} and {east}"
    );
    let lake = Board::new(0).map.reservoirs[0].centre(1.);
    assert_eq!(current(0, lake.into()), Vec2::ZERO);
}

// Red and green store the local slope of a continuous wave height field.
// Blue carries the crest height and alpha breaks up foam along the bank.
pub(super) fn waves() -> Image {
    use grain::pigment;
    const N: usize = 512;
    let height = |p: Vec2| {
        let q = p + vec2(pigment(p, 8, 8), pigment(p + 0.3, 8, 8)) * 0.045;
        pigment(q, 16, 64) + pigment(q, 32, 128) * 0.38 + pigment(q, 8, 16) * 0.45
    };
    grain::rgba::<N>(|p| {
        let rise = |v: Vec2| height(p + v / N as f32) - height(p - v / N as f32);
        let slope = vec2(rise(Vec2::X), rise(Vec2::Y));
        let foam = pigment(p, 16, 16) + 0.4 * pigment(p, 64, 64);
        [slope.x * 3., slope.y * 1.6, height(p), foam].map(|v| (127.5 + v * 238.) as u8)
    })
}

#[test]
fn deep_channel_colour_does_not_repeat_in_regular_bands() {
    let board = Board::new(0);
    // Compare equally deep water along Black Isle's eastern channel.
    // The original cosine repeated its light and dark bands every 1.4 km.
    let mut adjacent = 0.;
    let mut distant = 0.;
    let mut samples = 0;
    for i in -48..-14 {
        let p = vec2(11., i as f32 * 0.5);
        let points = [p, p + Vec2::Y * 3.5, p + Vec2::Y * 7.];
        if points.iter().all(|&q| board.shore(q) < -2.3) {
            let [a, b, c] = points.map(|q| (board.sea_color(q) & 255) as f32);
            adjacent += (b - a).abs();
            distant += (c - a).abs();
            samples += 1;
        }
    }
    assert!(samples >= 12);
    assert!(distant > 0.5 * adjacent, "{distant} vs {adjacent}");
}

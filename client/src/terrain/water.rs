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
    #[texture(103)]
    shingle: Handle<Image>,
    #[uniform(104)]
    board: u32,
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
    // A still reservoir needs no flow vector. Reuse those two channels for
    // position relative to the tower axis, with non-positive vertex alpha
    // giving the half-spacing. Assign the whole face so the two meanings
    // never interpolate into one another at a boundary.
    fn surface_field(&self, water: &mut Batch) -> Vec<[f32; 2]> {
        let intakes: Vec<_> = self
            .map
            .reservoirs
            .iter()
            .map(|lake| {
                let (centre, span) = reservoirs::intake_axis(lake, self.scale);
                (centre / self.scale, span * METRES / self.scale)
            })
            .collect();
        let mut field = Vec::with_capacity(water.points.len());
        for (face, colours) in water
            .points
            .as_chunks::<3>()
            .0
            .iter()
            .zip(water.colors.as_chunks_mut::<3>().0)
        {
            let corners = face.map(|[x, _, z]| vec2(x, z));
            let mid = (corners[0] + corners[1] + corners[2]) / 3.;
            // Covers a 100 m cell and the longest possible reflection.
            if let Some(&(centre, span)) = intakes.iter().find(|&&(centre, span)| {
                let d = (mid - centre).abs() * METRES;
                d.y < 115. && d.x < 115. + span
            }) {
                for color in colours {
                    color[3] = -span;
                }
                field.extend(corners.map(|p| ((p - centre) * METRES).to_array()));
            } else {
                // The two still slag lakes also need a natural shore mask.
                // Keep it independent of velocity, which is zero in lakes.
                for (p, colour) in corners.into_iter().zip(colours) {
                    let (flow, natural) = watercourse(self.id, p);
                    colour[3] = 1. + natural;
                    field.push(flow.to_array());
                }
            }
        }
        field
    }

    pub(super) fn water_surface(
        &self,
        mut water: Batch,
        commands: &mut Commands,
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<Surface>,
        grain: &grain::Grain,
    ) -> Entity {
        let flow = self.surface_field(&mut water);
        let mut mesh = water.mesh();
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, flow);
        let surface = Surface {
            base: StandardMaterial {
                perceptual_roughness: 0.46,
                reflectance: 0.24,
                ..default()
            },
            extension: Water {
                waves: grain.waves.clone(),
                shingle: grain.shingle.clone(),
                metres: METRES,
                board: self.id as u32,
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
fn watercourse(id: usize, p: Vec2) -> (Vec2, f32) {
    let speed = match id {
        0 => 3.6, // Black Isle
        1 => 2.4, // Cinder Airport
        3 => 1.1, // Bleak Sound
        _ => 0.,
    };
    let mut flow = Vec2::ZERO;
    let mut weight = 0.;
    let mut natural = 0_f32;
    for (radius, [a, b]) in maps::watercourses(id) {
        let [a, b] = [a, b].map(Vec2::from);
        let line = b - a;
        let t = ((p - a).dot(line) / line.length_squared()).clamp(0., 1.);
        let d = p.distance(a + line * t) / radius;
        natural = natural.max(blend((1.25 - d) * 5.));
        if d >= 1.1 {
            continue;
        }
        let w = blend(1.1 - d);
        flow += line.normalize() * w;
        weight += w;
    }
    (flow * (speed / weight.max(0.4)), natural)
}

#[test]
fn both_black_isle_channels_flow_south_through_their_outer_bends() {
    let (west, _) = watercourse(0, vec2(-3., 43.));
    let (east, _) = watercourse(0, vec2(3., -43.));
    assert!(
        west.y > 0. && west.abs_diff_eq(east, 0.001),
        "{west} and {east}"
    );
    let lake = Board::new(0).map.reservoirs[0].centre(1.);
    assert_eq!(watercourse(0, lake.into()), (Vec2::ZERO, 0.));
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

#[test]
fn still_water_tracks_both_intakes_without_creating_a_current() {
    let board = Board::new(0);
    for r in &board.map.reservoirs[..3] {
        let origin = Vec2::from(r.dam(board.scale));
        let dir = (origin.y - r.centre(board.scale)[1]).signum();
        let site = |x| (origin + vec2(x, -172. * dir)) / board.scale;
        for x in if r.metropolitan {
            vec![-138., 138.]
        } else {
            vec![-98.]
        } {
            let p = site(x);
            let mut water = Batch::default();
            let tri = [p, p + Vec2::Y * 0.05, p + Vec2::X * 0.05].map(|q| point(q, 0.));
            water.tri(tri[0], tri[1], tri[2], board.paint.water);
            let flow = board.surface_field(&mut water);
            let [u, v] = flow[0];
            let span = water.colors[0][3];
            assert!(span <= 0. && (u.abs() + span).abs() < 0.001 && v.abs() < 0.001);
            assert!((flow[1][1] - 10.).abs() < 0.001);
        }
    }
}

#[test]
fn still_slag_lakes_are_distinct_from_still_municipal_water() {
    let board = Board::new(2);
    let mut water = Batch::default();
    for p in [vec2(-6., -15.), board.map.reservoirs[0].centre(1.).into()] {
        let [a, b, c] = [p, p + Vec2::Y * 0.05, p + Vec2::X * 0.05].map(|q| point(q, 0.));
        water.tri(a, b, c, board.paint.water);
    }
    let flow = board.surface_field(&mut water);
    assert!(water.colors[..3].iter().all(|c| c[3] >= 2.));
    assert!(water.colors[3..].iter().all(|c| c[3] <= 1.));
    assert_eq!(&flow[..3], &[[0., 0.]; 3]);
}

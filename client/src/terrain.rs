//! Vertex-coloured map art shared by the menu, deployment and battle scenes.
//! The terrain and the surviving buildings have different lifetimes.
mod belfries;
mod cranes;
mod dispatch;
mod eastgate;
mod estate;
pub(crate) use estate::{farm_at, farm_counts};
mod fences;
use fences::Fence;
mod geometry;
pub(crate) mod grain;
mod industry;
mod landmarks;
mod meadows;
mod provinces;
mod railways;
mod regions;
mod roads;
pub(crate) use railways::{Route, railway};
mod parks;
mod precincts;
mod reservoirs;
pub(crate) use roads::{PAVEMENT as PAVEMENT_METRES, near_lane};
mod collapse;
mod damage;
mod detail;
mod ruin;
mod scars;
mod shore;
mod signals;
pub(crate) mod trampling;
mod water;
mod wharves;
mod wind;

use super::Game;
use bevy::{
    ecs::system::SystemParam,
    mesh::MeshTag,
    prelude::*,
    tasks::{AsyncComputeTaskPool, Task, futures::check_ready},
};
use geometry::Batch;
use isle_rules::maps::{self, Map, Settlement, Style};

pub(crate) fn install(app: &mut App) {
    water::install(app);
    wind::install(app);
    trampling::install(app);
    app.add_systems(Update, advance.after(draw));
}

#[derive(Component)]
enum SurfaceMotion {
    Water,
    Wind,
}

/// Small machines share the same deployment and replay clock as the cranes.
/// Their meshes are local to their pivot. No match state or simulation units
/// are created by the scenery.
#[derive(Component)]
enum Motion {
    Province(provinces::Activity),
    Industry(industry::Machine),
    Mill(roads::Mill),
}

impl Motion {
    fn pose(&self, seconds: f32) -> Transform {
        match self {
            Self::Province(v) => v.pose(seconds),
            Self::Industry(v) => v.pose(seconds),
            Self::Mill(v) => v.pose(seconds),
        }
    }
}

type FreeMotion = (Without<cranes::Rigging>, Without<signals::Rotor>);

#[derive(SystemParam)]
struct Machinery<'w, 's> {
    moving: Query<'w, 's, (&'static Motion, &'static mut Transform), FreeMotion>,
    hoists: Query<'w, 's, &'static cranes::Hoist>,
    parts: Query<'w, 's, &'static mut Transform, With<cranes::Rigging>>,
    rotors:
        Query<'w, 's, (&'static signals::Rotor, &'static mut Transform), Without<cranes::Rigging>>,
}

// Water and wind share the same ambient clock. Streaming a tile
// never restarts its gust, and replay seeks restore the same view.
fn advance(
    game: Res<Game>,
    time: Res<Time>,
    mut elapsed: Local<f64>,
    mut deployment: Local<f64>,
    mut surfaces: Query<(&SurfaceMotion, &mut MeshTag)>,
    mut machinery: Machinery,
) {
    let seconds = if game.history.cursor.is_some() {
        game.history.seconds()
    } else {
        if !game.solo_paused() {
            *elapsed += time.delta_secs_f64();
        }
        *elapsed as f32
    };
    // Keep the final deployment reading as the clock origin for both
    // live play and local replay seeks, including late connections.
    let shift = if !game.in_match() {
        *deployment = 0.;
        seconds
    } else if game.history.cursor.is_none() && game.state().phase == isle_rules::Phase::Lobby {
        if !game.solo_paused() {
            *deployment += time.delta_secs_f64();
        }
        *deployment as f32
    } else {
        (*deployment + game.state().tick as f64 / isle_rules::HZ as f64) as f32
    };
    for hoist in &machinery.hoists {
        hoist.advance(shift, &mut machinery.parts);
    }
    for (rotor, mut transform) in &mut machinery.rotors {
        transform.set_if_neq(rotor.pose(shift));
    }
    for (motion, mut transform) in &mut machinery.moving {
        transform.set_if_neq(motion.pose(shift));
    }
    let wind = wind::tag(&game, seconds);
    for (motion, mut tag) in &mut surfaces {
        let value = match motion {
            SurfaceMotion::Water => seconds.to_bits(),
            SurfaceMotion::Wind => wind,
        };
        if tag.value != value {
            tag.value = value;
        }
    }
}

#[derive(SystemParam)]
pub(crate) struct Materials<'w, 's> {
    detail: Local<'s, Option<Handle<wind::Surface>>>,
    plain: ResMut<'w, Assets<StandardMaterial>>,
    vegetation: ResMut<'w, Assets<wind::Surface>>,
    water: ResMut<'w, Assets<water::Surface>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streamed_groves_keep_separate_meshes_and_share_one_material() {
        let mut world = World::new();
        world.init_resource::<Assets<Mesh>>();
        world.init_resource::<Assets<StandardMaterial>>();
        world.init_resource::<Assets<water::Surface>>();
        world.init_resource::<Assets<wind::Surface>>();
        let mut schedule = Schedule::default();
        schedule.add_systems(
            |mut commands: Commands,
             mut meshes: ResMut<Assets<Mesh>>,
             mut materials: Materials,
             mut n: Local<usize>| {
                // Separate frames exercise the same path as asynchronous tile uploads.
                let mut detail = Geometry::default();
                let p = Vec3::X * *n as f32;
                detail.land.tri(p, p + Vec3::Y, p + Vec3::Z, 0x517a40);
                detail.land.root(0, p.xz());
                detail.spawn(
                    &mut commands,
                    &mut meshes,
                    &mut materials,
                    &grain::Grain::default(),
                );
                *n += 1;
            },
        );
        schedule.run(&mut world);
        schedule.run(&mut world);
        let parts = world
            .query::<(&Mesh3d, &MeshMaterial3d<wind::Surface>)>()
            .iter(&world)
            .map(|(m, s)| (m.id(), s.id()))
            .collect::<Vec<_>>();
        assert_eq!(parts.len(), 2);
        assert_ne!(parts[0].0, parts[1].0);
        assert_eq!(parts[0].1, parts[1].1);
    }

    #[test]
    fn bridges_leave_continuous_water_under_the_deck() {
        let b = Board::new(0);
        let mut geo = Geometry::default();
        let start = vec2(-11., 0.);
        b.shore_quad(
            &mut geo,
            [Vec2::ZERO, Vec2::Y, Vec2::ONE, Vec2::X].map(|p| b.landform(start + p * 0.5)),
        );
        assert!(geo.land.points.is_empty());
        assert_eq!(geo.water.points.len(), 6);
        assert!(geo.water.uv.iter().all(|uv| uv[0] > 100.));
    }

    #[test]
    fn only_the_exposed_cut_of_a_bank_descends_to_the_water() {
        let board = Board::new(0);
        for sign in [-1., 1.] {
            let mut geo = Geometry::default();
            let triangle = [(Vec3::ZERO, sign), (Vec3::Z, -sign), (Vec3::X, -sign)];
            board.coast(&mut geo, triangle, board.paint.water);
            let foot: Vec<_> = geo.land.points.iter().filter(|p| p[1] < 0.).collect();
            assert!(!foot.is_empty());
            assert!(foot.iter().all(|p| (p[0] + p[2] - 0.5).abs() < 1e-5));
        }
    }

    #[test]
    fn the_dry_bank_and_wave_wash_share_a_waterline() {
        use bevy::mesh::VertexAttributeValues;

        let board = Board::new(0);
        let mut geo = Geometry::default();
        let triangle = [(Vec3::ZERO, 0.1), (Vec3::Z, -0.1), (Vec3::X, -0.2)];
        board.coast(&mut geo, triangle, board.paint.water);
        let land = geo.land.mesh();
        let Some(VertexAttributeValues::Float32x4(colours)) = land.attribute(Mesh::ATTRIBUTE_COLOR)
        else {
            panic!("missing bank distance")
        };
        // The first dry vertex is 20 m inland, the two cuts meet the sea.
        assert_eq!(colours[0][3], -3. + geo.water.uv[0][0]);
        assert_eq!([colours[1][3], colours[2][3]], [-3.; 2]);
    }

    #[test]
    fn approaches_and_gate_lights_stop_at_the_playable_edge() {
        for index in 0..maps::COUNT {
            let board = Board::new(index);
            let mut geo = Geometry::default();
            board.frontier(&mut geo);
            for &[x, _, z] in geo.land.points.iter().chain(&geo.fire.points) {
                assert!(x.abs().max(z.abs()) <= 50., "{} {x} {z}", board.map.name);
            }
        }
    }

    #[test]
    fn destroyed_outlying_roofs_lose_their_lights_and_upper_walls() {
        let mut board = Board::new(0);
        let build = |board: &Board| {
            let mut geo = Geometry::default();
            board.facilities(&mut geo);
            geo
        };
        let live = build(&board);
        board.ruins = vec![true; board.map.site_count()];
        let fallen = build(&board);
        assert!(fallen.fire.points.len() < live.fire.points.len());
        let gate = Vec2::from(board.map.entries[0][1]);
        let warehouse = (gate + vec2(-99., 159.)) / board.scale;
        let height = |geo: &Geometry| {
            geo.land
                .points
                .iter()
                .filter_map(|&[x, y, z]| {
                    let p = vec2(x, z);
                    ((p - warehouse).abs().max_element() * board.scale <= 30.)
                        .then_some((y - board.surface(p)) * board.scale)
                })
                .fold(0., f32::max)
        };
        assert!(height(&live) > 13.);
        assert!(height(&fallen) < 13.);
    }

    #[test]
    fn junction_caps_follow_the_road_slope() {
        let board = Board::new(3);
        let mut terrain = Geometry::default();
        let origin = vec2(-12., -4.);
        board.road_cap(&mut terrain.land, origin, 11., 0.47, 0x999999);
        assert!(!terrain.land.points.is_empty());
        for p in terrain.land.points {
            assert!((p[1] - board.surface(vec2(p[0], p[2]))).abs() < 0.03);
        }
    }

    #[test]
    fn reservoir_shore_mesh_resolves_the_same_bends_as_movement() {
        let board = Board::new(0);
        let mut geo = Geometry::default();
        board.ground(&mut geo);
        let centre = Vec2::from(board.map.reservoirs[0].centre(1.));
        let mut crossings = 0;
        for tri in geo.water.points.as_chunks::<3>().0 {
            let [a, b, c] = tri.map(|p| Vec3::from(p).xz());
            if a.distance(centre) > 2.5 {
                continue;
            }
            let d = [a, b, c].map(|p| board.shore(p));
            if d.iter().any(|&v| v >= 0.) && d.iter().any(|&v| v < 0.) {
                crossings += 1;
                assert!(a.distance(c) <= 0.5 * 2_f32.sqrt() / maps::BANK_STEPS as f32);
            }
        }
        assert!(crossings > 0);
    }

    #[test]
    fn crossing_edges_align_with_movement_on_both_banks() {
        let board = Board::new(0);
        let mut geo = Geometry::default();
        board.road_run(&mut geo, vec2(-14., 0.), vec2(-7., 0.));
        for side in [-1., 1.] {
            let edge = geo
                .land
                .points
                .iter()
                .map(|v| v[2] * side * water::METRES)
                .fold(0., f32::max);
            let map = maps::get(0);
            assert!(map.ground([-2200., side * edge]));
            assert!(!map.ground([-2200., side * (edge + 0.05)]));
        }
    }

    #[test]
    fn every_board_has_solid_ground_water_bridges_and_lit_windows() {
        for index in 0..maps::COUNT {
            let board = Board::new(index);
            let start = std::time::Instant::now();
            let scene = board.landscape();
            let land = [&scene.land, &scene.woodland, &scene.fields];
            let vertices = land.iter().map(|layer| layer.points.len()).sum::<usize>();
            println!(
                "{}: {} land triangles in {:.1} ms",
                board.map.name,
                vertices / 3,
                start.elapsed().as_secs_f32() * 1000.
            );
            assert!(scene.land.points.len() > 40_000);
            assert!(!scene.woodland.points.is_empty());
            assert!(!scene.fields.points.is_empty());
            assert!(!scene.water.points.is_empty());
            assert!(
                land.into_iter()
                    .flat_map(|layer| &layer.points)
                    .all(|p| p.iter().all(|v| v.is_finite()))
            );
            let live = board.towns(|_| false);
            let fallen = board.towns(|_| true);
            assert!(!live.fire.points.is_empty());
            assert!(live.land.points.len() > fallen.land.points.len());
        }
    }
}

mod frontier;
mod villages;
pub(crate) use villages::chart_streets;
mod trees;
use trees::Species;
mod woods;

#[derive(Default)]
struct Geometry {
    landscape: bool,
    grain_scale: Option<f32>,
    land: Batch,
    fields: Batch,
    woodland: Batch,
    water: Batch,
    fire: Batch,
    cranes: Vec<cranes::Crane>,
    rotors: Vec<signals::Rotor>,
    moving: Vec<(Batch, Motion)>,
    dust: Vec<(Batch, Motion)>,
}

#[derive(Default)]
pub(crate) struct Scene {
    grain: Option<grain::Grain>,
    map: Option<usize>,
    frame: Option<frontier::Frame>,
    buildings: scars::Damage,
    landscape: Vec<Entity>,
    towns: Vec<Vec<Entity>>,
    facilities: Vec<Entity>,
    detail: detail::Tiles,
    damage: damage::Ground,
    collapses: collapse::Collapses,
    chart: Vec<Entity>,
    chart_key: Option<u8>,
    pending_chart: Option<Task<Geometry>>,
}

pub fn draw(
    mut commands: Commands,
    game: Res<Game>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: Materials,
    mut scene: Local<Scene>,
    mut images: ResMut<Assets<Image>>,
    mut tracks: ResMut<trampling::Tracks>,
) {
    let index = game.map_id();
    let mut board = Board::new(index);
    let changed = scene.map != Some(index);
    let pixel = (game.field_open() || game.in_lobby()).then(|| game.span() / game.size.x);
    scene.draw_frame(
        &mut commands,
        &mut meshes,
        &mut materials.plain,
        &board,
        pixel,
        game.yaw,
    );
    let scene = &mut *scene;
    let grain = scene.grain.get_or_insert_with(|| {
        let grain = grain::Grain::load(&mut images);
        tracks.image = grain.trampling.clone();
        grain
    });
    if let Some(mask) = scene.damage.update(&game, changed, |ids, geo| {
        for id in ids {
            commands.entity(id).despawn();
        }
        geo.spawn(&mut commands, &mut meshes, &mut materials, grain)
    }) {
        // Same-size writes keep existing texture views. Only rebind the
        // materials if the overflow list outgrows its reserved rows.
        if images.get(&grain.damage).unwrap().size() == mask.size() {
            *images.get_mut(&grain.damage).unwrap() = mask;
        } else {
            grain.damage = images.add(mask);
            for (_, surface) in materials.vegetation.iter_mut() {
                surface.extension.damage = grain.damage.clone();
            }
        }
    }
    if changed {
        for id in scene.landscape.drain(..) {
            commands.entity(id).despawn();
        }
        scene.map = Some(index);
        let mut geo = board.landscape();
        geo.grain_scale = Some(board.scale);
        let water = std::mem::take(&mut geo.water);
        let surface = board.water_surface(
            water,
            &mut commands,
            &mut meshes,
            &mut materials.water,
            grain,
        );
        scene.landscape = geo.spawn(&mut commands, &mut meshes, &mut materials, grain);
        scene.landscape.push(surface);
    }
    let changes = scene.buildings.update(&game, &mut board, changed);
    let towns_changed = changes.towns.contains(&true);
    if changed {
        for id in scene.towns.drain(..).flatten() {
            commands.entity(id).despawn();
        }
        scene.towns.resize_with(changes.towns.len(), Vec::new);
    }
    for (town, dirty) in changes.towns.into_iter().enumerate() {
        if !dirty {
            continue;
        }
        for id in scene.towns[town].drain(..) {
            commands.entity(id).despawn();
        }
        let mut geo = Geometry {
            grain_scale: Some(board.scale * 3.),
            ..default()
        };
        board.town(&mut geo, town, board.ruins[town]);
        scene.towns[town] = geo.spawn(&mut commands, &mut meshes, &mut materials, grain);
    }
    if changes.facilities {
        for id in scene.facilities.drain(..) {
            commands.entity(id).despawn();
        }
        let mut sites = Geometry::default();
        board.facilities(&mut sites);
        sites.grain_scale = Some(board.scale);
        scene.facilities = sites.spawn(&mut commands, &mut meshes, &mut materials, grain);
    }
    scene
        .collapses
        .update(&game, &board, &mut commands, |commands, geo| {
            geo.spawn(commands, &mut meshes, &mut materials, grain)
        });
    // Keep the diagram of the road network legible at strategic zoom.
    let chart = pixel.and_then(|px| roads::chart_key(px * board.scale));
    if changed || chart != scene.chart_key {
        scene.chart_key = chart;
        // A changed map or zoom drops the obsolete task. While switching
        // between strategic scales keep the previous chart until its replacement.
        scene.pending_chart = chart.map(|key| {
            AsyncComputeTaskPool::get().spawn(async move {
                let mut geo = Geometry::default();
                Board::new(index).chart(&mut geo, key);
                geo
            })
        });
        if changed || chart.is_none() {
            for id in scene.chart.drain(..) {
                commands.entity(id).despawn();
            }
        }
    }
    if let Some(geo) = scene.pending_chart.as_mut().and_then(check_ready) {
        scene.pending_chart = None;
        for id in scene.chart.drain(..) {
            commands.entity(id).despawn();
        }
        scene.chart = geo.spawn(&mut commands, &mut meshes, &mut materials, grain);
    }
    scene
        .detail
        .update(&game, &board, towns_changed, |ids, geo| {
            for id in ids {
                commands.entity(id).despawn();
            }
            geo.spawn(&mut commands, &mut meshes, &mut materials, grain)
        });
}

impl Geometry {
    fn spawn(
        self,
        commands: &mut Commands,
        meshes: &mut Assets<Mesh>,
        materials: &mut Materials,
        grain: &grain::Grain,
    ) -> Vec<Entity> {
        let mut ids = vec![];
        if !self.cranes.is_empty() {
            cranes::spawn(
                self.cranes,
                commands,
                meshes,
                &mut materials.plain,
                &mut ids,
            );
        }
        signals::spawn(
            self.rotors,
            commands,
            meshes,
            &mut materials.plain,
            &mut ids,
        );
        for (items, translucent) in [(self.moving, false), (self.dust, true)] {
            if items.is_empty() {
                continue;
            }
            let mut material = StandardMaterial {
                cull_mode: None,
                ..default()
            };
            if translucent {
                material.alpha_mode = AlphaMode::Blend;
                material.base_color = Color::WHITE.with_alpha(0.28);
                material.unlit = true;
            }
            let handle = materials.plain.add(material);
            for (batch, motion) in items {
                let mut entity = commands.spawn((
                    Mesh3d(meshes.add(batch.mesh())),
                    MeshMaterial3d(handle.clone()),
                    motion.pose(0.),
                    motion,
                ));
                if translucent {
                    entity.insert(bevy::light::NotShadowCaster);
                }
                ids.push(entity.id());
            }
        }
        enum Layer {
            Soil,
            Fire,
            Fields,
            Woodland,
        }
        for (mesh, layer) in [
            (self.land, Layer::Soil),
            (self.fire, Layer::Fire),
            (self.fields, Layer::Fields),
            (self.woodland, Layer::Woodland),
        ] {
            if mesh.points.is_empty() {
                continue;
            }
            let ground = self.landscape && !matches!(layer, Layer::Fire);
            let windy = mesh.windy || ground;
            let mut mesh = mesh.mesh();
            let glow = matches!(layer, Layer::Fire);
            let woodland = matches!(layer, Layer::Woodland);
            let mut surface = Color::WHITE;
            let mut texture = None;
            if let Some(scale) = self.grain_scale {
                let (image, repeat) = match layer {
                    Layer::Soil => (Some(&grain.ground), Some(2300.)),
                    Layer::Woodland => (Some(&grain.woodland), Some(woods::REPEAT)),
                    // Furrows use UVs along the boundaries of each plot.
                    Layer::Fields => (Some(&grain.fields), None),
                    Layer::Fire => (None, None),
                };
                if let Some(repeat) = repeat {
                    let uv_scale = scale / repeat;
                    let points = mesh
                        .attribute(Mesh::ATTRIBUTE_POSITION)
                        .unwrap()
                        .as_float3()
                        .unwrap();
                    let uv = points
                        .iter()
                        .map(|&[x, _, z]| [(x + z * 0.13) * uv_scale, (z - x * 0.13) * uv_scale])
                        .collect::<Vec<_>>();
                    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
                }
                texture = image.cloned();
                surface = Color::linear_rgb(1.34, 1.34, 1.34);
            }
            let mut material = StandardMaterial {
                unlit: glow,
                base_color_texture: texture,
                base_color: if glow {
                    Color::linear_rgb(11., 6., 2.8)
                } else {
                    surface
                },
                perceptual_roughness: 0.92,
                cull_mode: if glow {
                    None
                } else {
                    Some(bevy::render::render_resource::Face::Back)
                },
                ..default()
            };
            if windy {
                material.alpha_mode = AlphaMode::Mask(0.);
            }
            if woodland {
                material.alpha_mode = AlphaMode::Mask(woods::RIM_CUTOFF);
                // Low reflected light through the canopy keeps the ground
                // legible where a steep bank catches the long tree shadows.
                material.emissive_texture = material.base_color_texture.clone();
                material.emissive_exposure_weight = 1.;
                material.emissive = LinearRgba::rgb(4., 8., 3.);
            }
            // Wind carries the rest position of the leaves in the UVs.
            if windy && !mesh.contains_attribute(Mesh::ATTRIBUTE_UV_0) {
                mesh.insert_attribute(
                    Mesh::ATTRIBUTE_UV_0,
                    vec![[0_f32; 2]; mesh.count_vertices()],
                );
            }
            let mut node = commands.spawn(Mesh3d(meshes.add(mesh)));
            if windy {
                // Root positions, colour, wind and damage are in vertex data,
                // mesh tags and the shared crater mask. Reuse one binding across
                // streamed groves instead of preparing hundreds of copies when
                // the mask changes. Textured layers and lamps have distinct finishes.
                let make_surface = || wind::surface(material, grain, ground, woodland);
                let surface = if self.grain_scale.is_none() && !glow && !ground && !woodland {
                    materials
                        .detail
                        .get_or_insert_with(|| materials.vegetation.add(make_surface()))
                        .clone()
                } else {
                    materials.vegetation.add(make_surface())
                };
                node.insert((
                    MeshMaterial3d(surface),
                    MeshTag::default(),
                    SurfaceMotion::Wind,
                ));
            } else {
                node.insert(MeshMaterial3d(materials.plain.add(material)));
            }
            if glow || woodland {
                node.insert(bevy::light::NotShadowCaster);
            }
            ids.push(node.id());
        }
        ids
    }
}

#[derive(Clone, Copy)]
struct Colors {
    floor: [u32; 3],
    cliff: u32,
    pine: [u32; 2],
    water: u32,
    road: u32,
    roof: u32,
}
const PALETTES: [Colors; maps::COUNT] = [
    Colors {
        floor: [0x6d7948, 0x526944, 0x83714c],
        cliff: 0x625e69,
        pine: [0x23433c, 0x3c6254],
        water: 0x21445b,
        road: 0x8e8679,
        roof: 0x8b443d,
    },
    Colors {
        floor: [0x666250, 0x4c5944, 0x776555],
        cliff: 0x5f5b66,
        pine: [0x344444, 0x51605e],
        water: 0x203e4c,
        road: 0x848488,
        roof: 0x854141,
    },
    Colors {
        floor: [0x79543d, 0x746141, 0x996842],
        cliff: 0x8c5d50,
        pine: [0x514133, 0xa75f36],
        water: 0x2e514c,
        road: 0xba9070,
        roof: 0x514447,
    },
    Colors {
        floor: [0x829299, 0x63777e, 0x9da9aa],
        cliff: 0x4a545e,
        pine: [0x314449, 0x496062],
        water: 0x24516a,
        road: 0x5b656f,
        roof: 0xa74f42,
    },
    Colors {
        floor: [0x85804a, 0x516b43, 0x97804e],
        cliff: 0x635e5a,
        pine: [0x34503c, 0x7a7642],
        water: 0x234b5b,
        road: 0xa6987c,
        roof: 0x5e4254,
    },
];
struct Board {
    close_detail: bool,
    ruins: Vec<bool>,
    cuts: std::sync::Arc<[scars::Cut]>,
    collapsed: Vec<scars::Cut>,
    map: &'static Map,
    id: usize,
    scale: f32,
    paint: Colors,
}

fn tint(hex: u32, v: f32) -> u32 {
    let c = |n: u32| ((((hex >> n) & 255) as f32 * v).min(255.) as u32) << n;
    c(16) | c(8) | c(0)
}
fn mix(a: u32, b: u32, v: f32) -> u32 {
    let c = |n: u32| {
        let low = ((a >> n) & 255) as f32;
        let high = ((b >> n) & 255) as f32;
        ((low + (high - low) * v) as u32) << n
    };
    c(16) | c(8) | c(0)
}
fn blend(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn point(p: Vec2, h: f32) -> Vec3 {
    vec3(p.x, h, p.y)
}

impl Board {
    fn new(id: usize) -> Self {
        let map = maps::scenery(id);
        Self {
            map,
            id,
            scale: map.size / 100.,
            paint: PALETTES[id],
            close_detail: false,
            ruins: vec![],
            cuts: default(),
            collapsed: vec![],
        }
    }
    fn ruined_at(&self, p: Vec2) -> bool {
        !self.ruins.is_empty()
            && self
                .map
                .structure_at(self.pos(p))
                .is_some_and(|id| self.ruins[id])
    }
    fn pos(&self, p: Vec2) -> [f32; 2] {
        (p * self.scale).to_array()
    }
    fn surface(&self, p: Vec2) -> f32 {
        self.map.height(self.pos(p)) / self.scale
    }
    fn shore(&self, p: Vec2) -> f32 {
        self.map.shore(self.pos(p)) / self.scale
    }
    fn distance_to_road(&self, p: Vec2) -> f32 {
        self.map.road_distance(self.pos(p)) / self.scale
    }
    fn landscape(&self) -> Geometry {
        let mut geo = Geometry {
            landscape: true,
            ..default()
        };
        self.ground(&mut geo);
        self.meadows(&mut geo.fields);
        self.field_margins(&mut geo.land);
        self.terraces(&mut geo);
        regions::draw(self, &mut geo.land);
        regions::gateways(self, &mut geo);
        self.courtyards(&mut geo);
        self.roads(&mut geo);
        self.freight(&mut geo);
        wharves::draw(self, &mut geo);
        provinces::draw(self, &mut geo);
        eastgate::draw(self, &mut geo);
        self.verges(&mut geo);
        self.woods(&mut geo.woodland);
        geo
    }
    fn facilities(&self, geo: &mut Geometry) {
        let starts = [geo.land.points.len(), geo.fire.points.len()];
        self.parks(geo);
        self.reservoirs(geo);
        self.frontier(geo);
        self.freight_yards(geo);
        self.landmarks(geo);
        industry::draw(self, geo);
        for cut in self.cuts.iter().filter(|cut| cut.town.is_none()) {
            cut.apply(self, geo, starts, false);
        }
    }
    fn draw_ruin(&self, land: &mut Batch, p: Vec2) -> bool {
        if !self.ruined_at(p) {
            return false;
        }
        let id = self.map.structure_at(self.pos(p)).unwrap();
        let (centre, size, _) = self.map.roof(id).unwrap();
        self.rubble(
            land,
            Vec2::from(centre) / self.scale,
            Vec2::from(size) * 0.5,
            id,
        );
        true
    }
    fn landform(&self, p: Vec2) -> Vec3 {
        let shore = self.shore(p);
        let margin = (p.abs().max_element() - 50.).max(0.);
        let [x, z] = p.to_array();
        let high = (x * 0.14 + z * 0.07).sin()
            + (z * 0.19 - x * 0.13).cos()
            + (x * 0.042 - z * 0.09).cos();
        let detail =
            (x * 3.53 - z * 0.22).sin() * (x * 0.33 + z * 4.19).cos() + (x * 0.29 + z * 0.87).sin();
        let beach = blend((shore + 1.2) / 4.);
        let outer = blend(margin / 14.) * (6.4 + 1.45 * high + detail) * beach;
        // Chisel the non-playable mountain faces without changing road grades.
        let chisel = blend(margin / 3.)
            * beach
            * (0.41 * (x * z * 0.154).sin() + 0.55 * (x * 1.09 + z * 0.82).cos());
        point(p, self.surface(p) + outer + chisel)
    }
    fn sea_color(&self, p: Vec2) -> u32 {
        let inland = blend(1. + self.shore(p) * 0.44);
        // Keep the slow colour changes broader than the waves. Both
        // noise layers wrap beyond the playable area, on different axes.
        let q = vec2(0.8, 0.6).rotate(p) / 160.;
        let variation = 0.24 * grain::pigment(q, 32, 32) + 0.11 * grain::pigment(p / 192., 64, 64);
        tint(self.paint.water, 0.9 + variation + 0.65 * inland)
    }
    // Use the same world-space light on soil, crops and forest. The broad
    // samples catch folds even beyond the range of the shadow cascades.
    fn hillshade(&self, p: Vec2, height: f32, paint: u32) -> u32 {
        if p.abs().max_element() > 50. {
            return paint;
        }
        let [east, west, south, north] =
            [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y].map(|step| self.surface(p + step * 2.));
        let rise = height - (east + west + south + north) * 0.25;
        let aspect = 0.8 * (east - west) + 0.6 * (south - north);
        // Preserve contrast on gentle gradients without crushing steep
        // shaded faces. Snow already reflects much more light than pasture.
        let sun = 0.49 * aspect / (0.55 + aspect.abs());
        let light = (sun + rise * 0.82).clamp(-0.36, 0.45);
        if self.id == 3 {
            return tint(paint, 1. + 0.61 * light);
        }
        // Cool the valley floor and warm high ground. A continuous ramp
        // gives the same cue on either side of a ridge, including its lee.
        let high = height / (height + 0.8);
        let floor = mix(paint, 0x415874, 0.21);
        let crest = mix(paint, 0xdab67e, 0.28);
        tint(
            mix(floor, crest, high),
            0.96 + high * 0.14 + light.min(0.33),
        )
    }

    // Use a shared normal across the terrain and its low woodland layer.
    fn gradient(&self, p: Vec2) -> Vec2 {
        Vec2::new(
            self.surface(p + Vec2::X * 0.5) - self.surface(p - Vec2::X * 0.5),
            self.surface(p + Vec2::Y * 0.5) - self.surface(p - Vec2::Y * 0.5),
        )
    }

    fn ground_shading(&self, v: Vec3) -> (u32, Vec3) {
        let p = v.xz();
        let shore = self.shore(p);
        let edge = blend((p.abs().max_element() - 49.5) / 13.);
        let warp = (p.x * 0.31 + p.y * 0.55).cos() + (p.x * 0.55 - p.y * 0.17).sin();
        let patch = (p.x * 0.18 + p.y * 0.25 + warp * 0.71).cos()
            + (p.y * 0.23 - p.x * 0.14 - warp * 0.4).sin();
        let [lo, mid, hi] = self.paint.floor;
        let mut base = mix(
            mix(mid, lo, blend((patch + 1.42) * 0.94)),
            hi,
            blend((patch - 0.14) * 0.88),
        );
        base = mix(
            base,
            tint(self.paint.pine[1], 0.87),
            self.map.cover(self.pos(p)) * 0.92,
        );
        // Evaluate the same normal on both sides of every inland edge.
        let gradient = self.gradient(p);
        let normal = vec3(-gradient.x, 1., -gradient.y).normalize();
        let slope = gradient.length();
        if self.id == 3 {
            // Snow settles lower on sheltered faces and breaks up on the rock.
            let snowline = 3.2 + 0.28 * warp + 0.65 * gradient.x + 0.55 * slope;
            base = mix(base, 0xc1cacd, blend((v.y - snowline) * 0.75));
        } else {
            let outcrop = blend((v.y - 1.7 + patch * 0.36) * 0.42);
            base = mix(base, tint(self.paint.cliff, 1.24), 0.6 * outcrop);
        }
        let stone = blend((slope - 0.28 - 0.3 * edge) * 1.9).max(1. - blend((shore - 0.1) * 2.1));
        base = mix(base, self.paint.cliff, stone);
        // Moisture collects in shallow folds and along the banks. The same
        // broad runs of reeds, stone and heath survive the overview zoom.
        let run = (p.x * 1.17 - p.y * 0.91 + v.y * 2.6 + warp * 2.2).sin()
            + 0.53 * (p.y * 2.33 - p.x * 1.8 + patch * 2.1).cos();
        let damp = blend(1. - run.abs() * 1.9).max(blend(1. - shore * 1.4));
        base = mix(base, mid, 0.48 * damp);
        // Broken bars of silt and pale gravel back onto darker wet soil.
        // Let some reaches stay rocky right up to the water.
        if shore.abs() < 0.32 && self.distance_to_road(p) > maps::ROAD_RADIUS {
            let silt = grain::pigment(p / 16., 32, 32);
            let grit = grain::pigment(p / 16., 128, 128);
            let width = 0.13 + 0.17 * silt + 0.08 * grit;
            let gravel = if self.id == 3 { 0xb7bfc2 } else { 0xb69d74 };
            let sediment = mix(self.paint.cliff, gravel, blend(0.68 + silt + grit * 0.55));
            base = mix(base, sediment, blend((width - shore.abs()) * 9.));
        }
        base = regions::ground(self.id, p, shore, v.y, base);
        let grain =
            0.10 * (p.x * 2.25 + p.y * 1.38 + warp * 2.3).cos() * (p.x * 1.75 - p.y * 2.41).sin();
        let light = (1.08 + grain - 0.21 * damp) * (1. - 0.52 * edge);
        (tint(self.hillshade(p, v.y, base), light), normal)
    }
    fn ground(&self, geo: &mut Geometry) {
        // Extend the sky-facing ridge around the square in wide-screen views.
        // Use the same 0.5% spacing as the simulation on playable terrain.
        let axis = |i: i32| {
            let a = i.unsigned_abs() as f32;
            i.signum() as f32
                * if a <= 100. {
                    a * 0.5
                } else {
                    50. + (a - 100.) * (1. + (a - 100.) * 0.034)
                }
        };
        let mut previous = vec![];
        for j in -134..=134 {
            let row: Vec<_> = (-134..=134)
                .map(|i| {
                    let p = vec2(axis(i), axis(j));
                    let relief = Vec2::new(
                        (p.x * p.y * 0.16 + p.x + p.y * 1.2).sin(),
                        (p.y * p.y * 0.43 + p.x * 2.1).cos(),
                    );
                    let lateral = (p.abs() - Vec2::splat(50.)).clamp(Vec2::ZERO, Vec2::ONE) * 0.38;
                    let v = self.landform(p + relief * lateral);
                    (v, self.ground_shading(v))
                })
                .collect();
            for (line, prior) in row.windows(2).zip(previous.windows(2)) {
                let [(a, (ca, na)), (b, (cb, nb)), (c, (cc, nc)), (d, (cd, nd))] =
                    [prior[0], line[0], line[1], prior[1]];
                let mid = (a + c) * 0.5;
                let p = mid.xz();
                let shore = self.shore(p);
                if p.abs().max_element() < 50. && self.bank_mesh(geo, [a, b, c, d], mid) {
                    continue;
                }
                if shore > 0.5 {
                    if p.abs().max_element() < 50. {
                        let start = geo.land.points.len();
                        geo.land.shaded_tri([a, b, c], [ca, cb, cc], [na, nb, nc]);
                        geo.land.shaded_tri([a, c, d], [ca, cc, cd], [na, nc, nd]);
                        geo.land.pasture(start);
                    } else {
                        // The decorative outer cliffs have their own geometry.
                        geo.land.colored_tri(a, b, c, [ca, cb, cc]);
                        geo.land.colored_tri(a, c, d, [ca, cc, cd]);
                    }
                } else {
                    self.shore_quad(geo, [a, b, c, d]);
                }
            }
            previous = row;
        }
    }

    fn bank_mesh(&self, geo: &mut Geometry, quad: [Vec3; 4], mid: Vec3) -> bool {
        let fine = |p: Vec2| p.abs().max_element() < 50. && self.map.bank_cell(self.pos(p));
        if fine(mid.xz()) {
            // Preserve the terrain diagonal and the positions sampled by movement.
            let step = 0.5 / maps::BANK_STEPS as f32;
            for z in 0..maps::BANK_STEPS {
                for x in 0..maps::BANK_STEPS {
                    let lo = quad[0].xz() + vec2(x as f32, z as f32) * step;
                    let sub = [Vec2::ZERO, Vec2::Y, Vec2::ONE, Vec2::X]
                        .map(|d| self.landform(lo + d * step));
                    self.shore_quad(geo, sub);
                }
            }
            return true;
        }

        // Join every fine edge to the neighbouring cell centre. A single
        // long edge here would leave square seams in the gravel and shallows.
        let adjacent =
            [Vec2::NEG_X, Vec2::Y, Vec2::X, Vec2::NEG_Y].map(|dir| fine(mid.xz() + dir * 0.5));
        if !adjacent.contains(&true) {
            return false;
        }
        let centre = self.bank_vertex(mid);
        let sea = self.sea_color(mid.xz());
        for (i, split) in adjacent.into_iter().enumerate() {
            let steps = if split { maps::BANK_STEPS } else { 1 };
            let mut a = self.bank_vertex(quad[i]);
            for n in 1..=steps {
                let b = self.bank_vertex(quad[i].lerp(quad[(i + 1) % 4], n as f32 / steps as f32));
                self.coast(geo, [a, b, centre], sea);
                a = b;
            }
        }
        true
    }

    fn bank_vertex(&self, v: Vec3) -> (Vec3, f32) {
        (v, self.shore(v.xz()))
    }

    fn shore_quad(&self, geo: &mut Geometry, quad: [Vec3; 4]) {
        let sea = self.sea_color((quad[0] + quad[2]).xz() * 0.5);
        let [a, b, c, d] = quad.map(|v| self.bank_vertex(v));
        self.coast(geo, [a, b, c], sea);
        self.coast(geo, [a, c, d], sea);
    }

    // Clip only the natural shoreline here. A road deck is narrower
    // than a terrain cell, so it has its own continuous mesh above the water.
    fn coast(&self, geo: &mut Geometry, triangle: [(Vec3, f32); 3], water: u32) {
        let sea = |v: Vec3| point(v.xz(), -7. / self.scale);
        let mut dry = [Vec3::ZERO; 4];
        // Ground alpha -1 marks pasture and -2 marks paving. Below those
        // codes carry distance inland, zero at both ends of the cut.
        let mut bank = [-3.; 4];
        let mut count = 0;
        let mut outside = false;
        let mut cut = None;
        for i in 0..3 {
            let (a, u) = triangle[i];
            let (b, v) = triangle[(i + 1) % 3];
            if u >= 0. {
                dry[count] = a;
                bank[count] -= u * water::METRES;
                count += 1;
            } else {
                outside = true;
            }
            if (u >= 0.) != (v >= 0.) {
                // Leaving dry ground starts the only exposed edge. The
                // next clipped vertex (possibly the first) finishes it.
                if u >= 0. {
                    cut = Some(count);
                }
                dry[count] = a.lerp(b, u / (u - v));
                count += 1;
            }
        }
        if outside {
            let [a, b, c] = triangle.map(|(v, _)| sea(v));
            geo.water.colored_tri(
                a,
                b,
                c,
                [a, b, c].map(|v| mix(water, self.sea_color(v.xz()), 0.97)),
            );
            // Both wave wash and shallow water follow the clipped shore.
            let metres = water::METRES;
            geo.water
                .uv
                .extend(triangle.map(|(_, edge)| [-edge * metres; 2]));
        }
        // Share vertex colours with the adjacent inland triangles. Flat
        // per-cell colour would outline the sampling grid around the bank.
        let mut colours = [0; 4];
        for i in 0..count {
            colours[i] = self.ground_shading(dry[i]).0;
        }
        for n in 2..count {
            let face = [0, n - 1, n];
            let [a, b, c] = face.map(|i| dry[i]);
            if let Some(normal) = (b - a).cross(c - a).try_normalize() {
                geo.land.shaded_tri_alpha(
                    [a, b, c],
                    face.map(|i| colours[i]),
                    [normal; 3],
                    face.map(|i| bank[i]),
                );
            }
        }
        if let Some(i) = cut {
            let (a, b) = (dry[i], dry[(i + 1) % count]);
            let start = geo.land.points.len();
            geo.land.quad(a, sea(a), sea(b), b, self.paint.cliff);
            geo.land.rock(start);
        }
    }
}

pub(crate) fn surface(g: &Game, p: Vec2) -> f32 {
    g.map().height((p / g.scale()).into()) * g.scale()
}

#[test]
fn gate_lights_and_causeway_fixtures_are_measured_in_metres() {
    for id in 0..maps::COUNT {
        let b = Board::new(id);
        let mut geo = Geometry::default();
        b.frontier(&mut geo);
        b.roads(&mut geo);
        assert!(!geo.fire.points.is_empty());
        for tri in geo.fire.points.as_chunks::<3>().0 {
            let length = Vec3::from(tri[0]).distance(tri[1].into()) * b.scale;
            assert!(length <= 4.0, "{} lamp edge {length}m", b.map.name);
        }
    }
}

#[test]
fn entry_compounds_include_small_freight_yards_on_every_map() {
    for id in 0..maps::COUNT {
        let board = Board::new(id);
        let mut geo = Geometry::default();
        board.frontier(&mut geo);
        for &p in board.map.entries.iter().flatten() {
            let apron = geo
                .land
                .points
                .iter()
                .filter(|&&[x, _, z]| {
                    let offset = (vec2(x, z) * board.scale - Vec2::from(p)).abs();
                    offset.x < 800. && (100.0..700.0).contains(&offset.y)
                })
                .count();
            assert!(
                apron > 500,
                "{} at {p:?} has no freight yard",
                board.map.name
            );
        }
    }
}

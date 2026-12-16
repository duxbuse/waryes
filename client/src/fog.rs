//! Team exploration, evaluated exclusively from the player's filtered view.
use super::*;

use bevy::{
    asset::RenderAssetUsages,
    light::NotShadowCaster,
    mesh::Indices,
    render::render_resource::{Extent3d, PrimitiveTopology, TextureDimension, TextureFormat},
};

// Four texels along each axis per minimap display pixel. The texture is a visibility *hint*, never
// the authority for enemy contacts, selection or orders.
const SIDE: usize = 832;
const UNKNOWN: u8 = 124;
const EXPLORED: u8 = 57;
const REFRESH: u32 = HZ / 4;

fn cell(point: Point, width: f32) -> usize {
    let [x, z] = point.map(|v| (((v / width + 0.5) * SIDE as f32) as usize).min(SIDE - 1));
    z * SIDE + x
}

#[derive(Default)]
struct Exploration {
    // One timestamp per cell permits backwards seeks without a mask per frame.
    first_seen: Vec<u32>,
}

impl Exploration {
    fn paint(&mut self, s: &State, team: usize, replay: bool, pixels: &mut [u8]) {
        let map = s.map();
        self.first_seen.resize(SIDE * SIDE, u32::MAX);
        let buf = pixels.as_chunks_mut::<4>().0;
        for (pixel, &tick) in buf.iter_mut().zip(&self.first_seen) {
            *pixel = [10, 20, 36, if tick <= s.tick { EXPLORED } else { UNKNOWN }];
        }
        if s.phase == Phase::Lobby {
            // Show the deployment strip without banking exploration for battle.
            let depth = (SIDE as f32 * (0.5 - isle_rules::DEPLOYMENT_FRONT)).round() as usize;
            let start = if team == 0 { 0 } else { SIDE - depth };
            for row in buf.as_chunks_mut::<SIDE>().0 {
                row[start..start + depth].fill([10, 20, 36, 0]);
            }
        }
        let metres = map.size / SIDE as f32;
        for u in s.units.iter().filter(|u| u.team == team && u.present()) {
            let sight = catalog().units[u.kind].sight;
            let own_cell = cell(u.pos, map.size);
            let airborne = u.airborne();
            let centre = Vec2::from(u.pos);
            let lo = cell((centre - sight).into(), map.size);
            let hi = cell((centre + sight).into(), map.size);
            for z in lo / SIDE..=hi / SIDE {
                for x in lo % SIDE..=hi % SIDE {
                    let i = z * SIDE + x;
                    if buf[i][3] == 0 {
                        continue;
                    }
                    let p = (vec2(x as f32, z as f32) + 0.5) * metres - map.size * 0.5;
                    if p.distance_squared(centre) > sight * sight {
                        continue;
                    }
                    // Always include the observer's own cell, even if its
                    // centre falls on the far side of a very narrow ridge.
                    if i != own_cell && !airborne && !s.clear_sight(u.pos, p.into()) {
                        continue;
                    }
                    buf[i][3] = 0;
                    if !replay && s.phase != Phase::Lobby {
                        self.first_seen[i] = self.first_seen[i].min(s.tick);
                    }
                }
            }
        }
    }
}

// The same half-unit triangles and diagonal as the terrain and C survey.
// Index shared vertices once per board. Subsequent updates touch only pixels.
fn surface(g: &Game) -> Mesh {
    const ROW: u32 = 201;
    let mut vertices = Vec::with_capacity((ROW * ROW) as usize);
    let mut uv = Vec::with_capacity(vertices.capacity());
    let mut indices = Vec::with_capacity(200 * 200 * 6);
    for z in 0..ROW {
        for x in 0..ROW {
            let p = vec2(x as f32, z as f32) * 0.5 - 50.;
            vertices.push([p.x, terrain::surface(g, p) + 0.001, p.y]);
            uv.push((p / 100. + 0.5).to_array());
            if x + 1 < ROW && z + 1 < ROW {
                let a = z * ROW + x;
                indices.extend([a, a + ROW, a + ROW + 1, a, a + ROW + 1, a + 1]);
            }
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; vertices.len()])
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vertices)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
    .with_inserted_indices(Indices::U32(indices))
}

pub(super) struct Overlay {
    entity: Entity,
    map: usize,
    exploration: Exploration,
    last: Option<(Phase, u32, bool)>,
    deployment: Vec<(u32, Point)>,
    enabled: bool,
}

impl Overlay {
    fn refresh(&mut self, s: &State, replay: bool) -> bool {
        let key = (
            s.phase,
            if replay { s.tick } else { s.tick / REFRESH },
            replay,
        );
        let mut changed = self.last != Some(key);
        if s.phase == Phase::Lobby {
            let units = s.units.iter().map(|u| (u.id, u.pos));
            if !units.clone().eq(self.deployment.iter().copied()) {
                self.deployment.clear();
                self.deployment.extend(units);
                changed = true;
            }
        }
        self.last = Some(key);
        changed
    }
}

pub(super) fn draw(
    mut commands: Commands,
    mut game: ResMut<Game>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut cache: Local<Option<Overlay>>,
) {
    if (!game.field_open()
        || game.fog_texture.is_none()
        || cache.as_ref().is_some_and(|old| old.map != game.map_id()))
        && let Some(old) = cache.take()
    {
        commands.entity(old.entity).despawn();
        game.fog_texture = None;
    }
    if !game.field_open() {
        return;
    }
    let overlay = cache.get_or_insert_with(|| {
        let texture = images.add(Image::new(
            Extent3d {
                width: SIDE as u32,
                height: SIDE as u32,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            vec![0; SIDE * SIDE * 4],
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::all(),
        ));
        game.fog_texture = Some(texture.clone());
        let paint = materials.add(StandardMaterial {
            base_color_texture: Some(texture),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            fog_enabled: false,
            ..default()
        });
        let entity = commands
            .spawn((
                Mesh3d(meshes.add(surface(&game))),
                MeshMaterial3d(paint),
                NotShadowCaster,
            ))
            .id();
        Overlay {
            entity,
            map: game.map_id(),
            exploration: default(),
            last: None,
            deployment: vec![],
            enabled: true,
        }
    });
    if overlay.enabled != game.settings.fog {
        overlay.enabled = game.settings.fog;
        commands.entity(overlay.entity).insert(if overlay.enabled {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    let s = game.state();
    let replay = game.history.cursor.is_some();
    if overlay.refresh(s, replay) {
        let mut image = images.get_mut(game.fog_texture.as_ref().unwrap()).unwrap();
        overlay
            .exploration
            .paint(s, game.team(), replay, image.data.as_mut().unwrap());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deployment_is_temporary_and_only_active_allies_explore() {
        let mut s = State::default();
        let point = s.map().entries[1][1];
        let index = cell(point, s.map().size) * 4 + 3;
        let mut fog = Exploration::default();
        let mut pixels = vec![0; SIDE * SIDE * 4];
        fog.paint(&s, 1, false, &mut pixels);
        assert_eq!(pixels[index], 0);
        fog.paint(&s, 0, false, &mut pixels);
        assert_eq!(pixels[index], UNKNOWN);
        s.phase = Phase::Playing;
        for (team, hp, mounted) in [(0, 10., None), (1, 0., None), (1, 10., Some(8))] {
            s.units.push(Unit {
                team,
                hp,
                mounted,
                pos: point,
                ..default()
            });
        }
        fog.paint(&s, 1, false, &mut pixels);
        assert_eq!(pixels[index], UNKNOWN);
        s.units[2].mounted = None;
        fog.paint(&s, 1, false, &mut pixels);
        assert_eq!(pixels[index], 0);
    }

    #[test]
    fn ground_sight_respects_obstructions_while_air_sight_clears_them() {
        let mut s = State {
            phase: Phase::Playing,
            ..default()
        };
        let pos = [-4070., -4000.];
        let ground = catalog()
            .units
            .iter()
            .position(|u| u.category == "INF")
            .unwrap();
        let air = catalog()
            .units
            .iter()
            .position(|u| u.category == "AIR")
            .unwrap();
        s.units.push(Unit {
            kind: ground,
            hp: 10.,
            pos,
            ..default()
        });
        let mut fog = Exploration::default();
        let mut pixels = vec![0; SIDE * SIDE * 4];
        let width = s.map().size;
        let range = catalog().units[ground]
            .sight
            .min(catalog().units[air].sight);
        let blocked = (0..SIDE * SIDE)
            .find(|&i| {
                let p = (vec2((i % SIDE) as f32, (i / SIDE) as f32) + 0.5) * (width / SIDE as f32)
                    - width * 0.5;
                i != cell(pos, width)
                    && p.distance(pos.into()) < range
                    && !s.clear_sight(pos, p.into())
            })
            .expect("blocked ground on Black Isle");
        fog.paint(&s, 0, false, &mut pixels);
        assert_eq!(pixels[blocked * 4 + 3], UNKNOWN);
        s.units[0].kind = air;
        fog.paint(&s, 0, false, &mut pixels);
        assert_eq!(pixels[blocked * 4 + 3], 0);
        assert_eq!(pixels[3], UNKNOWN);
    }

    #[test]
    fn toggling_preserves_the_mask_and_a_new_round_replaces_it() {
        let mut game = Game::default();
        game.launch(Room::Practice);
        game.settings.fog = true;
        let mut app = App::new();
        app.init_resource::<Assets<Image>>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .insert_resource(game)
            .add_systems(Update, draw);
        app.update();
        let texture = app.world().resource::<Game>().fog_texture.clone().unwrap();
        app.world_mut().resource_mut::<Game>().settings.fog = false;
        app.update();
        let world = app.world_mut();
        assert_eq!(
            world.query::<&Visibility>().single(world).unwrap(),
            &Visibility::Hidden
        );
        assert_eq!(
            world.resource::<Game>().fog_texture.as_ref(),
            Some(&texture)
        );
        world.resource_mut::<Game>().launch(Room::Practice);
        app.update();
        let world = app.world_mut();
        assert_ne!(
            world.resource::<Game>().fog_texture.as_ref().unwrap(),
            &texture
        );
        assert_eq!(world.query::<&Mesh3d>().iter(world).count(), 1);
        world.resource_mut::<Game>().launch(Room::Home);
        app.update();
        let world = app.world_mut();
        assert_eq!(world.query::<&Mesh3d>().iter(world).count(), 0);
    }

    #[test]
    fn friendly_sight_fades_to_explored_and_cannot_reveal_future_ground() {
        let mut s = State {
            phase: Phase::Playing,
            tick: 60,
            ..default()
        };
        let point = s.map().entries[0][1];
        let mut fog = Exploration::default();
        let mut pixels = vec![0; SIDE * SIDE * 4];
        let index = cell(point, s.map().size);
        let alpha = |data: &[u8]| data[index * 4 + 3];
        s.units.push(Unit {
            id: 4,
            team: 0,
            owner: 2,
            hp: 10.,
            pos: point,
            ..default()
        });
        fog.paint(&s, 0, false, &mut pixels);
        assert_eq!(alpha(&pixels), 0);
        s.units.clear();
        s.tick = 120;
        fog.paint(&s, 0, false, &mut pixels);
        assert_eq!(alpha(&pixels), EXPLORED);
        s.tick = 30;
        fog.paint(&s, 0, true, &mut pixels);
        assert_eq!(alpha(&pixels), UNKNOWN);
    }
}

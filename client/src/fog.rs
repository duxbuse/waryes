//! Current ground coverage from the filtered team view. This texture is a
//! display aid only. The rules decide which contacts a player can see.
use super::*;

use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    light::NotShadowCaster,
    mesh::Indices,
    render::render_resource::{Extent3d, PrimitiveTopology, TextureDimension, TextureFormat},
    tasks::{AsyncComputeTaskPool, Task, futures::check_ready},
};

// Keep the blend width and sight checks per observer stable across map sizes.
const SIDE: usize = maps::PLAYABLE_SIZE as usize / 90;
const SHADE: u8 = 154;
const REFRESH: u32 = HZ / 10;

fn cell(point: Point, width: f32) -> usize {
    let [x, z] = point.map(|v| (((v / width + 0.5) * SIDE as f32) as usize).min(SIDE - 1));
    z * SIDE + x
}

#[derive(Clone, Copy, PartialEq)]
struct Eye {
    id: u32,
    pos: Point,
    range: f32,
    lookout: maps::Lookout,
}

fn observers(s: &State, team: usize) -> impl Iterator<Item = Eye> + '_ {
    s.units
        .iter()
        .filter(move |u| u.team == team && u.present())
        .filter_map(|u| {
            Some(Eye {
                id: u.id,
                pos: u.pos,
                range: catalog().units[u.kind].ground_sight()?,
                lookout: u.lookout(),
            })
        })
}

struct Change {
    alpha: usize,
    from: u8,
    to: u8,
}

#[derive(Default)]
struct Raster {
    coverage: Vec<u8>,
    horizontal: Vec<u16>,
    shade: Vec<u8>,
}

#[derive(Default)]
struct Mask {
    raster: Raster,
    changes: Vec<Change>,
    progress: f32,
}

impl Raster {
    // Start from uniform shade every time. Fractional coverage at a moving
    // radius avoids waiting for a whole texel to change sides.
    fn sample(
        &mut self,
        map: &maps::Map,
        intact: &[bool],
        eyes: &[Eye],
        smoke: &[isle_rules::SmokeScreen],
    ) {
        self.coverage.resize(SIDE * SIDE, 0);
        self.coverage.fill(0);
        let size = map.size;
        let metres = size / SIDE as f32;
        let standing = |id| intact[id];
        for eye in eyes {
            let own = cell(eye.pos, size);
            let centre = Vec2::from(eye.pos);
            let outer = eye.range + metres;
            let lo = cell((centre - outer).into(), size);
            let hi = cell((centre + outer).into(), size);
            for z in lo / SIDE..=hi / SIDE {
                for x in lo % SIDE..=hi % SIDE {
                    let i = z * SIDE + x;
                    if self.coverage[i] == 255 {
                        continue;
                    }
                    let p = (vec2(x as f32, z as f32) + 0.5) * metres - size * 0.5;
                    let d2 = p.distance_squared(centre);
                    if d2 >= outer * outer {
                        continue;
                    }
                    let weight = ((outer - d2.sqrt()) * (127.5 / metres)).round() as u8;
                    if weight > self.coverage[i]
                        && (i == own
                            || !isle_rules::smoke_blocks(smoke, eye.pos, p.into())
                                && map.ground_visible_from(
                                    eye.lookout,
                                    eye.pos,
                                    p.into(),
                                    eye.range,
                                    standing,
                                ))
                    {
                        self.coverage[i] = weight;
                    }
                }
            }
        }
    }

    // Two short separable passes round occluder silhouettes. Clamp samples
    // at the board edges, keeping the deployment strip clear right to its rim.
    fn render(
        &mut self,
        map: &maps::Map,
        intact: &[bool],
        eyes: &[Eye],
        smoke: &[isle_rules::SmokeScreen],
        deployment: Option<usize>,
    ) {
        self.sample(map, intact, eyes, smoke);
        self.horizontal.resize(SIDE * SIDE, 0);
        for (row, out) in self
            .coverage
            .as_chunks::<SIDE>()
            .0
            .iter()
            .zip(self.horizontal.as_chunks_mut::<SIDE>().0)
        {
            for x in 0..SIDE {
                out[x] = u16::from(row[x.saturating_sub(1)])
                    + 2 * u16::from(row[x])
                    + u16::from(row[(x + 1).min(SIDE - 1)]);
            }
        }
        let depth = (SIDE as f32 * (0.5 - isle_rules::DEPLOYMENT_FRONT)).round() as usize;
        let start = if deployment == Some(0) {
            0
        } else {
            SIDE - depth
        };
        self.shade.resize(SIDE * SIDE, SHADE);
        let rows = self.horizontal.as_chunks::<SIDE>().0;
        for (z, row) in self.shade.as_chunks_mut::<SIDE>().0.iter_mut().enumerate() {
            let above = &rows[z.saturating_sub(1)];
            let below = &rows[(z + 1).min(SIDE - 1)];
            for (x, pixel) in row.iter_mut().enumerate() {
                let value = above[x] + 2 * rows[z][x] + below[x];
                *pixel = if deployment.is_some() && (start..start + depth).contains(&x) {
                    0
                } else {
                    SHADE - ((u32::from(value) * u32::from(SHADE) + 2040) / 4080) as u8
                };
            }
        }
        // Smoothing a nearby wall must never shade the observer’s own position.
        for eye in eyes {
            self.shade[cell(eye.pos, map.size)] = 0;
        }
    }
}

impl Mask {
    fn accept(&mut self, pixels: &mut [u8], snap: bool) {
        self.changes.clear();
        self.progress = 0.;
        for (i, (pixel, &alpha)) in pixels
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(&self.raster.shade)
            .enumerate()
        {
            if snap {
                *pixel = [10, 20, 36, alpha];
            } else if alpha != pixel[3] {
                self.changes.push(Change {
                    alpha: i * 4 + 3,
                    from: pixel[3],
                    to: alpha,
                });
            }
        }
    }

    #[cfg(test)]
    fn paint(&mut self, s: &State, team: usize, eyes: &[Eye], pixels: &mut [u8], snap: bool) {
        let buildings = s.buildings.iter().map(|&hp| hp > 0.).collect::<Vec<_>>();
        self.raster.render(
            s.map(),
            &buildings,
            eyes,
            &s.smoke,
            (s.phase == Phase::Lobby).then_some(team),
        );
        self.accept(pixels, snap);
    }

    // Only transitioning pixels are touched between samples. Never retain
    // an exploration layer. At most one sample interval is blended.
    fn advance(&mut self, pixels: &mut [u8], ticks: f32) {
        self.progress = (self.progress + ticks / REFRESH as f32).min(1.);
        for c in &self.changes {
            let a = f32::from(c.from);
            pixels[c.alpha] = (a + (f32::from(c.to) - a) * self.progress).round() as u8;
        }
        if self.progress >= 1. {
            self.changes.clear()
        }
    }

    #[cfg(test)]
    fn current(&mut self, s: &State, team: usize, pixels: &mut [u8]) {
        self.paint(
            s,
            team,
            &observers(s, team).collect::<Vec<_>>(),
            pixels,
            true,
        );
    }
}

// The same half-unit triangles and diagonal as the terrain and C survey.
// Index shared vertices once per board. Subsequent updates touch only pixels.
fn surface(g: &Game) -> Mesh {
    const ROW: u32 = 201;
    // Split the gap between loading bay stripes (1.02 m) and the
    // strategic road casing (1.10 m). Both use the scenery scale.
    let lift = 1.06 * 100. / maps::scenery(g.map_id()).size;
    let mut vertices = Vec::with_capacity((ROW * ROW) as usize);
    let mut uv = Vec::with_capacity(vertices.capacity());
    let mut indices = Vec::with_capacity(200 * 200 * 6);
    for z in 0..ROW {
        for x in 0..ROW {
            let p = vec2(x as f32, z as f32) * 0.5 - 50.;
            vertices.push([p.x, terrain::surface(g, p) + lift, p.y]);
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
    mask: Mask,
    pending: Option<Task<Raster>>,
    last: Option<(Phase, u32, Option<u32>, usize)>,
    eyes: Vec<Eye>,
    smoke: Vec<isle_rules::SmokeScreen>,
    buildings: Vec<bool>,
    enabled: bool,
}

impl Overlay {
    fn needs_reset(&self, s: &State, team: usize, seek: Option<u32>) -> bool {
        self.last.is_none_or(|(phase, bucket, old_seek, owner)| {
            phase != s.phase || old_seek != seek || owner != team || s.tick / REFRESH < bucket
        })
    }

    fn update(&mut self, s: &State, team: usize, seek: Option<u32>) -> Option<bool> {
        let key = (s.phase, s.tick / REFRESH, seek, team);
        let reset = self.needs_reset(s, team, seek);
        let moved = !observers(s, team).eq(self.eyes.iter().copied());
        let changed = moved
            && !observers(s, team)
                .map(|eye| eye.id)
                .eq(self.eyes.iter().map(|eye| eye.id));
        let intact = s.buildings.iter().map(|&hp| hp > 0.);
        let rebuilt = self.smoke != s.smoke || !intact.clone().eq(self.buildings.iter().copied());
        let snap = reset || s.phase != Phase::Playing;
        if !snap && !changed && !rebuilt && self.last == Some(key) {
            return None;
        }
        self.last = Some(key);
        if !reset && !moved && !rebuilt {
            return None;
        }
        self.smoke.clone_from(&s.smoke);
        self.eyes.clear();
        self.eyes.extend(observers(s, team));
        self.buildings.clear();
        self.buildings.extend(intact);
        Some(snap || self.eyes.is_empty())
    }

    // Ordinary movement only schedules work. Keep the last blend running
    // while a worker checks the current sight rays. Workers only receive
    // friendly observers, visible smoke and the intact building mask.
    fn refresh(&mut self, s: &State, team: usize, seek: Option<u32>) -> Option<bool> {
        // A seek, rematch, perspective change or loss of the last
        // observer discards outstanding work before publishing pixels.
        if self.pending.is_some()
            && (self.needs_reset(s, team, seek) || observers(s, team).next().is_none())
        {
            self.pending = None;
        }
        if let Some(task) = self.pending.as_mut() {
            self.mask.raster = check_ready(task)?;
            self.pending = None;
            return Some(false);
        }
        let snap = self.update(s, team, seek)?;
        let map = s.map();
        if snap {
            self.mask.raster.render(
                map,
                &self.buildings,
                &self.eyes,
                &self.smoke,
                (s.phase == Phase::Lobby).then_some(team),
            );
            return Some(true);
        }
        let mut raster = std::mem::take(&mut self.mask.raster);
        let eyes = self.eyes.clone();
        let smoke = self.smoke.clone();
        let intact = self.buildings.clone();
        let map = map.clone();
        self.pending = Some(AsyncComputeTaskPool::get().spawn(async move {
            raster.render(&map, &intact, &eyes, &smoke, None);
            raster
        }));
        None
    }
}

pub(super) fn draw(
    mut commands: Commands,
    mut game: ResMut<Game>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut cache: Local<Option<Overlay>>,
    time: Option<Res<Time>>,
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
        let mut image = Image::new(
            Extent3d {
                width: SIDE as u32,
                height: SIDE as u32,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            vec![0; SIDE * SIDE * 4],
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::all(),
        );
        image.sampler = ImageSampler::linear();
        let texture = images.add(image);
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
            mask: default(),
            pending: None,
            last: None,
            eyes: vec![],
            smoke: vec![],
            buildings: vec![],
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
    if !overlay.enabled {
        overlay.last = None;
        overlay.pending = None;
        return;
    }
    let s = game.state();
    let seek = game.history.cursor.map(|_| game.history.seek_id);
    let refresh = overlay.refresh(s, game.team(), seek);
    if refresh.is_none() && overlay.mask.changes.is_empty() {
        return;
    }
    let mut image = images.get_mut(game.fog_texture.as_ref().unwrap()).unwrap();
    let pixels = image.data.as_mut().unwrap();
    if let Some(snap) = refresh {
        overlay.mask.accept(pixels, snap);
    }
    let speed = game.speed;
    let ticks = time.map_or(REFRESH as f32, |t| t.delta_secs() * (HZ * speed) as f32);
    overlay.mask.advance(pixels, ticks);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fog_clears_town_paving_and_yards_but_stays_below_the_road_chart() {
        let game = Game::default();
        let scenery = maps::scenery(game.map_id());
        let scale = scenery.size / 100.;
        let mesh = surface(&game);
        let points = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        for &[x, y, z] in points {
            let lift = y * scale - scenery.height([x * scale, z * scale]);
            // Keep at least 2 cm clearance on both sides in scenery metres.
            assert!((1.04..1.08).contains(&lift), "fog lift {lift} at {x}, {z}");
        }
    }

    fn kind(id: &str) -> usize {
        catalog().units.iter().position(|k| k.id == id).unwrap()
    }

    fn overlay() -> Overlay {
        Overlay {
            entity: Entity::PLACEHOLDER,
            map: 0,
            mask: default(),
            pending: None,
            last: None,
            eyes: vec![],
            smoke: vec![],
            buildings: vec![],
            enabled: true,
        }
    }

    #[test]
    fn losing_the_last_observer_or_seeking_discards_pending_sight() {
        AsyncComputeTaskPool::get_or_init(bevy::tasks::TaskPool::default);
        for seek in [Some(1), Some(2)] {
            let mut overlay = overlay();
            let mut state = State {
                phase: Phase::Playing,
                units: vec![Unit {
                    hp: 10.,
                    ..default()
                }],
                ..default()
            };
            assert_eq!(overlay.refresh(&state, 0, Some(1)), Some(true));
            state.tick = REFRESH;
            state.units[0].pos[0] += 100.;
            assert_eq!(overlay.refresh(&state, 0, Some(1)), None);
            assert!(overlay.pending.is_some());
            if seek == Some(1) {
                state.units.clear();
            } else {
                state.tick = 0;
                state.units[0].pos[0] += 10000.;
            }
            assert_eq!(overlay.refresh(&state, 0, seek), Some(true));
            assert!(overlay.pending.is_none());
            let shade = &overlay.mask.raster.shade;
            assert_eq!(shade[cell([100., 0.], state.map().size)], SHADE);
            assert_eq!(
                shade.iter().all(|&alpha| alpha == SHADE),
                state.units.is_empty()
            );
        }
    }

    #[test]
    fn replay_fog_follows_normal_cadence_but_refreshes_on_every_seek() {
        let mut overlay = overlay();
        let mut state = State {
            phase: Phase::Playing,
            ..default()
        };
        assert_eq!(overlay.update(&state, 0, Some(1)), Some(true));
        state.tick = REFRESH - 1;
        assert_eq!(overlay.update(&state, 0, Some(1)), None);
        state.tick -= 1;
        assert_eq!(overlay.update(&state, 0, Some(2)), Some(true));
        state.tick = REFRESH;
        assert_eq!(overlay.update(&state, 0, Some(2)), None);
        assert_eq!(overlay.update(&state, 0, None), Some(true));
    }

    #[test]
    fn fog_blocks_over_half_the_light_outside_sight_but_keeps_open_ground_clear() {
        let state = State::default();
        let mut pixels = vec![0; SIDE * SIDE * 4];
        Mask::default().current(&state, 0, &mut pixels);
        let alpha =
            |team: usize| pixels[cell(state.map().entries[team][1], state.map().size) * 4 + 3];
        assert_eq!(alpha(0), 0);
        assert!((140..=180).contains(&alpha(1)), "unseen alpha {}", alpha(1));
    }

    #[test]
    fn deployment_is_temporary_and_only_active_allies_provide_sight() {
        let mut s = State::default();
        let point = s.map().entries[1][1];
        let index = cell(point, s.map().size) * 4 + 3;
        let mut fog = Mask::default();
        let mut pixels = vec![0; SIDE * SIDE * 4];
        fog.current(&s, 1, &mut pixels);
        assert_eq!(pixels[index], 0);
        fog.current(&s, 0, &mut pixels);
        assert_eq!(pixels[index], SHADE);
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
        fog.current(&s, 1, &mut pixels);
        assert_eq!(pixels[index], SHADE);
        s.units[2].mounted = None;
        fog.current(&s, 1, &mut pixels);
        assert_eq!(pixels[index], 0);
    }

    #[test]
    fn overhead_observers_reveal_woods_and_roofs_only_within_a_hundred_metres() {
        let mut s = State::default();
        let map = &s.map().clone();
        let mut raster = Raster::default();
        let mut intact = vec![true; map.site_count()];
        s.units.push(Unit {
            hp: 10.,
            ..default()
        });
        // Two Black Isle texel centres near Abbey with a clear approach
        // from the west. Check the samples before the soft edge filter.
        for ([x, z], wooded) in [([103, 99], true), ([101, 103], false)] {
            let target =
                [x, z].map(|i| (i as f32 + 0.5) * (map.size / SIDE as f32) - map.size * 0.5);
            let roof = map.structure_at(target);
            assert_eq!(roof.is_none(), wooded);
            assert_eq!(map.cover(target) > maps::WOODLAND_THRESHOLD, wooded);
            let mut coverage = |id, distance, landed, intact: &[bool]| {
                let u = &mut s.units[0];
                u.pos = [target[0] - distance, target[1]];
                u.kind = kind(id);
                u.landing_ticks = if landed { isle_rules::LANDING_TICKS } else { 0 };
                let eye = observers(&s, 0).next().unwrap();
                raster.sample(map, intact, &[eye], &[]);
                raster.coverage[z * SIDE + x]
            };
            for id in ["sdf_nova_aa", "sdf_command_lift", "vanguard_scout_skimmer"] {
                assert_eq!(coverage(id, 100., false, &intact), 255, "{id}");
                assert_eq!(coverage(id, 101., false, &intact), 0, "{id}");
            }
            assert_eq!(coverage("sdf_command_lift", 101., true, &intact), 255);
            if let Some(id) = roof {
                intact[id] = false;
                assert_eq!(coverage("sdf_nova_aa", 101., false, &intact), 255);
            }
        }
    }

    #[test]
    fn helicopters_see_open_ground_behind_obstructions_while_skimmers_cannot() {
        let mut s = State {
            phase: Phase::Playing,
            ..default()
        };
        let abbey = -4. * s.map().size / 100.;
        let pos = [abbey - 70., abbey];
        let ground = kind("sdf_trooper_mech");
        let skimmer = kind("vanguard_scout_skimmer");
        let air = kind("sdf_falcon_gunship_rotary");
        s.units.push(Unit {
            kind: ground,
            hp: 10.,
            pos,
            ..default()
        });
        let mut fog = Mask::default();
        let mut pixels = vec![0; SIDE * SIDE * 4];
        let width = s.map().size;
        let range = [ground, skimmer, air]
            .map(|k| catalog().units[k].sight)
            .into_iter()
            .fold(f32::INFINITY, f32::min);
        let blocked = (0..SIDE * SIDE)
            .find(|&i| {
                let p = (vec2((i % SIDE) as f32, (i / SIDE) as f32) + 0.5) * (width / SIDE as f32)
                    - width * 0.5;
                i != cell(pos, width)
                    && p.distance(pos.into()) < range
                    && !s.map().sheltered_from_above(p.into(), |_| true)
                    && !s.clear_sight(pos, p.into())
            })
            .expect("blocked ground on Black Isle");
        fog.current(&s, 0, &mut pixels);
        assert_eq!(fog.raster.coverage[blocked], 0);
        let shadow = pixels[blocked * 4 + 3];
        s.units[0].kind = skimmer;
        fog.current(&s, 0, &mut pixels);
        assert_eq!(fog.raster.coverage[blocked], 0);
        s.units[0].kind = air;
        fog.current(&s, 0, &mut pixels);
        assert!(fog.raster.coverage[blocked] > 0);
        assert!(pixels[blocked * 4 + 3] < shadow);
        assert_eq!(pixels[3], SHADE);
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
    fn vacated_ground_has_the_same_shade_as_never_seen_ground() {
        let mut s = State {
            phase: Phase::Playing,
            tick: 60,
            ..default()
        };
        let point = s.map().entries[0][1];
        let mut fog = Mask::default();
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
        fog.current(&s, 0, &mut pixels);
        assert_eq!(alpha(&pixels), 0);
        s.units.clear();
        s.tick = 120;
        fog.current(&s, 0, &mut pixels);
        assert_eq!(alpha(&pixels), SHADE);
        s.tick = 30;
        fog.current(&s, 0, &mut pixels);
        assert_eq!(alpha(&pixels), SHADE);
    }

    #[test]
    fn moving_sight_has_gradual_edges_and_includes_planes() {
        let mut s = State {
            phase: Phase::Playing,
            ..default()
        };
        let point = [-8000., 0.];
        let mut fog = Mask::default();
        let mut pixels = vec![0; SIDE * SIDE * 4];
        let index = cell(point, s.map().size);
        s.units.push(Unit {
            kind: kind("sdf_falcon_gunship_rotary"),
            pos: point,
            hp: 8.,
            ..default()
        });
        fog.current(&s, 0, &mut pixels);
        let range = catalog().units[s.units[0].kind].ground_sight().unwrap();
        let cells = ((range + 200.) * SIDE as f32 / s.map().size).ceil() as usize;
        let line = |p: &[u8]| {
            (index..index + cells)
                .map(|i| p[i * 4 + 3])
                .collect::<Vec<_>>()
        };
        let before = line(&pixels);
        assert!(before.iter().filter(|&&a| a > 0 && a < SHADE).count() >= 3);
        s.units[0].pos[0] += 15.;
        fog.current(&s, 0, &mut pixels);
        let change = before
            .into_iter()
            .zip(line(&pixels))
            .map(|(a, b)| a.abs_diff(b))
            .max()
            .unwrap();
        assert!((1..=12).contains(&change), "{change}");
        s.units[0].kind = kind("sdf_nova_aa");
        fog.current(&s, 0, &mut pixels);
        assert!(pixels.as_chunks::<4>().0.iter().any(|p| p[3] < SHADE));
    }
}

#[test]
fn a_moving_edge_blends_over_six_ticks_and_matches_a_fresh_mask_at_the_end() {
    let mut state = State {
        phase: Phase::Playing,
        ..default()
    };
    let kind = catalog()
        .units
        .iter()
        .position(|u| u.id == "sdf_falcon_gunship_rotary")
        .unwrap();
    state.units.push(Unit {
        kind,
        hp: 5.,
        pos: [-6000., 3000.],
        ..default()
    });
    let mut mask = Mask::default();
    let mut pixels = vec![0; SIDE * SIDE * 4];
    mask.current(&state, 0, &mut pixels);
    state.units[0].pos[0] += 104.;
    let mut reference = vec![0; pixels.len()];
    Mask::default().current(&state, 0, &mut reference);
    mask.paint(
        &state,
        0,
        &observers(&state, 0).collect::<Vec<_>>(),
        &mut pixels,
        false,
    );
    let index = mask
        .changes
        .iter()
        .max_by_key(|c| c.from.abs_diff(c.to))
        .unwrap()
        .alpha;
    let start = u32::from(pixels[index]);
    let end = u32::from(reference[index]);
    assert_ne!(start, end);
    // Crossing a canopy can change more shade than crossing the outer
    // sight radius. Both must interpolate evenly over the same six ticks.
    for tick in 1..=REFRESH {
        mask.advance(&mut pixels, 1.);
        let expected = (start * (REFRESH - tick) + end * tick + REFRESH / 2) / REFRESH;
        assert_eq!(u32::from(pixels[index]), expected, "tick {tick}");
    }
    assert!(mask.changes.is_empty());
    assert!(pixels == reference);
}

#[test]
fn spread_out_friendly_observers_preserve_the_same_mask_in_reverse_order() {
    let mut s = State {
        phase: Phase::Playing,
        ..default()
    };
    let kind = catalog()
        .units
        .iter()
        .position(|u| u.id == "sdf_bastion_mbt")
        .unwrap();
    let step = s.map().size / 100.;
    for i in 0..180 {
        let p = [
            ((i % 15) as f32 * 5.65 - 42.) * step,
            ((i / 15) as f32 * 6.125 - 35.5) * step,
        ];
        if let Some(pos) = s.map().nearby_ground(p) {
            s.units.push(Unit {
                kind,
                pos,
                id: i + 1,
                hp: 5.,
                ..default()
            });
        }
    }
    let mut mask = Mask::default();
    let mut pixels = vec![0; SIDE * SIDE * 4];
    let mut eyes = observers(&s, 0).collect::<Vec<_>>();
    mask.paint(&s, 0, &eyes, &mut pixels, true);
    let saved = pixels.clone();
    eyes.reverse();
    mask.paint(&s, 0, &eyes, &mut pixels, false);
    assert!(mask.changes.is_empty() && pixels == saved);
}

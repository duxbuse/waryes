//! Hold C to survey sight from a proposed position. This only reads public
//! terrain and the selected unit specification, never hidden units.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Preview {
    pub origin: Point,
    pub radius: f32,
    pub air_ring: Option<(&'static str, f32)>,
    tile_radius: f32,
    pub optics: Option<usize>,
}

pub(crate) fn air_ring(unit: &isle_rules::catalog::UnitType) -> Option<(&'static str, f32)> {
    if unit.air_sight > 0. {
        Some(("Air", unit.air_sight))
    } else if unit.ground_sight().is_none() {
        Some(("Air", unit.sight))
    } else if unit.plane_sight > 0. {
        Some(("Planes", unit.plane_sight))
    } else if let Some(radius) = unit.air_optics {
        Some(("Air optics", radius))
    } else {
        unit.helicopter_sight().map(|radius| ("Helis", radius))
    }
}

impl Game {
    fn preview(&self, keys: &ButtonInput<KeyCode>) -> Option<Preview> {
        if !self.field_open()
            || self.options
            || self.confirm
            || self.airwing
            || self.guide.is_some()
            || self.history.cursor.is_some()
            || self.state().phase == Phase::Finished
            || !keys.pressed(KeyCode::KeyC)
            || keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight])
        {
            return None;
        }
        let screen = self.cursor.filter(|&p| !hud::panel_at(self, p))?;
        let origin = self.ground(screen);
        if origin.iter().any(|&v| v.abs() > self.map().size * 0.5) {
            return None;
        }
        let selected = self
            .selected
            .first()
            .and_then(|&id| self.unit(id))
            .or_else(|| self.inspected_unit())
            .map(|u| &catalog().units[u.kind]);
        let radius = selected.map_or(2000., |u| u.ground_sight().unwrap_or(0.));
        let optics = selected.and_then(|u| RINGS.iter().position(|r| r.0 == u.optics));
        // At street zoom, spend the texture resolution on visible metres.
        let bounds = self.visible_world();
        let c = Vec2::from(origin) * self.scale();
        let extent = (bounds.max - c).max(c - bounds.min).max_element() / self.scale();
        let tile_radius = radius.min((extent / 50.).ceil() * 50.);
        Some(Preview {
            origin,
            radius,
            air_ring: selected.and_then(air_ring),
            optics,
            tile_radius,
        })
    }
}

use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    light::NotShadowCaster,
    render::render_resource::{Extent3d, PrimitiveTopology, TextureDimension, TextureFormat},
};

// The unselected preview shows all optics tiers. Selected units use their
// actual ranges from the simulation catalogue.
pub(crate) const RINGS: [(&str, f32, u32); 5] = [
    ("Poor", 1200., 0xff4949),
    ("Normal", 1500., 0xff9933),
    ("Good", 1650., 0xffdd33),
    ("Very Good", 1800., 0x99dd33),
    ("Exceptional", 2000., 0x33cc55),
];
const N: usize = 192;
const CLEAR: [u8; 4] = [64, 156, 255, 92];
const MASKED: [u8; 4] = [225, 42, 44, 95];

impl Preview {
    fn raster(self, g: &Game, buf: &mut [u8]) {
        let map = g.map();
        for (i, px) in buf.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            // A transparent gutter lets the material clamp beyond the circle.
            let d =
                (vec2((i % N) as f32, (i / N) as f32) + 0.5 - N as f32 * 0.5) / (N / 2 - 1) as f32;
            let offset = d * self.tile_radius;
            let q = (Vec2::from(self.origin) + offset).to_array();
            if d.abs().max_element() > 1. || offset.length_squared() > self.radius * self.radius {
                px.fill(0);
            } else if map.clear_sight_with(self.origin, q, |id| !g.destroyed(id)) {
                px.copy_from_slice(&CLEAR);
            } else {
                px.copy_from_slice(&MASKED);
            }
        }
    }

    // Match both the edges and the diagonals of the ground triangles. A
    // floating horizontal disk would slide across the terrain on slopes.
    fn drape(self, g: &Game) -> Mesh {
        let mut positions = Vec::new();
        let mut tex = Vec::new();
        let centre = Vec2::from(self.origin) * g.scale();
        let r = self.tile_radius * g.scale();
        let lo = ((centre - r) * 2.)
            .floor()
            .as_ivec2()
            .max(IVec2::splat(-100));
        let hi = ((centre + r) * 2.).ceil().as_ivec2().min(IVec2::splat(100));
        for y in lo.y..hi.y {
            for x in lo.x..hi.x {
                let p = vec2(x as f32, y as f32) * 0.5;
                let (a, b, c) = (p + Vec2::Y * 0.5, p + 0.5, p + Vec2::X * 0.5);
                for q in [p, a, b, p, b, c] {
                    positions.push([q.x, terrain::surface(g, q) + 0.0015, q.y]);
                    tex.push(
                        ((q - centre) * ((N / 2 - 1) as f32 / (N as f32 * r)) + 0.5).to_array(),
                    );
                }
            }
        }
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; positions.len()]);
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, tex);
        mesh
    }
}

pub(super) struct Overlay {
    entity: Entity,
    surface: Handle<Mesh>,
    texture: Handle<Image>,
    key: (usize, Preview, u128),
}

pub(super) fn survey(
    mut commands: Commands,
    mut g: ResMut<Game>,
    keys: Res<ButtonInput<KeyCode>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut cache: Local<Option<Overlay>>,
) {
    g.sight = g.preview(&keys);
    let Some(preview) = g.sight.filter(|p| p.radius > 0.) else {
        if let Some(old) = cache.take() {
            commands.entity(old.entity).despawn();
        }
        return;
    };
    let mask = (0..g.map().buildings.len()).fold(0u128, |m, i| m | ((g.destroyed(i) as u128) << i));
    let key = (g.map_id(), preview, mask);
    if let Some(data) = cache.as_mut() {
        if data.key == key {
            return;
        }
        data.key = key;
        *meshes.get_mut(&data.surface).unwrap() = preview.drape(&g);
        let mut image = images.get_mut(&data.texture).unwrap();
        preview.raster(&g, image.data.as_mut().unwrap());
        return;
    }
    let mut pixels = vec![0; N * N * 4];
    preview.raster(&g, &mut pixels);
    let texture = images.add(Image::new(
        Extent3d {
            width: N as u32,
            height: N as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::all(),
    ));
    let surface = meshes.add(preview.drape(&g));
    let paint = materials.add(StandardMaterial {
        base_color_texture: Some(texture.clone()),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        fog_enabled: false,
        cull_mode: None,
        ..default()
    });
    let entity = commands
        .spawn((
            Mesh3d(surface.clone()),
            MeshMaterial3d(paint),
            NoFrustumCulling,
            NotShadowCaster,
        ))
        .id();
    *cache = Some(Overlay {
        entity,
        surface,
        texture,
        key,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn holding_c_previews_the_cursor_with_and_without_a_selection() {
        let mut g = Game::default();
        let mut keys = ButtonInput::default();
        g.launch(Room::Practice);
        g.perform(Action::Starter);
        g.cursor = Some(g.field_rect().center());
        assert!(g.preview(&keys).is_none());
        keys.press(KeyCode::KeyC);
        let selected = g.preview(&keys).expect("C held over deployment ground");
        assert_eq!(selected.origin, g.ground(g.cursor.unwrap()));
        assert_eq!(
            selected.radius,
            catalog().units[g.unit(g.selected[0]).unwrap().kind].sight
        );
        assert!(selected.optics.is_some());
        g.selected.clear();
        g.cursor = Some(g.field_rect().center() + Vec2::X * 51.);
        let all = g.preview(&keys).unwrap();
        assert_eq!((all.optics, all.radius), (None, 2000.));
        assert_ne!(selected.origin, all.origin);
        keys.release(KeyCode::KeyC);
        assert!(g.preview(&keys).is_none());
        keys.press(KeyCode::KeyC);
        g.guide = Some(0);
        assert!(g.preview(&keys).is_none());
        g.guide = None;
        g.cursor = Some(Vec2::ZERO);
        assert!(g.preview(&keys).is_none());
    }

    #[test]
    fn inspected_contacts_use_public_optics_only_while_visible() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        let kind = catalog()
            .units
            .iter()
            .position(|u| u.id == "sdf_nova_aa")
            .unwrap();
        g.view.state.units = vec![Unit {
            id: 10,
            owner: 1,
            team: 1,
            kind,
            hp: 5.,
            ..default()
        }];
        g.cursor = Some(g.field_rect().center());
        let mut keys = ButtonInput::default();
        keys.press(KeyCode::KeyC);
        let generic = g.preview(&keys);
        g.perform(Action::Select(10));
        let view = g.preview(&keys).unwrap();
        assert_eq!(view.radius, 0.);
        assert_eq!(
            view.air_ring,
            Some(("Air", catalog().units[kind].air_sight))
        );
        g.view.connected = false;
        g.sync_selection();
        assert!(g.inspected.is_none());
        assert_eq!(g.preview(&keys), generic);
    }

    #[test]
    fn radar_adds_a_separate_plane_ring_without_expanding_ground_sight() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.perform(Action::Starter);
        let radar = catalog()
            .units
            .iter()
            .position(|u| u.plane_sight > 0.)
            .unwrap();
        let id = g.selected[0];
        g.sim
            .as_mut()
            .unwrap()
            .units
            .iter_mut()
            .find(|u| u.id == id)
            .unwrap()
            .kind = radar;
        g.sync();
        g.cursor = Some(g.field_rect().center());
        let mut keys = ButtonInput::default();
        keys.press(KeyCode::KeyC);
        let preview = g.preview(&keys).unwrap();
        assert_eq!(preview.radius, catalog().units[radar].sight);
        assert_eq!(
            preview.air_ring,
            Some(("Planes", catalog().units[radar].plane_sight))
        );
        assert!(preview.air_ring.unwrap().1 > preview.radius);
    }

    #[test]
    fn air_rings_distinguish_fighters_guided_aa_and_ordinary_helicopters() {
        let by_id = |id| catalog().units.iter().find(|u| u.id == id).unwrap();
        let fighter = by_id("sdf_nova_aa");
        assert_eq!(air_ring(fighter), Some(("Air", fighter.air_sight)));
        assert!(fighter.air_sight > fighter.sight);
        assert_eq!(
            air_ring(by_id("sdf_falcon_aa")),
            Some(("Air optics", 2000.))
        );
        assert_eq!(
            air_ring(by_id("vanguard_skyguard")),
            Some(("Air optics", 2000.))
        );
        assert_eq!(air_ring(by_id("vanguard_raven_hunter")), None);
        assert_eq!(air_ring(by_id("sdf_manpads")), Some(("Helis", 2100.)));
    }

    #[test]
    fn a_destroyed_landmark_loses_its_shadow_in_the_cursor_preview() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        let [x, z] = g.atlas_position(-4., -4.);
        let tile = Preview {
            origin: [x - 70., z],
            radius: 2000.,
            air_ring: None,
            tile_radius: 190.,
            optics: None,
        };
        let mut pixels = vec![0; N * N * 4];
        let point = 4 * ((N / 2) * N + N / 2 + 75);
        tile.raster(&g, &mut pixels);
        assert_eq!(pixels[0..4], [0; 4]);
        assert_eq!(&pixels[point..point + 4], &MASKED);
        let landmark = g.map().structure_at([x, z]).unwrap();
        g.sim.as_mut().unwrap().buildings[landmark] = 0.;
        g.sync();
        tile.raster(&g, &mut pixels);
        assert_eq!(&pixels[point..point + 4], &CLEAR);
    }
}

#[test]
fn sight_legend_leaves_objective_and_commander_clickable() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    g.guidance_dismissed = true;
    g.selected.clear();
    let pos = g.map().zones[5].pos;
    g.zoom = g.zoom_for_width(1500.);
    g.focus_point(pos);
    let corner = g.field_rect().min + vec2(8., 8.);
    let legend = Rect::from_corners(corner, corner + vec2(182., 166.));
    let delta = g.project(pos) - legend.center();
    g.focus += delta * vec2(1., 1.25) * g.span() / g.size.x;
    assert!(legend.contains(g.project(pos)));
    g.cursor = Some(g.field_rect().center());
    let mut keys = ButtonInput::default();
    keys.press(KeyCode::KeyC);
    g.sight = g.preview(&keys);
    g.view.state.units = vec![Unit {
        id: 1,
        hp: 8.,
        pos,
        kind: catalog()
            .units
            .iter()
            .position(|k| k.id == "sdf_command_squad")
            .unwrap(),
        ..default()
    }];
    let items = hud::layout(&g);
    assert!(items.iter().any(|i| i.rect == legend));
    for action in [Action::Target(pos), Action::Select(1)] {
        let button = items.iter().find(|i| i.action == Some(action)).unwrap();
        assert_eq!(button.rect.intersect(legend).area(), 0.);
        assert!(hud::hit(&g, button.rect.center()) == Some(action));
    }
    g.diagnostics = Some("Frame timings".into());
    let items = hud::layout(&g);
    let area = |size| items.iter().find(|i| i.rect.size() == size).unwrap().rect;
    let legend = area(legend.size());
    let timings = area(vec2(500., 54.));
    assert_eq!(legend.intersect(timings).area(), 0.);
    for action in [Action::Target(pos), Action::Select(1)] {
        let button = items.iter().find(|i| i.action == Some(action)).unwrap();
        assert_eq!(button.rect.intersect(legend).area(), 0.);
        assert_eq!(button.rect.intersect(timings).area(), 0.);
        assert!(hud::hit(&g, button.rect.center()) == Some(action));
    }
}

#[test]
fn selecting_a_plane_shows_only_its_air_ring() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Starter);
    let id = g.selected[0];
    let mut keys = ButtonInput::default();
    keys.press(KeyCode::KeyC);
    for (kind, unit) in catalog()
        .units
        .iter()
        .enumerate()
        .filter(|(_, k)| k.category == "AIR")
    {
        g.view
            .state
            .units
            .iter_mut()
            .find(|u| u.id == id)
            .unwrap()
            .kind = kind;
        g.cursor = Some(g.field_rect().center());
        let preview = g.preview(&keys).unwrap();
        assert_eq!(preview.radius, 0.);
        assert_eq!(
            preview.air_ring,
            Some(("Air", unit.air_sight.max(unit.sight)))
        );
    }
}

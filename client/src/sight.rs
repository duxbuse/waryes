//! Hold C to survey sight from a proposed position. This only reads public
//! terrain and the selected unit specification, never hidden units.
use super::*;
use std::f32::consts::TAU;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Preview {
    pub origin: Point,
    pub vantage: Vantage,
    pub radius: f32,
    pub air_ring: Option<(&'static str, f32)>,
    tile_radius: f32,
    rays: usize,
    pub optics: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Vantage {
    Ground,
    Woodland,
    Garrison,
    Skimmer,
    Airborne,
}

impl Vantage {
    pub fn label(self) -> &'static str {
        match self {
            Self::Ground => "Ground",
            Self::Woodland => "Woodland",
            Self::Garrison => "Garrison",
            Self::Skimmer => "Skimmer",
            Self::Airborne => "Airborne",
        }
    }

    pub fn overhead_limit(self) -> bool {
        matches!(self, Self::Skimmer | Self::Airborne)
    }
}

pub(crate) fn air_ring(unit: &isle_rules::catalog::UnitType) -> Option<(&'static str, f32)> {
    if unit.air_sight > 0. {
        Some(("Air", unit.air_sight))
    } else if unit.category == "AIR" {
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
            || !self.held(Hotkey::Sight, keys)
        {
            return None;
        }
        let screen = self.cursor.filter(|&p| !hud::panel_at(self, p))?;
        let point = self.ground(screen);
        let observer = self
            .selected
            .first()
            .and_then(|&id| self.unit(id))
            .or_else(|| self.inspected_unit());
        let (origin, vantage) = match observer.map_or(maps::Lookout::Ground, Unit::lookout) {
            maps::Lookout::Airborne => (point, Vantage::Airborne),
            maps::Lookout::Skimmer => (point, Vantage::Skimmer),
            maps::Lookout::Ground => {
                if let Some(site) = self
                    .building_target(point)
                    .and_then(|id| self.state().building(id))
                {
                    (site.pos, Vantage::Garrison)
                } else if self.map().cover(point) > maps::WOODLAND_THRESHOLD {
                    (point, Vantage::Woodland)
                } else {
                    (point, Vantage::Ground)
                }
            }
        };
        if origin.iter().any(|&v| v.abs() > self.map().size * 0.5) {
            return None;
        }
        let selected = observer.map(|u| &catalog().units[u.kind]);
        let radius = selected.map_or_else(
            || {
                catalog()
                    .optics_tiers
                    .iter()
                    .map(|tier| tier.1)
                    .fold(0., f32::max)
            },
            |u| u.ground_sight().unwrap_or(0.),
        );
        let optics =
            selected.and_then(|u| catalog().optics_tiers.iter().position(|r| r.0 == u.optics));
        // Limit the survey to a disc covering the visible part of the map.
        let bounds = self.visible_world();
        let c = Vec2::from(origin) * self.scale();
        let extent = (bounds.max - c).max(c - bounds.min).length() / self.scale();
        let tile_radius = radius.min((extent / 25.).ceil() * 25.);
        // Aim for roughly one bearing per pixel on the outer arc. Bucket
        // the texture size to avoid reallocating as the pointer moves.
        let pixels = tile_radius / self.metres_per_pixel();
        let rays = ((4. * pixels) as usize)
            .next_power_of_two()
            .clamp(512, MAX_RAYS);
        Some(Preview {
            origin,
            rays,
            vantage,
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
    image::{ImageAddressMode, ImageSampler, ImageSamplerDescriptor},
    light::NotShadowCaster,
    mesh::Indices,
    render::render_resource::{Extent3d, PrimitiveTopology, TextureDimension, TextureFormat},
    tasks::{ComputeTaskPool, ParallelSliceMut},
};

// Only colours belong to the renderer. Tier names and values come from the catalogue.
const OPTICS_COLORS: &[u32] = &[0xff4949, 0xff9933, 0xffdd33, 0x99dd33, 0x33cc55];
const STEALTH_COLORS: &[u32] = &[0x66ccff, 0x33cc55, 0x99dd33, 0xffdd33, 0xff9933, 0xff4949];

const MAX_RAYS: usize = 4096;
const DEPTH: usize = 512;
const CLEAR: [u8; 4] = [64, 156, 255, 92];
const PARTIAL: [u8; 4] = [74, 238, 187, 128];
pub(super) const PARTIAL_TINT: u32 = u32::from_be_bytes(PARTIAL) >> 8;
const MASKED: [u8; 4] = [225, 42, 44, 95];

impl Preview {
    pub fn rings(self) -> impl Iterator<Item = (&'static str, f32, u32)> {
        let data = catalog();
        let (tiers, colors) = if self.optics.is_some() {
            (&data.stealth_tiers, STEALTH_COLORS)
        } else {
            (&data.optics_tiers, OPTICS_COLORS)
        };
        tiers.iter().enumerate().map(move |(i, (name, value))| {
            let radius = if self.optics.is_some() {
                isle_rules::catalog::sight_after_stealth(self.radius, *value, 1.).round()
            } else {
                *value
            };
            (name.as_str(), radius, colors[i.min(colors.len() - 1)])
        })
    }

    fn texture_size(self) -> Extent3d {
        Extent3d {
            width: DEPTH as u32,
            height: self.rays as u32,
            depth_or_array_layers: 1,
        }
    }

    fn air_tint(self, sight: maps::AirSight, distance: f32) -> [u8; 4] {
        match sight {
            maps::AirSight::Clear => CLEAR,
            maps::AirSight::Partial if distance <= self.radius * maps::TREE_SIGHT_FACTOR => PARTIAL,
            maps::AirSight::Partial | maps::AirSight::Blocked => MASKED,
        }
    }

    // Each row of the texture follows a bearing all the way from the observer
    // to the rim. A gap between roofs stays on that bearing at every zoom.
    fn raster(self, g: &Game, buf: &mut [u8]) {
        let mut pixels = buf.as_chunks_mut::<4>().0;
        let map = g.map();
        let origin = Vec2::from(self.origin);
        let intact = |id| !g.destroyed(id);
        let exempt =
            (DEPTH as f32 * maps::OVERHEAD_COVER_RANGE / self.tile_radius).round() as usize;
        let pool = ComputeTaskPool::get_or_init(bevy::tasks::TaskPool::default);
        const BATCH: usize = 64;
        pixels.par_chunk_map_mut(pool, BATCH * DEPTH, |batch, rows| {
            for (i, row) in rows.as_chunks_mut::<DEPTH>().0.iter_mut().enumerate() {
                let angle = (batch * BATCH + i) as f32 + 0.5;
                let ray = Vec2::from_angle(angle * TAU / self.rays as f32) * self.tile_radius;
                let target =
                    |i: usize| (origin + ray * ((i as f32 + 0.5) / DEPTH as f32)).to_array();
                // A short shadow behind a roof or tree can fall between terrain
                // samples, even inside the close-range cover exception.
                if self.vantage == Vantage::Airborne {
                    for (i, px) in row.iter_mut().enumerate() {
                        let sight = map.air_sight(self.origin, target(i), intact);
                        let distance = self.tile_radius * ((i as f32 + 0.5) / DEPTH as f32);
                        *px = if isle_rules::smoke_blocks(&g.state().smoke, self.origin, target(i))
                        {
                            MASKED
                        } else {
                            self.air_tint(sight, distance)
                        };
                    }
                    continue;
                }
                self.trace(row, |t| {
                    let pos = (origin + ray * t).into();
                    !isle_rules::smoke_blocks(&g.state().smoke, self.origin, pos)
                        && map.clear_sight_with(self.origin, pos, intact)
                });
                // Skimmers need both an ordinary ground lane and, beyond
                // close range, an exposed target.
                if self.vantage == Vantage::Skimmer {
                    for (i, px) in row.iter_mut().enumerate().skip(exempt) {
                        if *px == CLEAR && map.sheltered_from_above(target(i), intact) {
                            *px = MASKED;
                        }
                    }
                }
            }
        });
    }

    // A ridge can hide a valley while higher ground further away is visible
    // again. Check along the whole bearing, refining each change down to one
    // texel. The host still decides visibility, including the target's roof.
    fn trace(self, row: &mut [[u8; 4]], visible: impl Fn(f32) -> bool) {
        let length = row.len() as f32;
        let sample = |i: usize| visible((i as f32 + 0.5) / length);
        let stride = (row.len() as f32 * 75. / self.tile_radius).max(1.) as usize;
        let mut clear = true;
        let mut begin = 0;
        while begin < row.len() {
            let end = (begin + stride).min(row.len());
            let next = sample(end - 1);
            let mut low = begin;
            let mut high = end - 1;
            if clear != next {
                while low < high {
                    let mid = (low + high) / 2;
                    if sample(mid) == clear {
                        low = mid + 1;
                    } else {
                        high = mid;
                    }
                }
                row[begin..low].fill(if clear { CLEAR } else { MASKED });
            }
            row[low..end].fill(if next { CLEAR } else { MASKED });
            clear = next;
            begin = end;
        }
    }

    // Wrap the angle once around the observer and drape each ring on the
    // actual terrain. Duplicate the seam vertices with v=0 and v=1 so that
    // the final strip doesn't interpolate backwards across the whole image.
    fn drape(self, g: &Game) -> Mesh {
        const SIDES: usize = 256;
        const RINGS: usize = 64;
        let n = (SIDES + 1) * (RINGS + 1);
        let mut positions = Vec::with_capacity(n);
        let mut uv = Vec::with_capacity(n);
        let mut indices = Vec::with_capacity(SIDES * RINGS * 6);
        let centre = Vec2::from(self.origin) * g.scale();
        let radius = self.tile_radius * g.scale();
        for side in 0..=SIDES {
            let direction = Vec2::from_angle((side % SIDES) as f32 * TAU / SIDES as f32);
            let edge = (Vec2::splat(50.) - centre * direction.signum()) / direction.abs();
            let limit = edge.min_element().min(radius);
            for ring in 0..=RINGS {
                let distance = (radius * ring as f32 / RINGS as f32).min(limit);
                let q = centre + direction * distance;
                positions.push([q.x, terrain::surface(g, q) + 0.0015, q.y]);
                uv.push([distance / radius, side as f32 / SIDES as f32]);
                if side > 0 && ring > 0 {
                    let i = positions.len() as u32 - 1;
                    let j = i - (RINGS as u32 + 1);
                    indices.extend([j - 1, j, i, j - 1, i, i - 1]);
                }
            }
        }
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all())
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0., 1., 0.]; n])
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
            .with_inserted_indices(Indices::U32(indices))
    }
}

pub(super) struct Overlay {
    entity: Entity,
    surface: Handle<Mesh>,
    texture: Handle<Image>,
    key: (usize, Preview, usize),
    smoke: Vec<isle_rules::SmokeScreen>,
    yaw: f32,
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
    // Raise the tint along the camera axis to stay visible over trees and
    // roofs. The orthographic projection keeps every sample on its ground pixel.
    let transform = || Transform::from_translation(Quat::from_rotation_y(g.yaw) * field::OVERLAY);
    let mask = g.state().buildings.iter().filter(|&&hp| hp <= 0.).count();
    let key = (g.map_id(), preview, mask);
    if let Some(data) = cache.as_mut() {
        if data.yaw != g.yaw {
            commands.entity(data.entity).insert(transform());
            data.yaw = g.yaw;
        }
        if data.key == key && data.smoke == g.state().smoke {
            return;
        }
        data.key = key;
        data.smoke.clone_from(&g.state().smoke);
        *meshes.get_mut(&data.surface).unwrap() = preview.drape(&g);
        let mut image = images.get_mut(&data.texture).unwrap();
        if image.height() != preview.rays as u32 {
            image.resize(preview.texture_size());
        }
        preview.raster(&g, image.data.as_mut().unwrap());
        return;
    }
    let mut pixels = vec![0; preview.rays * DEPTH * 4];
    preview.raster(&g, &mut pixels);
    let mut image = Image::new(
        preview.texture_size(),
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::all(),
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_v: ImageAddressMode::Repeat,
        ..ImageSamplerDescriptor::linear()
    });
    let texture = images.add(image);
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
            transform(),
            MeshMaterial3d(paint),
            NoFrustumCulling,
            NotShadowCaster,
        ))
        .id();
    *cache = Some(Overlay {
        entity,
        surface,
        texture,
        yaw: g.yaw,
        smoke: g.state().smoke.clone(),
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
        assert_eq!(all.optics, None);
        let data = catalog();
        assert_eq!(all.rings().count(), data.optics_tiers.len());
        for ((label, radius, _), (name, range)) in all.rings().zip(&data.optics_tiers) {
            assert_eq!(label, name);
            assert_eq!(radius, *range);
            assert!(radius <= all.radius);
        }
        assert_eq!(selected.rings().count(), data.stealth_tiers.len());
        for ((label, radius, _), (name, stealth)) in selected.rings().zip(&data.stealth_tiers) {
            assert_eq!(label, name);
            assert_eq!(radius, (selected.radius * (1. - stealth)).round());
        }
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
        assert_eq!(view.radius, 1000.);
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
    fn the_survey_spends_more_bearings_on_a_closeup_than_on_a_small_disc() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        let mut keys = ButtonInput::default();
        keys.press(KeyCode::KeyC);
        g.cursor = Some(g.field_rect().center());
        let mut rays = vec![];
        for width in [520., 4500., 20000.] {
            g.zoom = g.zoom_for_width(width);
            g.focus_point([-4070., 220.]);
            let preview = g.preview(&keys).unwrap();
            rays.push(preview.rays);
        }
        assert!(rays.windows(2).all(|w| w[0] > w[1]), "{rays:?}");
    }

    #[test]
    fn narrow_sight_lanes_stay_continuous_out_of_a_garrison() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        let origin = g.atlas_position(-4., -4.);
        let tile = Preview {
            origin,
            vantage: Vantage::Garrison,
            radius: 1650.,
            air_ring: None,
            tile_radius: 350.,
            rays: MAX_RAYS,
            optics: Some(2),
        };
        let mut pixels = vec![0; tile.rays * DEPTH * 4];
        tile.raster(&g, &mut pixels);
        let mut lanes = 0;
        // Sample the centre of each lane that is open for at least a
        // quarter of a degree on either side, including gaps between houses.
        for degree in 0..360 {
            let dir = |offset: f32| Vec2::from_angle((degree as f32 + offset).to_radians());
            let at = |angle: f32, r: f32| (Vec2::from(origin) + dir(angle) * r).to_array();
            if ![-0.25, 0., 0.25]
                .into_iter()
                .all(|angle| g.state().clear_sight(origin, at(angle, 245.)))
            {
                continue;
            }
            lanes += 1;
            for metre in (5..245).step_by(2) {
                let r = metre as f32;
                if !g.state().clear_sight(origin, at(0., r)) {
                    continue;
                }
                let i = 4
                    * (degree * tile.rays / 360 * DEPTH
                        + (r / tile.tile_radius * DEPTH as f32) as usize);
                assert_eq!(&pixels[i..i + 4], &CLEAR, "gap at {degree} degrees, {r} m");
            }
        }
        assert!(lanes > 0);
    }

    #[test]
    fn treeline_preview_and_legend_agree_with_both_sides_of_an_ambush() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.zoom = g.zoom_for_width(144.);
        g.focus_point([-3540., 812.]);
        let mut keys = ButtonInput::default();
        keys.press(KeyCode::KeyC);
        for (x, heading, tint, label) in [
            (-3576., 0, CLEAR, "Third tree blocks sight"),
            (-3504., 1, MASKED, "Second tree blocks sight"),
        ] {
            g.cursor = Some(g.project([x, 812.]));
            g.sight = g.preview(&keys);
            let tile = g.sight.unwrap();
            let mut pixels = vec![0; tile.rays * DEPTH * 4];
            tile.raster(&g, &mut pixels);
            let i = 4
                * (heading * tile.rays / 2 * DEPTH
                    + (72. * DEPTH as f32 / tile.tile_radius) as usize);
            assert_eq!(&pixels[i..i + 4], &tint);
            assert!(
                hud::layout(&g).iter().any(|i| i.caption() == label),
                "{label}"
            );
        }
    }

    #[test]
    fn a_destroyed_landmark_loses_its_shadow_in_the_cursor_preview() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        let [x, z] = g.atlas_position(-4., -4.);
        let tile = Preview {
            origin: [x - 31., z],
            vantage: Vantage::Ground,
            radius: 2000.,
            air_ring: None,
            tile_radius: 84.,
            rays: MAX_RAYS,
            optics: None,
        };
        let mut pixels = vec![0; tile.rays * DEPTH * 4];
        let point = 4 * (DEPTH * 4 / 5);
        tile.raster(&g, &mut pixels);
        assert_eq!(pixels[0..4], CLEAR);
        assert_eq!(&pixels[point..point + 4], &MASKED);
        let landmark = g.map().structure_at([x, z]).unwrap();
        g.sim.as_mut().unwrap().buildings[landmark] = 0.;
        g.sync();
        tile.raster(&g, &mut pixels);
        assert_eq!(&pixels[point..point + 4], &CLEAR);
    }

    #[test]
    fn one_tree_reduces_the_airborne_sight_radius_independently_of_zoom() {
        use maps::AirSight::{Blocked, Clear, Partial};

        for tile_radius in [700., 1000.] {
            let tile = Preview {
                origin: [0., 0.],
                vantage: Vantage::Airborne,
                radius: 1000.,
                air_ring: None,
                tile_radius,
                rays: 512,
                optics: Some(2),
            };
            assert_eq!(tile.air_tint(Clear, 660.), CLEAR);
            assert_eq!(tile.air_tint(Partial, 650.), PARTIAL);
            assert_eq!(tile.air_tint(Partial, 651.), MASKED);
            assert_eq!(tile.air_tint(Blocked, 5.), MASKED);
            assert_ne!(PARTIAL, CLEAR);
            assert_ne!(PARTIAL, MASKED);
        }
    }

    #[test]
    fn airborne_survey_hides_a_short_strip_beyond_the_far_wall() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        let ([x, z], [width, _], _) = g.map().roof(0).unwrap();
        let tile = Preview {
            origin: [x + 255., z],
            vantage: Vantage::Airborne,
            radius: 1000.,
            air_ring: None,
            tile_radius: 320.,
            rays: 1024,
            optics: Some(2),
        };
        // Look west past the house from outside and inside the 100 m limit.
        let sample = |tile: Preview, distance: f32| {
            let column = (distance * DEPTH as f32 / tile.tile_radius) as usize;
            (tile.rays / 2) * DEPTH + column
        };
        let mut pixels = vec![0; tile.rays * DEPTH * 4];
        let close = Preview {
            origin: [x + 50., z],
            tile_radius: 100.,
            ..tile
        };
        close.raster(&g, &mut pixels);
        assert_eq!(pixels.as_chunks::<4>().0[sample(close, 50.)], CLEAR);
        assert_eq!(
            pixels.as_chunks::<4>().0[sample(close, 50. + width * 0.5 + 2.)],
            MASKED
        );
        let behind = |metres: f32| sample(tile, 255. + width * 0.5 + metres);
        tile.raster(&g, &mut pixels);
        assert_eq!(pixels.as_chunks::<4>().0[behind(2.)], MASKED);
        assert_eq!(pixels.as_chunks::<4>().0[behind(28.)], CLEAR);
        g.sim.as_mut().unwrap().buildings[0] = 0.;
        g.sync();
        tile.raster(&g, &mut pixels);
        assert_eq!(pixels.as_chunks::<4>().0[behind(2.)], CLEAR);
    }

    #[test]
    fn overhead_survey_masks_a_narrow_roof_but_reveals_the_far_side() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        // A small roof between two 75 m ground-ray samples.
        let map = g.map();
        let (id, [x, z]) = (0..map.site_count())
            .find_map(|id| {
                let ([x, z], [w, _], _) = map.roof(id)?;
                (w < 20.
                    && map.structure_at([x, z]) == Some(id)
                    && map.structure_at([x + 20., z]).is_none()
                    && map.cover([x, z]).max(map.cover([x + 20., z])) <= maps::WOODLAND_THRESHOLD)
                    .then_some((id, [x, z]))
            })
            .unwrap();
        let tile = Preview {
            origin: [x - 120., z],
            vantage: Vantage::Airborne,
            radius: 1000.,
            air_ring: None,
            tile_radius: 256.,
            rays: 512,
            optics: Some(2),
        };
        let mut pixels = vec![0; tile.rays * DEPTH * 4];
        let east = |buf: &[u8], distance: usize| {
            let i = distance * 2 * 4;
            <[u8; 4]>::try_from(&buf[i..i + 4]).unwrap()
        };
        tile.raster(&g, &mut pixels);
        assert_eq!(east(&pixels, 120), MASKED);
        assert_eq!(east(&pixels, 140), CLEAR);
        g.sim.as_mut().unwrap().buildings[id] = 0.;
        g.sync();
        tile.raster(&g, &mut pixels);
        assert_eq!(east(&pixels, 120), CLEAR);
    }

    #[test]
    fn a_clear_lane_into_woods_stops_at_100_m_only_for_overhead_observers() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        let map = g.map();
        let into_woods = Vec2::from_angle(0.5 * TAU / 512.);
        let origin = vec2(-3701., 812.);
        for (vantage, lookout) in [
            (Vantage::Skimmer, maps::Lookout::Skimmer),
            (Vantage::Airborne, maps::Lookout::Airborne),
        ] {
            let tile = Preview {
                origin: origin.into(),
                vantage,
                radius: 1200.,
                air_ring: None,
                tile_radius: 256.,
                rays: 512,
                optics: Some(0),
            };
            let mut pixels = vec![0; tile.rays * DEPTH * 4];
            tile.raster(&g, &mut pixels);
            for (i, radius) in [(199, 99.75), (200, 100.25)] {
                let target = (origin + into_woods * radius).into();
                assert!(map.cover(target) > maps::WOODLAND_THRESHOLD);
                assert!(map.clear_sight(tile.origin, target));
                let visible =
                    map.ground_visible_from(lookout, tile.origin, target, tile.radius, |_| true);
                assert_eq!(visible, radius <= 100.);
                assert_eq!(
                    &pixels[i * 4..i * 4 + 4],
                    if visible { &CLEAR } else { &MASKED }
                );
            }
        }
    }

    #[test]
    fn flying_observers_and_skimmers_show_the_ground_limit_without_snapping_to_roofs() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.perform(Action::Starter);
        let id = g.selected[0];
        let mut keys = ButtonInput::default();
        keys.press(KeyCode::KeyC);
        let (pos, size, _) = g.map().roof(g.map().buildings.len()).unwrap();
        g.zoom = g.zoom_for_width(360.);
        g.focus_point(pos);
        let cursor = g.project([pos[0] + size[0] * 0.2, pos[1]]);
        g.cursor = Some(cursor);
        for (kind, label) in [
            ("sdf_nova_aa", "Airborne"),
            ("vanguard_scout_skimmer", "Skimmer"),
            ("support_heli", "Airborne"),
        ] {
            let u = g.view.state.units.iter_mut().find(|u| u.id == id).unwrap();
            u.kind = catalog().units.iter().position(|k| k.id == kind).unwrap();
            g.sight = g.preview(&keys);
            let preview = g.sight.unwrap();
            assert_eq!(preview.origin, g.ground(cursor));
            assert_eq!(preview.vantage.label(), label);
            assert_eq!(preview.rings().count(), 6);
            let legend = hud::layout(&g);
            assert_eq!(
                legend
                    .iter()
                    .any(|i| i.caption().contains("One tree · 65% range")),
                label == "Airborne"
            );
            for text in [
                "GROUND LINE OF SIGHT",
                "Woods & roofs · 100 m",
                "Looking up",
            ] {
                assert!(legend.iter().any(|i| i.caption().contains(text)), "{text}");
            }
        }
        let heli = g.view.state.units.iter_mut().find(|u| u.id == id).unwrap();
        heli.landing_ticks = isle_rules::LANDING_TICKS;
        g.sight = g.preview(&keys);
        assert_eq!(g.sight.unwrap().vantage, Vantage::Garrison);
        assert!(
            !hud::layout(&g)
                .iter()
                .any(|i| i.caption().contains("Woods & roofs"))
        );
    }
}

#[test]
fn sight_legend_leaves_objective_and_commander_clickable() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    g.selected.clear();
    let pos = g.map().zones[5].pos;
    g.zoom = g.zoom_for_width(1500.);
    g.focus_point(pos);
    let corner = g.map_viewport().min + vec2(8., 8.);
    let legend = Rect::from_corners(corner, corner + vec2(208., 229.));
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
fn selecting_a_plane_shows_air_and_ground_vision() {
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
        assert_eq!(preview.radius, 1000.);
        assert_eq!(preview.vantage, Vantage::Airborne);
        assert_eq!(
            preview.air_ring,
            Some(("Air", unit.air_sight.max(unit.sight)))
        );
    }
}

#[test]
fn selected_sight_snaps_to_a_secondary_roof_and_displays_stealth_ranges() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Starter);
    let (pos, size, _) = g.map().roof(g.map().buildings.len()).unwrap();
    g.zoom = g.zoom_for_width(360.);
    g.focus_point(pos);
    g.cursor = Some(g.project([pos[0] + size[0] * 0.2, pos[1]]));
    let mut keys = ButtonInput::default();
    keys.press(KeyCode::KeyC);
    let p = g.preview(&keys).unwrap();
    assert_eq!(p.origin, pos);
    g.sight = Some(p);
    let legend = hud::layout(&g);
    assert!(legend.iter().any(|i| i.caption().contains("LINE OF SIGHT")));
    assert!(legend.iter().any(|i| i.caption().contains("Garrison")));
    let rings: Vec<_> = p.rings().collect();
    assert_eq!(rings.len(), 6);
    assert_eq!(rings[0].1, p.radius);
    assert!(rings.windows(2).all(|r| r[0].1 > r[1].1));
}

//! Armoury turntable. Fit the entire revolution once, including turrets,
//! barrels and rotors, so a rotating chassis never changes apparent scale.
mod volume;
use super::*;
use models::Kind;
use volume::Atlas;

const ELEVATION: f32 = 0.463648;
const PERIOD: f32 = 22.;

fn yaw(elapsed: f32) -> f32 {
    -0.38 - std::f32::consts::TAU * (elapsed % PERIOD) / PERIOD
}

struct Display {
    parked: muster::Model,
    mesh_space: Transform,
    backdrop: usize,
    size: Vec2,
    studio_scale: f32,
}

pub(super) fn positions(mesh: &Mesh) -> impl Iterator<Item = Vec3> + '_ {
    mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap()
        .iter()
        .copied()
        .map(Vec3::from)
}

impl Display {
    fn fit(
        mut mesh: Mesh,
        store: &mut impl FnMut(Mesh) -> usize,
        atlas: &mut Atlas,
        kind: Kind,
    ) -> Self {
        let mut lo = Vec3::splat(f32::INFINITY);
        let mut hi = Vec3::splat(f32::NEG_INFINITY);
        for p in positions(&mesh) {
            lo = lo.min(p);
            hi = hi.max(p);
        }
        let mut pivot = (lo + hi) * 0.5;
        let (sin, cos) = ELEVATION.sin_cos();
        let mut left = 0_f32;
        let mut bottom = f32::INFINITY;
        let mut top = f32::NEG_INFINITY;
        for p in positions(&mesh) {
            let radius = (p - pivot).xz().length();
            left = left.max(radius);
            bottom = bottom.min(cos * p.y - sin * radius);
            top = top.max(cos * p.y + sin * radius);
        }
        pivot.y = (top + bottom) * 0.5 / cos;
        // Keep the model and its shadow volume in the same local space.
        // The border leaves room for soft shadow samples at the silhouette.
        let span = (hi - pivot).max(pivot - lo).max_element() * 2.28;
        let size = vec2(2. * left, top - bottom) / span;
        occlusion::shade(&mut mesh);
        let mesh_space =
            Transform::from_translation(-pivot / span).with_scale(Vec3::splat(span.recip()));
        mesh.transform_by(mesh_space);
        // Match the Cycles portrait (camera at 5, -7, 4.3). Fit in light
        // space only once, independently of the rotating UI bounds.
        let reference = Quat::from_rotation_x(ELEVATION) * Quat::from_rotation_y(-5_f32.atan2(7.));
        let mut frame = Rect::EMPTY;
        for p in positions(&mesh) {
            frame = frame.union_point((reference * p).xy());
        }
        let studio_scale = 5.22 / frame.width().max(frame.height() / 0.78);
        let layer = atlas.insert(&mesh);
        let Some(bevy::mesh::VertexAttributeValues::Float32x2(data)) =
            mesh.attribute_mut(Mesh::ATTRIBUTE_UV_1)
        else {
            unreachable!("gallery models carry surface finishes")
        };
        for coating in data {
            coating[0] += 8. * (layer + 1) as f32;
        }
        let mut panel = Mesh::from(Rectangle::default());
        let airborne = matches!(kind, Kind::Jet | Kind::Lift | Kind::Scout);
        let height = (pivot.y - lo.y) / span + if airborne { 0.53 / studio_scale } else { 0. };
        let fit = [size.x, size.y, cos * height, sin];
        panel.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![fit; panel.count_vertices()]);
        panel.insert_attribute(
            Mesh::ATTRIBUTE_UV_1,
            vec![[5., layer as f32]; panel.count_vertices()],
        );
        Self {
            parked: muster::Model::bake(mesh, kind, span, store),
            mesh_space,
            backdrop: store(panel),
            size,
            studio_scale,
        }
    }

    // Share one tag between the floor and the model. Upper 12 bits store
    // the fixed scale in 1/256 units. Lower 20 bits store a fraction of a turn.
    fn tag(&self, elapsed: f32) -> u32 {
        let scale = (self.studio_scale * 256.).round() as u32;
        let turn = (yaw(elapsed) / std::f32::consts::TAU).rem_euclid(1.);
        (scale << 20) | ((turn * 1048576.).round() as u32 & 0xfffff)
    }

    fn pose(&self, area: Vec2, elapsed: f32) -> Transform {
        let yaw = yaw(elapsed);
        let rotation = Quat::from_rotation_x(ELEVATION) * Quat::from_rotation_y(yaw);
        let scale = (area / self.size).min_element() * 0.91;
        Transform::from_rotation(rotation).with_scale(Vec3::splat(scale))
    }
}

pub(super) struct Gallery {
    displays: HashMap<(usize, usize, u32), Display>,
    march: muster::march::March,
}

fn key(id: usize, faction: usize) -> (usize, usize, u32) {
    let unit = &catalog().units[id];
    let count = if models::classify(unit).squad() {
        models::troop_count(unit)
    } else {
        1
    };
    (faction, id, count)
}

pub(super) fn miniature(faction: usize, data: &isle_rules::catalog::UnitType) -> Mesh {
    if models::classify(data).squad() {
        infantry::preview(faction, data)
    } else {
        models::showroom(faction, data)
    }
}

impl Gallery {
    pub(super) fn new(mut store: impl FnMut(Mesh) -> usize) -> (Self, Image) {
        let mut atlas = Atlas::default();
        let mut displays = HashMap::new();
        let mut march = muster::march::March::default();
        // Bake only liveries that can occur. Neutral support and any shared
        // transports are registered in each division that offers them.
        let mut liveries = vec![[false; 2]; catalog().units.len()];
        for division in &catalog().divisions {
            let faction = usize::from(division.faction != "sdf");
            for entry in &division.roster {
                liveries[entry.unit][faction] = true;
                for &id in &entry.transports {
                    liveries[id][faction] = true;
                }
            }
        }
        for (id, mut enabled) in liveries.into_iter().enumerate() {
            if !enabled.contains(&true) {
                enabled[usize::from(catalog().units[id].id.starts_with("vanguard_"))] = true;
            }
            for (faction, show) in enabled.into_iter().enumerate() {
                if !show {
                    continue;
                }
                let key = key(id, faction);
                displays.entry(key).or_insert_with(|| {
                    let data = &catalog().units[id];
                    let mesh = miniature(faction, data);
                    let kind = if data.category == "RAIL" {
                        Kind::Support
                    } else {
                        models::classify(data)
                    };
                    if kind.squad() {
                        march.prepare(faction, data, &mut store);
                    }
                    Display::fit(mesh, &mut store, &mut atlas, kind)
                });
            }
        }
        (Self { displays, march }, atlas.image())
    }

    fn display(&self, id: usize, faction: usize) -> &Display {
        self.displays
            .get(&key(id, faction))
            .unwrap_or_else(|| &self.displays[&key(id, 1 - faction)])
    }

    pub(super) fn parked(&self, id: usize, faction: usize) -> muster::Model {
        self.display(id, faction).parked
    }

    pub(super) fn normalization(&self, id: usize, faction: usize) -> Transform {
        self.display(id, faction).mesh_space
    }

    pub(super) fn march(
        &self,
        id: usize,
        faction: usize,
        pose: Transform,
        remaining: f32,
        place: impl FnMut(usize, Transform),
    ) {
        let root = pose * self.normalization(id, faction);
        self.march
            .draw(faction, &catalog().units[id], root, remaining, place);
    }

    pub(super) fn transfer(
        &self,
        id: usize,
        faction: usize,
        pose: Transform,
        passage: muster::march::Passage,
        place: impl FnMut(usize, Transform),
    ) {
        let root = pose * self.normalization(id, faction);
        self.march
            .transfer(faction, &catalog().units[id], root, passage, place);
    }

    pub(super) fn scene(
        &self,
        g: &Game,
        camera: &Transform,
        id: usize,
        faction: usize,
        elapsed: f32,
    ) -> [(usize, Transform, u32); 2] {
        let area = g.armoury.preview_area();
        let centre = area.center() - vec2(600., 340.);
        let k = g.span() / g.size.x;
        let frame = Transform::from_translation(
            camera.translation + *camera.right() * centre.x * k - *camera.up() * centre.y * k,
        )
        .with_rotation(camera.rotation)
        .with_scale(Vec3::splat(k));
        let backdrop =
            Transform::from_xyz(0., 0., -67. / k).with_scale((area.size() + 2.).extend(1.));
        let display = self.display(id, faction);
        let mut model = display.pose(area.size(), elapsed);
        model.translation.z -= 35. / k;
        let tag = display.tag(elapsed);
        [
            (display.backdrop, frame * backdrop, tag),
            (display.parked.mesh, frame * model, tag),
        ]
    }
}

#[test]
fn full_turn_keeps_every_part_visible_at_a_stable_readable_scale() {
    let mut meshes = Vec::new();
    let (gallery, _) = Gallery::new(|mesh| {
        meshes.push(mesh);
        meshes.len() - 1
    });
    for display in gallery.displays.values() {
        let mesh = &meshes[display.parked.mesh];
        for size in [vec2(266., 190.), vec2(722., 440.)] {
            let mut biggest = 0_f32;
            for frame in 0..24 {
                let transform = display.pose(size, PERIOD * frame as f32 / 24.);
                let mut edge = Vec2::ZERO;
                for vertex in positions(mesh) {
                    edge = edge.max(transform.transform_point(vertex).xy().abs() * 2. / size);
                }
                assert!(edge.max_element() < 0.92);
                biggest = biggest.max(edge.max_element());
            }
            assert!(biggest > 0.89);
        }
    }
}

#[test]
fn squad_preview_shows_the_number_of_people_on_the_card() {
    let soldier = models::preview(0, Kind::Squad, 1).count_vertices();
    for n in [2, 8] {
        assert_eq!(
            models::preview(0, Kind::Squad, n).count_vertices(),
            soldier * n as usize
        );
    }
}

#[test]
fn canopy_shades_the_recess_below_it_without_discolouring_the_roof() {
    let mut shelf = Mesh::from(Cuboid::new(0.6, 0.1, 0.6));
    let mut roof = Mesh::from(Cuboid::new(1., 0.1, 1.));
    roof.transform_by(Transform::from_xyz(0., 0.17, 0.));
    shelf.merge(&roof).unwrap();
    let n = shelf.count_vertices();
    shelf.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1.; 4]; n]);
    shelf.insert_attribute(Mesh::ATTRIBUTE_UV_1, vec![[0.; 2]; n]);
    let mut assets = vec![];
    Display::fit(
        shelf,
        &mut |m| {
            assets.push(m);
            0
        },
        &mut Atlas::default(),
        Kind::Support,
    );
    let mesh = &assets[0];
    let normals = mesh
        .attribute(Mesh::ATTRIBUTE_NORMAL)
        .unwrap()
        .as_float3()
        .unwrap();
    let Some(bevy::mesh::VertexAttributeValues::Float32x4(colours)) =
        mesh.attribute(Mesh::ATTRIBUTE_COLOR)
    else {
        unreachable!()
    };
    // The upper face of the roof is the highest normalized surface.
    let top = positions(mesh)
        .map(|p| p.y)
        .fold(f32::NEG_INFINITY, f32::max);
    for ((p, n), c) in positions(mesh).zip(normals).zip(colours) {
        if n[1] > 0.99 {
            assert!(
                if p.y == top { c[0] > 0.96 } else { c[0] < 0.88 },
                "{p:?} {c:?}"
            );
        }
    }
}

#[test]
fn the_studio_keeps_occluders_above_and_below_an_open_gap() {
    use bevy::render::render_resource::TextureDimension;
    let mut assets = vec![];
    let (gallery, volume) = Gallery::new(|m| {
        assets.push(m);
        assets.len() - 1
    });
    // A single projected footprint cannot distinguish a gun barrel from
    // the deck underneath. Preserve all three dimensions and soft mips.
    assert_eq!(volume.texture_descriptor.dimension, TextureDimension::D3);
    assert!(volume.texture_descriptor.mip_level_count >= 4);
    // A shared catalogue ID can have two different hulls. Reusing its
    // first shadow would darken empty space on the other model.
    let mut layers = std::collections::HashSet::new();
    for (&(faction, unit, _), display) in &gallery.displays {
        let model = &assets[display.parked.mesh];
        let Some(bevy::mesh::VertexAttributeValues::Float32x2(tags)) =
            model.attribute(Mesh::ATTRIBUTE_UV_1)
        else {
            unreachable!()
        };
        let layer = tags[0][0] as u32 / 8;
        assert!(layer > 0 && tags.iter().all(|tag| tag[0] as u32 / 8 == layer));
        assert!(
            layers.insert(layer),
            "volume {layer} reused by unit {unit} in faction {faction}"
        );
        assert!(positions(model).all(|p| p.abs().max_element() < 0.48));
    }
    assert_eq!(layers.len(), gallery.displays.len());
    assert!(layers.len() > catalog().units.len());
}

#[test]
fn turntable_fits_the_reference_frame_without_moving_the_lamps() {
    // An isolated model covers 87% of a 6 by 4.68 studio frame.
    let (gallery, _) = Gallery::new(|_| 0);
    for display in gallery.displays.values() {
        let start = display.tag(0.);
        let later = display.tag(7.);
        assert_eq!(start >> 20, later >> 20);
        let scale = (start >> 20) as f32 / 256.;
        assert!((2.0..11.).contains(&scale));
        let angle = (later & 0xfffff) as f32 * std::f32::consts::TAU / 1048576.;
        assert!((angle - yaw(7.)).sin().abs() < 0.00001);
    }
}

#[test]
fn different_weapons_survive_the_armoury_cache() {
    let profile = |name: &str| {
        key(
            catalog().units.iter().position(|u| u.id == name).unwrap(),
            0,
        )
    };
    for (a, b) in [
        ("sdf_tremor_cannon", "sdf_barrage_launcher"),
        ("sdf_manpads", "sdf_sniper_team"),
        ("sdf_centurion_mk1", "sdf_centurion_mk3"),
        ("vanguard_titan_bomber", "vanguard_talon_aa"),
        ("vanguard_exo_armor_shock", "vanguard_iron_walker_fusion"),
    ] {
        let (left, right) = (profile(a), profile(b));
        assert_ne!(left, right, "{a} and {b}");
        let first = miniature(0, &catalog().units[left.1]);
        let second = miniature(0, &catalog().units[right.1]);
        assert!(
            !positions(&first).eq(positions(&second)),
            "identical geometry for {a} and {b}"
        );
    }
}

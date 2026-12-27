//! Armoury turntable. Fit the entire revolution once, including turrets,
//! barrels and rotors, so a rotating chassis never changes apparent scale.
use super::*;
#[cfg(test)]
use models::Kind;

const ELEVATION: f32 = 0.49;
const PERIOD: f32 = 22.;

struct Display {
    mesh: usize,
    size: Vec2,
    pivot: Vec3,
}

fn positions(mesh: &Mesh) -> impl Iterator<Item = Vec3> + '_ {
    mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap()
        .iter()
        .copied()
        .map(Vec3::from)
}

impl Display {
    fn fit(mesh: Mesh, store: &mut impl FnMut(Mesh) -> usize) -> Self {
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
        Self {
            mesh: store(mesh),
            size: vec2(2. * left, top - bottom),
            pivot,
        }
    }
    fn pose(&self, area: Vec2, elapsed: f32) -> Transform {
        let yaw = -0.38 - std::f32::consts::TAU * elapsed / PERIOD;
        let rotation = Quat::from_rotation_x(ELEVATION) * Quat::from_rotation_y(yaw);
        let scale = (area / self.size).min_element() * 0.91;
        Transform::from_rotation(rotation)
            .with_scale(Vec3::splat(scale))
            .with_translation(rotation * -self.pivot * scale)
    }
}

pub(super) struct Gallery {
    backdrop: usize,
    displays: HashMap<(usize, usize, u32), Display>,
}

fn key(id: usize, faction: usize) -> (usize, usize, u32) {
    let unit = &catalog().units[id];
    let kind = models::classify(unit);
    let troops = if kind.squad() {
        unit.model_count.max(1)
    } else {
        1
    };
    (faction, kind as usize, troops)
}

impl Gallery {
    pub(super) fn new(mut store: impl FnMut(Mesh) -> usize) -> Self {
        let mut displays = HashMap::new();
        for faction in 0..2 {
            for id in 0..catalog().units.len() {
                let key = key(id, faction);
                displays.entry(key).or_insert_with(|| {
                    let mesh = models::preview(faction, models::KINDS[key.1], key.2);
                    Display::fit(mesh, &mut store)
                });
            }
        }
        let mut panel = Mesh::from(Rectangle::default());
        let colors = positions(&panel)
            .map(|p| {
                if p.y > 0. {
                    [0.087, 0.147, 0.196, 1.]
                } else {
                    [0.027, 0.044, 0.063, 1.]
                }
            })
            .collect::<Vec<[f32; 4]>>();
        panel.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
        panel.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.; 2]; panel.count_vertices()]);
        Self {
            backdrop: store(panel),
            displays,
        }
    }

    pub(super) fn scene(
        &self,
        g: &Game,
        camera: &Transform,
        id: usize,
        faction: usize,
        elapsed: f32,
    ) -> [(usize, Transform); 2] {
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
        let display = &self.displays[&key(id, faction)];
        let mut model = display.pose(area.size(), elapsed);
        model.translation.z -= 35. / k;
        [
            (self.backdrop, frame * backdrop),
            (display.mesh, frame * model),
        ]
    }
}

#[test]
fn full_turn_keeps_every_part_visible_at_a_stable_readable_scale() {
    let mut meshes = Vec::new();
    let gallery = Gallery::new(|mesh| {
        meshes.push(mesh);
        meshes.len() - 1
    });
    for display in gallery.displays.values() {
        let mesh = &meshes[display.mesh];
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

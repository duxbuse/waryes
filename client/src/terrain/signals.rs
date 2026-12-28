//! Slow mechanical motion uses the same clock as the container cranes.
use super::*;
use maps::LandmarkKind::{self, *};

#[derive(Component)]
pub(super) struct Rotor {
    origin: Vec3,
    radius: f32,
    kind: LandmarkKind,
}

impl Rotor {
    pub(super) fn on_roof(
        kind: LandmarkKind,
        centre: Vec2,
        half: Vec2,
        base: f32,
        height: f32,
    ) -> Option<Self> {
        let radius = half.min_element();
        let mut origin = point(centre, base);
        match kind {
            ControlTower => origin.y += height,
            Lighthouse => origin.y += height * 0.85,
            Headframe => {
                origin.y += height * 0.59;
                origin.z += radius * 0.56;
            }
            _ => return None,
        }
        Some(Self {
            origin,
            radius,
            kind,
        })
    }

    pub(super) fn pose(&self, seconds: f32) -> Transform {
        let phase = self.origin.x * 2.9;
        let rotation = match self.kind {
            Headframe => Quat::from_rotation_z(3.6 * (0.71 * seconds + phase).sin()),
            ControlTower => Quat::from_rotation_y(1.18 * seconds + phase),
            _ => Quat::from_rotation_y(0.73 * seconds + phase),
        };
        Transform::from_translation(self.origin)
            .with_rotation(rotation)
            .with_scale(Vec3::splat(self.radius))
    }
}

fn radar() -> Batch {
    let mut mesh = Batch::default();
    mesh.taper(Vec3::ZERO, 0.17, 0.09, 0.32, 8, 0x485362);
    mesh.block(vec3(0., 0.33, 0.), vec3(1.28, 0.055, 0.18), 0x6a3324);
    for i in -3..=3 {
        let x = i as f32 * 0.18;
        let z = x * x * 0.42;
        mesh.block(
            vec3(x, 0.47, z),
            vec3(0.18, 0.26, 0.079),
            if i % 2 == 0 { 0xe7ded1 } else { 0xbb4138 },
        );
    }
    mesh.block(vec3(0., 0.39, 0.26), vec3(0.03, 0.03, 0.58), 0x485362);
    mesh.block(vec3(0., 0.42, 0.53), Vec3::splat(0.09), 0xffba52);
    mesh
}

fn wheel() -> Batch {
    use std::f32::consts::TAU;
    let mut mesh = Batch::default();
    mesh.block(Vec3::ZERO, vec3(0.15, 0.15, 0.34), 0x343037);
    for i in 0..16 {
        let p = |j: i32| Vec2::from_angle(TAU * j as f32 / 16.).extend(0.);
        let (a, b) = (p(i), p(i + 1));
        let front = Vec3::Z * 0.048;
        let (u, v) = (a * 0.36, b * 0.36);
        mesh.quad(u - front, v - front, v + front, u + front, 0x553b2e);
        mesh.quad(
            u + front,
            v + front,
            b * 0.292 + front,
            a * 0.292 + front,
            0xe7ab51,
        );
        if i % 2 == 0 {
            let side = vec3(-a.y, a.x, 0.) * 0.024;
            mesh.quad(
                front - side,
                u + front - side,
                u + front + side,
                front + side,
                0xdcb890,
            );
        }
    }
    mesh
}

pub(super) fn spawn(
    rotors: Vec<Rotor>,
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    ids: &mut Vec<Entity>,
) {
    let mut cache = std::collections::HashMap::new();
    for rotor in rotors {
        let (mesh, mat) = cache.entry(rotor.kind).or_insert_with(|| {
            let lens = rotor.kind == Lighthouse;
            let batch = match rotor.kind {
                Headframe => wheel(),
                ControlTower => radar(),
                _ => {
                    let mut batch = Batch::default();
                    batch.block(vec3(0., 0., 0.46), vec3(0.37, 0.46, 0.15), 0xffd899);
                    batch
                }
            };
            let material = StandardMaterial {
                base_color: if lens {
                    Color::linear_rgb(11., 9., 6.)
                } else {
                    Color::WHITE
                },
                unlit: lens,
                cull_mode: None,
                ..default()
            };
            (meshes.add(batch.mesh()), materials.add(material))
        });
        ids.push(
            commands
                .spawn((
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(mat.clone()),
                    rotor.pose(0.),
                    rotor,
                ))
                .id(),
        );
    }
}

#[test]
fn moving_parts_are_seekable() {
    for kind in [ControlTower, Lighthouse, Headframe] {
        let rotor = Rotor::on_roof(kind, vec2(0.2, 0.3), Vec2::splat(0.06), 0.1, 0.3).unwrap();
        let start = rotor.pose(8.);
        assert_ne!(rotor.pose(9.).rotation, start.rotation);
        assert_eq!(rotor.pose(8.), start);
    }
}

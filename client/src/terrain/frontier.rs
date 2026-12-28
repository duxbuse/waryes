//! Approach roads end at the playable edge. The brass rule and its dark
//! surround follow the actual terrain samples, even across water and ridges.
use super::*;

impl Board {
    pub(super) fn frontier(&self, geo: &mut Geometry) {
        for (side, entries) in self.map.entries.iter().enumerate() {
            let dir = if side == 0 { -1. } else { 1. };
            for &gate in entries {
                let origin = Vec2::from(gate) / self.scale;
                self.yard_at_gate(geo, origin, dir);
                self.marshalling(geo, origin, dir);
                let u = self.scale.recip();
                self.road_run(geo, origin, Vec2::new(dir * 50., origin.y));
                for dz in [-maps::GATEHOUSE_OFFSET, maps::GATEHOUSE_OFFSET] {
                    let p = origin + vec2(dir * 74., dz) * u;
                    if self.draw_ruin(&mut geo.land, p) {
                        continue;
                    }
                    let root = point(p, self.surface(p));
                    geo.land
                        .block(root + Vec3::Y * 5. * u, vec3(11., 16., 10.) * u, 0x514f5c);
                    geo.land
                        .block(root + Vec3::Y * 13. * u, vec3(13., 2., 12.) * u, 0x887c75);
                    geo.fire
                        .block(root + Vec3::Y * 15. * u, Vec3::splat(1.6 * u), 0xffae65);
                    geo.land
                        .taper(root + Vec3::Y * 16. * u, 7. * u, u, 6. * u, 4, 0x4d4650);
                }
            }
        }
    }
}

// Projecting a point toward the orthographic camera keeps its pixel fixed.
// This lift makes the survey line continuous over pillars and outlying trees.
fn frame_pose(yaw: f32) -> Transform {
    Transform::from_translation(Quat::from_rotation_y(yaw) * crate::field::OVERLAY * 30.)
}

const GOLD: u32 = 0xe0b472;
const SHADE: u32 = 0x0b1118;
const GRAPHITE: u32 = 0x111922;

impl Board {
    fn perimeter(&self, pixel: f32) -> Batch {
        let mut frame = Batch::default();
        for normal in [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y] {
            let across = normal.perp();
            // Each edge follows the same half-percent knots as the height
            // lattice. Expand the corners together, without gaps at mitres.
            let knot = |i: i32| {
                let p = 50. * normal + 0.5 * i as f32 * across;
                let pos = point(p, self.surface(p));
                let outward = vec3(p.x * 0.02, 0., p.y * 0.025);
                move |d: f32| pos + outward * d
            };
            for i in -100..100 {
                let a = knot(i);
                let b = knot(i + 1);
                frame.quad(a(-pixel), b(-pixel), b(0.), a(0.), SHADE);
                let width = pixel * 1.55;
                frame.quad(a(0.), b(0.), b(width), a(width), GOLD);
                frame.gradient(
                    a(width),
                    b(width),
                    b(width + 7.),
                    a(width + 7.),
                    0x273441,
                    GRAPHITE,
                );
                frame.quad(a(width + 7.), b(width + 7.), b(512.), a(512.), GRAPHITE);
                if i % 10 == 0 && i != -100 {
                    let major = i % 20 == 0;
                    let delta = vec3(normal.x, 0., normal.y * 1.25) * pixel;
                    let cap = vec3(across.x, 0., across.y * 1.25)
                        * pixel
                        * if major { 0.88 } else { 0.65 };
                    let head = a(0.) + Vec3::Y * (pixel * 0.1);
                    let foot = head + delta * if major { 10. } else { 6. };
                    frame.quad(
                        head - cap,
                        head + cap,
                        foot + cap,
                        foot - cap,
                        if major { GOLD } else { 0x96876c },
                    );
                }
            }
        }
        frame
    }
}

pub(super) struct Frame {
    entity: Entity,
    mesh: Handle<Mesh>,
    pixel: f32,
    yaw: f32,
}

impl Scene {
    pub(super) fn draw_frame(
        &mut self,
        commands: &mut Commands,
        meshes: &mut Assets<Mesh>,
        materials: &mut Assets<StandardMaterial>,
        board: &Board,
        pixel: Option<f32>,
        yaw: f32,
    ) {
        let Some(pixel) = pixel else {
            if let Some(old) = self.frame.take() {
                commands.entity(old.entity).despawn();
            }
            return;
        };
        if let Some(frame) = &mut self.frame {
            if frame.yaw != yaw {
                commands.entity(frame.entity).insert(frame_pose(yaw));
                frame.yaw = yaw;
            }
            if frame.pixel != pixel || self.map != Some(board.id) {
                meshes
                    .insert(frame.mesh.id(), board.perimeter(pixel).mesh())
                    .expect("frame handle is retained by the scene");
                frame.pixel = pixel;
            }
            return;
        }
        let mesh = meshes.add(board.perimeter(pixel).mesh());
        let entity = commands
            .spawn((
                frame_pose(yaw),
                Mesh3d(mesh.clone()),
                MeshMaterial3d(materials.add(StandardMaterial {
                    unlit: true,
                    fog_enabled: false,
                    cull_mode: None,
                    ..default()
                })),
                bevy::light::NotShadowCaster,
            ))
            .id();
        self.frame = Some(Frame {
            entity,
            mesh,
            pixel,
            yaw,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boundary_follows_actual_click_limits_across_ridges_and_water() {
        let project = |p: Vec3| vec2(p.x, 0.8 * p.z - 0.6 * p.y);
        for yaw in [0., 0.63, 1.8, 3.46] {
            let shift = project(Quat::from_rotation_y(-yaw) * frame_pose(yaw).translation);
            assert!(
                shift.length() < 0.0001,
                "Border offset at {yaw} radians is {shift}"
            );
        }
        for id in 0..maps::COUNT {
            let board = Board::new(id);
            let perimeter = board.perimeter(0.12);
            let mut contour = std::collections::HashSet::new();
            let key = |v: Vec2| (v * 100.).round().as_ivec2();
            for p in perimeter.points {
                contour.insert(key(project(Vec3::from(p))));
            }
            for side in [Vec2::X, Vec2::Y, Vec2::NEG_X, Vec2::NEG_Y] {
                for i in -100..=100 {
                    let p = side * 50. + side.perp() * (i as f32 * 0.5);
                    let q = project(point(p, board.surface(p)));
                    assert!(contour.contains(&key(q)), "{} {p:?}", board.map.name);
                }
            }
        }
    }
}

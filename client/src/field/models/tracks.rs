//! Rigid shoes move together along each straight or around each corner.
//! Hand a shoe to the next run at the tangent, with no sampled poses or
//! per-link entities. The same four sets of meshes serve both teams.
use super::*;

#[derive(Clone, Copy)]
struct Pod {
    size: Vec3,
    x: f32,
    z: f32,
    toe: f32,
    wheels: usize,
    straight: usize,
    bend: usize,
}

const PODS: [Pod; 4] = [
    Pod {
        size: vec3(1.78, 0.84, 0.75),
        x: 0.98,
        z: 1.19,
        toe: 0.,
        wheels: 3,
        straight: 7,
        bend: 3,
    },
    Pod {
        size: vec3(3.89, 1.01, 0.7),
        x: 0.,
        z: 1.22,
        toe: 0.,
        wheels: 7,
        straight: 15,
        bend: 3,
    },
    Pod {
        size: vec3(3.51, 0.65, 0.51),
        x: 0.,
        z: 1.02,
        toe: 0.22,
        wheels: 7,
        straight: 17,
        bend: 2,
    },
    Pod {
        size: vec3(3.72, 0.86, 0.56),
        x: 0.,
        z: 1.1,
        toe: 0.,
        wheels: 6,
        straight: 17,
        bend: 3,
    },
];

fn profile(kind: Kind) -> Option<usize> {
    match kind {
        Kind::Titan
        | Kind::BastionCommand
        | Kind::BastionHunter
        | Kind::BastionRotary
        | Kind::BastionSiege
        | Kind::Battery => Some(0),
        Kind::Behemoth => Some(1),
        Kind::Hunter | Kind::HunterCommand | Kind::HunterLaser | Kind::MissileTank => Some(2),
        Kind::Carrier | Kind::TrackedAA => Some(3),
        _ => None,
    }
}

impl Pod {
    fn mounts(self) -> impl Iterator<Item = Transform> {
        [-1., 1.].into_iter().flat_map(move |side| {
            [-self.x, self.x]
                .into_iter()
                .take(if self.x == 0. { 1 } else { 2 })
                .map(move |x| {
                    Transform::from_xyz(x, 0., side * self.z)
                        .with_rotation(Quat::from_rotation_y(side * self.toe))
                })
        })
    }

    fn spacing(self) -> f32 {
        (self.size.x - 0.33 * self.size.y) / self.wheels as f32
    }

    fn wheel_radius(self) -> f32 {
        0.445 * self.spacing()
    }

    fn hubs(self, side: f32) -> impl Iterator<Item = Vec3> {
        (0..self.wheels).map(move |i| {
            let x = self.spacing() * (i as f32 - (self.wheels - 1) as f32 * 0.5);
            vec3(x, self.wheel_radius() + 0.1, self.size.z * 0.5 * side)
        })
    }

    // A single upright link between each pair of quarter circles. The
    // centres of curvature are exactly 'straight' links apart along X.
    fn pitch(self) -> f32 {
        (self.size.x + 0.08) / (self.straight as f32 + 2. * self.bend as f32 / FRAC_PI_2)
    }

    fn radius(self) -> f32 {
        self.bend as f32 * self.pitch() / FRAC_PI_2
    }
}

pub(super) fn housings(hull: &mut Hull, kind: Kind) {
    let Some(index) = profile(kind) else { return };
    let pod = PODS[index];
    for mount in pod.mounts() {
        let axle = mount.rotation * Quat::from_rotation_x(FRAC_PI_2);
        let centre = mount.translation + Vec3::Y * pod.size.y * 0.5;
        hull.armour(centre, pod.size.xzy(), axle, 0., DARK);
        let side = mount.translation.z.signum();
        let r = pod.wheel_radius();
        for hub in pod.hubs(side) {
            for (radius, offset, tint) in [(r, 0., GUNMETAL), (r * 0.42, 0.035, STEEL)] {
                hull.add(
                    Cylinder::new(radius, 0.052).mesh().resolution(12).build(),
                    Transform::from_translation(
                        mount.transform_point(hub + Vec3::Z * offset * side),
                    )
                    .with_rotation(axle),
                    tint,
                );
            }
        }
    }
}

#[derive(Clone, Copy)]
enum Section {
    Run,
    Bend,
    End,
    Hub,
}

// The lighter keeper repeats every fourth shoe, so travel is legible
// even when a vehicle covers more than half a link in one frame.
const REPEAT: usize = 4;

impl Pod {
    fn hub(self) -> Mesh {
        let mut hub = Hull::default();
        let r = self.wheel_radius();
        hub.add(
            Cylinder::new(0.82 * r, 0.014).mesh().resolution(12).build(),
            Transform::from_xyz(0., 0., 0.029).with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
            DARK,
        );
        for i in 0..5 {
            let turn = Quat::from_rotation_z(i as f32 * std::f32::consts::TAU / 5.);
            hub.plate(
                turn * vec3(0.59 * r, 0., 0.044),
                vec3(0.438 * r, 0.158 * r, 0.022),
                turn,
                if i == 0 { 0xad9d80 } else { STEEL },
            );
        }
        hub.add(
            Cylinder::new(0.27 * r, 0.024).mesh().resolution(6).build(),
            Transform::from_xyz(0., 0., 0.065).with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
            GUNMETAL,
        );
        hub.0.unwrap()
    }

    fn shoe(self, worn: bool) -> Mesh {
        use bevy::mesh::VertexAttributeValues;
        let mut shoe = Hull::default();
        let mut link = Mesh::from(Cuboid::new(self.pitch() * 0.79, 0.055, self.size.z + 0.075));
        // The inside of the belt follows a smaller radius. Taper the
        // existing side faces to stay just inside one pitch's angular
        // sector. The tread pads and the pitch circle stay put.
        let radius = self.radius();
        let slope = (0.5 * self.pitch() / radius).tan();
        let Some(VertexAttributeValues::Float32x3(points)) =
            link.attribute_mut(Mesh::ATTRIBUTE_POSITION)
        else {
            unreachable!()
        };
        for [x, y, _] in points {
            *y -= 0.055;
            let limit = (radius + *y) * slope - 0.002;
            *x = x.clamp(-limit, limit);
        }
        shoe.add(
            link.with_computed_smooth_normals(),
            Transform::IDENTITY,
            if worn { 0x9fadb7 } else { 0x607287 },
        );
        for side in [-1., 1.] {
            shoe.panel(
                [0., -0.023, self.size.z * 0.259 * side],
                [self.pitch() * 0.54, 0.034, self.size.z * 0.415],
                if worn { 0x807762 } else { 0x303743 },
            );
        }
        shoe.0.unwrap()
    }

    // Paint in shoe space before joining the run. A shoe keeps the same
    // scuffs and ambient shading as it passes from one mesh to the next.
    fn mesh(self, section: Section, first: usize) -> Mesh {
        let count = match section {
            Section::Run => self.straight,
            Section::Bend => self.bend,
            Section::End => 1,
            Section::Hub => return self.hub(),
        };
        let mut pieces = (0..count).map(|i| {
            let mut piece = self.shoe((first + i).is_multiple_of(REPEAT));
            let step = i as f32 * self.pitch();
            let local = if let Section::Bend = section {
                let turn = Quat::from_rotation_z(-step / self.radius());
                Transform::from_translation(turn * Vec3::Y * self.radius()).with_rotation(turn)
            } else {
                Transform::from_xyz(step, 0., 0.)
            };
            piece.transform_by(local);
            piece
        });
        let mut run = pieces.next().unwrap();
        for shoe in pieces {
            run.merge(&shoe).unwrap();
        }
        run
    }

    fn pose(
        self,
        body: Transform,
        travel: f32,
        yaw: f32,
        mut place: impl FnMut(Section, usize, Transform),
    ) {
        let pitch = self.pitch();
        let radius = self.radius();
        let half = self.straight as f32 * pitch * 0.5;
        for mount in self.mounts() {
            let z = mount.translation.z;
            // A positive heading swings the nose towards +Z. The +Z side
            // slows down, or runs backwards in a pivot. Project the swept
            // Hunter housings onto their own rolling axes.
            let distance = (travel - yaw * z) * self.toe.cos();
            let root = body * mount;
            let cycle = (distance / pitch).rem_euclid(REPEAT as f32);
            let mut first = (REPEAT - cycle as usize) % REPEAT;
            let advance = cycle.fract() * pitch;
            let roll = Quat::from_rotation_z(-advance / radius);
            let mid = Vec3::Y * (radius + 0.5 * pitch);
            for (i, corner) in [
                vec2(half, 0.5 * pitch),
                vec2(half, -0.5 * pitch),
                vec2(-half, -0.5 * pitch),
                vec2(-half, 0.5 * pitch),
            ]
            .into_iter()
            .enumerate()
            {
                let (run, n) = if i % 2 == 0 {
                    (Section::Run, self.straight)
                } else {
                    (Section::End, 1)
                };
                let turn = Quat::from_rotation_z(-FRAC_PI_2 * i as f32);
                let pivot = mid + corner.extend(0.);
                let start = pivot + turn * vec3(advance - pitch * n as f32, radius, 0.);
                place(
                    run,
                    first,
                    root * Transform::from_translation(start).with_rotation(turn),
                );
                first = (first + n) % REPEAT;
                place(
                    Section::Bend,
                    first,
                    root * Transform::from_translation(pivot).with_rotation(turn * roll),
                );
                first = (first + self.bend) % REPEAT;
            }
            let side = z.signum();
            let axis = Quat::from_rotation_y(if side > 0. { 0. } else { std::f32::consts::PI });
            for (i, hub) in self.hubs(side).enumerate() {
                let spin = Quat::from_rotation_z(-distance / self.wheel_radius() + i as f32 * 1.7);
                place(
                    Section::Hub,
                    0,
                    root * Transform::from_translation(hub).with_rotation(spin * axis),
                );
            }
        }
    }
}

// The turntable rotates a stationary vehicle, including its parked belts.
pub(super) fn parked(body: &mut Mesh, kind: Kind) {
    let Some(index) = profile(kind) else { return };
    let pod = PODS[index];
    pod.pose(Transform::IDENTITY, 0., 0., |section, first, t| {
        let mut part = pod.mesh(section, first);
        part.transform_by(t);
        body.merge(&part).unwrap();
    });
}

type Sections = [[usize; REPEAT]; 4];

pub(in super::super) struct Tracks([Sections; PODS.len()]);

impl Tracks {
    pub(in super::super) fn fitted(kind: Kind) -> bool {
        profile(kind).is_some()
    }

    pub(in super::super) fn new(store: &mut impl FnMut(Mesh) -> usize) -> Self {
        Self(PODS.map(|pod| {
            [Section::Run, Section::Bend, Section::End, Section::Hub].map(|section| {
                if matches!(section, Section::Hub) {
                    [store(pod.hub()); REPEAT]
                } else {
                    std::array::from_fn(|first| store(pod.mesh(section, first)))
                }
            })
        }))
    }

    pub(in super::super) fn draw(
        &self,
        kind: Kind,
        metres_per_pixel: f32,
        (metres, yaw): (f32, f32),
        body: Transform,
        mut place: impl FnMut(usize, Transform),
    ) {
        let Some(index) = profile(kind) else { return };
        let pod = PODS[index];
        if pod.pitch() * kind.metres() < 2. * metres_per_pixel {
            return;
        }
        pod.pose(body, metres / kind.metres(), yaw, |section, first, t| {
            place(self.0[index][section as usize][first], t);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    #[test]
    fn shoe_edges_clear_each_other_entering_the_tightest_turn() {
        for pod in PODS {
            let shoe = pod.shoe(false);
            let points = shoe
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
                .unwrap();
            let radius = pod.radius();
            for sample in 0..=16 {
                let travel = pod.pitch() * sample as f32 / 16.;
                // Adjacent shoes straddle the tangent. Project both onto
                // the bisector of their headings to measure the clearance.
                let roll = Quat::from_rotation_z(-travel / radius);
                let direction = (Vec3::X + roll * Vec3::X).normalize();
                let mut front = f32::NEG_INFINITY;
                let mut rear = f32::INFINITY;
                for &point in points {
                    let p = Vec3::from(point) + Vec3::Y * radius;
                    let straight = p + Vec3::X * (travel - pod.pitch());
                    front = front.max(straight.dot(direction));
                    rear = rear.min((roll * p).dot(direction));
                }
                assert!(
                    rear > front,
                    "radius {radius}, travel {travel}, gap {}",
                    rear - front
                );
            }
        }
    }

    #[test]
    fn turning_a_corner_keeps_the_paint_and_scuffs_on_each_shoe() {
        for pod in PODS {
            let shoe = pod.mesh(Section::End, 0);
            let bend = pod.mesh(Section::Bend, REPEAT + 1 - pod.bend);
            for attr in [
                Mesh::ATTRIBUTE_UV_0,
                Mesh::ATTRIBUTE_UV_1,
                Mesh::ATTRIBUTE_COLOR,
            ] {
                let marker = shoe.attribute(attr).unwrap().get_bytes();
                assert!(bend.attribute(attr).unwrap().get_bytes().ends_with(marker));
            }
        }
    }

    #[test]
    fn ground_links_cancel_forward_reverse_and_pivot_motion_without_a_jump() {
        let mut meshes = Vec::new();
        let tracks = Tracks::new(&mut |mesh| {
            meshes.push(mesh);
            meshes.len() - 1
        });
        for kind in [Kind::Titan, Kind::Hunter, Kind::Carrier, Kind::Behemoth] {
            let scale = kind.metres();
            let pod = PODS[profile(kind).unwrap()];
            let contacts = |metres, yaw| {
                let mut points = vec![];
                tracks.draw(
                    kind,
                    120. / 816.,
                    (metres, yaw),
                    Transform::IDENTITY,
                    |id, t| {
                        let vertices = meshes[id]
                            .attribute(Mesh::ATTRIBUTE_POSITION)
                            .unwrap()
                            .as_float3()
                            .unwrap();
                        let VertexAttributeValues::Float32x4(colors) =
                            meshes[id].attribute(Mesh::ATTRIBUTE_COLOR).unwrap()
                        else {
                            unreachable!()
                        };
                        for (&point, &color) in vertices.iter().zip(colors) {
                            let p = t.transform_point(point.into());
                            assert!(p.y >= -0.0001);
                            if p.y < 0.007 {
                                points.push((p, color));
                            }
                        }
                    },
                );
                points
            };
            let parked = contacts(0., 0.);
            for mount in pod.mounts() {
                let forward = mount.rotation * Vec3::X;
                let local = |p: Vec3| (p - mount.translation).dot(forward);
                let (p, color) = *parked
                    .iter()
                    .find(|(p, _)| p.z * mount.translation.z > 0. && local(*p).abs() < 0.14)
                    .expect("grounded cleat");
                for (distance, yaw) in [(0.24, 0.), (-0.24, 0.), (0., 0.15)] {
                    let moved = contacts(distance * scale, yaw);
                    let expected = p - Vec3::X.project_onto_normalized(forward)
                        * (distance - mount.translation.z * yaw);
                    assert!(
                        moved
                            .iter()
                            .any(|(q, tint)| expected.distance(*q) < 1e-5 && color == *tint),
                        "{kind:?} at {p:?}, travel {distance}, turn {yaw}"
                    );
                }
            }
            tracks.draw(kind, 2., (0., 0.), Transform::IDENTITY, |_, _| {
                panic!("distant links")
            });
        }
    }
}

#[test]
fn paired_tread_pads_leave_a_gap_along_the_centre_of_each_shoe() {
    for pod in PODS {
        let shoe = pod.shoe(false);
        for f in shoe.triangles().unwrap() {
            let [a, b, c] = f.vertices;
            if [a, b, c].iter().all(|p| p.y > -0.007) {
                assert!(
                    a.z * b.z > 0. && b.z * c.z > 0.,
                    "continuous ground pad across link"
                );
            }
        }
    }
}

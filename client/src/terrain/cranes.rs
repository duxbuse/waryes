//! Rail-mounted container cranes. The bridge stays in the town mesh.
//! All of the moving assemblies share the same meshes and material.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct Crane {
    // Scene coordinates at the two landing surfaces, measured underneath
    // the container. Rails are level even on a hillside.
    pub(super) landings: [Vec3; 2],
    pub(super) rail: f32,
    pub(super) transit: f32,
    // Local X follows the long side of the box and Z follows the rails.
    pub(super) cargo: Vec3,
    pub(super) trolley: Vec3,
}

// Each move is described by the position of the bottom of a box. On an
// empty trip this is just a reference for the height of the lifting frame.
struct Transfer {
    from: Vec3,
    to: Vec3,
    transit: f32,
    start: f32,
    raised: f32,
    across: f32,
    landed: f32,
}

impl Transfer {
    fn new(from: Vec3, to: Vec3, transit: f32, speed: f32, start: f32) -> Self {
        let raised = start + (transit - from.y) / speed;
        let across = raised + from.xz().distance(to.xz()) / speed;
        let landed = across + (transit - to.y) / speed;
        Self {
            from,
            to,
            transit,
            start,
            raised,
            across,
            landed,
        }
    }

    fn at(&self, t: f32) -> Vec3 {
        let between = |a, b| blend((t - a) / (b - a));
        if t <= self.start {
            self.from
        } else if t < self.raised {
            self.from.with_y(
                self.from
                    .y
                    .lerp(self.transit, between(self.start, self.raised)),
            )
        } else if t < self.across {
            self.from
                .lerp(self.to, between(self.raised, self.across))
                .with_y(self.transit)
        } else if t < self.landed {
            self.to.with_y(
                self.transit
                    .lerp(self.to.y, between(self.across, self.landed)),
            )
        } else {
            self.to
        }
    }
}

// Move two boxes down the same lane. Only the frame comes back for the
// second one. The first stays where it was set down and supports the second.
struct Shift {
    first: Transfer,
    empty: Transfer,
    second: Transfer,
    park: f32,
    lift_clear: f32,
    lower: f32,
    span: f32,
    offset: f32,
    rotation: Quat,
}

impl Crane {
    // A destroyed neighbour can change the order of the cranes in a rebuilt
    // district. Keep the cargo, speed and clock tied to the physical site.
    fn seed(&self) -> u32 {
        woods::pattern((self.landings[0].xz() * water::METRES).round().as_ivec2())
    }

    fn shift(&self) -> Shift {
        let [a, b] = self.landings;
        let h = self.cargo.y;
        let seed = self.seed();
        let speed = h * (0.86 + 0.3 * woods::byte(seed, 1));
        let light = speed * 1.35;
        let locks = 0.72 + 0.64 * woods::byte(seed, 0);
        let park = 1. + woods::byte(seed, 3) * 2.;
        let lower = park + (self.transit - a.y - h) / light;
        let first = Transfer::new(a + Vec3::Y * h, b, self.transit, speed, lower + locks);
        let empty = Transfer::new(b, a, self.transit, light, first.landed + locks);
        let second = Transfer::new(
            a,
            b + Vec3::Y * h,
            self.transit,
            speed,
            empty.landed + locks,
        );
        let lift_clear = second.landed + locks;
        let span = lift_clear + (self.transit - b.y - h) / light + park;
        let rotation = Quat::from_rotation_arc(Vec3::Z, (b - a).with_y(0.).normalize());
        Shift {
            first,
            empty,
            second,
            park,
            lift_clear,
            lower,
            span,
            offset: woods::byte(seed, 2) * (2. * span),
            rotation,
        }
    }
}

const HEAD_HEIGHT: f32 = 0.34;
impl Shift {
    fn poses(&self, c: &Crane, seconds: f32) -> [Transform; 5] {
        // Reverse the entire manifest at the other end. The unloaded
        // spreader retracts and parks while the next batch is assigned.
        let phase = (seconds + self.offset).rem_euclid(2. * self.span);
        let t = self.span - (phase - self.span).abs();
        let first = self.first.at(t);
        let second = self.second.at(t);
        let frame = if t < self.lower {
            first.with_y(
                c.transit
                    .lerp(first.y, blend((t - self.park) / (self.lower - self.park))),
            )
        } else if t <= self.first.landed {
            first
        } else if t < self.second.start {
            self.empty.at(t)
        } else if t <= self.lift_clear {
            second
        } else {
            second.with_y(second.y.lerp(
                c.transit,
                blend((t - self.lift_clear) / (self.span - self.park - self.lift_clear)),
            ))
        } + Vec3::Y * c.cargo.y;
        let hooks = frame.y + HEAD_HEIGHT * c.cargo.y;
        let pose = |translation, scale| Transform {
            translation,
            rotation: self.rotation,
            scale,
        };
        [
            pose(frame.with_y(c.rail), c.trolley),
            pose(frame.with_y(hooks), c.cargo.with_y(c.rail - hooks)),
            pose(frame, c.cargo),
            pose(first, c.cargo),
            pose(second, c.cargo),
        ]
    }
}

// Evaluate one timetable per crane. Parked boxes retain their transform
// and never need a new mesh just because the other box is in flight.
#[derive(Component)]
pub(super) struct Hoist {
    crane: Crane,
    shift: Shift,
    parts: [Entity; 5],
}

#[derive(Component)]
pub(super) struct Rigging;

impl Hoist {
    pub(super) fn advance(&self, seconds: f32, parts: &mut Query<&mut Transform, With<Rigging>>) {
        for (id, pose) in self
            .parts
            .into_iter()
            .zip(self.shift.poses(&self.crane, seconds))
        {
            if let Ok(mut transform) = parts.get_mut(id) {
                transform.set_if_neq(pose);
            }
        }
    }
}

pub(super) fn spawn(
    cranes: Vec<Crane>,
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    ids: &mut Vec<Entity>,
) {
    let material = materials.add(StandardMaterial {
        perceptual_roughness: 0.74,
        ..default()
    });
    let trolley = meshes.add(carriage().mesh());
    let wires = meshes.add(ropes().mesh());
    let lift = meshes.add(spreader().mesh());
    let boxes = [0xab4936, 0x3e7682, 0x985535, 0x527a62].map(|c| meshes.add(container(c).mesh()));
    for crane in cranes {
        let seed = crane.seed() as usize;
        let first = &boxes[seed % boxes.len()];
        let second = &boxes[(seed + 1 + (seed >> 8) % (boxes.len() - 1)) % boxes.len()];
        let parts = [&trolley, &wires, &lift, first, second].map(|mesh| {
            commands
                .spawn((
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(material.clone()),
                    Rigging,
                ))
                .id()
        });
        commands.entity(parts[0]).insert(Hoist {
            crane,
            shift: crane.shift(),
            parts,
        });
        ids.extend(parts);
    }
}

const GOLD: u32 = 0xe39936;
const STEEL: u32 = 0x454351;

fn carriage() -> Batch {
    let mut mesh = Batch::default();
    mesh.block(vec3(0., 0.16, 0.), vec3(1., 0.32, 1.), STEEL);
    // Winch, fan louvres and striped approach markings on the far sill.
    mesh.block(vec3(0.06, 0.58, 0.), vec3(0.58, 0.54, 0.89), GOLD);
    mesh.block(vec3(-0.09, 0.9, 0.), vec3(0.21, 0.16, 0.72), 0xb46c32);
    for z in [-0.24, -0.08, 0.08, 0.24] {
        mesh.block(vec3(0.19, 0.88, z), vec3(0.21, 0.09, 0.073), STEEL);
    }
    for z in [-0.46, -0.22, 0.02, 0.26] {
        mesh.quad(
            vec3(0.35, 0.33, z),
            vec3(0.35, 0.33, z + 0.11),
            vec3(0.5, 0.33, z + 0.21),
            vec3(0.5, 0.33, z + 0.10),
            0xf4ce72,
        );
    }
    // Hang the cab outboard of the guide rail, with wraparound glazing.
    mesh.block(vec3(-0.453, -0.31, -0.24), vec3(0.14, 1., 0.47), GOLD);
    mesh.block(
        vec3(-0.453, -0.37, -0.24),
        vec3(0.146, 0.55, 0.49),
        0x253b4c,
    );
    mesh
}

fn ropes() -> Batch {
    let mut mesh = Batch::default();
    for x in [-0.24, 0.24] {
        for z in [-0.32, 0.32] {
            mesh.block(vec3(x, 0.5, z), vec3(0.019, 1., 0.052), STEEL);
        }
    }
    mesh
}

fn container(paint: u32) -> Batch {
    let mut mesh = Batch::default();
    mesh.block(vec3(0., 0.5, 0.), vec3(1., 1., 1.), paint);
    // Double-ended boxes. Keep the door gear inside the corner castings
    // so the spreader and the box above still seat flush.
    for end in [-1., 1.] {
        let x = end * 0.5;
        let shadow = tint(paint, 0.52);
        mesh.block(vec3(x, 0.5, 0.), vec3(0.008, 0.86, 0.94), shadow);
        for side in [-1., 1.] {
            mesh.block(
                vec3(x + end * 0.004, 0.5, side * 0.23),
                vec3(0.006, 0.78, 0.42),
                paint,
            );
            mesh.block(
                vec3(x + end * 0.008, 0.5, side * 0.145),
                vec3(0.007, 0.83, 0.036),
                0xb3adb1,
            );
            mesh.block(
                vec3(x + end * 0.011, 0.33, side * 0.205),
                vec3(0.006, 0.046, 0.165),
                STEEL,
            );
        }
    }
    for x in [-0.474, 0.474] {
        mesh.block(
            vec3(x, 0.5, 0.),
            vec3(0.045, 0.96, 1.035),
            tint(paint, 0.68),
        );
    }
    for i in -4..=4 {
        let x = i as f32 * 0.09;
        mesh.block(
            vec3(x, 0.5, 0.),
            vec3(0.035, 0.81, 1.022),
            tint(paint, 1.18),
        );
    }
    mesh
}

fn spreader() -> Batch {
    let mut mesh = Batch::default();
    // The two lock bars bear on the four corner posts. The inboard
    // crossheads sit above the lid and carry the four cable anchors.
    mesh.block(vec3(0., 0.18, 0.), vec3(0.89, 0.22, 0.44), GOLD);
    for side in [-1., 1.] {
        mesh.block(vec3(side * 0.44, 0.1, 0.), vec3(0.107, 0.2, 0.97), STEEL);
        let h = HEAD_HEIGHT;
        mesh.block(
            vec3(side * 0.24, h * 0.6, 0.),
            vec3(0.16, h * 0.8, 0.93),
            GOLD,
        );
    }
    mesh
}

#[test]
fn hoist_freezes_in_solo_pause_and_rewinds_with_the_replay() {
    let mut game = Game::default();
    game.launch(crate::Room::Practice);
    game.guide = None;
    let mut yards = Geometry::default();
    Board::new(0).freight_yards(&mut yards);
    let crane = yards.cranes[0];
    let mut time = Time::<()>::default();
    time.advance_by(std::time::Duration::from_secs(3));
    let mut app = App::new();
    app.insert_resource(game)
        .insert_resource(time)
        .add_systems(Update, advance);
    let world = app.world_mut();
    let parts = std::array::from_fn(|_| world.spawn((Rigging, Transform::IDENTITY)).id());
    world.entity_mut(parts[0]).insert(Hoist {
        crane,
        shift: crane.shift(),
        parts,
    });
    let mut frame = |paused, cursor, tick| {
        let mut game = app.world_mut().resource_mut::<Game>();
        game.paused = paused;
        game.history.cursor = cursor;
        if let Some(tick) = tick {
            game.view.state.phase = isle_rules::Phase::Playing;
            game.view.state.tick = tick;
        }
        app.update();
        parts.map(|id| *app.world().get::<Transform>(id).unwrap())
    };
    let poses = |seconds| crane.shift().poses(&crane, seconds);
    let lobby = frame(false, None, None);
    assert_eq!(lobby, poses(3.));
    assert_eq!(frame(true, None, None), lobby);
    assert_eq!(frame(false, None, None), poses(6.));
    let departure = frame(false, None, Some(0));
    assert_eq!(departure, poses(6.), "crane jumped when deployment ended");
    let live = frame(false, None, Some(7 * isle_rules::HZ));
    assert_eq!(live, poses(13.));
    assert_eq!(frame(true, None, None), live);
    assert_eq!(frame(false, Some(0), Some(0)), departure);
    assert_eq!(frame(false, Some(0), Some(7 * isle_rules::HZ)), live);
}

#[test]
fn an_unloaded_bridge_returns_for_the_next_container() {
    let mut yards = Geometry::default();
    Board::new(0).freight_yards(&mut yards);
    let crane = yards.cranes[0];
    let cycle = crane.shift();
    assert!(
        (0..2400).any(|i| {
            let time = i as f32 / 20.;
            let [trolley, _, _, cargo, other] = cycle.poses(&crane, time);
            cargo.translation == crane.landings[1]
                && other.translation == crane.landings[0]
                && cargo.translation.xz().distance(trolley.translation.xz()) > crane.cargo.z
                && other.translation.xz().distance(trolley.translation.xz()) > crane.cargo.z
        }),
        "hoist never releases the box"
    );
}

#[test]
fn cranes_land_at_both_ends_and_keep_the_load_clear_while_travelling() {
    let mut depots = 0;
    for map in 0..maps::COUNT {
        let b = Board::new(map);
        let mut yards = Geometry::default();
        b.freight_yards(&mut yards);
        depots += yards.cranes.len();
        let towns = b.towns(|_| false);
        assert!(!towns.cranes.is_empty());
        for c in towns.cranes.into_iter().chain(yards.cranes) {
            let [a, b] = c.landings;
            let shift = c.shift();
            let height = Vec3::Y * c.cargo.y;
            let mut seated = [0; 2];
            let mut crossing = [0; 2];
            let mut released = [0; 2];
            let period = 2. * shift.span;
            let mut previous = shift.poses(&c, 0.);
            for i in 1..=1200 {
                let time = i as f32 * period / 1200.;
                let poses = shift.poses(&c, time);
                let [trolley, lines, frame, first, second] = poses;
                let cargo = [first.translation, second.translation];
                let foot = frame.translation;
                assert!(lines.scale.y > c.cargo.y);
                assert!(
                    lines
                        .translation
                        .abs_diff_eq(foot + HEAD_HEIGHT * height, 1e-6)
                );
                assert!(
                    (lines.translation + Vec3::Y * lines.scale.y)
                        .abs_diff_eq(trolley.translation, 1e-6)
                );
                for (i, p) in cargo.into_iter().enumerate() {
                    let other = cargo[1 - i];
                    let supported = p == a || p == b || p == other + height;
                    let attached = foot == p + height;
                    assert!(attached || supported, "suspended box {p} at {time}");
                    if p.xz() != a.xz() && p.xz() != b.xz() {
                        assert_eq!(p.y, c.transit);
                        crossing[i] += 1;
                    }
                    if supported && !attached {
                        released[i] += 1;
                    }
                    if p.xz() == other.xz() {
                        assert!((p.y - other.y).abs() + 1e-6 >= c.cargo.y);
                    }
                }
                if cargo == [a + height, a] {
                    seated[0] += 1;
                }
                if cargo == [b, b + height] {
                    seated[1] += 1;
                }
                for ((p, old), repeat) in poses
                    .into_iter()
                    .zip(previous)
                    .zip(shift.poses(&c, time + period))
                {
                    assert!(p.translation.abs_diff_eq(repeat.translation, 0.00001));
                    assert!(
                        p.translation.distance(old.translation)
                            < period / 1200. * 2.5 * c.cargo.y + 0.00001
                    );
                }
                previous = poses;
            }
            for counts in [seated, crossing, released] {
                assert!(counts.iter().all(|&n| n > 3));
            }
        }
    }
    assert!(depots > 0);
}

#[test]
fn twist_locks_seat_on_the_end_posts_without_roof_fighting() {
    let load = container(0);
    // Only the box lid occupies the upper plane. Recess end posts slightly.
    assert_eq!(
        load.points
            .as_chunks::<3>()
            .0
            .iter()
            .filter(|triangle| triangle.iter().all(|p| p[1] == 1.))
            .count(),
        2
    );
    let head = spreader();
    for x in [-1., 1.] {
        for z in [-1., 1.] {
            assert!(
                head.points
                    .iter()
                    .any(|v| v[1] == 0. && v[0] * x > 0.45 && v[2] * z > 0.45)
            );
        }
    }
}

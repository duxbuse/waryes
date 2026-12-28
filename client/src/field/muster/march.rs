//! Distance-driven gait for marching, boarding and dismounting squads.
use super::*;
use infantry::{PARADE_FILES, ParadePart};
use isle_rules::catalog::UnitType;

#[derive(Clone, Copy)]
pub(in crate::field) struct Passage {
    pub door: Vec3,
    pub outside: Vec3,
    /// Zero when mounted and one when formed up on the ground.
    pub progress: f32,
    pub departing: bool,
}

struct Stride {
    pose: Transform,
    remaining: f32,
}

impl Passage {
    fn soldier(self, root: Transform, i: usize, count: usize) -> Option<Stride> {
        // The same member follows the same path in either direction. Even a
        // removal halfway through unloading only turns the visible men back.
        // A small team lines up to the left of its ride. Larger squads
        // turn right around its nose, filling each rank from right to left.
        let rank = if count > PARADE_FILES {
            let file = i % PARADE_FILES;
            (i - file + PARADE_FILES).min(count) - 1 - file
        } else {
            i
        };
        let progress = squads::file_progress(self.progress, rank, count);
        if progress <= 0. {
            return None;
        }
        let goal = root.transform_point(infantry::parade_slot(i, count));
        if progress >= 1. {
            return Some(Stride {
                pose: root.with_translation(goal),
                remaining: 0.,
            });
        }
        let ramp = (self.outside - self.door).with_y(0.);
        // All carriers park facing down the yard. A rear ramp points north,
        // a side hatch points west. Follow the left track to the soldier's
        // rank before fanning out, keeping the entire file clear of the hull.
        let rear = ramp.z < -ramp.x.abs();
        let left = if rear { Vec3::Y.cross(ramp) } else { ramp };
        let flank = if rear {
            self.outside + left * 1.6
        } else {
            self.outside
        };
        let forward = Vec3::Y.cross(left).normalize_or_zero();
        let turn = flank + forward * (goal - flank).dot(forward).max(0.);
        let route = [self.door, self.outside, flank, turn, goal];
        let length: f32 = route.windows(2).map(|p| p[0].distance(p[1])).sum();
        let sample = |mut distance: f32| {
            for pair in route.windows(2) {
                let segment = pair[0].distance(pair[1]);
                if segment > 0. && distance < segment {
                    return pair[0].lerp(pair[1], distance / segment);
                }
                distance -= segment;
            }
            goal
        };
        let distance = length * (progress / 0.87).min(1.);
        let radius = root.scale.x * 0.53;
        let mut direction = sample(distance + radius) - sample((distance - radius).max(0.));
        if self.departing {
            direction = -direction;
        }
        let turn = ((progress - 0.82) / 0.18).clamp(0., 1.);
        let facing = Quat::from_rotation_y(-direction.z.atan2(direction.x));
        let pose = Transform::from_translation(sample(distance))
            .with_rotation(facing.slerp(root.rotation, turn * turn * (3. - 2. * turn)))
            .with_scale(root.scale);
        let remaining = length - distance;
        Some(Stride {
            pose,
            remaining: if self.departing {
                -remaining
            } else {
                remaining
            },
        })
    }
}

#[derive(Default)]
pub(in crate::field) struct March {
    parts: HashMap<(usize, ParadePart), Option<usize>>,
}

impl March {
    // Only cache poses and uniforms that occur in each division. Every
    // member with the same kit and livery uses the same equipment handles.
    pub(in crate::field) fn prepare(
        &mut self,
        faction: usize,
        data: &UnitType,
        store: &mut impl FnMut(Mesh) -> usize,
    ) {
        let mut register = |part: ParadePart, _: Transform| {
            self.parts.entry((faction, part)).or_insert_with(|| {
                part.mesh(faction).map(|mut mesh| {
                    occlusion::shade(&mut mesh);
                    store(mesh)
                })
            });
        };
        for i in 0..models::troop_count(data) as usize {
            for step in 0..STEPS {
                infantry::parade_member(data, i, Some(step), 0., &mut register);
            }
            for level in 0..=CROUCH_STEPS {
                infantry::parade_member(
                    data,
                    i,
                    None,
                    level as f32 / CROUCH_STEPS as f32,
                    &mut register,
                );
            }
        }
    }

    pub(in crate::field) fn draw(
        &self,
        faction: usize,
        data: &UnitType,
        root: Transform,
        remaining: f32,
        mut place: impl FnMut(usize, Transform),
    ) {
        for i in 0..models::troop_count(data) as usize {
            self.member(faction, data, i, root, remaining, &mut place);
        }
    }

    pub(in crate::field) fn transfer(
        &self,
        faction: usize,
        data: &UnitType,
        root: Transform,
        passage: Passage,
        mut place: impl FnMut(usize, Transform),
    ) {
        let count = models::troop_count(data) as usize;
        for i in 0..count {
            if let Some(step) = passage.soldier(root, i, count) {
                // The parade rig already includes the soldier's formation offset.
                let pose =
                    step.pose * Transform::from_translation(-infantry::parade_slot(i, count));
                self.member(faction, data, i, pose, step.remaining, &mut place);
            }
        }
    }

    fn member(
        &self,
        faction: usize,
        data: &UnitType,
        i: usize,
        root: Transform,
        remaining: f32,
        mut place: impl FnMut(usize, Transform),
    ) {
        // Signed distance keeps the boots moving forward on the way out.
        let stride = 4. * models::HALF_STEP * root.scale.x;
        let cycles = remaining / stride;
        let settled = (1. - cycles.abs() / 0.19).clamp(0., 1.);
        let phase = 0.045 * (i as f32 * 2.4).sin() - cycles;
        let step =
            (settled == 0.).then(|| (phase.rem_euclid(1.) * STEPS as f32).round() as usize % STEPS);
        infantry::parade_member(data, i, step, settled, |part, at| {
            if let Some(mesh) = self.parts[&(faction, part)] {
                place(mesh, root * at)
            }
        });
    }
}

#[test]
fn passengers_file_through_one_door_and_can_reverse_midway() {
    let passage = Passage {
        door: vec3(0., 0.25, -2.),
        outside: vec3(-1., 0., -2.),
        progress: 0.,
        departing: false,
    };
    let root = Transform::from_xyz(-1.2, 0., 1.)
        .with_rotation(Quat::from_rotation_y(-1.41))
        .with_scale(Vec3::splat(0.25));
    let file = |progress, departing| {
        let state = Passage {
            progress,
            departing,
            ..passage
        };
        (0..8)
            .filter_map(|i| state.soldier(root, i, 8))
            .collect::<Vec<_>>()
    };
    assert!(file(0., false).is_empty());
    assert!(file(0., true).is_empty());
    let first = file(0.001, false);
    assert_eq!(first.len(), 1);
    assert!(first[0].pose.translation.distance(passage.door) < 0.03);
    let leaving = file(0.25, true);
    let arriving = file(0.25, false);
    assert!((2..8).contains(&arriving.len()));
    assert_eq!(arriving.len(), leaving.len());
    for (a, b) in arriving.iter().zip(leaving) {
        assert_eq!(a.pose.translation, b.pose.translation);
        assert!((a.pose.rotation * Vec3::X).dot(b.pose.rotation * Vec3::X) < -0.99);
    }
    assert_eq!(file(1., true).len(), 8);
}

#[test]
fn rear_ramps_route_soldiers_around_the_track() {
    let mut passage = Passage {
        door: vec3(0., 0.67, -1.8),
        outside: vec3(0., 0., -2.89),
        progress: 0.,
        departing: false,
    };
    let root = Transform::from_xyz(-0.5, 0., 4.2)
        .with_rotation(Quat::from_rotation_y(-1.41))
        .with_scale(Vec3::splat(0.48));
    // Fill the end of each rank first so the rest of the squad never
    // needs to walk through a soldier who has already taken his place.
    passage.progress = 0.04;
    assert!(passage.soldier(root, 2, 8).is_some());
    assert!(passage.soldier(root, 0, 8).is_none());
    for t in 1..=120 {
        passage.progress = t as f32 / 120.;
        for i in 0..8 {
            if let Some(step) = passage.soldier(root, i, 8) {
                let feet = step.pose.translation;
                if feet.z.abs() < 1.8 {
                    assert!(feet.x < -1.5, "inside carrier at {feet:?}");
                    assert!(feet.y.abs() < 1e-5);
                }
            }
        }
    }
}

#[test]
fn approaching_soldiers_step_independently_then_match_the_parked_squad() {
    let mut meshes = Vec::new();
    let (gallery, _) = preview::Gallery::new(|mesh| {
        meshes.push(mesh);
        meshes.len() - 1
    });
    let mut squads = std::collections::BTreeSet::new();
    for division in &catalog().divisions {
        let faction = usize::from(division.faction != "sdf");
        for entry in &division.roster {
            if models::classify(&catalog().units[entry.unit]).squad() {
                squads.insert((faction, entry.unit));
            }
        }
    }
    assert!(squads.len() > 1);
    for (faction, unit) in squads {
        let count = models::troop_count(&catalog().units[unit]) as usize;
        let pose = Transform::from_xyz(0., 0., 3.).with_scale(Vec3::splat(4.));
        let draw = |distance| {
            let mut parts = Vec::new();
            gallery.march(unit, faction, pose, distance, |mesh, transform| {
                parts.push((mesh, transform))
            });
            parts
        };
        let stride =
            4. * models::HALF_STEP * pose.scale.x * gallery.normalization(unit, faction).scale.x;
        let early = draw(2. * stride);
        let late = draw(1.5 * stride);
        assert_eq!(late, draw(-0.5 * stride));
        let mut formed = Vec::new();
        let passage = Passage {
            door: vec3(0., 0.3, -3.),
            outside: vec3(-1., 0., -3.),
            progress: 1.,
            departing: true,
        };
        gallery.transfer(unit, faction, pose, passage, |mesh, at| {
            formed.push((mesh, at))
        });
        let resting = draw(0.);
        assert_eq!(formed.len(), resting.len());
        for ((a, before), &(b, after)) in formed.into_iter().zip(&resting) {
            assert_eq!(a, b);
            assert!(before.translation.abs_diff_eq(after.translation, 1e-5));
            assert!(before.rotation.dot(after.rotation).abs() > 0.999999);
            assert_eq!(before.scale, after.scale);
        }
        assert!(early.len() >= count * 2);
        assert_eq!(
            early.iter().zip(&late).filter(|(a, b)| a.0 != b.0).count(),
            count
        );
        let idle = gallery.parked(unit, faction);
        let mut reference = preview::positions(&meshes[idle.mesh]).map(|p| pose.transform_point(p));
        for (mesh, at) in resting {
            for p in preview::positions(&meshes[mesh]) {
                assert!(at.transform_point(p).distance(reference.next().unwrap()) < 0.001);
            }
        }
        assert!(reference.next().is_none());
    }
}

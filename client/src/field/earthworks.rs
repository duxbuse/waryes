//! Field-built defences keep their original heading and footprint through a
//! witnessed loss. A ruin learned through a later sighting has no animation.
use super::*;
use isle_rules::{Outcome, Site};

// The local X axis points out of the firing slit. Site dimensions are
// [frontage, depth], so exchange them before rotating a field dust bank.
pub(super) fn footprint(g: &Game, pos: Point) -> Option<(Vec2, Vec2)> {
    if let Some(id) = g.map().structure_at(pos) {
        let (_, size, _) = g.map().roof(id)?;
        return Some((Vec2::from(size) * 0.5, Vec2::X));
    }
    if pos == g.map().entries[g.team()][0] {
        return None;
    }
    let state = g.state();
    let i = state.defenses.iter().rposition(|d| d.pos == pos)?;
    let site = state.building(g.map().site_count() + i)?;
    (site.hp == 0.).then(|| {
        (
            Vec2::from(site.size).yx() * 0.5,
            Vec2::from_angle(site.heading),
        )
    })
}

pub(super) struct Rig {
    intact: usize,
    ruin: usize,
    wall: usize,
    top: usize,
    floor: usize,
    debris: usize,
    loose: usize,
}

impl Rig {
    pub(super) fn new(heavy: bool, store: &mut impl FnMut(Mesh) -> usize) -> Self {
        let shade = |mut mesh: Mesh| {
            occlusion::shade(&mut mesh);
            mesh
        };
        let [_, wall, top] = models::earthwork_parts(heavy, false, false);
        let [floor, debris, loose] = models::earthwork_parts(heavy, true, false).map(shade);
        // Bake the settled mesh from the same shaded sections. At rest the
        // ruin returns to a single slot without a colour or silhouette pop.
        let mut ruin = floor.clone();
        ruin.merge(&debris).unwrap();
        ruin.merge(&loose).unwrap();
        Self {
            intact: store(shade(models::earthwork(heavy, false))),
            ruin: store(ruin),
            wall: store(shade(wall)),
            top: store(shade(top)),
            floor: store(floor),
            debris: store(debris),
            loose: store(loose),
        }
    }

    pub(super) fn draw(
        &self,
        g: &Game,
        site: Site,
        pose: Transform,
        place: &mut impl FnMut(usize, Transform, u32),
    ) {
        if site.hp > 0. {
            place(self.intact, pose, 0);
            return;
        }
        let loss = g.feedback.active.iter().rev().find(|fx| {
            fx.event.impact.is_some_and(|hit| {
                hit.unit.is_none() && hit.outcome == Outcome::Destroyed && hit.pos == site.pos
            })
        });
        let Some(fx) = loss.filter(|fx| fx.impact_age() < feedback::GROUND_LOSS_DURATION) else {
            place(self.ruin, pose, 0);
            return;
        };
        let age = fx.impact_age();
        if age < 0. {
            place(self.intact, pose, 0);
            return;
        }
        let side = if feedback::shot_seed(fx.event.id) < 0.5 {
            -1.
        } else {
            1.
        };
        let [wall, top, debris, loose] = fall(site.heavy, age, side);
        place(self.floor, pose, 0);
        for (part, local) in [
            (self.wall, wall),
            (self.top, top),
            (self.debris, debris),
            (self.loose, loose),
        ] {
            place(part, pose * local, 0);
        }
    }
}

fn fall(heavy: bool, age: f32, side: f32) -> [Transform; 4] {
    let progress = |start: f32, end: f32| ((age - start) / (end - start)).clamp(0., 1.);
    let tilt = |pivot: Vec3, rotation: Quat, offset: Vec3| {
        Transform::from_translation(pivot - rotation * pivot + offset).with_rotation(rotation)
    };
    // The skirt shears first. The bunker roof twists off its supports,
    // while the lighter sandbags tip inwards over the firing step.
    let t = progress(0.02, 0.59).powi(2);
    let wall = tilt(
        Vec3::Y * 0.5,
        Quat::from_rotation_x(side * 0.22 * t) * Quat::from_rotation_z(-0.19 * t),
        vec3(0.24, if heavy { -2.55 } else { -2. }, side * 0.15) * t,
    );
    let t = progress(0.08, 0.74).powi(2);
    let top = if heavy {
        tilt(
            Vec3::Y * 1.68,
            Quat::from_rotation_x(-side * 0.29 * t) * Quat::from_rotation_z(0.40 * t),
            vec3(-0.38, -3.9, side * 0.26) * t,
        )
    } else {
        tilt(
            Vec3::X * 0.71,
            Quat::from_rotation_z(1.22 * t),
            Vec3::NEG_Y * t,
        )
    };

    // The hatch fragment (or loose bags) bounces after the first stones
    // settle. Both trajectories end at the authored, scorched positions.
    let t = progress(0.15, 0.63);
    let debris = Transform::from_xyz(0., t * (1. - t) * 0.64, 0.);
    let t = progress(0.32, 0.81);
    let hop = t * (1. - t);
    let loose = tilt(
        vec3(-0.47, 0.33, 0.36),
        Quat::from_rotation_z(-0.77 * hop),
        vec3(0.8, if heavy { 1.44 } else { 0.82 }, -side * 0.62) * hop,
    );
    [wall, top, debris, loose]
}

#[cfg(test)]
mod tests {
    use super::*;
    use isle_rules::{CombatEvent, Defense, Impact};

    #[test]
    fn earthwork_dust_follows_the_frontage_and_skips_concealed_sites() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        let pos = [-3480., 812.];
        let heading = 0.71;
        g.view.state.defenses.push(Defense {
            pos,
            heading,
            heavy: false,
        });
        g.view.state.buildings.push(0.);
        let (half, axis) = footprint(&g, pos).unwrap();
        assert_eq!(half, vec2(2., 4.));
        assert_eq!(axis, Vec2::from_angle(heading));
        let hidden = g.map().entries[g.team()][0];
        g.view.state.defenses.last_mut().unwrap().pos = hidden;
        assert!(footprint(&g, pos).is_none());
        assert!(footprint(&g, hidden).is_none());
    }

    #[test]
    fn earthwork_walls_clear_the_surface_before_the_settled_mesh_takes_over() {
        for heavy in [false, true] {
            let [_, wall, top] = models::earthwork_parts(heavy, false, false);
            for side in [-1., 1.] {
                let [body, crown, debris, loose] = fall(heavy, 0.86, side);
                for (section, pose) in [(&wall, body), (&top, crown)] {
                    assert!(
                        section
                            .triangles()
                            .unwrap()
                            .flat_map(|t| t.vertices)
                            .all(|p| pose.transform_point(p).y < 0.)
                    );
                }
                assert_eq!([debris, loose], [Transform::IDENTITY; 2]);
            }
        }
    }

    #[test]
    fn only_witnessed_earthworks_lose_power_and_fold_into_their_own_ruins() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        g.zoom = g.zoom_for_width(120.);
        for heavy in [false, true] {
            let pos = if heavy {
                [-3460., 812.]
            } else {
                [-3420., 812.]
            };
            let id = g.state().buildings.len();
            g.view.state.defenses.push(Defense {
                pos,
                heading: 0.71,
                heavy,
            });
            g.view.state.buildings.push(0.);
            let site = g.state().building(id).unwrap();
            let mut meshes = Vec::new();
            let rig = Rig::new(heavy, &mut |mesh| {
                meshes.push(mesh);
                meshes.len() - 1
            });
            let pose = Transform::from_xyz(3., 2., -4.)
                .with_rotation(Quat::from_rotation_y(-site.heading))
                .with_scale(earthwork_scale(site.size, heavy, g.scale()));
            let draw = |game: &Game, site| {
                let mut pieces = Vec::new();
                rig.draw(game, site, pose, &mut |part, pose, _| {
                    pieces.push((part, pose))
                });
                pieces
            };
            let lit = |part: usize| {
                let Some(bevy::mesh::VertexAttributeValues::Float32x2(finishes)) =
                    meshes[part].attribute(Mesh::ATTRIBUTE_UV_1)
                else {
                    panic!()
                };
                finishes.iter().any(|[coating, _]| *coating == 4.)
            };
            let live = draw(&g, Site { hp: 1., ..site });
            assert_eq!(live.len(), 1);
            assert!(lit(live[0].0));
            let unseen = draw(&g, site);
            assert_eq!(unseen.len(), 1);
            assert!(!lit(unseen[0].0));
            let event = CombatEvent {
                id: id as u32,
                tick: 1,
                source: None,
                impact: Some(Impact {
                    pos,
                    unit: None,
                    outcome: Outcome::Destroyed,
                }),
            };
            g.feedback.playback(&[event], 0., true);
            let contact = draw(&g, site);
            assert!(contact.len() > 1, "a witnessed hit should break the wall");
            assert!(contact.iter().all(|&(part, _)| !lit(part)));
            g.feedback.active[0].age = 0.34;
            let falling = draw(&g, site);
            assert_ne!(falling, contact);
            assert!(falling.iter().filter(|(_, p)| *p != pose).count() >= 2);
            g.feedback.active[0].age = feedback::GROUND_LOSS_DURATION;
            assert_eq!(draw(&g, site), unseen);
            g.feedback.active[0].age = 0.34;
            assert_eq!(draw(&g, site), falling);
            assert_eq!(
                draw(
                    &g,
                    Site {
                        pos: [5., 5.],
                        ..site
                    }
                ),
                unseen
            );
            g.feedback.active.clear();
        }
    }
}

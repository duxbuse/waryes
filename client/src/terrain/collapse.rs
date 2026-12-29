//! The permanent rubble replaces a lost site at the simulation tick.
//! Recover the upper walls and roof for the short fall witnessed by this seat.
use super::*;
use isle_rules::Outcome;

const DURATION: f32 = 0.82;

#[derive(Default)]
pub(super) struct Collapses(Vec<Collapse>);

struct Collapse {
    site: usize,
    event: u32,
    sections: Vec<(Slab, Vec<Entity>)>,
}

struct Slab {
    pivot: Vec3,
    axis: Vec3,
    delay: f32,
    drop: f32,
}

impl Slab {
    fn pose(&self, age: f32) -> Transform {
        let t = ((age - self.delay) / (DURATION - self.delay)).clamp(0., 1.);
        let rotation = Quat::from_axis_angle(self.axis, t * (0.28 + 1.8 * self.delay));
        let fall = Vec3::Y * (self.drop * t * t);
        Transform::from_rotation(rotation)
            .with_translation(self.pivot - rotation * self.pivot - fall)
    }
}

impl Collapses {
    pub(super) fn update(
        &mut self,
        game: &Game,
        board: &Board,
        commands: &mut Commands,
        mut spawn: impl FnMut(&mut Commands, Geometry) -> Vec<Entity>,
    ) {
        let mut previous = std::mem::take(&mut self.0);
        for fx in &game.feedback.active {
            let Some(hit) = fx.event.impact else { continue };
            if hit.unit.is_some() || hit.outcome != Outcome::Destroyed {
                continue;
            }
            let age = fx.impact_age();
            if !(0.0..DURATION).contains(&age)
                || game.metres_per_pixel() > 1.5
                || !game
                    .visible_world()
                    .inflate(0.4)
                    .contains(Vec2::from(hit.pos) * game.scale())
            {
                continue;
            }
            let Some(site) = game
                .map()
                .structure_at(hit.pos)
                .filter(|&id| game.destroyed(id))
            else {
                continue;
            };
            let event = fx.event.id;
            let collapse = if let Some(i) = previous
                .iter()
                .position(|c| c.site == site && c.event == event)
            {
                previous.swap_remove(i)
            } else {
                let sections = fracture(board, site)
                    .into_iter()
                    .map(|(slab, geo)| (slab, spawn(commands, geo)))
                    .collect();
                Collapse {
                    site,
                    event,
                    sections,
                }
            };
            for (slab, entities) in &collapse.sections {
                let pose = slab.pose(age);
                for &entity in entities {
                    commands.entity(entity).insert(pose);
                }
            }
            self.0.push(collapse);
        }
        for obsolete in previous {
            for (_, entities) in obsolete.sections {
                for entity in entities {
                    commands.entity(entity).despawn();
                }
            }
        }
    }
}

// Split once, using the authored faces instead of generic blocks. Only rigid
// transforms change during playback. Street furniture and neighbours stay put.
fn fracture(board: &Board, site: usize) -> Vec<(Slab, Geometry)> {
    let Some((pos, size, town)) = board.map.roof(site) else {
        return vec![];
    };
    let mut geo = Geometry::default();
    let intact = Board::new(board.id);
    if board.map.facility_name(site).is_some() {
        intact.facilities(&mut geo);
    } else {
        intact.intact_roof(&mut geo, site, town);
    }
    if let Some(cut) = board.collapsed.iter().find(|cut| cut.site == site) {
        cut.apply(board, &mut geo, [0, 0], true);
    }
    let centre = Vec2::from(pos) / board.scale;
    let half = Vec2::from(size) / (2. * board.scale);
    let pivot = point(centre, board.surface(centre));
    let mut parts: [Batch; 4] = default();
    for (source, lamp) in [(geo.land, false), (geo.fire, true)] {
        for i in (0..source.points.len()).step_by(3) {
            let [a, b, c] = [0, 1, 2].map(|j| Vec3::from(source.points[i + j]));
            let mid = (a + b + c) / 3. - pivot;
            if mid.y * board.scale < 0.65 || mid.xz().abs().cmpgt(half * 1.1).any() {
                continue;
            }
            let index = usize::from(mid.x > 0.) + 2 * usize::from(mid.z > 0.);
            let part = &mut parts[index];
            if lamp {
                // Cut power immediately. Keep the panes as dark, opaque
                // glass attached to the same slab until it hits the ground.
                part.tri(a, b, c, 0x202631);
            } else {
                part.points.extend_from_slice(&source.points[i..i + 3]);
                part.normals.extend_from_slice(&source.normals[i..i + 3]);
                part.colors.extend_from_slice(&source.colors[i..i + 3]);
            }
        }
    }
    parts
        .into_iter()
        .enumerate()
        .filter_map(|(i, mut land)| {
            if land.points.is_empty() {
                return None;
            }
            let drop = land
                .points
                .iter()
                .map(|&p| Vec3::from(p).distance(pivot))
                .fold(0., f32::max);
            let axis = vec3(
                if i < 2 { 1. } else { -1. },
                0.,
                if i % 2 == 0 { -1. } else { 1. },
            )
            .normalize();
            let delay = [0.02, 0.14, 0.08, 0.20][(i + site) % 4];
            let slab = Slab {
                pivot,
                axis,
                delay,
                drop: drop + 0.4 / board.scale,
            };
            land.architecture(0, board.id);
            Some((
                slab,
                Geometry {
                    land,
                    grain_scale: Some(board.scale * 3.),
                    ..default()
                },
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_go_dark_but_stay_attached_to_the_falling_wall() {
        let board = Board::new(0);
        let id = board
            .map
            .buildings
            .iter()
            .position(|site| site.name == "Marlfield")
            .unwrap();
        let mut intact = Geometry::default();
        board.intact_roof(&mut intact, id, id);
        let pieces = fracture(&board, id);
        assert!(!intact.fire.points.is_empty());
        assert!(pieces.iter().all(|(_, geo)| geo.fire.points.is_empty()));
        let pane = &intact.fire.points[..3];
        assert!(pieces.iter().any(|(_, geo)| {
            geo.land
                .points
                .as_chunks::<3>()
                .0
                .iter()
                .enumerate()
                .any(|(i, tri)| {
                    tri == pane && geo.land.colors[i * 3][..3].iter().all(|&v| v < 0.05)
                })
        }));
    }

    #[test]
    fn a_witnessed_collapse_divides_the_original_roof_and_settles_below_the_rubble() {
        let board = Board::new(0);
        let landmark = board.map.structure_at(board.map.buildings[0].pos).unwrap();
        let (_, _, town) = board.map.roof(landmark).unwrap();
        let house = (board.map.buildings.len()..board.map.site_count())
            .find(|&site| {
                board
                    .map
                    .roof(site)
                    .is_some_and(|(_, _, district)| district == town)
            })
            .unwrap();
        for id in [landmark, house] {
            let pieces = fracture(&board, id);
            assert!(
                pieces.len() >= 2,
                "site {id} had {} fragments",
                pieces.len()
            );
            let mut heights = vec![];
            for (slab, mesh) in pieces {
                let start = slab.pose(0.);
                let falling = slab.pose(0.44);
                let end = slab.pose(DURATION);
                let mut top = 0_f32;
                for p in mesh.land.points {
                    let p = Vec3::from(p);
                    assert!(start.transform_point(p).distance(p) * board.scale < 0.02);
                    assert!(end.transform_point(p).y <= slab.pivot.y);
                    top = top.max(p.y - slab.pivot.y);
                }
                assert!(top * board.scale > 1.);
                heights.push((falling.transform_point(slab.pivot).y - slab.pivot.y) * board.scale);
            }
            assert!(heights.iter().any(|&a| (a - heights[0]).abs() > 0.1));
        }
    }
}

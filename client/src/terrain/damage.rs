//! The persistent ground batches are too coarse for a shell hole. Clip the
//! original surface and plant roots with one spatial lookup, then fill the
//! opening with a lit mesh as the impact throws soil out of the bowl.
use super::*;
use bevy::{
    asset::RenderAssetUsages,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use isle_rules::Outcome;
use maps::Crater;
use std::collections::BTreeMap;
use woods::{byte, pattern};

const SIDE: usize = 128;

pub(super) fn mask(holes: &[Crater]) -> Image {
    // One texel per cell stores the first circle and a link to overflow
    // texels. The shader only walks circles touching the current cell.
    let width = SIDE;
    let mut pixels = vec![[0u32; 4]; width * width];
    let cell =
        |p: f32| (((p / maps::PLAYABLE_SIZE as f32 + 0.5) * SIDE as f32) as usize).min(SIDE - 1);
    for c in holes {
        // Zero denotes an empty cell. A strike at first contact must not
        // replace the head of another crater's linked list.
        if c.radius <= 0. {
            continue;
        }
        let [x, z] = c.pos.map(|v| cell(v - c.radius));
        let [u, w] = c.pos.map(|v| cell(v + c.radius));
        for j in z..=w {
            for i in x..=u {
                let index = i + j * SIDE;
                let prev = pixels[index];
                let next = if prev[2] != 0 {
                    pixels.push(prev);
                    (pixels.len() - 1) as u32
                } else {
                    0
                };
                pixels[index] = [
                    c.pos[0].to_bits(),
                    c.pos[1].to_bits(),
                    c.radius.powi(2).to_bits(),
                    next,
                ];
            }
        }
    }
    let height = pixels
        .len()
        .div_ceil(width)
        .max(2 * SIDE)
        .next_power_of_two();
    pixels.resize(width * height, [0; 4]);
    Image::new(
        Extent3d {
            width: width as u32,
            height: height as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels
            .into_iter()
            .flatten()
            .flat_map(u32::to_le_bytes)
            .collect(),
        TextureFormat::Rgba32Uint,
        RenderAssetUsages::all(),
    )
}

struct Opening {
    target: Crater,
    start: f32,
    event: u32,
}

impl Opening {
    fn radius(&self, age: f32) -> f32 {
        // Fast initial cut, then a slowing front as the soil falls back.
        // An existing bowl only gains the newly excavated annulus.
        let travel = self.target.radius - self.start;
        let seconds = (0.16 + 0.016 * travel).min(0.42);
        let t = (age / seconds).clamp(0., 1.);
        if t == 0. {
            self.start
        } else {
            self.target.radius - travel * (1. - t).powi(2)
        }
    }

    fn clod_lift(&self, radius: f32) -> f32 {
        // Carry loose soil up with the advancing lip. It returns to the
        // ground at the same positions used for the permanent debris.
        let run = radius - self.start;
        run * (1. - run / (self.target.radius - self.start))
    }
}

#[derive(Default)]
pub(super) struct Ground {
    holes: Vec<Crater>,
    openings: Vec<Opening>,
    tiles: BTreeMap<[i32; 2], (Vec<Crater>, Vec<Entity>)>,
}

impl Ground {
    fn displayed(&mut self, holes: &[Crater], effects: &[crate::feedback::Effect]) -> Vec<Crater> {
        let mut shown = holes.to_vec();
        let mut next = Vec::new();
        for (i, hole) in shown.iter_mut().enumerate() {
            if self.holes.get(i) == Some(hole) {
                continue;
            }
            // The filtered list can gain an older crater anywhere. Only an
            // observed ground impact can start an excavation at this site.
            let previous = self
                .holes
                .iter()
                .find(|c| c.pos == hole.pos)
                .map_or(0., |c| c.radius);
            if previous >= hole.radius {
                continue;
            }
            let prior = self.openings.iter().find(|o| o.target.pos == hole.pos);
            let active = prior.filter(|o| o.target == *hole);
            // The rules merge impacts near the old centre, even if a
            // previous hit has not finished widening the displayed rim.
            let merge = prior.map_or(previous, |o| o.target.radius) * 0.8;
            let Some(fx) = effects.iter().rev().find(|fx| {
                if let Some(o) = active {
                    return fx.event.id == o.event;
                }
                fx.event.impact.is_some_and(|hit| {
                    hit.unit.is_none()
                        && matches!(hit.outcome, Outcome::Miss | Outcome::Detonation { .. })
                        && Vec2::from(hit.pos).distance_squared(Vec2::from(hole.pos))
                            <= merge * merge
                })
            }) else {
                continue;
            };
            let opening = Opening {
                target: *hole,
                start: active.map_or(previous, |o| o.start),
                event: fx.event.id,
            };
            hole.radius = opening.radius(fx.impact_age());
            if hole.radius < opening.target.radius {
                next.push(opening);
            }
        }
        self.openings = next;
        shown
    }

    pub(super) fn update(
        &mut self,
        g: &Game,
        changed: bool,
        mut replace: impl FnMut(Vec<Entity>, Geometry) -> Vec<Entity>,
    ) -> Option<Image> {
        let holes = if g.in_match() {
            g.state().terrain.craters()
        } else {
            &[]
        };
        if !changed && self.holes == holes {
            return None;
        }
        if changed {
            self.openings.clear();
        }
        let shown = self.displayed(holes, &g.feedback.active);
        if !changed && self.holes == shown {
            return None;
        }
        let image = (self.holes != shown).then(|| mask(&shown));
        self.holes = shown;
        let mut tiles = BTreeMap::<_, Vec<_>>::new();
        // The rim can cross a tile boundary. Track neighbouring cuts
        // there too, but emit each bowl only on its centre tile.
        let tile = |x: f32| (x / 400.).floor() as i32;
        for &c in &self.holes {
            if c.radius <= 0. {
                continue;
            }
            let reach = c.radius + 1.6 * Crater::MAX_RADIUS;
            let [x, z] = c.pos.map(|v| tile(v - reach));
            let [u, w] = c.pos.map(|v| tile(v + reach));
            for j in z..=w {
                for i in x..=u {
                    tiles.entry([i, j]).or_default().push(c);
                }
            }
        }
        self.tiles.retain(|key, (old, ids)| {
            if !changed && tiles.get(key) == Some(old) {
                tiles.remove(key);
                true
            } else {
                replace(std::mem::take(ids), Geometry::default());
                false
            }
        });
        for (key, group) in tiles {
            let mut geo = Geometry {
                grain_scale: Some(3600.),
                ..default()
            };
            for &hole in &group {
                if hole.pos.map(tile) == key {
                    let lift = self
                        .openings
                        .iter()
                        .find(|o| o.target.pos == hole.pos)
                        .map_or(0., |o| o.clod_lift(hole.radius));
                    bowl(&mut geo.land, maps::get(g.map_id()), hole, &group, lift);
                }
            }
            if !geo.land.points.is_empty() {
                self.tiles.insert(key, (group, replace(vec![], geo)));
            }
        }
        image
    }
}

fn bowl(mesh: &mut Batch, map: &Map, hole: Crater, group: &[Crater], lift: f32) {
    const SIDES: i32 = 36;
    let start = mesh.points.len();
    let centre = Vec2::from(hole.pos);
    let seed = pattern(centre.floor().as_ivec2());
    // The simulation already has the complete hole. Cut the original
    // surface only to the depth reached by the visible bowls this frame.
    let neighbours: Vec<_> = group
        .iter()
        .filter(|c| {
            c.pos != hole.pos && centre.distance(Vec2::from(c.pos)) < 1.6 * hole.radius + c.radius
        })
        .collect();
    let depth = |p: Vec2| {
        neighbours
            .iter()
            .map(|c| c.depth(p.into()))
            .fold(hole.depth(p.into()), f32::max)
    };
    let point_at =
        |p: Vec2, rise: f32| point(p, map.height(p.into()) - depth(p) + rise) / water::METRES;
    let floor = point_at(centre, 0.);
    let spoke = |i| {
        let key = pattern(ivec2(seed as i32, i));
        let ray = Vec2::from_angle(-std::f32::consts::TAU * i as f32 / SIDES as f32);
        let jag = byte(key, 0);
        let soil = 0.83 + byte(key, 1) * 0.34;
        let lip = (0.04 * hole.radius).min(0.6) * (0.65 + jag);
        let ring = |fraction: f32, h: f32, colour| {
            let p = centre + ray * (fraction * hole.radius);
            // A neighbouring excavation can cut through this rim.
            let extra = (depth(p) - hole.depth(p.into())).max(0.);
            let cut = (extra / 0.55).min(1.);
            (
                point_at(p, h * (1. - cut) - 0.15 * cut),
                tint(mix(colour, 0x33281e, cut), soil),
            )
        };
        [
            ring(0.26 + jag * 0.12, 0.01, 0x322923),
            ring(0.52 + byte(key, 2) * 0.16, 0.02, 0x534031),
            ring(0.82 + jag * 0.04, lip * 0.4, 0x684834),
            ring(0.96 + jag * 0.06, lip, 0x856548),
            ring(1.05 + byte(key, 2) * 0.26, -0.06, 0x513f33),
        ]
    };
    let mut a = spoke(0);
    for i in 1..=SIDES {
        let b = spoke(i % SIDES);
        mesh.colored_tri(floor, a[0].0, b[0].0, [0x27211c, a[0].1, b[0].1]);
        for k in 1..a.len() {
            let [(p, c), (q, d), (r, e), (s, f)] = [a[k - 1], a[k], b[k], b[k - 1]];
            mesh.colored_tri(p, q, r, [c, d, e]);
            mesh.colored_tri(p, r, s, [c, e, f]);
        }
        a = b;
    }
    // Loose clods beyond the torn rim. Break up the silhouette in short
    // outward streaks rather than a second continuous ring of soil.
    for i in 0..52 {
        let key = pattern(ivec2(i, seed as i32));
        let dir = Vec2::from_angle(std::f32::consts::TAU * byte(key, 0));
        let reach = byte(key, 1);
        let size = (0.015 + byte(key, 2) * 0.043) * hole.radius * (1. - 0.65 * reach);
        let p = centre + dir * hole.radius * (1.08 + 0.45 * reach);
        if neighbours.iter().any(|c| c.contains(p.into())) || map.shore(p.into()) < 0. {
            continue;
        }
        let axis = dir * size;
        let y = 0.09 + lift * (0.32 + byte(key, 3) * 1.65);
        let a = point_at(p - axis * 1.25, y);
        let b = point_at(p + axis.perp() * 0.6, y);
        let c = point_at(p + axis, y);
        let d = point_at(p - axis.perp() * 0.55, y);
        let top = point_at(p, y + 0.03 + 0.52 * size);
        let clay = tint(0x654836, 0.66 + byte(key, 3) * 0.62);
        for (left, right) in [(a, b), (b, c), (c, d), (d, a)] {
            mesh.tri(left, right, top, clay);
        }
    }
    // Use the already resident village detail pipeline on the very first
    // strike. The static tag keeps the bowl out of both the wind and the
    // excavation discard, including in the shadow pass. A cold standalone
    // material otherwise leaves the mask open while its shader compiles.
    mesh.root(start, Vec2::splat(100.));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zero_width_cut_does_not_hide_other_craters_in_its_mask_cell() {
        let hole = Crater {
            pos: [3., 3.],
            radius: 6.,
        };
        let fresh = Crater {
            pos: [20., 3.],
            radius: 0.,
        };
        assert!(mask(&[hole]).data == mask(&[hole, fresh]).data);
    }

    #[test]
    fn another_shell_widens_the_visible_bowl_without_replaying_a_surveyed_one() {
        let first = Crater {
            pos: [12., 8.],
            radius: 6.,
        };
        let larger = Crater {
            radius: 10.,
            ..first
        };
        let known = Crater {
            pos: [4., 60.],
            radius: 4.,
        };
        let mut ground = Ground {
            holes: vec![first],
            ..default()
        };
        let mut fx = crate::feedback::Effect {
            event: isle_rules::CombatEvent {
                id: 5,
                tick: 100,
                source: None,
                impact: Some(isle_rules::Impact {
                    unit: None,
                    pos: [14., 8.],
                    outcome: Outcome::Detonation {
                        kind: isle_rules::ShellKind::Howitzer,
                        radius: 48,
                    },
                }),
            },
            age: 0.,
            flight: Default::default(),
        };
        let reported = [known, larger];
        ground.holes = ground.displayed(&reported, &[fx]);
        assert_eq!(ground.holes, [known, first]);
        fx.age = 0.09;
        ground.holes = ground.displayed(&reported, &[fx]);
        assert!((6.1..10.).contains(&ground.holes[1].radius));
        assert_eq!(ground.displayed(&reported, &[]), reported);
        assert!(ground.openings.is_empty());
    }

    #[test]
    fn the_bowl_opens_with_the_impact_and_stops_updating_when_settled() {
        let mut game = Game::default();
        game.launch(crate::Room::Practice);
        let mut ground = Ground::default();
        let update = |ground: &mut Ground, game: &Game| ground.update(game, false, |_, _| vec![]);
        let hole = Crater {
            pos: [-3475., 813.],
            radius: 6.,
        };
        update(&mut ground, &game);
        game.view.state.terrain = vec![hole].into();
        game.feedback.active.push(crate::feedback::Effect {
            event: isle_rules::CombatEvent {
                id: 1,
                tick: 10,
                source: None,
                impact: Some(isle_rules::Impact {
                    unit: None,
                    pos: hole.pos,
                    outcome: isle_rules::Outcome::Miss,
                }),
            },
            age: 0.,
            flight: Default::default(),
        });
        update(&mut ground, &game);
        assert!(ground.holes.first().is_none_or(|c| c.radius < 1.));
        for i in 1..=7 {
            let last = ground.holes.first().map_or(0., |c| c.radius);
            game.feedback.active[0].age = i as f32 / 60.;
            assert!(update(&mut ground, &game).is_some());
            let r = ground.holes[0].radius;
            assert!(r > last && r < hole.radius);
            assert!(update(&mut ground, &game).is_none(), "paused");
        }
        game.feedback.active[0].age = 0.5;
        update(&mut ground, &game);
        assert_eq!(ground.holes, [hole]);
        assert!(update(&mut ground, &game).is_none());
    }

    #[test]
    fn a_fresh_bowl_uses_the_resident_detail_pipeline_without_clipping_itself() {
        let mut land = Batch::default();
        let hole = Crater {
            pos: [-3462., 827.],
            radius: 6.,
        };
        bowl(&mut land, maps::get(0), hole, &[hole], 0.);
        assert!(!land.points.is_empty());
        assert!(land.windy, "first impact must reuse the terrain pipeline");
        assert!(land.colors.iter().all(|colour| colour[3] == 1.));
        let mesh = land.mesh();
        let Some(bevy::mesh::VertexAttributeValues::Float32x2(roots)) =
            mesh.attribute(Mesh::ATTRIBUTE_UV_1)
        else {
            panic!("crater has no static surface tag");
        };
        assert!(roots.iter().all(|uv| *uv == [100.; 2]));
    }

    #[test]
    fn terrain_destruction_mask_keeps_both_holes_across_cell_edges() {
        let holes = [-4., 4.].map(|x| Crater {
            pos: [x, 0.],
            radius: 8.,
        });
        let bytes = mask(&holes).data.unwrap();
        let word = |pixel: usize, channel: usize| {
            let start = pixel * 16 + channel * 4;
            u32::from_le_bytes(bytes[start..start + 4].try_into().unwrap())
        };
        for row in [SIDE / 2 - 1, SIDE / 2] {
            for col in [SIDE / 2 - 1, SIDE / 2] {
                let cell = row * SIDE + col;
                assert_eq!(f32::from_bits(word(cell, 0)), 4.);
                let next = word(cell, 3) as usize;
                assert!(next >= SIDE * SIDE);
                assert_eq!(f32::from_bits(word(next, 0)), -4.);
                assert_eq!(word(next, 3), 0);
            }
        }
    }
}

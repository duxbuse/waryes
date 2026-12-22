//! One outline per visible site, regardless of how many squads share it.
use super::*;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Highlight {
    Occupied(usize),
    Hovered,
    Selected,
}

fn highlights(g: &Game) -> BTreeMap<usize, Highlight> {
    let mut sites = BTreeMap::new();
    if g.can_order()
        && !g.placing()
        && g.selection_box().is_none()
        && let Some(p) = g.cursor.filter(|&p| !hud::panel_at(g, p))
        && let Some(id) = g.building_target(g.ground(p))
        // Unit tags and nearby field units take priority over a roof click.
        && match hud::hit(g, p) {
            Some(Action::Select(unit)) => g.unit(unit).is_some_and(|u| u.building == Some(id)),
            Some(_) => false,
            None => g.waypoint(p).is_none(),
        }
    {
        sites.insert(id, Highlight::Hovered);
    }
    if let Some(id) = g.selected_building {
        sites.insert(id, Highlight::Selected);
    }
    // The filtered player view also supplies replays. A building's integrity
    // alone says nothing about whether its occupants have been spotted.
    for u in &g.state().units {
        if let Some(id) = u.building
            && u.present()
        {
            if g.highlighted(u.id) {
                sites.insert(id, Highlight::Selected);
            } else {
                sites.entry(id).or_insert(Highlight::Occupied(u.team));
            }
        }
    }
    sites
}

impl Painter<'_> {
    pub(super) fn building_borders(&mut self) {
        let g = self.g;
        let scale = g.scale();
        for (id, highlight) in highlights(g) {
            let Some(site) = g.state().building(id).filter(|s| s.hp > 0.) else {
                continue;
            };
            let centre = Vec2::from(site.pos) * scale;
            let half = Vec2::from(site.size) * (0.5 * scale);
            let [bottom, top] = g
                .map()
                .roof_elevations(id)
                .map(|ys| ys.map(|y| y * scale))
                .unwrap_or_else(|| {
                    // Player-built earthworks have no authored roof.
                    let y = self.ground(centre).y;
                    [y, y + scale]
                });
            if !self
                .visible
                .inflate(half.length() + top - bottom)
                .contains(centre)
            {
                continue;
            }
            let (colour, width) = match highlight {
                Highlight::Selected => (GOLD, 2.4),
                Highlight::Hovered => (Vec3::splat(1.55), 1.9),
                Highlight::Occupied(team) => (TEAM[team], 1.65),
            };

            let (sin, cos) = site.heading.sin_cos();
            let x = vec2(sin, -cos);
            let z = vec2(cos, sin);
            // Follow the two far roof edges, then the two near foundation
            // edges. The side edges meet them at the screen's X extremes.
            let padded = half.max(Vec2::splat(9. * self.pixel)) + 2. * self.pixel;
            let (a, b) = (x * padded.x, z * padded.y);
            let mut corners = [-a - b, a - b, a + b, -a + b];
            let right = Vec2::from_angle(-g.yaw);
            let left = (0..4)
                .min_by(|&i, &j| corners[i].dot(right).total_cmp(&corners[j].dot(right)))
                .unwrap();
            corners.rotate_left(left);
            let at = |i: usize, y| {
                let p = centre + corners[i];
                vec3(p.x, y, p.y)
            };
            let path = [
                at(0, top),
                at(1, top),
                at(2, top),
                at(2, bottom),
                at(3, bottom),
                at(0, bottom),
            ];
            self.border_stroke(path, colour, width);
        }
    }

    fn border_stroke(&mut self, path: [Vec3; 6], colour: Vec3, width: f32) {
        // Join adjacent strokes in the camera plane so the corners stay
        // closed and the dark backing remains even as the camera turns.
        let normals = [0, 1, 2, 3, 4, 5].map(|i| {
            (path[(i + 1) % 6] - path[i])
                .cross(self.eye)
                .normalize_or_zero()
        });
        let joins = [0, 1, 2, 3, 4, 5].map(|i| {
            let (a, b) = (normals[(i + 5) % 6], normals[i]);
            (a + b) / (1. + a.dot(b)).max(0.5)
        });
        for (tint, w, lift) in [(INK, width + 2., 0.84), (colour, width, 0.86)] {
            let half = 0.5 * w * self.pixel;
            let edge = |i: usize| {
                let p = path[i] + self.eye * lift;
                (p - joins[i] * half, p + joins[i] * half)
            };
            for i in 0..6 {
                let (a, b) = edge(i);
                let (c, d) = edge((i + 1) % 6);
                self.ink.quad(a, b, d, c, tint);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hover_tracks_the_elevated_roof_and_ignores_a_ruin() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        let p = g.atlas_position(-4., -4.);
        let id = g.map().structure_at(p).unwrap();
        let h = g.map().roof_elevations(id).unwrap()[1] - g.map().height(p);
        for yaw in [0., 1.6, 3.1, -1.6] {
            g.yaw = yaw;
            g.zoom = g.zoom_for_width(260.);
            g.focus_point(p);
            // Aim at the roof instead of the wall. The terrain under this
            // pixel is outside the building's footprint.
            let roof = g.project(p) - Vec2::Y * (0.6 * h / g.metres_per_pixel());
            g.cursor = Some(roof);
            assert_eq!(highlights(&g).get(&id), Some(&Highlight::Hovered));
        }
        g.sim.as_mut().unwrap().buildings[id] = 0.;
        g.sync();
        assert!(highlights(&g).is_empty());
    }

    #[test]
    fn shared_garrison_follows_the_selection_and_the_players_sight() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.perform(Action::Starter);
        g.perform(Action::Vote);
        g.perform(Action::Clear);
        let p = g.atlas_position(-4., -4.);
        let id = g.map().structure_at(p).unwrap();
        let sim = g.sim.as_mut().unwrap();
        let mut squads = Vec::new();
        for u in sim
            .units
            .iter_mut()
            .filter(|u| u.owner == 0 && u.mounted.is_some())
            .take(2)
        {
            u.pos = p;
            u.mounted = None;
            u.building = Some(id);
            squads.push(u.id);
        }
        assert_eq!(squads.len(), 2);
        g.sync();
        assert_eq!(
            highlights(&g),
            BTreeMap::from([(id, Highlight::Occupied(0))])
        );
        g.perform(Action::Select(squads[0]));
        assert_eq!(highlights(&g), BTreeMap::from([(id, Highlight::Selected)]));
        // The opposing player has no eyes on this town.
        g.view.state = g.sim.as_ref().unwrap().for_seat(1);
        assert!(highlights(&g).is_empty());
    }
}

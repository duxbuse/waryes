//! Tactical contours use the same triangles as ground picking and sight.
//! Keep positions in playable metres until the renderer projects them.
use super::*;

pub(super) struct Contours {
    map: usize,
    bounds: Rect,
    pub step: u32,
    pub lines: Vec<Line>,
}

pub(super) struct Line {
    pub a: Vec2,
    pub b: Vec2,
    pub height: u32,
    pub major: bool,
}

impl Game {
    pub(super) fn cursor_terrain(&self) -> Option<Vec2> {
        let p = self.cursor.filter(|&p| !hud::panel_at(self, p))?;
        let world = Vec2::from(self.ground(p));
        (world.abs().max_element() <= self.map().size * 0.5).then_some(world)
    }

    fn update_contours(&mut self, keys: &ButtonInput<KeyCode>) {
        // The sight survey already checks the cursor, modifiers and active panels.
        if (self.sight.is_none() && !self.held(Hotkey::Elevation, keys))
            || !self.field_open()
            || self.confirm
            || self.options
            || self.guide.is_some()
            || self.airwing
            || self.history.cursor.is_none() && self.state().phase == Phase::Finished
        {
            self.contours = None;
            return;
        }
        // Aim for about 40 pixels between lines on a 20% slope.
        let step = [2, 5, 10, 20, 50, 100, 200]
            .into_iter()
            .find(|&step| step as f32 >= 6. * self.metres_per_pixel())
            .unwrap_or(200);
        let view = self.visible_world();
        if self.contours.as_ref().is_some_and(|c| {
            c.map == self.map_id()
                && c.step == step
                && c.bounds.contains(view.min)
                && c.bounds.contains(view.max)
        }) {
            return;
        }
        // Pan a little way before resampling. Cursor motion needs no rebuild.
        let bounds = view.inflate(view.size().max_element() * 0.2);
        self.contours = Some(Contours::new(self, bounds, step));
    }
}

pub(super) fn survey(mut g: ResMut<Game>, keys: Res<ButtonInput<KeyCode>>) {
    g.update_contours(&keys);
}

impl Contours {
    fn new(g: &Game, bounds: Rect, step: u32) -> Self {
        let mut result = Self {
            map: g.map_id(),
            bounds,
            step,
            lines: Vec::new(),
        };
        // The terrain grid spans -50..50 in half-unit steps. Every cell
        // splits from northwest to southeast, including saddle points.
        let lo = (bounds.min * 2.).floor().as_ivec2().max(IVec2::splat(-100));
        let hi = (bounds.max * 2.).ceil().as_ivec2().min(IVec2::splat(100));
        let grid = 0.5 / g.scale();
        let map = g.map();
        let vertex = |x, z| {
            let p = vec2(x as f32, z as f32) * grid;
            p.extend(map.height(p.into()))
        };
        for z in lo.y..hi.y {
            let mut a = vertex(lo.x, z);
            let mut b = vertex(lo.x, z + 1);
            for x in lo.x..hi.x {
                let c = vertex(x + 1, z + 1);
                let d = vertex(x + 1, z);
                result.triangle([a, b, c]);
                result.triangle([a, c, d]);
                (a, b) = (d, c);
            }
        }
        // Place crest labels first when adjacent heights compete for space.
        result
            .lines
            .sort_unstable_by_key(|line| std::cmp::Reverse(line.height));
        result
    }

    fn triangle(&mut self, mut points: [Vec3; 3]) {
        points.sort_unstable_by(|a, b| a.z.total_cmp(&b.z));
        let [low, mid, high] = points;
        // Open at the bottom so flat land and water never draw a grid.
        for n in (low.z as u32 / self.step + 1)..=high.z as u32 / self.step {
            let height = n * self.step;
            let at = |a: Vec3, b: Vec3| a.xy().lerp(b.xy(), (height as f32 - a.z) / (b.z - a.z));
            let a = at(low, high);
            let b = if height as f32 <= mid.z {
                at(low, mid)
            } else {
                at(mid, high)
            };
            if a.distance_squared(b) > 0.0001 {
                let major = n.is_multiple_of(if self.step <= 20 { 5 } else { 2 });
                self.lines.push(Line {
                    a,
                    b,
                    height,
                    major,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sight_shows_hillside_contours_and_leaves_the_reticle_clear() {
        let mut g = Game {
            board: 1,
            ..default()
        };
        g.launch(Room::Practice);
        g.perform(Action::Starter);
        let hill = [-7266.7, 3738.1];
        g.zoom = g.zoom_for_width(2000.);
        g.focus_point(hill);
        g.cursor = Some(g.project(hill));
        let mut app = App::new();
        app.insert_resource(g)
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<Image>>()
            .init_resource::<Assets<StandardMaterial>>()
            .add_systems(Update, (sight::survey, survey).chain());
        let mut check = |held: &[KeyCode], los: bool, contours: bool| {
            let mut keys = ButtonInput::default();
            for &key in held {
                keys.press(key);
            }
            app.insert_resource(keys);
            app.update();
            let g = app.world().resource::<Game>();
            assert_eq!(g.sight.is_some(), los, "{held:?}");
            assert_eq!(g.contours.is_some(), contours, "{held:?}");
            if let Some(lines) = &g.contours {
                assert!(lines.lines.iter().any(|l| l.a.distance(hill.into()) < 150.));
                let grade = hud::layout(g)
                    .iter()
                    .any(|i| i.caption().0.ends_with("% grade"));
                assert_eq!(grade, !los, "{held:?}");
            }
        };
        use KeyCode::*;
        check(&[KeyC], true, true);
        check(&[], false, false);
        check(&[ControlLeft, KeyC], false, false);
        check(&[AltRight, KeyC], true, true);
        check(&[AltRight], false, true);
    }

    #[test]
    fn contours_follow_the_playable_surface_on_every_map() {
        for board in 0..maps::COUNT {
            let g = Game { board, ..default() };
            let contours = Contours::new(&g, Rect::new(-50., -50., 50., 50.), 100);
            assert!(!contours.lines.is_empty());
            for line in contours.lines {
                assert!(line.height > 0 && line.height.is_multiple_of(100));
                for p in [line.a, line.a.midpoint(line.b), line.b] {
                    let actual = g.map().height(p.into());
                    assert!(
                        (actual - line.height as f32).abs() < 0.02,
                        "{} at {p:?} shows {} m over {actual} m",
                        g.map().name,
                        line.height
                    );
                }
            }
        }
    }

    #[test]
    fn inspecting_a_rotated_hillside_tracks_the_pointer_and_zoom_until_alt_is_released() {
        let mut g = Game {
            board: 1,
            ..default()
        };
        g.launch(Room::Practice);
        g.perform(Action::Starter);
        g.yaw = 0.1864;
        g.zoom = g.zoom_for_width(2000.);
        let p = [-7266.7, 3738.1];
        g.focus_point(p);
        g.cursor = Some(g.project(p));
        let mut keys = ButtonInput::default();
        keys.press(KeyCode::AltLeft);
        g.update_contours(&keys);
        assert!(g.cursor_terrain().unwrap().distance(p.into()) < 0.05);
        let near = g.contours.as_ref().unwrap();
        assert!(near.lines.iter().any(|l| l.a.distance(p.into()) < 150.));
        let step = near.step;
        g.zoom = 1.;
        g.cursor = Some(hud::mini(&g).center());
        g.update_contours(&keys);
        assert!(g.cursor_terrain().is_none());
        assert!(g.contours.as_ref().unwrap().step > step);
        keys.release(KeyCode::AltLeft);
        g.update_contours(&keys);
        assert!(g.contours.is_none());
    }
}

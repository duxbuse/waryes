//! Camera offsets are measured in projected terrain coordinates. Both picking
//! and rendering use the same area of the window left free by the HUD.
use super::*;
use std::sync::OnceLock;

pub(super) struct WheelZoom {
    target: f32,
    remaining: f32,
    anchor: Vec2,
}

/// Inverse of the orthographic projection's vertical foreshortening.
const SCREEN_TO_BOARD: Vec2 = Vec2::new(1., 1.25);

/// Scale edge movement by how far the pointer is inside the edge zone.
/// Corners should move no faster than the middle of an edge.
pub(super) fn edge_direction(cursor: Vec2, size: Vec2) -> Vec2 {
    // Reach full speed before the pointer hits the window border. The
    // centre of the buttons in the top bar stays outside the scroll zone.
    let depth = |p: Vec2| ((Vec2::splat(18.) - p) / 14.).clamp(Vec2::ZERO, Vec2::ONE);
    (depth(size - cursor) - depth(cursor)).clamp_length_max(1.)
}

impl Game {
    pub(super) fn wheel_factor(&self, lines: f32) -> f32 {
        (lines * self.settings.scroll as f32 * 0.0026).exp()
    }

    pub(super) fn pan_pixels(&mut self, delta: Vec2) {
        self.focus += delta * SCREEN_TO_BOARD * self.span() / self.size.x;
    }

    /// Ease in log space. A burst of wheel events keeps its full range.
    /// Keep the anchor from the last event, even as the cursor moves away.
    pub(super) fn wheel_zoom(&mut self, cursor: Vec2, lines: f32, dt: f32) {
        if lines != 0. {
            let from = self.gestures.zoom.as_ref().map_or(self.zoom, |z| z.target);
            self.gestures.zoom = Some(WheelZoom {
                target: (from * self.wheel_factor(lines)).clamp(1., self.max_zoom()),
                remaining: 0.10,
                anchor: cursor,
            });
        }
        let Some(mut gesture) = self.gestures.zoom.take() else {
            return;
        };
        let offset = (gesture.anchor - self.field_rect().center()) * SCREEN_TO_BOARD / self.size.x;
        let before = self.span();
        if dt >= gesture.remaining || gesture.target == self.zoom {
            self.zoom = gesture.target;
        } else {
            let progress = 1. - (1. - dt / gesture.remaining).powi(3);
            self.zoom *= (gesture.target / self.zoom).powf(progress);
            gesture.remaining -= dt;
            self.gestures.zoom = Some(gesture);
        }
        self.focus += offset * (before - self.span());
    }
}

impl Game {
    pub(super) fn docked(&self) -> bool {
        self.size.y >= 1090. && self.size.y >= self.size.x * 0.84
    }
    /// Keep the camera centre independent of transient panels. The central
    /// rectangle is always clear at home and when focussing a unit.
    pub(super) fn field_rect(&self) -> Rect {
        if self.in_lobby() {
            // The left column controls the match, the middle one is the
            // persistent team roster. Keep the whole map in its own column.
            Rect::new(
                (self.size.x * 0.05).min(94.) + 760.,
                65.,
                self.size.x - 35.,
                self.size.y - 120.,
            )
        } else if self.docked() {
            let bottom = if self.history.cursor.is_some() {
                274.
            } else {
                412.
            };
            Rect::new(8., 48., self.size.x - 8., self.size.y - bottom)
        } else {
            let bottom = if self.history.cursor.is_some() {
                108.
            } else {
                76.
            };
            Rect::new(232., 48., self.size.x - 232., self.size.y - bottom)
        }
    }

    fn flat(&self, p: Point) -> Vec2 {
        let world = Vec2::from(p) * self.scale();
        Vec2::from_angle(self.yaw).rotate(world) - Vec2::Y * 0.75 * terrain::surface(self, world)
    }
    pub(super) fn metres_per_pixel(&self) -> f32 {
        self.span() / self.size.x / self.scale()
    }
    // Snap the HUD ruler and optional ground grid to the same 1/2/5 series.
    pub(super) fn grid_metres(&self) -> f32 {
        let max = 120. * self.metres_per_pixel();
        let unit = 10_f32.powf(max.log10().floor());
        unit * if max >= unit * 5. {
            5.
        } else if max >= unit * 2. {
            2.
        } else {
            1.
        }
    }
    /// Bounds for rendering and picking. Corner panels may fold away, so
    /// include the terrain beyond the camera's central safe rectangle.
    pub(super) fn map_viewport(&self) -> Rect {
        if self.docked() || !self.field_open() {
            let mut view = self.field_rect();
            // Dock mixed cards above the command shelf without moving the camera
            // when Tab switches the selected subgroup.
            if self.docked() && self.field_open() {
                view.max.y = view.max.y.min(hud::selection_area(self).min.y);
            }
            view
        } else {
            Rect::new(0., self.field_rect().min.y, self.size.x, self.size.y)
        }
    }

    /// Normalized terrain under the active play area. Include samples across
    /// the top and bottom for the rise and fall of the mountain skyline.
    pub(super) fn visible_world(&self) -> Rect {
        let field = self.map_viewport();
        let mut lo = Vec2::splat(f32::INFINITY);
        let mut hi = Vec2::splat(f32::NEG_INFINITY);
        for row in [field.min.y, field.max.y] {
            for i in 0..=8 {
                let x = field.min.x + field.width() * i as f32 / 8.;
                let p = Vec2::from(self.ground(vec2(x, row))) * self.scale();
                lo = lo.min(p);
                hi = hi.max(p);
            }
        }
        Rect::from_corners(lo, hi)
    }
    pub(super) fn zoom_for_width(&self, width: f32) -> f32 {
        let field = self.field_rect().size();
        let board = self.projected_bounds().size();
        let span = (board.x / (field.x - 16.)).max(0.8 * board.y / (field.y - 16.));
        (span * field.x / self.scale() / width).max(1.)
    }
    pub(super) fn deployment_view(&mut self) {
        self.gestures.zoom = None;
        let gate = self.map().entries[self.team()][1];
        // Fit the middle gate and its flanking approaches between the score
        // and command bars, including on ultrawide displays.
        let field = self.field_rect().size();
        let width = 7_111_f32.max(6400. * field.x / (field.y * SCREEN_TO_BOARD.y));
        self.zoom = self.zoom_for_width(width);
        // The left edge has no permanent panel. Frame the actual boundary
        // there, keeping the right-hand gate clear of the inspector.
        let extra = if gate[0] < 0. && !self.docked() {
            (self.field_rect().min.x - 8.) * self.metres_per_pixel()
        } else {
            0.
        };
        let center = [
            gate[0].signum() * (self.map().size * 0.5 - width * 0.5 - extra),
            gate[1],
        ];
        // Include the nearest settlement beside the entry if it is close.
        let mut focus = self.flat(center);
        let nearest = self
            .map()
            .buildings
            .iter()
            .map(|b| Vec2::from(b.pos))
            .min_by(|a, b| {
                a.distance_squared(center.into())
                    .total_cmp(&b.distance_squared(center.into()))
            });
        if let Some(town) = nearest
            && town.distance(center.into()) < 4900.
        {
            let offset = self.flat(town.into()).y - focus.y;
            let allowance = self.scale() * 1600.;
            focus.y += (offset * 0.5).clamp(-allowance, allowance);
        }
        if extra > 0. {
            // Leave one marker row above the northern approach, and keep
            // the gate below the open cards even on a 720p display.
            let row = 22. * SCREEN_TO_BOARD.y * self.span() / self.size.x;
            focus.y = focus.y.min(self.flat(gate).y - row);
        }
        self.focus = focus - self.projected_bounds().center();
        self.clamp_focus();
    }
    pub(super) fn inspect(&mut self) -> Option<u32> {
        let center = self.field_rect().center();
        let target = self
            .inspected_unit()
            .or_else(|| {
                self.state()
                    .units
                    .iter()
                    .filter(|u| u.owner == self.team() && u.present())
                    .min_by_key(|u| {
                        (
                            !self.selected.contains(&u.id),
                            self.project(u.pos).distance_squared(center) as u64,
                        )
                    })
            })
            .map(|u| u.id);
        let point = target
            .and_then(|id| self.inspection_point(id))
            .unwrap_or_else(|| self.ground(center));
        self.zoom = self.zoom_for_width(480.);
        self.focus_point(point);
        target
    }

    pub(super) fn inspection_point(&self, id: u32) -> Option<Point> {
        // Only follow a contact still present in the filtered player view.
        // Use the interpolated model position to avoid stepping between ticks.
        let u = self.unit(id).filter(|u| u.present())?;
        Some(self.displayed.get(&id).copied().map_or(u.pos, Into::into))
    }
    // The north and south edges follow piecewise-linear ridges. Sample
    // at their knots so Home includes the full boundary at every aspect.
    fn projected_bounds(&self) -> Rect {
        if self.yaw != 0. {
            let (s, c) = self.yaw.sin_cos();
            return Rect::from_center_size(Vec2::ZERO, Vec2::splat(100. * (s.abs() + c.abs())));
        }
        static BOUNDS: [OnceLock<Rect>; maps::COUNT] = [const { OnceLock::new() }; maps::COUNT];
        *BOUNDS[self.map_id()].get_or_init(|| self.edge_bounds(-50., 50.))
    }

    fn edge_bounds(&self, left: f32, right: f32) -> Rect {
        let h = self.map().size * 0.5;
        let project_edge = |x: f32, z: f32| self.flat([x * (h / 50.), z]).y;
        let mut bounds = Rect::new(left, project_edge(left, -h), right, project_edge(left, h));
        let first = (left * 2.).ceil() as i32;
        let last = (right * 2.).floor() as i32;
        for x in (first..=last).map(|i| i as f32 * 0.5).chain([right]) {
            bounds.min.y = bounds.min.y.min(project_edge(x, -h));
            bounds.max.y = bounds.max.y.max(project_edge(x, h));
        }
        bounds
    }

    pub(super) fn focus_point(&mut self, p: Point) {
        self.gestures.zoom = None;
        self.focus = self.flat(p) - self.projected_bounds().center();
        self.clamp_focus();
    }
    pub(super) fn clamp_focus(&mut self) {
        if !self.field_open() {
            return;
        }
        let visible = (self.field_rect().size() - Vec2::splat(16.)) * vec2(1., 1.25) * self.span()
            / self.size.x;
        let bounds = self.projected_bounds();
        let limit = ((bounds.size() - visible) * 0.5).max(Vec2::ZERO);
        self.focus = self.focus.clamp(-limit, limit);
        // Include both corners and every ridge under the visible strip.
        // A centre-only clamp can hide a low bank beside a high ridge.
        if self.yaw == 0. && limit.y > 0. && limit.x > 0. {
            let half = visible.x * 0.5;
            let edges = self.edge_bounds(self.focus.x - half, self.focus.x + half);
            let offset = edges.center().y - bounds.center().y;
            let reach = ((edges.height() - visible.y) * 0.5).max(0.);
            self.focus.y = self.focus.y.clamp(offset - reach, offset + reach);
        }
    }
    pub(super) fn scale(&self) -> f32 {
        100. / self.map().size
    }
    /// Convert atlas coordinates to metres for staged scenes and their checks.
    #[cfg(any(test, feature = "playtest"))]
    pub(super) fn atlas_position(&self, x: f32, z: f32) -> [f32; 2] {
        let step = self.map().size / 100.;
        [x * step, z * step]
    }
    pub(super) fn landmark(&self) -> Vec2 {
        let site = self
            .map()
            .buildings
            .iter()
            .min_by_key(|b| {
                (
                    !matches!(b.style, maps::Style::Shrine),
                    Vec2::from(b.pos).length_squared() as u64,
                )
            })
            .expect("each map has towns");
        Vec2::from(site.pos) * self.scale()
    }
    pub(super) fn span(&self) -> f32 {
        if self.room == Room::Home {
            235. * self.scale()
        } else if !self.in_lobby() && !self.field_open() {
            68.
        } else {
            let field = self.field_rect().size() - Vec2::splat(16.);
            let board = self.projected_bounds().size();
            self.size.x * (board.x / field.x).max(0.8 * board.y / field.y)
                / if self.field_open() { self.zoom } else { 1. }
        }
    }
    pub(super) fn center(&self) -> Vec2 {
        if self.field_open() || self.in_lobby() {
            self.projected_bounds().center()
                + if self.field_open() {
                    self.focus
                } else {
                    Vec2::ZERO
                }
                + (self.size * 0.5 - self.field_rect().center()) * vec2(1., 1.25) * self.span()
                    / self.size.x
        } else {
            vec2(-9., -3.)
        }
    }
    pub(super) fn project(&self, p: Point) -> Vec2 {
        self.size * 0.5 + (self.flat(p) - self.center()) * vec2(1., 0.8) * self.size.x / self.span()
    }
    pub(super) fn ground(&self, p: Vec2) -> Point {
        let flat = (self.center()
            + (p - self.size * 0.5) * vec2(1., 1.25) * self.span() / self.size.x)
            / self.scale();
        // All five height fields are monotone under this orthographic tilt.
        let world = |y| Vec2::from_angle(-self.yaw).rotate(vec2(flat.x, y));
        let reach = self.map().size * 0.1;
        let (mut low, mut high) = (flat.y - reach, flat.y + reach);
        for _ in 0..20 {
            let mid = (low + high) * 0.5;
            if mid - 0.75 * terrain::surface(self, world(mid) * self.scale()) / self.scale()
                < flat.y
            {
                low = mid;
            } else {
                high = mid;
            }
        }
        world((low + high) * 0.5).into()
    }
}

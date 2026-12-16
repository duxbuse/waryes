//! Camera offsets are measured in projected terrain coordinates. Both picking
//! and rendering use the same area of the window left free by the HUD.
use super::*;
use std::sync::OnceLock;
impl Game {
    pub(super) fn docked(&self) -> bool {
        self.size.y >= 1090.
    }
    pub(super) fn field_rect(&self) -> Rect {
        if self.room == Room::Setup {
            Rect::new(475., 65., self.size.x - 35., self.size.y - 120.)
        } else if self.docked() {
            let bottom = if self.history.cursor.is_some() {
                274.
            } else {
                412.
            };
            Rect::new(8., 72., self.size.x - 8., self.size.y - bottom)
        } else {
            Rect::new(247., 72., self.size.x - 235., self.size.y - 107.)
        }
    }

    fn flat(&self, p: Point) -> Vec2 {
        let world = Vec2::from(p) * self.scale();
        world - Vec2::Y * 0.75 * terrain::surface(self, world)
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
    /// Normalized terrain under the active play area. Include samples across
    /// the top and bottom for the rise and fall of the mountain skyline.
    pub(super) fn visible_world(&self) -> Rect {
        let field = self.field_rect();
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
        let gate = self.map().entries[self.team()][1];
        self.zoom = self.zoom_for_width(16_000.);
        let center = [gate[0].signum() * (self.map().size * 0.5 - 8_000.), gate[1]];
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
            && town.distance(center.into()) < 11_000.
        {
            let offset = self.flat(town.into()).y - focus.y;
            let allowance = self.scale() * 3600.;
            focus.y += (offset * 0.5).clamp(-allowance, allowance);
        }
        self.focus = focus - self.projected_bounds().center();
        self.clamp_focus();
    }
    pub(super) fn inspect(&mut self) {
        let center = self.field_rect().center();
        let target = self
            .state()
            .units
            .iter()
            .filter(|u| u.owner == self.team() && u.mounted.is_none() && u.alive())
            .min_by_key(|u| {
                (
                    !self.selected.contains(&u.id),
                    self.project(u.pos).distance_squared(center) as u64,
                )
            })
            .map(|u| u.pos)
            .unwrap_or_else(|| self.ground(center));
        self.zoom = self.zoom_for_width(480.);
        self.focus_point(target);
    }
    // The north and south edges follow piecewise-linear ridges. Sample
    // at their knots so Home includes the full boundary at every aspect.
    fn projected_bounds(&self) -> Rect {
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
        if limit.y > 0. && limit.x > 0. {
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
        } else if self.room != Room::Setup && !self.field_open() {
            68.
        } else {
            let field = self.field_rect().size() - Vec2::splat(16.);
            let board = self.projected_bounds().size();
            self.size.x * (board.x / field.x).max(0.8 * board.y / field.y)
                / if self.field_open() { self.zoom } else { 1. }
        }
    }
    pub(super) fn center(&self) -> Vec2 {
        if self.field_open() || self.room == Room::Setup {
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
        let reach = self.map().size * 0.1;
        let (mut low, mut high) = (flat.y - reach, flat.y + reach);
        for _ in 0..20 {
            let mid = (low + high) * 0.5;
            if mid - 0.75 * terrain::surface(self, vec2(flat.x, mid) * self.scale()) / self.scale()
                < flat.y
            {
                low = mid;
            } else {
                high = mid;
            }
        }
        [flat.x, (low + high) * 0.5]
    }
}

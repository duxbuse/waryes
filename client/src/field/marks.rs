//! All moving ground markings share one unlit vertex-colour batch. Reuse
//! the buffers between frames, including when a long group order ends.
use super::*;
use bevy::mesh::{Indices, VertexAttributeValues};

pub(super) const TEAM: [Vec3; 2] = [vec3(0.04, 0.72, 1.65), vec3(1.62, 0.14, 0.06)];
pub(super) const GOLD: Vec3 = vec3(1.74, 0.87, 0.21);
pub(super) const BONE: Vec3 = vec3(0.93, 0.81, 0.56);
pub(super) const INK: Vec3 = vec3(0.014, 0.019, 0.028);

pub(super) struct Marks {
    pub eye: Vec3,
    pos: Vec<[f32; 3]>,
    color: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl Marks {
    pub fn begin(mesh: &mut Mesh) -> Self {
        let mut pos = match mesh.remove_attribute(Mesh::ATTRIBUTE_POSITION) {
            Some(VertexAttributeValues::Float32x3(v)) => v,
            _ => vec![],
        };
        let mut indices = match mesh.remove_indices() {
            Some(Indices::U32(v)) => v,
            _ => vec![],
        };
        let mut color = match mesh.remove_attribute(Mesh::ATTRIBUTE_COLOR) {
            Some(VertexAttributeValues::Float32x4(v)) => v,
            _ => vec![],
        };
        indices.clear();
        pos.clear();
        color.clear();
        Self {
            eye: OVERLAY,
            pos,
            color,
            indices,
        }
    }
    pub fn finish(self, mesh: &mut Mesh) {
        // Both overlay materials are unlit and never cast shadows.
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.pos);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.color);
        mesh.insert_indices(Indices::U32(self.indices));
    }
    pub fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, tint: Vec3) {
        self.facet(a, b, c, tint, 1.);
    }
    /// Wreckage uses the blended batch so its faces can fade with the soot.
    pub fn facet(&mut self, a: Vec3, b: Vec3, c: Vec3, tint: Vec3, opacity: f32) {
        let i = self.pos.len() as u32;
        self.indices.extend([i, i + 1, i + 2]);
        self.pos.extend([a.to_array(), b.to_array(), c.to_array()]);
        self.color.extend([tint.extend(opacity).to_array(); 3]);
    }
    /// Soft-edged disc in an arbitrary plane. Only used on the separate
    /// blended material so transparent edges never occlude tactical lines.
    pub fn feather(&mut self, p: Vec3, x: Vec3, y: Vec3, rgb: Vec3, opacity: f32) {
        if opacity < 0.002 {
            return;
        }
        let inner = rgb.extend(opacity).to_array();
        let outer = rgb.extend(0.).to_array();
        let center = self.pos.len() as u32;
        self.pos.push(p.to_array());
        self.color.push(inner);
        const D: f32 = std::f32::consts::FRAC_1_SQRT_2;
        let ring = [
            x,
            (x + y) * D,
            y,
            (y - x) * D,
            -x,
            -(x + y) * D,
            -y,
            (x - y) * D,
        ];
        self.pos.extend(ring.map(|v| (p + v).to_array()));
        self.color.extend([outer; 8]);
        for i in 0..8 {
            self.indices
                .extend([center, center + 1 + i, center + 1 + (i + 1) % 8]);
        }
    }
    /// Join centre samples with shared transparent edges, so bends have no seams.
    pub fn ribbon(&mut self, tint: Vec3, samples: impl Iterator<Item = (Vec3, Vec3, f32)>) {
        let edge = tint.extend(0.).to_array();
        for (row, (p, offset, opacity)) in samples.enumerate() {
            let i = self.pos.len() as u32;
            self.pos
                .extend([p - offset, p, p + offset].map(|v| v.to_array()));
            self.color
                .extend([edge, tint.extend(opacity).to_array(), edge]);
            if row > 0 {
                for j in [i, i + 1] {
                    self.indices.extend([j - 3, j, j + 1, j + 1, j - 2, j - 3]);
                }
            }
        }
    }
    pub fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, tint: Vec3) {
        let i = self.pos.len() as u32;
        self.indices.extend([i, i + 1, i + 2, i + 2, i + 3, i]);
        self.pos.extend([a, b, c, d].map(|v| v.to_array()));
        self.color.extend([tint.extend(1.).to_array(); 4]);
    }
    /// Camera-facing stroke. Projected right vector of this orthographic view.
    pub fn line(&mut self, a: Vec3, b: Vec3, width: f32, tint: Vec3) {
        let d = (b - a).cross(self.eye).normalize_or_zero() * (width * 0.5);
        self.quad(a + d, b + d, b - d, a - d, tint);
    }
    pub fn diamond(&mut self, p: Vec3, width: f32, ink: Vec3) {
        let x = Vec3::X * width;
        let z = Vec3::Z * width;
        self.quad(p + x, p + z, p - x, p - z, ink);
    }
}

/// Horizontal frame for a compass, a destination or a heading indicator.
#[derive(Clone, Copy)]
pub(super) struct Base {
    pub p: Vec3,
    pub x: Vec3,
    pub z: Vec3,
}
impl Base {
    pub fn flat(p: Vec3, scale: f32) -> Self {
        Self {
            p,
            x: Vec3::X * scale,
            z: Vec3::Z * scale,
        }
    }
    pub fn at(self, x: f32, z: f32) -> Vec3 {
        self.p + self.x * x + self.z * z
    }
    fn radial(self, phase: f32, r: f32) -> Vec3 {
        let (s, c) = (std::f32::consts::TAU * phase).sin_cos();
        self.at(s * r, -c * r)
    }
    pub fn arc(
        self,
        m: &mut Marks,
        radius: f32,
        width: f32,
        span: std::ops::Range<f32>,
        color: Vec3,
    ) {
        // Filled contact shadows use a short triangle fan instead of a
        // zero-radius inner ring of degenerate triangles.
        let filled = radius == width;
        let n = ((span.end - span.start) * if filled { 12. } else { 32. }).ceil() as usize;
        if n == 0 {
            return;
        }
        let start = m.pos.len() as u32;
        if filled {
            m.pos.push(self.p.to_array());
        }
        for i in 0..=n {
            let angle = span.start + (span.end - span.start) * (i as f32 / n as f32);
            let outer = m.pos.len() as u32;
            m.pos.push(self.radial(angle, radius).to_array());
            if filled {
                if i > 0 {
                    m.indices.extend([outer - 1, start, outer]);
                }
            } else {
                m.pos.push(self.radial(angle, radius - width).to_array());
                if i > 0 {
                    m.indices.extend([
                        outer - 2,
                        outer - 1,
                        outer + 1,
                        outer + 1,
                        outer,
                        outer - 2,
                    ]);
                }
            }
        }
        m.color.resize(m.pos.len(), color.extend(1.).to_array());
    }
    pub fn chevron(self, m: &mut Marks, x: f32, size: f32, color: Vec3) {
        for sign in [-1., 1.] {
            m.quad(
                self.at(x, 0.),
                self.at(x - size, sign * size),
                self.at(x - size * 1.64, sign * size),
                self.at(x - size * 0.64, 0.),
                color,
            );
        }
    }
    pub fn garrison(self, m: &mut Marks, team: Vec3) {
        let outer = Self {
            p: self.p - m.eye * 0.01,
            ..self
        };
        outer.arc(m, 1.68, 1.68, 0.0..1., INK);
        m.diamond(self.p, 1.2 * self.x.length(), team);
    }

    pub fn token(self, m: &mut Marks, u: &Unit, selected: bool, pixel: f32) {
        let team = TEAM[u.team];
        let accent = if selected { GOLD } else { team };
        self.chevron(m, 3.08, 0.53, accent);
        let stroke = (1.65 * pixel / self.x.length()).min(0.68);
        if selected {
            for n in 0..4 {
                let a = n as f32 * 0.25;
                self.arc(m, 2.48, stroke, a + 0.035..a + 0.214, accent);
            }
        } else {
            self.arc(m, 2.48, stroke, 0.67..0.83, team);
        }
    }
}

impl Painter<'_> {
    /// Follow the relief without displacing a line into a neighbouring road
    /// at high zoom. Clip before subdivision, especially for the metre grid.
    fn stripe(&mut self, a: Vec2, b: Vec2, width: f32, ink: Vec3) {
        let Some((lo, hi)) = clip(self.visible, a, b) else {
            return;
        };
        let (a, b) = (a.lerp(b, lo), a.lerp(b, hi));
        let spacing = (self.pixel * 22.).min(0.25);
        let n = (a.distance(b) / spacing).ceil().max(1.) as usize;
        let mut last = self.ground(a) + self.eye * 0.45;
        for i in 1..=n {
            let next = self.ground(a.lerp(b, i as f32 / n as f32)) + self.eye * 0.45;
            self.ink.line(last, next, width, ink);
            last = next;
        }
    }
    fn contours(&mut self, survey: &crate::elevation::Contours) {
        let scale = self.g.scale();
        for line in &survey.lines {
            let elevation = line.height as f32 * scale;
            let at = |p: Vec2| vec3(p.x, elevation, p.y) + self.eye * 0.32;
            let a = at(line.a * scale);
            let b = at(line.b * scale);
            if line.major {
                self.ink.line(a, b, 3. * self.pixel, INK);
                let lift = self.eye * 0.01;
                self.ink.line(a + lift, b + lift, 1.55 * self.pixel, BONE);
            } else {
                self.ink.line(a, b, self.pixel, BONE * 0.44);
            }
        }
    }
    fn grid(&mut self) {
        let step = self.g.grid_metres() * self.g.scale();
        let tint = vec3(0.11, 0.15, 0.18);
        let lo = self.visible.min.max(Vec2::splat(-50.));
        let hi = self.visible.max.min(Vec2::splat(50.));
        for axis in 0..2 {
            for i in (lo[axis] / step).ceil() as i32..=(hi[axis] / step).floor() as i32 {
                let mut a = lo;
                let mut b = hi;
                a[axis] = i as f32 * step;
                b[axis] = a[axis];
                self.stripe(a, b, self.pixel * 0.85, tint);
            }
        }
    }
    /// A swallowtail banner with a bright hem. Animate from snapshot time so
    /// the same replay frame and the pause screen show the same silhouette.
    fn standard(&mut self, pos: Vec2, ink: Vec3, phase: f32, h: f32) {
        let p = self.ground(pos) + self.eye * 0.55;
        let at = |x: f32, y: f32| {
            let ripple = (phase - x * 4.).sin() * x * 0.115;
            p + self.rotation * vec3(x, y + ripple, ripple * 0.69) * h
        };
        self.ink.line(p, at(0., 3.58), 0.18 * h, INK);
        self.ink.line(
            p + self.eye * 0.01,
            at(0., 3.58) + self.eye * 0.01,
            0.075 * h,
            BONE,
        );
        self.ink
            .line(at(0., 3.52), at(0., 3.74), 0.23 * h, ink * 2.);
        for i in 0..5 {
            let l = i as f32 * 0.34;
            let r = l + 0.34;
            let shade = ink * [0.74, 1., 0.86, 0.63, 0.79][i];
            self.ink
                .quad(at(l, 3.4), at(r, 3.4), at(r, 1.96), at(l, 1.96), shade);
            self.ink
                .quad(at(l, 1.96), at(r, 1.96), at(r, 1.81), at(l, 1.81), BONE);
        }
        self.ink
            .tri(at(1.7, 3.4), at(2.32, 3.4), at(1.7, 2.52), ink);
        self.ink
            .tri(at(1.7, 1.81), at(2.32, 1.81), at(1.7, 2.52), ink);
        let f = Vec3::Z * h * 0.2;
        self.ink.quad(
            at(0.79, 3.21) + f,
            at(1.2, 2.68) + f,
            at(0.79, 2.15) + f,
            at(0.38, 2.68) + f,
            INK,
        );
        self.ink.line(
            at(0.79, 2.94) + f * 1.1,
            at(0.79, 2.42) + f * 1.1,
            0.18 * h,
            ink * 2.,
        );
    }
    pub(super) fn supply_ranges(&mut self) {
        let g = self.g;
        let scale = g.scale();
        for u in &g.state().units {
            if u.team != g.team() {
                continue;
            }
            let Some(metres) = u.active_supply_radius() else {
                continue;
            };
            let radius = metres * scale;
            let center = Vec2::from(u.pos) * scale;
            if !self.visible.inflate(radius).contains(center) {
                continue;
            }
            let segments = (6. * (radius / self.pixel).sqrt()).clamp(32., 192.) as usize;
            let rim = |i: usize| {
                center
                    + Vec2::from_angle(std::f32::consts::TAU * i as f32 / segments as f32) * radius
            };
            let width = (self.pixel * 2.).min(radius * 0.3);
            for i in 0..segments {
                self.stripe(rim(i), rim(i + 1), width, vec3(2.1, 0.46, 0.035));
            }
        }
    }

    fn artillery_minimums(&mut self) {
        let g = self.g;
        if !matches!(g.mode, Mode::AttackGround | Mode::SmokeShell) || !g.can_order() || g.placing()
        {
            return;
        }
        for (_, origin, w) in g.firing_weapons(g.fire_queued()) {
            let radius = w.minimum_range() * g.scale();
            let center = Vec2::from(origin) * g.scale();
            if radius == 0. || !self.visible.inflate(radius).contains(center) {
                continue;
            }
            let segments =
                (std::f32::consts::TAU * radius / (18. * self.pixel)).clamp(32., 384.) as usize;
            let step = std::f32::consts::TAU / segments as f32;
            let rim = |i: f32| center + Vec2::from_angle(i * step) * radius;
            for i in 0..segments {
                self.stripe(
                    rim(i as f32),
                    rim(i as f32 + 0.62),
                    self.pixel * 1.8,
                    vec3(1.8, 0.19, 0.1),
                );
            }
        }
    }

    pub(super) fn artillery_spread(&mut self) {
        self.artillery_minimums();
        let Some(aim) = self.g.gestures.artillery else {
            return;
        };
        let scale = self.g.scale();
        let center = Vec2::from(aim.center) * scale;
        // At tactical zoom even a whole mortar group can fit inside one pixel.
        // Keep a visible ring around the pointer and the exact metres in the HUD.
        let radius = (aim.radius * scale).max(4. * self.pixel);
        let color = if aim.guided {
            vec3(0.21, 1.34, 0.74)
        } else {
            GOLD
        };
        self.ground_ring(center, radius, |_| color);
    }

    fn ground_ring(&mut self, center: Vec2, radius: f32, tint_at: impl Fn(f32) -> Vec3) {
        let segments = (6. * (radius / self.pixel).sqrt()).clamp(32., 192.) as usize;
        // Sample the terrain around the rim. Lifting along the camera ray
        // keeps the boundary visible over buildings without shifting it uphill.
        let edge = |painter: &Self, i: usize| {
            let angle = std::f32::consts::TAU * i as f32 / segments as f32;
            let dir = -Vec2::from_angle(angle).perp();
            let p = painter.ground(center + dir * radius) + painter.eye * 1.2;
            let step = vec3(dir.x, 0., dir.y) * self.pixel;
            [p - 2.2 * step, p - step, p + step, p + 2.2 * step]
        };
        let mut last = edge(self, 0);
        for i in 1..=segments {
            let next = edge(self, i);
            let color = tint_at((i as f32 - 0.5) / segments as f32);
            for (j, tint) in [INK, color, INK].into_iter().enumerate() {
                self.ink
                    .quad(last[j], last[j + 1], next[j + 1], next[j], tint);
            }
            last = next;
        }
    }

    pub(super) fn facing_arrow(&mut self, p: Vec2, direction: Vec2, color: Vec3) {
        let along = direction * self.pixel;
        let across = along.perp();
        let tip = p + along * 45.;
        let tail = p + along * 10.;
        let wing = tip - along * 12.;
        for (width, ink) in [(5., INK), (2.6, color)] {
            for end in [tail, wing + across * 8., wing - across * 8.] {
                self.stripe(tip, end, self.pixel * width, ink);
            }
        }
    }

    // The destination corners are fixed from the first frame of a pull. The
    // coloured border and its leading chevrons travel with the standard.
    fn zone_destination(&mut self, destination: Vec2, moving: Vec2, half: Vec2) {
        let length = (half * 0.32).min(Vec2::splat(28. * self.pixel));
        for sign in [vec2(-1., -1.), vec2(1., -1.), vec2(1., 1.), vec2(-1., 1.)] {
            let corner = destination + sign * half;
            for delta in [Vec2::X, Vec2::Y] {
                self.stripe(
                    corner,
                    corner - delta * sign * length,
                    4. * self.pixel,
                    GOLD,
                );
            }
        }
        let direction = (destination.x - moving.x).signum();
        let mut arrow = self.symbol(moving + Vec2::X * half.x * direction, self.pixel);
        arrow.x *= direction;
        for x in [14., 24.] {
            arrow.chevron(&mut self.ink, x + 2., 10., INK);
            arrow.p += self.eye * 0.01;
            arrow.chevron(&mut self.ink, x, 7., GOLD);
        }
    }

    pub fn objectives(&mut self) {
        let g = self.g;
        let scale = g.scale();
        let map = g.map();
        let s = g.state();
        let width = 1.4 * self.pixel;
        let marker = 7.5 * self.pixel;
        if let Some(drag) = g.facing_preview() {
            let color = if drag.queued {
                vec3(0.21, 1.34, 0.74)
            } else {
                GOLD
            };
            self.facing_arrow(Vec2::from(drag.origin) * scale, drag.direction, color);
        }
        if let Some(dir) = g.wall_direction() {
            for u in g
                .controlled_selection()
                .filter(|u| u.orders.first() == Some(&Command::DigIn))
            {
                let p = Vec2::from(u.pos) * scale;
                let front = p + dir * 12. * self.pixel;
                let side = dir.perp() * 14. * self.pixel;
                self.stripe(front - side, front + side, 3. * self.pixel, GOLD);
                self.stripe(p, p + dir * 26. * self.pixel, 2. * self.pixel, GOLD);
            }
        }
        if let Some(survey) = &g.contours {
            self.contours(survey);
        } else if g.settings.grid {
            self.grid();
        }
        for (i, (z, c)) in map.zones.iter().zip(&s.zones).enumerate() {
            let color = if c.contested {
                GOLD
            } else {
                c.owner.map_or(BONE, |team| TEAM[team])
            };
            let destination = Vec2::from(z.pos) * scale;
            let p = Vec2::from(s.zone_position(z.pos)) * scale;
            let r = Vec2::from(z.size) * scale * 0.5;
            let zone = Rect::from_corners(p.min(destination) - r, p.max(destination) + r);
            if zone.intersect(self.visible).area() == 0. {
                continue;
            }
            for (a, b) in [
                (p - r, p + vec2(r.x, -r.y)),
                (p + vec2(r.x, -r.y), p + r),
                (p + r, p + vec2(-r.x, r.y)),
                (p + vec2(-r.x, r.y), p - r),
            ] {
                let l = a.lerp(b, 0.15);
                let h = a.lerp(b, 0.85);
                self.stripe(a, l, width * 1.83, color * 1.2);
                self.stripe(l, h, width * 0.79, color * 0.73);
                self.stripe(h, b, width * 1.83, color * 1.2);
            }
            if p != destination {
                self.zone_destination(destination, p, r);
            }
            let phase = s.tick as f32 * 0.077 + i as f32;
            // At strategic scale the standard is a map icon. When near,
            // the 18 metre mast is shown at its own physical size.
            let mast = (18. * scale / 3.74).max(marker);
            let mut dial = self.symbol(p, marker);
            dial.arc(&mut self.ink, 1.47, 0.33, 0.0..1., INK);
            dial.p += self.eye * 0.01;
            for j in 0..4 {
                let a = j as f32 * 0.25;
                dial.arc(&mut self.ink, 1.41, 0.17, a + 0.012..a + 0.238, color);
            }
            if let Some(side) = c.capturing {
                dial.arc(&mut self.ink, 1.91, 0.24, 0.0..c.progress, TEAM[side]);
            }
            if c.contested {
                let pulse = (phase.sin() + 1.) * 0.5;
                dial.arc(
                    &mut self.ink,
                    2.1 + 0.43 * pulse,
                    0.16,
                    0.0..1.,
                    GOLD * (1. - pulse * 0.77),
                );
            }
            self.standard(p, color, phase, mast);
        }
        for (team, entries) in map.entries.iter().enumerate() {
            for &p in entries {
                let mut b = self.symbol(Vec2::from(p) * scale, marker);
                b.x *= if team == 0 { 1. } else { -1. };
                b.arc(&mut self.ink, 1.26, 0.19, 0.0..1., TEAM[team]);
                b.chevron(&mut self.ink, 0.56, 0.66, TEAM[team]);
                b.chevron(&mut self.ink, 2.16, 0.53, TEAM[team]);
            }
        }
        if s.phase == Phase::Lobby {
            let x = if g.team() == 0 { -35. } else { 35. };
            let mut edges = Vec::new();
            let reposition = g.mode == Mode::Reposition && g.can_order();
            for c in g.buying.into_iter().chain(
                g.controlled_selection()
                    .filter(|_| reposition)
                    .map(|u| u.card),
            ) {
                let edge = s.deployment_edge(g.team(), c) * scale;
                if edges.contains(&edge) {
                    continue;
                }
                edges.push(edge);
                if (edge - x).abs() > 0.01 {
                    let step = (self.pixel * 10.).clamp(0.04, 1.);
                    for i in 0..(100. / step).ceil() as usize {
                        let z = -50. + i as f32 * step;
                        self.stripe(
                            vec2(edge, z),
                            vec2(edge, (z + step * 0.36).min(50.)),
                            width,
                            GOLD,
                        );
                    }
                }
            }
            self.stripe(vec2(x, -50.), vec2(x, 50.), width, TEAM[g.team()]);
        }
        // The original deployment overlay connects the chosen entry to
        // the pointer. Actual terrain routing starts at dispatch.
        if s.phase == Phase::Playing
            && g.can_order()
            && g.placing()
            && let Some(cursor) = g.cursor.filter(|&p| !hud::panel_at(g, p))
        {
            let dest = Vec2::from(g.ground(cursor));
            let gates = &map.entries[g.team()];
            let distance = |p: Point| dest.distance_squared(p.into());
            let rail = g.rail_preview().filter(|r| g.choose_rail(r));
            let gate = rail
                .as_ref()
                .map(|r| &r.stop.exit)
                .or_else(|| g.entry.gate().and_then(|i| gates.get(i)))
                .or_else(|| {
                    if g.entry.rail() && g.rail_card() {
                        return None;
                    }
                    gates
                        .iter()
                        .min_by(|a, b| distance(**a).total_cmp(&distance(**b)))
                });
            if let Some(&entry) = gate
                && dest.abs().max_element() <= map.size * 0.5
            {
                let ink = match g.mode {
                    Mode::Reverse => BONE,
                    Mode::Fast => vec3(0.21, 1.34, 0.74),
                    _ => GOLD,
                };
                if let Some(r) = rail
                    && let Some(line) = isle_rules::freight_line(s.map_id, g.team())
                {
                    let mut from = None;
                    for (m, p) in line.track() {
                        if m > r.stop.metres {
                            break;
                        }
                        let p = Vec2::from(p) * scale;
                        if let Some(last) = from {
                            self.stripe(last, p, width, GOLD);
                        }
                        from = Some(p);
                    }
                    let stop = Vec2::from(r.stop.platform) * scale;
                    self.symbol(stop, marker)
                        .arc(&mut self.ink, 1.5, 0.3, 0.0..1., GOLD);
                    self.stripe(stop, Vec2::from(entry) * scale, width, GOLD);
                }
                self.stripe(Vec2::from(entry) * scale, dest * scale, width, ink);
                self.symbol(dest * scale, marker)
                    .arc(&mut self.ink, 0.91, 0.21, 0.0..1., ink);
            }
        }
        if let Some(r) = &s.relay
            && s.tick < r.until
            && !r.resolved
        {
            let p = Vec2::from(r.pos) * scale;
            // At close range, show the exact square that counts for the hold.
            let half = isle_rules::RELAY_SIZE * 0.5 * scale;
            if half >= 12. * self.pixel {
                let corners = [vec2(-1., -1.), vec2(1., -1.), vec2(1., 1.), vec2(-1., 1.)];
                for i in 0..4 {
                    self.stripe(
                        p + corners[i] * half,
                        p + corners[(i + 1) % 4] * half,
                        width * 1.4,
                        GOLD,
                    );
                }
            }
            // Keep the rim inscribed in the square at every zoom. Only the
            // highlight pulses, so the marked distance never changes.
            let pulse = if g.settings.reduced_flashes {
                1.
            } else {
                1. + 0.22 * (s.tick as f32 * std::f32::consts::PI / HZ as f32).sin()
            };
            let held = r.held as f32 / isle_rules::RELAY_HOLD_TICKS as f32;
            self.ground_ring(p, half, |phase| {
                if let Some(team) = r.side
                    && phase < held
                {
                    TEAM[team]
                } else {
                    GOLD * pulse
                }
            });
        }
    }
}

#[test]
fn moving_zone_standard_reaches_the_new_centre_in_thirty_seconds() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.view.state.phase = Phase::Playing;
    g.zoom = g.zoom_for_width(3600.);
    let old = g.map().zones[5].pos;
    g.focus_point(old);
    g.view.state.zone_shift = -1;
    let start = 615 * HZ;
    g.view.state.relay = Some(isle_rules::Relay {
        resolved: true,
        side: Some(0),
        until: start + isle_rules::RELAY_SLIDE_TICKS + isle_rules::RELAY_RESULT_TICKS,
        ..default()
    });
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
    for (elapsed, metres) in [(0, 0.), (15 * HZ, 250.), (30 * HZ, 500.)] {
        g.view.state.tick = start + elapsed;
        let mut painter = Painter::begin(&g, &mut mesh);
        painter.objectives();
        let centre = (Vec2::from(old) - Vec2::X * metres) * g.scale();
        let expected = painter.ground(centre) + painter.eye;
        assert!(
            painter
                .ink
                .pos
                .iter()
                .any(|v| { Vec3::from(*v).distance(expected) < 13. * painter.pixel })
        );
    }
}

#[test]
fn relay_ring_spans_the_capture_width_at_tactical_and_close_zoom() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.view.state.phase = Phase::Playing;
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
    for width in [4200., 880.] {
        g.zoom = g.zoom_for_width(width);
        g.focus_point([0., 0.]);
        g.view.state.relay = None;
        let mut baseline = Painter::begin(&g, &mut mesh);
        baseline.objectives();
        let first = baseline.ink.pos.len();
        g.view.state.relay = Some(isle_rules::Relay {
            opens: 120 * HZ,
            until: 420 * HZ,
            ..default()
        });
        let mut painter = Painter::begin(&g, &mut mesh);
        painter.objectives();
        let radius = painter.ink.pos[first..]
            .iter()
            .zip(&painter.ink.color[first..])
            .filter(|(_, c)| **c == INK.extend(1.).to_array())
            .map(|(p, _)| p[0].abs())
            .fold(0., f32::max);
        assert!((radius - isle_rules::RELAY_SIZE * g.scale() / 2.).abs() <= 3. * painter.pixel);
    }
}

#[test]
fn orange_supply_rings_match_stocked_friendly_vehicles_and_bases() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.view.state.phase = Phase::Playing;
    g.zoom = g.zoom_for_width(300.);
    g.focus_point([0., 0.]);
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
    for (id, team, moving, stock, radius) in [
        ("support_truck", 0, false, 750, 30.),
        ("support_truck_small", 0, false, 1, 30.),
        ("support_truck_heavy", 0, false, 1500, 30.),
        ("support_truck", 0, false, 0, 0.),
        ("support_truck", 0, true, 750, 0.),
        ("support_truck", 1, false, 750, 0.),
        ("sdf_transport_truck", 0, false, 0, 0.),
        ("support_heli", 0, false, 750, 30.),
        ("support_heli_small", 0, false, 500, 30.),
        ("support_heli_heavy", 0, false, 1500, 30.),
        ("support_heli", 0, true, 750, 0.),
        ("support_heli", 0, false, 0, 0.),
        ("support_heli", 1, false, 750, 0.),
        ("support_fob", 0, false, 16000, 100.),
        ("support_fob", 0, false, 0, 0.),
        ("support_fob", 1, false, 16000, 0.),
    ] {
        g.view.state.units = vec![Unit {
            id: 1,
            team,
            kind: catalog().units.iter().position(|u| u.id == id).unwrap(),
            hp: 5.,
            supply_points: stock,
            orders: if moving {
                vec![Command::Move([80., 0.])]
            } else {
                vec![]
            },
            ..default()
        }];
        let mut painter = Painter::begin(&g, &mut mesh);
        painter.supply_ranges();
        assert_eq!(!painter.ink.pos.is_empty(), radius > 0.);
        for (v, col) in painter.ink.pos.iter().zip(&painter.ink.color) {
            let p = (Vec3::from(*v) - painter.eye * 0.45).xz();
            assert!((p.length() - radius * g.scale()).abs() < 2. * painter.pixel);
            assert!(col[0] > col[1] && col[1] > col[2]);
        }
        painter.ink.finish(&mut mesh);
    }
}

#[test]
fn minimum_ring_follows_the_planned_firing_position_even_without_a_valid_aim() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.view.state.phase = Phase::Playing;
    g.view.state.units = vec![Unit {
        id: 1,
        kind: catalog()
            .units
            .iter()
            .position(|u| u.id == "sdf_tremor_cannon")
            .unwrap(),
        pos: [-1000., 0.],
        orders: vec![Command::Move([0., 0.])],
        hp: 5.,
        ammo: vec![2, 0],
        ..default()
    }];
    g.selected = vec![1];
    g.zoom = g.zoom_for_width(10000.);
    g.focus_point([0., 0.]);
    g.mode = Mode::AttackGround;
    g.gestures.queue_fire = true;
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
    let mut painter = Painter::begin(&g, &mut mesh);
    painter.artillery_spread();
    assert!(!painter.ink.pos.is_empty());
    for v in &painter.ink.pos {
        let at = (Vec3::from(*v) - painter.eye * 0.45).xz();
        assert!((at.length() - 2000. * g.scale()).abs() < 2. * painter.pixel);
    }
}

#[test]
fn artillery_ring_scales_with_the_map_and_keeps_a_visible_tactical_minimum() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.view.state.phase = Phase::Playing;
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
    for (width, radius, guided) in [(500., 49., false), (500., 8., true), (16000., 4., true)] {
        g.zoom = g.zoom_for_width(width);
        g.yaw = 0.6;
        g.gestures.artillery = Some(crate::controls::ArtilleryPreview {
            center: [0., 0.],
            radius,
            guided,
        });
        let mut painter = Painter::begin(&g, &mut mesh);
        painter.artillery_spread();
        let expected = (radius / g.metres_per_pixel()).max(4.);
        let mut radii = Vec::new();
        for (v, color) in painter.ink.pos.iter().zip(&painter.ink.color) {
            if *color == INK.extend(1.).to_array() {
                continue;
            }
            assert_eq!(color[1] > color[0], guided);
            let offset = Vec3::from(*v) - painter.eye * 1.2;
            radii.push(offset.xz().length() / painter.pixel);
        }
        assert!(!radii.is_empty());
        assert!(
            radii
                .iter()
                .all(|&r| ((r - expected).abs() - 1.).abs() < 0.01)
        );
        painter.ink.finish(&mut mesh);
    }
    g.gestures.artillery = None;
    let mut painter = Painter::begin(&g, &mut mesh);
    painter.artillery_spread();
    assert!(painter.ink.pos.is_empty());
}

#[test]
fn clearing_orders_removes_all_old_markings_in_the_same_mesh() {
    let g = Game::default();
    let u = Unit {
        path: vec![[-200., 0.], [0., 0.], [500., 0.]],
        orders: vec![Command::Fast([500., 0.]), Command::Move([600., 100.])],
        ..default()
    };
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
    let mut count = vec![];
    for selected in [false, true, false] {
        let mut painter = Painter::begin(&g, &mut mesh);
        let p = vec2(-10., 0.);
        painter.objectives();
        painter.unit(&u, p, selected);
        if selected {
            painter.orders(&u, p);
        }
        assert!(painter.ink.pos.iter().flatten().all(|v| v.is_finite()));
        painter.ink.finish(&mut mesh);
        assert!(
            mesh.attributes()
                .all(|(_, data)| data.len() == mesh.count_vertices())
        );
        count.push(mesh.count_vertices());
    }
    assert!(count[1] > count[0]);
    assert_eq!(count[0], count[2]);
}

#[test]
fn queued_boarding_and_garrison_draw_a_green_leg_to_the_current_target() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Starter);
    let carrier = g.state().units.iter().find_map(|u| u.mounted).unwrap();
    let mut squad = g
        .state()
        .units
        .iter()
        .find(|u| u.mounted == Some(carrier))
        .unwrap()
        .clone();
    squad.mounted = None;
    g.selected = vec![squad.id];
    for (command, dest) in [
        (Command::Mount(carrier), g.unit(carrier).unwrap().pos),
        (Command::Garrison(0), g.state().building(0).unwrap().pos),
    ] {
        g.focus_point(dest);
        let start = [dest[0] + 500., dest[1]];
        squad.orders = vec![Command::Move(start), command];
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
        let mut painter = Painter::begin(&g, &mut mesh);
        painter.orders(&squad, Vec2::from(start) * g.scale());
        assert!(
            painter.ink.color.iter().any(|c| c[1] > c[0] && c[1] > c[2]),
            "missing queued destination for {command:?}"
        );
    }
}

#[test]
fn long_orders_at_street_level_draw_the_visible_section() {
    let mut g = Game {
        board: 3,
        ..Default::default()
    };
    g.launch(Room::Practice);
    g.zoom = g.zoom_for_width(300.);
    g.focus_point(g.atlas_position(0., -4.));
    let u = Unit {
        path: vec![g.atlas_position(48., -4.)],
        ..Default::default()
    };
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
    let mut painter = Painter::begin(&g, &mut mesh);
    painter.orders(&u, vec2(-48., -4.));
    let visible = painter
        .ink
        .indices
        .iter()
        .filter(|&&i| painter.ink.pos[i as usize][0].abs() < 150. * g.scale())
        .count();
    assert!((240..420).contains(&visible), "visible vertices {visible}");
    assert!(
        painter.ink.indices.len() < 900,
        "off-screen trail was generated"
    );
}

#[test]
fn movement_chevrons_follow_travel_and_disappear_at_counter_zoom() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    let pos = g.atlas_position(-40., -13.);
    let u = Unit {
        kind: catalog()
            .units
            .iter()
            .position(|u| u.id == "sdf_centurion_apc")
            .unwrap(),
        hp: 10.,
        pos,
        heading: 0.58_f32.atan(),
        ..default()
    };
    g.focus_point(pos);
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
    for width in [240., 12000.] {
        g.zoom = g.zoom_for_width(width);
        for reversing in [false, true] {
            g.travel.clear();
            if reversing {
                g.travel.insert(u.id, vec2(-1., -0.58));
            }
            let mut painter = Painter::begin(&g, &mut mesh);
            let p = Vec2::from(pos) * g.scale();
            painter.unit(&u, p, false);
            let project = |i: usize| {
                let [x, y, z] = painter.ink.pos[painter.ink.indices[i] as usize];
                vec2(x, z * 0.8 - y * 0.6)
            };
            if width == 12000. {
                assert!(
                    painter.ink.indices.is_empty(),
                    "the HUD owns the distant counter"
                );
                continue;
            }
            let (tip, left, right) = (0, 1, 7);
            let (a, b) = (project(tip) - project(left), project(tip) - project(right));
            let axis = (a + b).normalize();
            let expected = (g.project([pos[0] + 10., pos[1] + 5.8]) - g.project(pos)).normalize();
            let direction = if reversing { -expected } else { expected };
            let err = axis.angle_to(direction).to_degrees().abs();
            let skew = (a.length() - b.length()).abs() / a.length();
            eprintln!(
                "{width} m, reversing {reversing}, wing length difference {:.2}%, heading error {err:.3} degrees",
                skew * 100.
            );
            assert!(skew < 0.01 && err < 0.5);
        }
    }
}

#[test]
fn reposition_draws_the_same_extra_boundary_as_buying_a_scout() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Starter);
    let u = g
        .state()
        .units
        .iter()
        .find(|u| u.present() && catalog().units[g.deck().cards[u.card].unit].forward > 0.)
        .unwrap();
    let (card, id) = (u.card, u.id);
    g.selected = vec![id];
    g.focus_point([g.state().deployment_edge(g.team(), card), 0.]);
    let gold = |g: &Game| {
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
        let mut painter = Painter::begin(g, &mut mesh);
        painter.objectives();
        painter
            .ink
            .color
            .into_iter()
            .filter(|c| c[0] == GOLD.x)
            .count()
    };
    let baseline = gold(&g);
    g.mode = Mode::Reposition;
    let reposition = gold(&g);
    g.buying = Some(card);
    g.mode = Mode::Move;
    let purchase = gold(&g);
    assert!(purchase > baseline);
    assert_eq!(reposition, purchase);
}

#[test]
fn soft_discs_share_vertices_and_clear_the_previous_frame() {
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
    for count in [2, 1] {
        let mut marks = Marks::begin(&mut mesh);
        marks.tri(Vec3::ZERO, Vec3::X, Vec3::Y, INK);
        for i in 0..count {
            marks.feather(Vec3::Z * i as f32, Vec3::X, Vec3::Y, GOLD, 0.6);
        }
        marks.finish(&mut mesh);
        assert_eq!(mesh.count_vertices(), 3 + 9 * count);
        assert!(mesh.attribute(Mesh::ATTRIBUTE_NORMAL).is_none());
        let indices = mesh.indices().unwrap().iter().collect::<Vec<_>>();
        assert_eq!(&indices[..3], &[0, 1, 2]);
        assert_eq!(indices.len(), 3 + 24 * count);
        for (disc, fan) in indices[3..].as_chunks::<24>().0.iter().enumerate() {
            let center = 3 + disc * 9;
            for (i, tri) in fan.as_chunks::<3>().0.iter().enumerate() {
                assert_eq!(*tri, [center, center + 1 + i, center + 1 + (i + 1) % 8]);
            }
        }
    }
}

#[test]
fn arc_segments_share_their_common_edge_and_keep_the_original_winding() {
    let base = Base::flat(Vec3::ZERO, 1.);
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
    for (width, segments, vertices) in [(1., 3, 5), (0.5, 8, 18)] {
        let mut marks = Marks::begin(&mut mesh);
        base.arc(&mut marks, 1., width, 0.0..0.25, GOLD);
        assert_eq!(marks.pos.len(), vertices);
        let points = marks
            .indices
            .iter()
            .map(|&i| marks.pos[i as usize])
            .collect::<Vec<_>>();
        let mut expected = Vec::new();
        for i in 0..segments {
            let angle = |j| j as f32 * 0.25 / segments as f32;
            let a = base.radial(angle(i), 1.);
            let b = base.radial(angle(i + 1), 1.);
            if width == 1. {
                expected.extend([a, base.p, b]);
            } else {
                let c = base.radial(angle(i), 1. - width);
                let d = base.radial(angle(i + 1), 1. - width);
                expected.extend([a, c, d, d, b, a]);
            }
        }
        assert_eq!(
            points,
            expected.iter().map(|p| p.to_array()).collect::<Vec<_>>()
        );
        marks.finish(&mut mesh);
    }
}

#[test]
fn facing_arrow_points_along_the_heading_at_both_zoom_levels() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.view.state.phase = Phase::Playing;
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
    for (width, dir) in [(500., Vec2::X), (16000., -Vec2::Y)] {
        g.zoom = g.zoom_for_width(width);
        g.yaw = 0.6;
        g.focus_point([0., 0.]);
        let mut painter = Painter::begin(&g, &mut mesh);
        painter.facing_arrow(Vec2::ZERO, dir, GOLD);
        let mut reach = 0_f32;
        for (v, color) in painter.ink.pos.iter().zip(&painter.ink.color) {
            if *color == GOLD.extend(1.).to_array() {
                let offset = Vec3::from(*v) - painter.eye * 0.45;
                let along = offset.xz().dot(dir) / painter.pixel;
                assert!(along > 8.);
                reach = reach.max(along);
            }
        }
        assert!((43. ..47.).contains(&reach), "{reach}");
        painter.ink.finish(&mut mesh);
    }
}

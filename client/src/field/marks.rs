//! All moving ground markings share one unlit vertex-colour batch. Reuse
//! the buffers between frames, including when a long group order ends.
use super::*;
use bevy::mesh::VertexAttributeValues;

pub(super) const TEAM: [Vec3; 2] = [vec3(0.04, 0.72, 1.65), vec3(1.62, 0.14, 0.06)];
pub(super) const GOLD: Vec3 = vec3(1.74, 0.87, 0.21);
pub(super) const BONE: Vec3 = vec3(0.93, 0.81, 0.56);
pub(super) const INK: Vec3 = vec3(0.014, 0.019, 0.028);

pub(super) struct Marks {
    pub eye: Vec3,
    pos: Vec<[f32; 3]>,
    color: Vec<[f32; 4]>,
    normals: Vec<[f32; 3]>,
}

impl Marks {
    pub fn begin(mesh: &mut Mesh) -> Self {
        let take3 = |v| {
            if let Some(VertexAttributeValues::Float32x3(a)) = v {
                a
            } else {
                vec![]
            }
        };
        let mut pos = take3(mesh.remove_attribute(Mesh::ATTRIBUTE_POSITION));
        let normals = take3(mesh.remove_attribute(Mesh::ATTRIBUTE_NORMAL));
        let mut color = if let Some(VertexAttributeValues::Float32x4(a)) =
            mesh.remove_attribute(Mesh::ATTRIBUTE_COLOR)
        {
            a
        } else {
            vec![]
        };
        pos.clear();
        color.clear();
        Self {
            eye: OVERLAY,
            pos,
            color,
            normals,
        }
    }
    pub fn finish(mut self, mesh: &mut Mesh) {
        self.normals.resize(self.pos.len(), [0., 1., 0.]);
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, self.pos);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, self.color);
        mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals);
    }
    pub fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, tint: Vec3) {
        self.facet(a, b, c, tint, 1.);
    }
    /// Wreckage uses the blended batch so its faces can fade with the soot.
    pub fn facet(&mut self, a: Vec3, b: Vec3, c: Vec3, tint: Vec3, opacity: f32) {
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
        let mut prev = p + x;
        const D: f32 = std::f32::consts::FRAC_1_SQRT_2;
        for v in [
            (x + y) * D,
            y,
            (y - x) * D,
            -x,
            -(x + y) * D,
            -y,
            (x - y) * D,
            x,
        ] {
            let next = p + v;
            self.pos
                .extend([p.to_array(), prev.to_array(), next.to_array()]);
            self.color.extend([inner, outer, outer]);
            prev = next;
        }
    }
    pub fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, tint: Vec3) {
        self.tri(a, b, c, tint);
        self.tri(c, d, a, tint);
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
        let mut l = self.radial(span.start, radius);
        let mut r = self.radial(span.start, radius - width);
        for i in 1..=n {
            let angle = span.start + (span.end - span.start) * (i as f32 / n as f32);
            let a = self.radial(angle, radius);
            if filled {
                m.tri(l, self.p, a, color);
            } else {
                let b = self.radial(angle, radius - width);
                m.quad(l, r, b, a, color);
                r = b;
            }
            l = a;
        }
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
    pub fn token(self, m: &mut Marks, u: &Unit, selected: bool, distant: bool, pixel: f32) {
        let team = TEAM[u.team];
        let accent = if selected { GOLD } else { team };
        if distant {
            // A screen-sized unit glyph and a dark keyline, distinct from
            // a physical body. Keep a team's own colour inside selection.
            let outer = Self {
                p: self.p - m.eye * 0.01,
                ..self
            };
            outer.arc(m, 1.68, 1.68, 0.0..1., INK);
            if u.building.is_some() {
                m.diamond(self.p, 1.2 * self.x.length(), team);
            } else {
                // The notch is the back of the symbol.
                let tip = self.at(1.63, 0.);
                let tail = self.at(-0.58, 0.);
                for side in [-1., 1.] {
                    m.tri(tip, self.at(-1.14, side * 1.12), tail, team);
                }
            }
        } else {
            self.chevron(m, 3.08, 0.53, accent);
        }
        let stroke = (1.65 * pixel / self.x.length()).min(0.68);
        if selected || u.building.is_some() {
            for n in 0..4 {
                let a = n as f32 * 0.25;
                self.arc(m, 2.48, stroke, a + 0.035..a + 0.214, accent);
            }
        } else if !distant {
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
    pub fn objectives(&mut self) {
        let g = self.g;
        let scale = g.scale();
        let map = g.map();
        let s = g.state();
        let width = 1.4 * self.pixel;
        let marker = 7.5 * self.pixel;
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
        if g.settings.grid {
            self.grid();
        }
        for (i, (z, c)) in map.zones.iter().zip(&s.zones).enumerate() {
            let color = if c.contested {
                GOLD
            } else {
                c.owner.map_or(BONE, |team| TEAM[team])
            };
            let p = Vec2::from(z.pos) * scale;
            let r = Vec2::from(z.size) * scale * 0.5;
            let zone = Rect::from_corners(p - r, p + r);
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
            let gate = g.gate.and_then(|i| gates.get(i)).or_else(|| {
                gates
                    .iter()
                    .min_by(|a, b| distance(**a).total_cmp(&distance(**b)))
            });
            if let Some(&entry) = gate
                && dest.abs().max_element() <= map.size * 0.5
            {
                let ink = match g.mode {
                    Mode::Attack => vec3(2., 0.26, 0.1),
                    Mode::Reverse => BONE,
                    Mode::Fast => vec3(0.21, 1.34, 0.74),
                    _ => GOLD,
                };
                self.stripe(Vec2::from(entry) * scale, dest * scale, width, ink);
                self.symbol(dest * scale, marker)
                    .arc(&mut self.ink, 0.91, 0.21, 0.0..1., ink);
            }
        }
        if let Some(r) = &s.relay
            && s.tick < r.until
            && r.recovered.is_none()
        {
            let base = self.symbol(Vec2::from(r.pos) * scale, marker);
            base.arc(&mut self.ink, 2.1, 0.21, 0.0..1., GOLD);
            base.arc(&mut self.ink, 1.5, 0.26, 0.0..1., GOLD);
        }
    }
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
        painter.unit(&u, p, 4. * painter.pixel, selected);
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
        .pos
        .iter()
        .filter(|v| v[0].abs() < 150. * g.scale())
        .count();
    assert!((240..420).contains(&visible), "visible vertices {visible}");
    assert!(
        painter.ink.pos.len() < 900,
        "off-screen trail was generated"
    );
}

#[test]
fn movement_glyphs_have_symmetric_wings_in_screen_space_at_both_zooms() {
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
            painter.unit(&u, p, 4. * painter.pixel, false);
            let project = |i: usize| {
                let [x, y, z] = painter.ink.pos[i];
                vec2(x, z * 0.8 - y * 0.6)
            };
            let (tip, left, right) = if width < 500. {
                (0, 1, 7)
            } else {
                (36, 37, 40)
            };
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

//! Per-soldier cover around a squad's order position.
use super::*;
use glam::Vec2;

pub const SHELTER_RANGE: f32 = 32.;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum CoverKind {
    Tree,
    Crater,
    Wall,
    Wreck,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SoldierPose {
    pub pos: Point,
    pub cover: Option<CoverKind>,
    pub low: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CoverPlan {
    anchor: Point,
    facing: Vec2,
    next_check: u32,
    features: Vec<Feature>,
    posts: Vec<Post>,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Post {
    feature: Option<Feature>,
    // Reversed so each completed leg just pops off the end.
    route: Vec<Point>,
    recoil_until: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Feature {
    Wreck { id: u32, centre: Vec2, radius: f32 },
    Tree { centre: Vec2, half: f32 },
    Wall { id: usize, centre: Vec2, half: Vec2 },
    Crater(maps::Crater),
}

impl Wreck {
    pub fn foot_clearance(&self) -> f32 {
        self.radius() + 0.45
    }
}

impl Unit {
    pub fn soldier_count(&self) -> usize {
        if !self.alive() || !self.on_foot() {
            return 0;
        }
        let n = self.data().troop_count() as f32;
        (self.hp / self.data().hp * n).ceil().clamp(1., n) as usize
    }
}

fn cuts_circle(a: Vec2, b: Vec2, centre: Vec2, radius: f32) -> bool {
    let leg = b - a;
    let along = (centre - a).dot(leg) / leg.length_squared().max(1e-6);
    (a + leg * along.clamp(0., 1.)).distance_squared(centre) < radius * radius
}

impl Feature {
    fn kind(self) -> CoverKind {
        match self {
            Self::Tree { .. } => CoverKind::Tree,
            Self::Crater(_) => CoverKind::Crater,
            Self::Wall { .. } => CoverKind::Wall,
            Self::Wreck { .. } => CoverKind::Wreck,
        }
    }

    fn intact(self, s: &State) -> bool {
        match self {
            Self::Tree { centre, .. } => !s.map().cleared(centre.into()),
            Self::Wall { id, .. } => s.buildings[id] > 0.,
            Self::Wreck { id, .. } => s.wrecks.iter().any(|w| w.id == id && w.hp > 0.),
            Self::Crater(_) => true,
        }
    }

    // A shot from the exposed side can bypass even a fully occupied post.
    fn shields(self, pos: Vec2, source: Vec2) -> bool {
        match self {
            Self::Crater(c) => c.depth(pos.into()) >= 0.45,
            Self::Wreck { centre, radius, .. } => cuts_circle(pos, source, centre, radius),
            Self::Tree { centre, half } => cuts_circle(pos, source, centre, half),
            Self::Wall { centre, half, .. } => {
                let d = centre - pos;
                let inv = (source - pos)
                    .recip()
                    .clamp(Vec2::splat(-1e7), Vec2::splat(1e7));
                let a = (d - half) * inv;
                let b = (d + half) * inv;
                a.min(b).max_element().max(0.) <= a.max(b).min_element().min(1.)
            }
        }
    }

    // Fill the protected face from the middle out. A narrow obstacle
    // only has room for a few files. Overflow must find another post.
    fn place(self, anchor: Vec2, facing: Vec2, rank: usize, clearance: f32) -> Option<Vec2> {
        let row = |width: f32| {
            let files = (width / 1.65).floor() as usize * 2 + 1;
            let file = rank % files;
            let side = if file.is_multiple_of(2) { 1. } else { -1. };
            (file.div_ceil(2) as f32 * 1.65 * side, rank / files)
        };
        let point = match self {
            Self::Wreck { centre, radius, .. } => {
                let (x, z) = row(radius - 0.55);
                if z >= 2 {
                    return None;
                }
                centre - facing * (radius + 1.8 + z as f32 * 1.55) + facing.perp() * x
            }
            Self::Wall { centre, half, .. } => {
                let normal = if facing.x.abs() > facing.y.abs() {
                    Vec2::X * facing.x.signum()
                } else {
                    Vec2::Y * facing.y.signum()
                };
                let side = normal.perp();
                let width = half.dot(side.abs()) - 0.65;
                if width <= 0. {
                    return None;
                }
                let (x, z) = row(width);
                if z >= 2 {
                    return None;
                }
                // Shift the entire line inward at a corner. Clamping every
                // soldier separately would send several to the same point.
                let margin = (width - (width / 1.65).floor().min(4.) * 1.65).max(0.);
                let offset = (anchor - centre).dot(side).clamp(-margin, margin);
                centre - normal * (half.dot(normal.abs()) + clearance + 0.6 + z as f32 * 1.55)
                    + side * (offset + x)
            }
            Self::Tree { centre, half } => {
                let (x, z) = row(half * 0.8);
                if z >= 2 {
                    return None;
                }
                let edge = half / facing.abs().max_element();
                centre - facing * (edge + 0.75 + z as f32 * 1.55) + facing.perp() * x
            }
            Self::Crater(c) => {
                // A shallow scrape has less usable inner slope than a large bowl.
                let radius = (c.radius * 0.65).min((c.radius - 2.5).max(0.) * 0.9);
                let (x, z) = row(1.3 * radius);
                let r = radius - 1.7 * z as f32;
                if r < 0. {
                    return None;
                }
                Vec2::from(c.pos) + Vec2::from_angle(x / radius.max(0.1)).rotate(facing) * r
            }
        };
        (point.distance_squared(anchor) <= (SHELTER_RANGE - 1.).powi(2)
            && self.shields(point, point + facing * 100.))
        .then_some(point)
    }
}

impl State {
    fn nearby_cover(&self, anchor: Point) -> Vec<Feature> {
        let map = self.map();
        let at = Vec2::from(anchor);
        let mut result = Vec::new();
        for w in &self.wrecks {
            if w.hp > 0. && w.tick < self.tick && distance(w.pos, anchor) <= w.radius() + 4. {
                result.push(Feature::Wreck {
                    id: w.id,
                    centre: w.pos.into(),
                    radius: w.radius(),
                });
            }
        }
        for &c in map.local_craters(anchor) {
            if c.radius >= 2.5 && distance(c.pos, anchor) <= c.radius + 2. {
                result.push(Feature::Crater(c));
            }
        }
        for id in map.structures_near(anchor, 6.) {
            if let Some(site) = self.building(id).filter(|b| b.hp > 0.) {
                let centre = Vec2::from(site.pos);
                let half = Vec2::from(site.size) * 0.5;
                if ((centre - at).abs() - half)
                    .max(Vec2::ZERO)
                    .length_squared()
                    <= 36.
                {
                    result.push(Feature::Wall { id, centre, half });
                }
            }
        }
        let mut trees = map.nearby_trunks(anchor, 12.);
        trees.sort_by(|a, b| distance(anchor, a.0).total_cmp(&distance(anchor, b.0)));
        result.extend(trees.into_iter().map(|(p, half)| Feature::Tree {
            centre: p.into(),
            half,
        }));
        result
    }

    // Prefer observed fire directed at this squad, even if a weapon still
    // has a lock on the old contact. Never query the aim of a hidden unit.
    fn cover_direction(&self, u: &Unit, previous: Vec2) -> Vec2 {
        let mut best = None;
        for other in &self.units {
            if other.team == u.team || !other.present() || other.airborne() || other.train() {
                continue;
            }
            let delta = Vec2::from(other.pos) - Vec2::from(u.pos);
            let d = delta.length_squared();
            if d < 1. || d > u.data().sight.powi(2) || !self.visible(other) {
                continue;
            }
            let fired = other
                .shot
                .filter(|&(when, p)| {
                    self.tick.saturating_sub(when) < 3 * HZ && distance(p, u.pos) <= 16.
                })
                .map_or(0, |(tick, _)| tick + 1);
            let score = d * if u.target == Some(other.id) { 0.75 } else { 1. };
            if best.is_none_or(|(t, r, _)| fired > t || (fired == t && score < r)) {
                best = Some((fired, score, delta));
            }
        }
        best.map_or_else(
            || {
                previous
                    .try_normalize()
                    .unwrap_or(Vec2::from_angle(u.heading))
            },
            |(_, _, delta)| delta.normalize(),
        )
    }

    fn clear_of_hulls(&self, from: Vec2, to: Vec2) -> bool {
        self.wrecks
            .iter()
            .all(|w| !cuts_circle(from, to, w.pos.into(), w.foot_clearance()))
    }

    // The squad anchor can be ordered right onto a wreck. Its individual
    // members still skirt the hull, including on a full reversal of the threat.
    fn foot_route(&self, start: Vec2, end: Vec2, anchor: Vec2) -> Option<Vec<Point>> {
        let map = self.map();
        let route = if let Some(w) = self
            .wrecks
            .iter()
            .find(|w| cuts_circle(start, end, w.pos.into(), w.foot_clearance()))
        {
            let centre = Vec2::from(w.pos);
            let from = (start - centre).to_angle();
            let angle = ((end - centre).to_angle() - from + PI).rem_euclid(2. * PI) - PI;
            let mut result = None;
            for turn in [angle, angle - angle.signum() * 2. * PI] {
                let n = (turn.abs() / 0.28).ceil().max(1.) as usize;
                let mut path = Vec::with_capacity(n + 2);
                let mut p = start;
                // Pass inside the front rank and outside the rear one.
                // Leave space for the chord between successive turns.
                let radius = if end.distance(centre) > w.radius() + 3. {
                    w.radius() + 4.65
                } else {
                    w.foot_clearance() + 0.3
                };
                for j in 0..=n {
                    let t = j as f32 / n as f32;
                    let q = centre + Vec2::from_angle(from + turn * t) * radius;
                    if !map.segment_open(p.into(), q.into()) || !self.clear_of_hulls(p, q) {
                        break;
                    }
                    path.push(q.into());
                    p = q;
                }
                if path.len() == n + 1
                    && map.segment_open(p.into(), end.into())
                    && self.clear_of_hulls(p, end)
                {
                    path.push(end.into());
                    result = Some(path);
                    break;
                }
            }
            result?
        } else {
            map.refine(start.into(), vec![end.into()])
        };
        let mut p = start;
        let mut length = 0.;
        for &q in &route {
            let q = Vec2::from(q);
            length += p.distance(q);
            if length > 2. * SHELTER_RANGE
                || anchor.distance_squared(q) > SHELTER_RANGE.powi(2)
                || !self.clear_of_hulls(p, q)
            {
                return None;
            }
            p = q;
        }
        (p == end).then_some(route)
    }

    fn initial_poses(&self, u: &Unit, facing: Vec2) -> Vec<SoldierPose> {
        let count = u.soldier_count();
        let at = Vec2::from(u.pos);
        let forward = Vec2::from_angle(u.heading);
        let mut poses: Vec<SoldierPose> = Vec::with_capacity(count);
        for i in 0..count {
            let side = if i.is_multiple_of(2) { -1. } else { 1. };
            let rank = (count - 1) as f32 * 0.5 - i as f32;
            let offset = forward * (rank * 0.91) + forward.perp() * side;
            let mut p = at + offset;
            if !self.map().segment_open(u.pos, p.into()) {
                p = at;
            }
            for w in &self.wrecks {
                let centre = Vec2::from(w.pos);
                let delta = at - centre;
                if p.distance(centre) < w.foot_clearance() {
                    let away = delta.try_normalize().unwrap_or(-facing);
                    p = centre
                        + away * (w.foot_clearance() + 0.25)
                        + away.perp() * ((i as f32 + 1.) * 0.55 * side);
                }
            }
            if !self.map().walkable(p.into())
                || !self.clear_of_hulls(p, p)
                || poses.iter().any(|q| p.distance_squared(q.pos.into()) < 0.8)
            {
                let Some(free) = (0..80).find_map(|k| {
                    let q = at + Vec2::from_angle(k as f32 * 2.4) * ((k + 1) as f32).sqrt();
                    (self.map().segment_open(u.pos, q.into())
                        && self.clear_of_hulls(q, q)
                        && poses
                            .iter()
                            .all(|p| q.distance_squared(p.pos.into()) >= 0.8))
                    .then_some(q)
                }) else {
                    return Vec::new();
                };
                p = free;
            }
            poses.push(SoldierPose {
                pos: p.into(),
                ..Default::default()
            });
        }
        poses
    }

    fn assign_posts(&self, plan: &CoverPlan, poses: &[SoldierPose]) -> Vec<Post> {
        let anchor = Vec2::from(plan.anchor);
        let mut posts = vec![Post::default(); poses.len()];
        let mut occupied = Vec::new();
        for rank in 0..poses.len() {
            for &feature in &plan.features {
                let Some(goal) =
                    feature.place(anchor, plan.facing, rank, self.map().wall_clearance())
                else {
                    continue;
                };
                if !self.map().walkable(goal.into())
                    || !self.clear_of_hulls(goal, goal)
                    || occupied
                        .iter()
                        .any(|&p| goal.distance_squared(p) < 1.35 * 1.35)
                {
                    continue;
                }
                let Some((i, man)) = poses
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| posts[*i].feature.is_none())
                    .min_by(|(_, a), (_, b)| {
                        goal.distance_squared(a.pos.into())
                            .total_cmp(&goal.distance_squared(b.pos.into()))
                    })
                else {
                    return posts;
                };
                if let Some(mut route) = self.foot_route(man.pos.into(), goal, anchor) {
                    route.reverse();
                    posts[i] = Post {
                        feature: Some(feature),
                        route,
                        recoil_until: 0,
                    };
                    occupied.push(goal);
                    if occupied.len() == poses.len() {
                        return posts;
                    }
                }
            }
        }
        // No room behind a trunk? The rest still finish the move near
        // the ordered point without being counted as protected.
        if !occupied.is_empty() {
            for (pose, post) in poses.iter().zip(&mut posts) {
                if post.feature.is_some() {
                    continue;
                }
                let from = Vec2::from(pose.pos);
                let free = |q: Vec2| {
                    occupied
                        .iter()
                        .all(|&p| q.distance_squared(p) >= 1.35 * 1.35)
                };
                if from.distance_squared(anchor) <= 16. && free(from) {
                    occupied.push(from);
                    continue;
                }
                for i in 1..=36 {
                    let q = anchor + Vec2::from_angle(i as f32 * 2.4) * (i as f32).sqrt();
                    if free(q)
                        && self.map().segment_open(plan.anchor, q.into())
                        && let Some(mut route) = self.foot_route(from, q, anchor)
                    {
                        route.reverse();
                        post.route = route;
                        occupied.push(q);
                        break;
                    }
                }
            }
        }
        posts
    }

    fn prepare_posts(&self, u: &Unit, plan: &mut CoverPlan, poses: &mut Vec<SoldierPose>) {
        plan.next_check = self.tick + HZ / 3;
        let features = self.nearby_cover(plan.anchor);
        if features.is_empty() {
            poses.clear();
            plan.posts.clear();
            plan.features.clear();
            return;
        }
        let facing = self.cover_direction(u, plan.facing);
        if features == plan.features
            && plan.facing.dot(facing) > 0.9
            && plan.posts.len() == u.soldier_count()
        {
            return;
        }
        plan.facing = facing;
        plan.features = features;
        if poses.len() != u.soldier_count() {
            *poses = self.initial_poses(u, facing);
        }
        plan.posts = self.assign_posts(plan, poses);
        if plan.posts.iter().all(|p| p.feature.is_none()) {
            poses.clear();
        }
    }

    pub(super) fn advance_shelter(&mut self) {
        for i in 0..self.units.len() {
            let u = &mut self.units[i];
            let Some(anchor) = u.shelter_anchor() else {
                u.cover_plan = None;
                u.shelter.clear();
                continue;
            };
            let mut plan = u.cover_plan.take().unwrap_or_default();
            let mut poses = std::mem::take(&mut u.shelter);
            if plan.anchor != anchor {
                plan.anchor = anchor;
                plan.next_check = 0;
                plan.posts.clear();
                if poses
                    .iter()
                    .any(|m| distance(m.pos, anchor) > SHELTER_RANGE)
                {
                    poses.clear();
                }
            }
            let count = u.soldier_count();
            poses.truncate(count);
            let u = &self.units[i];
            if self.tick >= plan.next_check
                || (!plan.posts.is_empty() && plan.posts.len() != count)
                || plan.features.iter().any(|&f| !f.intact(self))
            {
                self.prepare_posts(u, &mut plan, &mut poses);
            }
            for index in 0..poses.len() {
                let route = &plan.posts[index].route;
                if let Some(&next) = route.last() {
                    let p = Vec2::from(poses[index].pos);
                    let step = p.move_towards(next.into(), 5. * STEP);
                    // Let the soldier ahead finish a turn first. Remaining
                    // legs and model order give a strict priority at merges.
                    let waiting =
                        poses
                            .iter()
                            .zip(&plan.posts)
                            .enumerate()
                            .any(|(j, (other, post))| {
                                let q = Vec2::from(other.pos);
                                !post.route.is_empty()
                                    && (post.route.len(), j) < (route.len(), index)
                                    && step.distance_squared(q) < 1.
                                    && step.distance_squared(q) < p.distance_squared(q)
                            });
                    if !waiting && step.distance_squared(u.pos.into()) <= SHELTER_RANGE.powi(2) {
                        poses[index].pos = step.into();
                    }
                    if poses[index].pos == next {
                        plan.posts[index].route.pop();
                    }
                }
                let pose = &mut poses[index];
                let post = &plan.posts[index];
                pose.cover = post
                    .feature
                    .filter(|_| post.route.is_empty())
                    .map(Feature::kind);
                pose.low =
                    pose.cover.is_some() && self.tick >= post.recoil_until && !u.peeking(index);
            }
            let u = &mut self.units[i];
            u.shelter = poses;
            u.cover_plan = Some(plan);
        }
    }
}

impl Unit {
    fn shelter_anchor(&self) -> Option<Point> {
        if !self.present()
            || !self.on_foot()
            || self.building.is_some()
            || self.routing
            || self.close.flight_ticks > 0
            || self.close.engaged
            || self.close.planting > 0
        {
            return None;
        }
        if let Some(&goal) = self.path.last() {
            if self.path.len() == 1 && distance(self.pos, goal) <= 10. {
                return Some(goal);
            }
            if self.last_step != [0.; 2] || self.target.is_none() {
                return None;
            }
        }
        Some(self.pos)
    }

    // A single-shot weapon enters reload on the launch tick. Keep the
    // firer up for its muzzle flash and recoil before dropping behind cover.
    pub(super) fn shelter_recoil(&mut self, slot: usize, tick: u32) {
        let data = self.data();
        if let Some(plan) = &mut self.cover_plan {
            for (i, post) in plan.posts.iter_mut().enumerate() {
                if data.troop_weapon(i) == slot {
                    post.recoil_until = tick + HZ.div_ceil(8);
                }
            }
        }
    }

    fn peeking(&self, index: usize) -> bool {
        if self.suppressed() || self.return_fire && self.retaliate.is_none() {
            return false;
        }
        match self.weapon_phase(self.data().troop_weapon(index)) {
            WeaponPhase::Firing { .. } | WeaponPhase::Ready => true,
            WeaponPhase::Aiming(progress) => progress >= 0.8,
            _ => false,
        }
    }

    /// Direct fire uses its launch point. Blast fragments radiate outwards
    /// from the impact. The squad still takes a single accuracy roll.
    pub(super) fn cover_from(&self, state: &State, source: Point) -> f32 {
        if self.shelter.is_empty()
            || !self.present()
            || self.building.is_some()
            || self.close.flight_ticks != 0
        {
            // Walking through a hull's footprint alone does not stop a bullet.
            if self.on_foot()
                && self.present()
                && self.building.is_none()
                && self.close.flight_ticks == 0
                && !state.map().infantry_cover(self.pos)
            {
                return state.map().cover(self.pos);
            }
            return self.cover(state);
        }
        let n = self.soldier_count().min(self.shelter.len());
        let mut sum = 0.;
        for (i, man) in self.shelter.iter().take(n).enumerate() {
            let ground = state.map().cover(man.pos).min(0.8);
            let shielded = man.cover.is_some()
                && self
                    .cover_plan
                    .as_ref()
                    .and_then(|plan| plan.posts.get(i))
                    .and_then(|post| post.feature)
                    .is_some_and(|f| f.intact(state) && f.shields(man.pos.into(), source.into()));
            let solid = if !shielded {
                0.
            } else if man.low {
                0.4
            } else {
                0.2
            };
            sum += (ground + (1. - ground) * solid).min(0.8);
        }
        sum / n.max(1) as f32
    }
}

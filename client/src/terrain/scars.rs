//! Use the same per-wall damage for every view of the building. Replay
//! seeks, late joins and multiple tiers lost in one hit all use the same mesh.
use super::*;
use isle_rules::{Site, State};
use std::sync::Arc;

#[derive(Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Stage {
    #[default]
    Intact,
    Chipped,
    Breached,
    Broken,
    Shell,
    Ruins,
}

impl Stage {
    fn of(site: Site) -> Self {
        let count = site.tier_count();
        let lost = count - site.tiers_left();
        match lost * 4 / count {
            4 => Self::Ruins,
            3 => Self::Shell,
            2 => Self::Broken,
            1 => Self::Breached,
            _ if site.max_hp - site.hp >= site.max_hp * 0.5 / f32::from(count) => Self::Chipped,
            _ => Self::Intact,
        }
    }

    fn cut(self) -> (f32, f32) {
        // Height of the cut at the centre, and amount of loose debris.
        match self {
            Self::Intact => unreachable!(),
            Self::Chipped => (1.68, 0.18),
            Self::Breached => (1.34, 0.36),
            Self::Broken => (0.98, 0.62),
            Self::Shell => (0.56, 0.9),
            Self::Ruins => (0., 1.),
        }
    }
}

// Quantise the HP lost to each wall independently. An old breach never
// shrinks when the next salvo hits a different side of the building.
#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
struct Profile {
    stage: Stage,
    walls: [Stage; 4],
}

impl Profile {
    fn of(site: Site, damage: Option<&[f32; 4]>) -> Self {
        let stage = Stage::of(site);
        let walls = damage.copied().unwrap_or_default().map(|loss| {
            let fraction = loss / site.max_hp;
            let wall = if fraction >= 0.75 {
                Stage::Shell
            } else if fraction >= 0.5 {
                Stage::Broken
            } else if fraction >= 0.25 {
                Stage::Breached
            } else if fraction > 0. {
                Stage::Chipped
            } else {
                Stage::Intact
            };
            wall.min(stage)
        });
        Self { stage, walls }
    }
}

#[derive(Default)]
pub(super) struct Damage {
    profiles: Vec<Profile>,
    cuts: Arc<[Cut]>,
}

pub(super) struct Changes {
    pub towns: Vec<bool>,
    pub facilities: bool,
}

impl Damage {
    // Look up geometry only for damaged sites, and upload only the affected
    // district when a visible threshold changes. Never rebuild for each bullet.
    pub(super) fn update(&mut self, game: &Game, board: &mut Board, changed: bool) -> Changes {
        let map = board.map;
        let mut changes = Changes {
            towns: vec![changed; map.buildings.len()],
            facilities: changed,
        };
        if changed {
            self.profiles = vec![Profile::default(); map.site_count()];
        }
        let state = game
            .in_match()
            .then(|| game.state())
            .filter(|s| s.map_id == board.id);
        let initial = state.map(|s| State::initial_buildings(s.map_id));
        for (id, old) in self.profiles.iter_mut().enumerate() {
            let profile = if let (Some(state), Some(initial)) = (state, initial)
                && let Some(&hp) = state.buildings.get(id)
                && hp < initial[id]
            {
                Profile::of(state.building(id).unwrap(), state.building_damage.get(&id))
            } else {
                Profile::default()
            };
            if profile == *old {
                continue;
            }
            if profile.stage == Stage::Ruins
                && old.stage != Stage::Ruins
                && let Some(cut) = Cut::new(board, id, *old)
            {
                board.collapsed.push(cut);
            }
            *old = profile;
            if map.facility_name(id).is_some() {
                changes.facilities = true;
            } else {
                changes.towns[map.roof(id).unwrap().2] = true;
            }
        }
        if changes.facilities || changes.towns.contains(&true) {
            board.ruins = self
                .profiles
                .iter()
                .map(|s| s.stage == Stage::Ruins)
                .collect();
            self.cuts = self
                .profiles
                .iter()
                .enumerate()
                .filter_map(|(id, &profile)| Cut::new(board, id, profile))
                .collect();
        }
        board.cuts = self.cuts.clone();
        changes
    }
}

// A broken roof line in local coordinates. The same chipped edge recedes as
// sections fail, without changing orientation or rerolling the rubble.
const STRIPS: usize = 24;

#[derive(Clone)]
pub(super) struct Cut {
    pub site: usize,
    pub town: Option<usize>,
    origin: Vec3,
    half: Vec2,
    height: f32,
    floor: f32,
    fallen: bool,
    severity: f32,
    walls: Vec<Wall>,
}

#[derive(Clone)]
struct Wall {
    side: Vec2,
    front: Vec2,
    line: [f32; STRIPS + 1],
    severity: f32,
}

const FACES: [Vec2; 4] = [Vec2::Y, Vec2::X, Vec2::NEG_Y, Vec2::NEG_X];

impl Wall {
    fn new(front: Vec2, seed: u32, level: f32, severity: f32) -> Self {
        let side = front.perp() * if seed & 4 == 0 { 1. } else { -1. };
        let line = std::array::from_fn(|i| {
            let x = i as f32 * 3. / STRIPS as f32 - 1.5;
            let noise = woods::byte(woods::pattern(ivec2(seed as i32, i as i32)), 1);
            level + 0.17 * x + 0.29 * (noise - 0.5) - 0.31 * (1. - (x + 0.23).abs() * 1.6).max(0.)
        });
        Self {
            side,
            front,
            line,
            severity,
        }
    }

    // u selects a strip across the roof, v measures height on a slope
    // running down the front wall. Cut solid and lit geometry together.
    fn project(&self, cut: &Cut, p: Vec3) -> Vec2 {
        let q = p - cut.origin;
        let xz = q.xz() / cut.half;
        vec2(
            (xz.dot(self.side) + 1.5) * (STRIPS as f32 / 3.),
            q.y / cut.height + 0.62 * xz.dot(self.front),
        )
    }

    fn distance(&self, p: Vec2, strip: usize) -> f32 {
        p.y - self.line[strip].lerp(self.line[strip + 1], p.x - strip as f32)
    }
}

impl Cut {
    fn new(board: &Board, site: usize, profile: Profile) -> Option<Self> {
        if profile.stage == Stage::Intact {
            return None;
        }
        let (p, size, district) = board.map.roof(site)?;
        let [base, top] = board.map.roof_elevations(site)?;
        let town = board.map.facility_name(site).is_none().then_some(district);
        let origin = point(Vec2::from(p), base) / board.scale;
        let height = (top - base) / board.scale;
        let floor = board.surface(origin.xz()) + (0.15 * height).min(3.2 / board.scale);
        let half = Vec2::from(size) / (2. * board.scale);
        let seed = woods::pattern(ivec2(site as i32, board.id as i32));
        let mut faces = profile.walls;
        if faces == [Stage::Intact; 4] {
            // Some scripted scenarios specify only the remaining HP.
            faces[seed as usize % 4] = profile.stage;
        }
        let (_, severity) = profile.stage.cut();
        let mut walls = Vec::new();
        for (i, stage) in faces.into_iter().enumerate() {
            if stage == Stage::Intact {
                continue;
            }
            let (mut level, amount) = stage.cut();
            // Tier loss also lowers the exposed edges of a split breach.
            level -= 0.22 * (severity - amount);
            // Keep storeys are set back. Pitched house roofs rise above their eaves.
            if site == district && board.map.buildings[district].style == Style::Keep {
                level -= 0.14;
            } else if site != district && town.is_some() {
                level += 0.19 * (1. - amount);
            }
            let noise = woods::pattern(ivec2(seed as i32, i as i32));
            walls.push(Wall::new(FACES[i], noise, level, amount));
        }
        Some(Self {
            site,
            town,
            origin,
            half,
            height,
            floor,
            fallen: profile.stage == Stage::Ruins,
            walls,
            severity,
        })
    }

    pub(super) fn near(&self, tile: IVec2) -> bool {
        // Include attachments that stream with their parent's adjacent tile.
        let delta = self.origin.xz() - tile.as_vec2() * 2. - Vec2::ONE;
        delta.abs().cmple(self.half + Vec2::splat(1.5)).all()
    }

    pub(super) fn apply(
        &self,
        board: &Board,
        geo: &mut Geometry,
        starts: [usize; 2],
        detail: bool,
    ) {
        if !self.fallen {
            self.clip(&mut geo.land, starts[0], false, board.id);
            self.clip(&mut geo.fire, starts[1], true, board.id);
        }
        if !detail {
            self.debris(board, &mut geo.land);
        }
    }

    fn clip(&self, batch: &mut Batch, start: usize, light: bool, map: usize) {
        let original_end = batch.points.len();
        for (index, wall) in self.walls.iter().enumerate() {
            // Each face cuts the fragments left by its predecessors. Only
            // add an inner skin once, otherwise every hit doubles the mesh.
            self.clip_wall(batch, start, wall, light, index == 0);
        }
        if !light {
            batch.architecture(original_end, map);
        }
    }

    fn clip_wall(
        &self,
        batch: &mut Batch,
        start: usize,
        wall: &Wall,
        light: bool,
        line_inside: bool,
    ) {
        let end = batch.points.len();
        let bounds = self.half * 1.18;
        for i in (start..end).step_by(3) {
            let points = [0, 1, 2].map(|j| Vec3::from(batch.points[i + j]));
            let centre = (points[0] + points[1] + points[2]) / 3. - self.origin;
            if centre.xz().abs().cmpgt(bounds).any() || centre.y < self.height * 0.045 {
                continue;
            }
            // Foundations and paving remain in place even when the cut
            // reaches the ground. Spanning pipes and aprons extend past
            // the eaves and are not part of the structure.
            if points.iter().all(|p| p.y <= self.floor) {
                continue;
            }
            if points.iter().any(|p| {
                (p.xz() - self.origin.xz())
                    .abs()
                    .cmpgt(self.half * 1.42)
                    .any()
            }) {
                continue;
            }
            let local = points.map(|p| wall.project(self, p));
            let [lo, hi] = [
                local.into_iter().fold(Vec2::MAX, Vec2::min),
                local.into_iter().fold(Vec2::MIN, Vec2::max),
            ];
            let first = (lo.x as usize).min(STRIPS - 1);
            let last = (hi.x as usize).min(STRIPS - 1);
            let line = &wall.line[first..=last + 1];
            let normal = Vec3::from(batch.normals[i]);
            let solid = !light && !detail_surface(normal, &points, self.height);
            let inset = normal * self.half.min_element().min(self.height) * 0.044;
            if line.iter().all(|&h| h > hi.y + 0.14) {
                if solid && line_inside {
                    lining(batch, points, inset);
                }
                continue;
            }
            let vertices = [0, 1, 2].map(|j| Vertex {
                pos: points[j],
                local: local[j],
                colour: Vec4::from(batch.colors[i + j]),
            });
            // Keep previously assigned UV ranges valid. Replace the first
            // face in place, and append only extra fragments to the batch.
            let mut slot = Some(i);
            if !line.iter().all(|&h| h < lo.y) {
                for strip in first..=last {
                    let mut poly = Polygon::triangle(vertices);
                    if strip > first {
                        poly.clip(|q| strip as f32 - q.x);
                    }
                    if strip < last {
                        poly.clip(|q| q.x - strip as f32 - 1.);
                    }
                    poly.clip(|q| wall.distance(q, strip));
                    if poly.len < 3 {
                        continue;
                    }
                    for j in 2..poly.len {
                        let tri = [poly.v[0], poly.v[j - 1], poly.v[j]];
                        let colours = tri.map(|v| {
                            let burn = (1. + wall.distance(v.local, strip) / 0.18).clamp(0., 1.);
                            let mut c = v.colour;
                            c *= 1. - 0.84 * burn;
                            c.w = v.colour.w;
                            c.to_array()
                        });
                        if solid && line_inside {
                            lining(batch, tri.map(|v| v.pos), inset);
                        }
                        let p = tri.map(|v| v.pos.to_array());
                        if let Some(index) = slot.take() {
                            batch.points[index..index + 3].copy_from_slice(&p);
                            batch.colors[index..index + 3].copy_from_slice(&colours);
                        } else {
                            batch.points.extend(p);
                            batch.colors.extend(colours);
                            batch.normals.extend([normal.to_array(); 3]);
                        }
                    }
                    if solid {
                        for j in 0..poly.len {
                            let a = poly.v[j];
                            let b = poly.v[(j + 1) % poly.len];
                            if wall.distance(a.local, strip).abs() < 0.0001
                                && wall.distance(b.local, strip).abs() < 0.0001
                            {
                                batch.quad(a.pos, a.pos - inset, b.pos - inset, b.pos, 0x6f5140);
                            }
                        }
                    }
                }
            }
            if slot.is_some() {
                batch.points[i..i + 3].fill(self.origin.to_array());
            }
        }
    }

    fn debris(&self, board: &Board, batch: &mut Batch) {
        let seed = ivec2(self.site as i32, board.id as i32);
        let unit = self.half.min_element().min(self.height);
        let floor = self.floor;
        let at = |x: f32, z: f32, rise: f32| {
            let p = self.origin.xz() + vec2(x, z) * self.half;
            point(p, floor + rise * unit)
        };
        // An ash-covered floor and the broken bases of interior partitions.
        // Keep them inside the surviving envelope and below the eaves.
        if self.town != Some(self.site) && !self.fallen {
            batch.block(
                point(self.origin.xz(), floor - unit * 0.14),
                point(self.half * 1.91, unit * 0.28),
                0x332d2b,
            );
            for x in [-0.45, 0.38] {
                for i in 0..5 {
                    let v = woods::byte(woods::pattern(seed + ivec2(i, (x * 31.) as i32)), 2);
                    let rise = 0.08 + v * 0.26;
                    let p = at(x, -0.7 + i as f32 * 0.225, 0.5 * rise);
                    let span = vec2(unit * 0.06, self.half.y * 0.221);
                    batch.block(p, point(span, unit * rise), tint(0x725646, 0.65 + 0.4 * v));
                }
            }
        }
        // Lay the same cracked beams and fragments under each successive
        // breach. Use the gameplay metre scale expected by the beam mesh.
        for n in 0..(6. + 23. * self.severity) as i32 {
            let h = woods::pattern(seed + ivec2(324, n));
            let x = 1.42 * woods::byte(h, 0) - 0.71;
            let z = 1.23 * woods::byte(h, 1) - 0.46;
            let angle = woods::byte(h, 2) * std::f32::consts::PI;
            let length = 0.13 + woods::byte(h, 3) * 0.20;
            let offset = Vec2::from_angle(angle) * length;
            let width = unit * water::METRES * (0.03 + 0.046 * woods::byte(h, 2));
            industry::beam(
                batch,
                at(x - offset.x, z - offset.y, 0.022) * water::METRES,
                at(x + offset.x, z + offset.y, 0.05 + length * 0.37) * water::METRES,
                width,
                width * 0.82,
                [0x655242, 0x352c2a, 0x89705a, 0x4a4142][h as usize % 4],
            );
        }
        for n in 0..(self.severity * 86.) as i32 {
            let h = woods::pattern(seed + ivec2(18, n));
            let x = 1.60 * woods::byte(h, 0) - 0.8;
            let z = 1.43 * woods::byte(h, 1) - 0.6;
            let size = unit * (0.04 + 0.15 * woods::byte(h, 2));
            let paint = [0x554846, 0x694639, 0x827366, 0x473d39][h as usize % 4];
            batch.taper(at(x, z, 0.001), size, 0.32 * size, 0.85 * size, 4, paint);
        }
        for wall in &self.walls {
            for n in 0..(wall.severity * 43.) as i32 {
                let hash = woods::pattern(seed + ivec2(17 * n, 79));
                let offset = wall.side * (woods::byte(hash, 0) * 1.65 - 0.92)
                    + wall.front * (0.84 + 0.45 * woods::byte(hash, 1));
                let p = self.origin.xz() + offset * self.half;
                let size = unit * (0.032 + 0.089 * woods::byte(hash, 2));
                let ground = board.surface(p) + size * 0.1;
                let paint = [0x443937, 0x725d4c, 0x95877b, 0x5b4d4a][hash as usize % 4];
                batch.taper(
                    point(p, ground + 0.015 * unit),
                    size,
                    0.6 * size,
                    1.2 * size,
                    5,
                    paint,
                );
            }
        }
    }
}

// Exterior faces are backface culled. A recessed reverse face keeps the
// ground and roads behind the building from showing through an opening.
fn lining(batch: &mut Batch, [a, b, c]: [Vec3; 3], inset: Vec3) {
    batch.tri(c - inset, b - inset, a - inset, 0x493b35);
}

fn detail_surface(normal: Vec3, points: &[Vec3; 3], height: f32) -> bool {
    normal == Vec3::ZERO
        || normal.y < -0.85
        || (points[1] - points[0])
            .cross(points[2] - points[0])
            .length_squared()
            < (height * 0.04).powi(4)
}

#[derive(Clone, Copy, Default)]
struct Vertex {
    pos: Vec3,
    local: Vec2,
    colour: Vec4,
}

// Clipping a triangle against three half planes adds at most three vertices.
#[derive(Default)]
struct Polygon {
    v: [Vertex; 6],
    len: usize,
}

impl Polygon {
    fn triangle(tri: [Vertex; 3]) -> Self {
        let mut p = Self::default();
        p.v[..3].copy_from_slice(&tri);
        p.len = 3;
        p
    }

    fn clip(&mut self, distance: impl Fn(Vec2) -> f32) {
        if self.len == 0 {
            return;
        }
        let input = self.v;
        let count = self.len;
        self.len = 0;
        let mut a = input[count - 1];
        let mut da = distance(a.local);
        for b in input.into_iter().take(count) {
            let db = distance(b.local);
            if (da > 0.) != (db > 0.) {
                let t = da / (da - db);
                self.v[self.len] = Vertex {
                    pos: a.pos.lerp(b.pos, t),
                    local: a.local.lerp(b.local, t),
                    colour: a.colour.lerp(b.colour, t),
                };
                self.len += 1;
            }
            if db <= 0. {
                self.v[self.len] = b;
                self.len += 1;
            }
            a = b;
            da = db;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn single(stage: Stage) -> Profile {
        Profile {
            stage,
            walls: [stage, Stage::Intact, Stage::Intact, Stage::Intact],
        }
    }

    fn area(batch: &Batch) -> f32 {
        batch
            .points
            .as_chunks::<3>()
            .0
            .iter()
            .map(|tri| {
                let [a, b, c] = tri.map(Vec3::from);
                (b - a).cross(c - a).length() * 0.5
            })
            .sum()
    }

    #[test]
    fn losing_a_tier_opens_the_original_roof_and_wall() {
        let board = Board::new(0);
        let mut last = f32::MAX;
        for stage in [
            Stage::Intact,
            Stage::Chipped,
            Stage::Breached,
            Stage::Broken,
            Stage::Shell,
        ] {
            let mut geo = Geometry::default();
            board.intact_roof(&mut geo, 0, 0);
            if let Some(cut) = Cut::new(&board, 0, single(stage)) {
                // Measure the surviving original faces without the new inner skin.
                cut.clip(&mut geo.land, 0, true, board.id);
            }
            let current = area(&geo.land);
            assert!(
                current > 0. && current < last,
                "{stage:?} area {current} previous {last}"
            );
            last = current;
        }
    }

    #[test]
    fn opposite_and_adjacent_hits_cut_the_matching_upper_walls_and_lights() {
        let board = Board::new(0);
        let state = State::default();
        let mut site = state.building(0).unwrap();
        for sides in [[0, 2], [1, 3], [0, 1], [2, 3]] {
            let mut damage = [0.; 4];
            for side in sides {
                damage[side] = site.max_hp * 0.25;
            }
            site.hp = site.max_hp * 0.5;
            let cut = Cut::new(&board, 0, Profile::of(site, Some(&damage))).unwrap();
            // A strip boundary can split even an intact window into new
            // triangles, so check the actual surviving area on each layer.
            for (i, face) in FACES.into_iter().enumerate() {
                let mut geo = Geometry::default();
                let p = cut.origin + point(face * cut.half, cut.height * 0.71);
                for batch in [&mut geo.land, &mut geo.fire] {
                    batch.block(p, Vec3::splat(0.001), 0xffffff);
                }
                let before = area(&geo.fire);
                cut.apply(&board, &mut geo, [0, 0], true);
                for batch in [&geo.land, &geo.fire] {
                    let remaining = area(batch) / before;
                    let expected = if sides.contains(&i) { 0. } else { 1. };
                    assert!(
                        (remaining - expected).abs() < 0.001,
                        "hit {sides:?}, wall {i} has {remaining} of its window"
                    );
                }
            }
        }
    }

    #[test]
    fn changing_the_struck_wall_at_equal_hp_refreshes_the_district() {
        let mut game = Game::default();
        game.launch(crate::Room::Practice);
        let mut damage = Damage::default();
        let mut board = Board::new(game.map_id());
        let half = game.state().building(0).unwrap().max_hp * 0.5;
        game.view.state.buildings[0] = half;
        game.view
            .state
            .building_damage
            .insert(0, [half, 0., 0., 0.]);
        damage.update(&game, &mut board, true);
        game.view
            .state
            .building_damage
            .insert(0, [0., 0., half, 0.]);
        let changes = damage.update(&game, &mut board, false);
        assert!(changes.towns[0]);
        assert!(!changes.towns[1..].contains(&true) && !changes.facilities);
        assert!(!damage.update(&game, &mut board, false).towns[0]);
    }

    #[test]
    fn damage_refreshes_only_changed_districts_and_rewinds_with_the_view() {
        let mut game = Game::default();
        game.launch(crate::Room::Practice);
        let mut damage = Damage::default();
        let mut board = Board::new(game.map_id());
        damage.update(&game, &mut board, true);
        let site = game.state().building(0).unwrap();
        let max = site.max_hp;
        assert_eq!(site.tier_count(), 4);
        for (hp, stage, refresh) in [
            (max - 1., Stage::Intact, false),
            (max * 0.875, Stage::Chipped, true),
            (max * 0.75 + 1., Stage::Chipped, false),
            (max * 0.75, Stage::Breached, true),
            (max * 0.50, Stage::Broken, true),
            (1., Stage::Shell, true),
            (0., Stage::Ruins, true),
            (max, Stage::Intact, true),
        ] {
            game.view.state.buildings[0] = hp;
            let mut board = Board::new(game.map_id());
            let changes = damage.update(&game, &mut board, false);
            assert_eq!(changes.towns[0], refresh);
            assert!(!changes.towns[1..].contains(&true) && !changes.facilities);
            assert_eq!(damage.profiles[0].stage, stage);
            assert_eq!(!board.cuts.is_empty(), stage != Stage::Intact);
            assert_eq!(!board.collapsed.is_empty(), stage == Stage::Ruins);
        }
        let lodge = (0..board.map.site_count())
            .find(|&i| board.map.facility_name(i) == Some("Park lodge"))
            .unwrap();
        let site = game.state().building(lodge).unwrap();
        assert_eq!(site.tier_count(), 2);
        game.view.state.buildings[lodge] = site.max_hp * 0.5;
        let changes = damage.update(&game, &mut board, false);
        assert!(!changes.towns.contains(&true) && changes.facilities);
        assert_eq!(damage.profiles[lodge].stage, Stage::Broken);
        assert_eq!(board.cuts[0].site, lodge);
    }

    #[test]
    fn removed_sections_lose_their_windows_on_both_mesh_layers() {
        let board = Board::new(0);
        let cut = Cut::new(&board, 0, single(Stage::Shell)).unwrap();
        let anchor = cut.origin + point(cut.walls[0].front * cut.half, cut.height);
        let neighbour = anchor + Vec3::X;
        let size = Vec3::splat(0.001);
        for detail in [false, true] {
            let mut geo = Geometry::default();
            for batch in [&mut geo.land, &mut geo.fire] {
                batch.block(neighbour, size, 0x777777);
                batch.block(anchor, size, 0x999999);
            }
            let before = geo.land.points[..36].to_vec();
            cut.apply(&board, &mut geo, [0, 0], detail);
            for batch in [&geo.land, &geo.fire] {
                assert_eq!(batch.points[..36], before);
                assert!(
                    batch.points[36..72]
                        .iter()
                        .all(|&v| Vec3::from(v) == cut.origin)
                );
                assert_eq!(batch.points.len(), batch.normals.len());
                assert_eq!(batch.points.len(), batch.colors.len());
            }
        }
    }

    #[test]
    fn lowering_a_wall_leaves_the_plaza_and_piles_debris_on_the_ruin() {
        let board = Board::new(0);
        let cut = Cut::new(&board, 0, single(Stage::Shell)).unwrap();
        let mut geo = Geometry::default();
        let paving = cut.origin + point(cut.half * cut.walls[0].front, cut.height * 0.055);
        geo.land.block(paving, Vec3::splat(0.0001), 0x808080);
        let plaza = geo.land.points.clone();
        cut.apply(&board, &mut geo, [0, 0], false);
        assert_eq!(&geo.land.points[..plaza.len()], plaza);
        let mut rubble = Geometry::default();
        Cut::new(&board, 0, single(Stage::Ruins)).unwrap().apply(
            &board,
            &mut rubble,
            [0, 0],
            false,
        );
        assert!(!rubble.land.points.is_empty() && rubble.fire.points.is_empty());
    }
}

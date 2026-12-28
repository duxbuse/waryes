//! On the map a convoy can project to a few pixels. Lay out the
//! highest priority contacts first, with short leaders back to the ground.
use super::*;

pub(super) enum Layer<'a> {
    Map(&'a Corridors),
    Ground,
    Flank(f32),
}

pub(super) struct Theatre {
    anchors: Vec<(Vec2, bool)>,
    placed: Vec<Rect>,
    displaced: std::collections::HashMap<u32, Vec2>,
}

impl Theatre {
    pub(super) fn new(anchors: Vec<(Vec2, bool)>) -> Self {
        Self {
            anchors,
            placed: Vec::new(),
            displaced: default(),
        }
    }

    pub(super) fn centre(&self, id: u32, anchor: Vec2) -> Vec2 {
        self.displaced.get(&id).copied().unwrap_or(anchor)
    }

    // Garrisons keep their world-space footprint when units switch to
    // counters. Protect their outlines before placing passing vehicles.
    pub(super) fn garrison(&mut self, anchor: Vec2) {
        self.placed
            .push(Rect::from_center_size(anchor, Vec2::splat(17.)));
    }

    // Reserve only the capture dial. Units keep their actual ground dot
    // and the same short leader limit as a column of vehicles.
    pub(super) fn flags(&mut self, g: &Game, space: &mut MarkerSpace) {
        for zone in g.map().zones.iter() {
            let p = g.project(g.state().zone_position(zone.pos));
            let dial = Rect::from_center_size(p, Vec2::splat(24.));
            self.placed.push(dial);
            space.symbols.push(dial);
        }
    }

    // Leave the label to the left of the aircraft throughout a pass.
    // Search outwards in short steps so that the pair hugs the edge of
    // the obstruction, including through diagonal crossings.
    pub(super) fn flight(
        &self,
        space: &MarkerSpace,
        anchor: Vec2,
        height: f32,
        width: f32,
    ) -> Vec2 {
        let size = vec2(1.4 * height, height);
        let clear = |p, caption| {
            let icon = Rect::from_center_size(p, size);
            let mut bounds = icon.inflate(1.);
            if caption {
                bounds.min.x = p.x - 13. - width;
                bounds.min.y = bounds.min.y.min(p.y - 8.5);
                bounds.max.y = bounds.max.y.max(p.y + 8.5);
            }
            space.free(bounds)
                && (p == anchor
                    || self
                        .anchors
                        .iter()
                        .all(|&(a, _)| a == anchor || !icon.inflate(2.).contains(a)))
        };
        let in_formation = |radius: f32| {
            self.anchors
                .iter()
                .filter(|&&(p, flying)| flying && anchor.distance_squared(p) < radius * radius)
                .nth(1)
                .is_some()
        };
        // Search up to two caption rows on either side of the obstacle.
        // Keep the two routes until the aircraft have cleared each
        // other's reach, so lifting off doesn't swap their labels.
        if in_formation(80.) {
            for step in 0..=20 {
                let d = 2. * step as f32;
                let lower = anchor + vec2(-d, d);
                if d <= 32. && clear(lower, true) {
                    return lower;
                }
                let upper = anchor - Vec2::Y * d;
                if clear(upper, true) {
                    return upper;
                }
            }
        }
        // In tighter formations fit every symbol before spending space
        // on repeated labels.
        let formation = in_formation(28.);
        // Follow one diagonal round the lower-left corner of the stack.
        // The nearest horizontal and vertical exits can be a full icon
        // apart even when the actual flight only advanced a pixel.
        if !formation {
            // Include the next row as the jet approaches it. A row
            // farther than the maximum leader length has no influence.
            let half = (size * 0.5 + Vec2::ONE).max(vec2(0., 8.5));
            let offset = space
                .symbols
                .iter()
                .chain(&space.occupied)
                .map(|r| {
                    let left = anchor.x + half.x - r.min.x;
                    let down = r.max.y + half.y - anchor.y;
                    let gap = (r.min.y - half.y - anchor.y)
                        .max(anchor.x - 13. - width - r.max.x)
                        .max(0.);
                    left.min(down).min(32. - gap)
                })
                .fold(0., f32::max);
            let p = anchor + vec2(-1., 1.) * (offset + 0.25);
            if offset > 0. && clear(p, true) {
                return p;
            }
        }
        if clear(anchor, !formation) {
            return anchor;
        }
        for caption in [true, false] {
            if caption && formation {
                continue;
            }
            for step in 1..=24 {
                let d = 2. * step as f32;
                for delta in [
                    vec2(-d, 0.),
                    vec2(0., d),
                    vec2(0., -d),
                    vec2(d, 0.),
                    vec2(-d, d) * std::f32::consts::FRAC_1_SQRT_2,
                    vec2(-d, -d) * std::f32::consts::FRAC_1_SQRT_2,
                    vec2(d, d) * std::f32::consts::FRAC_1_SQRT_2,
                    vec2(d, -d) * std::f32::consts::FRAC_1_SQRT_2,
                ] {
                    let p = anchor + delta;
                    if clear(p, caption) {
                        return p;
                    }
                }
            }
        }
        anchor
    }

    pub(super) fn place(
        &mut self,
        space: &MarkerSpace,
        id: u32,
        anchor: Vec2,
        height: f32,
        layer: Layer<'_>,
    ) {
        let size = vec2(height * 1.4, height);
        let bounds = |p| Rect::from_center_size(p, size);
        let clear = |r: Rect| self.placed.iter().all(|b| r.intersect(*b).is_empty());
        let mut slot = bounds(anchor);
        // A displaced counter has a 34 px role tag on its right. Allow
        // room for that tag and the next icon before reusing its row.
        let open_row = |p: Vec2| {
            self.displaced.values().all(|&other| {
                let gap = (p - other).abs();
                gap.x >= 60. || gap.y >= 18.
            })
        };
        let overlap = !clear(slot);
        if overlap
            || !matches!(layer, Layer::Map(_)) && (!clear(slot.inflate(1.5)) || !open_row(anchor))
        {
            // Prefer a single straight stem. Only a dense stack needs the
            // diagonals. Preserve the map pick at every real position.
            let offsets = [
                (0., 16.),
                (0., 19.),
                (20., 0.),
                (24., 0.),
                (0., 24.),
                (20., 16.),
                (0., 29.),
                (29., 0.),
                (24., 19.),
                (0., 35.),
                (35., 0.),
                (28., 21.),
                (20., 28.),
            ];
            // Use the same side for the whole pass, rather than flipping
            // above and below whenever the shortest available side changes.
            let preferred: &[Vec2] = match layer {
                Layer::Map(_) => &[],
                Layer::Ground => &[vec2(0., 24.), vec2(0., -24.)],
                Layer::Flank(side) => &[
                    vec2(side, 0.),
                    vec2(2. * side, 0.),
                    vec2(4. * side, 0.),
                    vec2(8. * side, 0.),
                    vec2(12. * side, 0.),
                    vec2(0., 24.),
                    vec2(0., -24.),
                ],
            };
            // Only an icon collision warrants going farther than one row.
            let fallback = offsets
                .into_iter()
                .take_while(|_| overlap)
                .flat_map(|(x, y)| [vec2(x, y), vec2(-x, -y), vec2(x, -y), vec2(-x, y)]);
            let mut first_free = None;
            let position = preferred
                .iter()
                .copied()
                .map(|d| anchor + d)
                .filter(|&p| open_row(p))
                .chain(fallback.map(|d| anchor + d))
                .filter(|&p| {
                    let r = bounds(p);
                    clear(r)
                        && space.free(r)
                        && self.anchors.iter().all(|&(a, flying)| {
                            (flying && !matches!(layer, Layer::Map(_)))
                                || (a == anchor && matches!(layer, Layer::Flank(_)))
                                || !r.inflate(2.).contains(a)
                        })
                })
                .find(|&p| {
                    // A clear anchor may be beside a garrison or dial. Its
                    // replacement must leave the approach clear too.
                    first_free.get_or_insert(p);
                    !matches!(layer, Layer::Map(roads) if roads.shoulder(p, size + Vec2::splat(6.)).is_some())
                });
            if let Some(p) = position.or(first_free) {
                self.displaced.insert(id, p);
                slot = bounds(p);
            }
        }
        self.placed.push(slot.inflate(1.5));
    }
}

// On the full map an entire village can fit under three counters.
// Project each main road once. Columns get a short perpendicular stem
// to the nearest free shoulder, with the true position at its foot.
#[derive(Default)]
pub(super) struct Corridors(Vec<(Vec2, Vec2, f32)>);

impl Corridors {
    pub(super) fn project(g: &Game) -> Self {
        Self(
            g.map()
                .roads
                .iter()
                .filter_map(|segment| {
                    let [a, b] = segment.map(|p| g.project(p));
                    let d = b - a;
                    Some((a, d.try_normalize()?, d.length()))
                })
                .collect(),
        )
    }

    pub(super) fn shoulder(&self, p: Vec2, size: Vec2) -> Option<Vec2> {
        let mut result = None;
        let mut best = f32::INFINITY;
        for &(a, along, length) in &self.0 {
            let rel = p - a;
            // A tag can cover a turn even when its centre projects beyond
            // the end of the road. Test the full rectangle on both screen
            // axes and then on the road normal (separating axis test).
            let end = along * length;
            let bounds = size * 0.5 + Vec2::ONE;
            if rel.cmplt(end.min(Vec2::ZERO) - bounds).any()
                || rel.cmpgt(end.max(Vec2::ZERO) + bounds).any()
            {
                continue;
            }
            let normal = along.perp();
            let offset = rel.dot(normal);
            let near = offset.abs();
            if near >= best {
                continue;
            }
            let half = normal.abs().dot(size) * 0.5;
            // The leader is an axis-aligned stroke, including at a bend.
            // Use the dominant axis so the short stroke crosses just one
            // lane and ends outside the symbol's original hit rectangle.
            if near < half + 1. {
                let axis = if normal.y.abs() >= normal.x.abs() {
                    Vec2::Y
                } else {
                    Vec2::X
                };
                let extent = ((half + 3.5) / normal.dot(axis).abs()).ceil();
                let side = if offset.abs() < 3. {
                    -1.
                } else {
                    (offset * normal.dot(axis)).signum()
                };
                result = Some(axis * side * extent);
                best = near;
            }
        }
        result
    }
}

impl Theatre {
    pub(super) fn roadside(
        &mut self,
        space: &MarkerSpace,
        roads: &Corridors,
        id: u32,
        anchor: Vec2,
        height: f32,
    ) -> bool {
        let size = vec2(height * 1.4, height);
        // Leave the casing and a little ground visible beside the
        // route. At forks prefer the clear arm, then a narrow shoulder,
        // and only then an otherwise free position across the route.
        let clearance = size + Vec2::splat(6.);
        let Some(step) = roads.shoulder(anchor, clearance) else {
            return false;
        };
        // At a fork, either straight shoulder can be on the other road.
        // Search the four corners before falling back to a blocked arm.
        let axis = step.normalize();
        let across = axis.perp();
        let mut narrow = None;
        let mut fallback = None;
        for offset in [
            step,
            -step,
            step + across * 16.,
            step - across * 16.,
            -step + across * 16.,
            -step - across * 16.,
            step * 1.65,
            -step * 1.65,
            step * 1.65 + across * 19.,
            step * 1.65 - across * 19.,
            -step * 1.65 + across * 19.,
            -step * 1.65 - across * 19.,
            axis * 21. + across * 28.,
            axis * 21. - across * 28.,
            -axis * 21. + across * 28.,
            -axis * 21. - across * 28.,
            axis * 34.,
            -axis * 34.,
        ] {
            if offset.length_squared() > 36. * 36. {
                continue;
            }
            let centre = anchor + offset;
            let rect = Rect::from_center_size(centre, size).inflate(1.5);
            if space.free(rect)
                && self.placed.iter().all(|b| b.intersect(rect).is_empty())
                && self
                    .anchors
                    .iter()
                    .all(|&(a, _)| !rect.inflate(1.).contains(a))
            {
                if roads.shoulder(centre, clearance).is_none() {
                    self.displaced.insert(id, centre);
                    self.placed.push(rect);
                    return true;
                }
                if narrow.is_none() && roads.shoulder(centre, size).is_none() {
                    narrow = Some((centre, rect));
                }
                fallback.get_or_insert((centre, rect));
            }
        }
        if let Some((centre, rect)) = narrow.or(fallback) {
            self.displaced.insert(id, centre);
            self.placed.push(rect);
            return true;
        }
        false
    }

    pub(super) fn crowded(&self, anchor: Vec2) -> bool {
        self.anchors
            .iter()
            .filter(|&&(a, _)| a.distance_squared(anchor) < 90. * 90.)
            .nth(3)
            .is_some()
    }
}

#[test]
fn sector_convoy_keeps_its_rows_as_the_tow_pulls_away() {
    let space = MarkerSpace::new(&Game::default());
    let centre = space.field.center();
    // Tow, command carrier, transport and infantry in placement order.
    for offsets in [
        [(0., 0.), (-1., 4.), (-16., -1.), (5., -36.)],
        [(-1., 0.), (0., 4.), (-16., -1.), (5., -36.)],
        [(-3., 0.), (1., 4.), (-18., -1.), (5., -36.)],
        [(-10., -1.), (5., 4.), (-24., -2.), (5., -37.)],
        [(-9., -8.), (11., 4.), (-33., -3.), (5., -37.)],
    ] {
        let anchors = offsets.map(|(x, y)| centre + vec2(x, y));
        let mut theatre = Theatre::new(anchors.map(|p| (p, false)).to_vec());
        let mut spacing = CounterSpacing::default();
        for p in anchors {
            spacing.add(p);
        }
        let mut rows = [0.; 4];
        for (id, p) in anchors.into_iter().enumerate() {
            let height = if id == 0 {
                16.
            } else {
                spacing.height(p).max(12.)
            };
            theatre.place(&space, id as u32, p, height, Layer::Ground);
            let slot = theatre.centre(id as u32, p);
            if slot != p {
                let icon = Rect::from_center_size(slot, vec2(height * 1.4, height));
                assert!(anchors.iter().all(|&a| !icon.inflate(2.).contains(a)));
            }
            rows[id] = slot.y;
        }
        let [tow, command, transport, infantry] = rows;
        assert!(
            infantry + 17. <= transport && transport + 17. <= tow && tow + 17. <= command,
            "convoy rows at {offsets:?}: {rows:?}"
        );
    }
}

impl Layout {
    // Keep the map pick through a tag crossing a leader's endpoint.
    // Reserving that dot as a full obstacle makes neighbouring captions
    // jump a whole icon width whenever a column shifts by a few pixels.
    pub(super) fn preserve_anchor(&mut self, anchor: Vec2) {
        self.text([anchor.x - 2., anchor.y - 2., 4., 4.], "", 1., CLEAR, CLEAR)
            .disabled = true;
    }

    pub(super) fn stroke(&mut self, a: Vec2, b: Vec2, width: f32, ink: u32) {
        let d = b - a;
        let length = d.length();
        if length < 0.01 {
            return;
        }
        let p = a.midpoint(b) - vec2(length, width) * 0.5;
        self.text([p.x, p.y, length, width], "", 1., CLEAR, ink)
            .rotation = Rot2::radians(d.to_angle());
    }

    // Adjacent labels read as one badge. Link a displaced caption
    // back to its exact counter, under the intervening text and icons.
    pub(super) fn caption_leader(&mut self, anchor: Vec2, tag: Rect, ink: u32) {
        let end = anchor.clamp(tag.min, tag.max);
        if anchor.distance_squared(end) > 12. * 12. {
            self.stroke(anchor, end, 2.6, INK);
            self.stroke(anchor, end, 1.15, ink);
        }
    }

    pub(super) fn leader(&mut self, anchor: Vec2, to: Vec2, ink: u32) {
        self.stroke(anchor, to, 1.05, ink);
        self.block([anchor.x - 2., anchor.y - 2., 4., 4.], ink);
    }
}

#[test]
fn helicopter_tags_stay_with_their_flight_past_infantry() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    g.zoom = g.zoom_for_width(3450.);
    g.focus_point([-4000., 1500.]);
    let centre = g.field_rect().center();
    let mut previous = [None; 2];
    for step in -4..=72 {
        let rise = (step as f32).max(0.);
        g.view.state.units = [
            (1, "sdf_trooper", 0., 0.),
            (2, "vanguard_raven_hunter", 24., 1.),
            (3, "vanguard_raven_dropship", 24. + 0.54 * rise, 1. - rise),
        ]
        .map(|(id, name, dx, dy)| {
            let kind = catalog().units.iter().position(|d| d.id == name).unwrap();
            let p = centre + vec2(dx, dy);
            let mut u = Unit {
                id,
                kind,
                team: 1,
                owner: 1,
                hp: catalog().units[kind].hp,
                morale: 100.,
                pos: g.ground(p),
                ..default()
            };
            u.pos = g.ground(p + (p - crate::field::unit_anchor(&g, &u, u.pos)));
            u
        })
        .to_vec();
        let mut layout = Layout::default();
        layout.markers(&g);
        for (id, last) in [2, 3].into_iter().zip(&mut previous) {
            let tag = layout
                .0
                .iter()
                .find(|i| i.content == "HEL" && i.action == Some(Action::Select(id)))
                .unwrap()
                .rect
                .center();
            if let Some(p) = last.replace(tag) {
                assert!(
                    p.distance(tag) < 5.,
                    "helicopter {id} at {step} jumped from {p} to {tag}"
                );
            }
        }
    }
}

#[test]
fn aircraft_clears_the_corner_of_a_convoy_without_switching_sides() {
    let mut space = MarkerSpace {
        field: Rect::from_center_size(Vec2::ZERO, Vec2::splat(780.)),
        panels: [Rect::default(); 5],
        symbols: Vec::new(),
        occupied: Vec::new(),
        overlays: 0,
    };
    for (x, y) in [(-5., -30.), (0., 0.), (-6., 25.)] {
        space
            .symbols
            .push(Rect::from_center_size(vec2(x, y), vec2(22., 16.)));
        space
            .occupied
            .push(Rect::from_center_size(vec2(x + 41., y), vec2(48., 17.)));
    }
    let theatre = Theatre::new(vec![]);
    let mut previous: Option<Vec2> = None;
    for i in -16..=20 {
        let t = i as f32;
        let p = vec2(-8. + 2.9 * t, 11. + 3.1 * t);
        let icon = theatre.flight(&space, p, 16., 34.);
        assert!(space.free(Rect::from_center_size(icon, vec2(22., 16.))));
        if let Some(last) = previous.replace(icon) {
            assert!(
                last.distance(icon) < 10.,
                "flight jumped from {last} to {icon}"
            );
        }
    }
}

#[test]
fn full_map_column_leaves_the_road_open_and_picks_at_both_ends_of_each_leader() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    g.selected.clear();
    g.zoom = 1.;
    g.focus_point([0., 0.]);
    let [a, b] = g
        .map()
        .roads
        .iter()
        .map(|r| r.map(Vec2::from))
        .filter(|[a, b]| a.midpoint(*b).length() < 6700.)
        .max_by(|[a, b], [c, d]| a.distance_squared(*b).total_cmp(&c.distance_squared(*d)))
        .unwrap();
    let entries = [
        "sdf_trooper",
        "sdf_cloudguard",
        "sdf_bastion_mbt",
        "sdf_centurion_apc",
    ];
    let mid = a.midpoint(b);
    let d = (b - a).normalize();
    let gap = (a.distance(b) * 0.085).min(g.metres_per_pixel() * 28.);
    g.view.state.units = (0..10)
        .map(|i| {
            let kind = catalog()
                .units
                .iter()
                .position(|u| u.id == entries[i % 4])
                .unwrap();
            Unit {
                id: i as u32 + 1,
                kind,
                hp: catalog().units[kind].hp,
                morale: 100.,
                pos: (mid + d * gap * (i as f32 - 4.5)).into(),
                owner: 0,
                team: 0,
                ..default()
            }
        })
        .collect();
    let mut layout = Layout::default();
    layout.markers(&g);
    let content = &layout.0;
    let counters: Vec<_> = content
        .iter()
        .filter(|item| item.icon.is_some_and(Icon::is_tactical))
        .collect();
    assert_eq!(counters.len(), 10);
    assert!(
        counters
            .iter()
            .all(|c| (12.0..=13.0).contains(&c.rect.height())),
        "packed rear column uses front-line symbol heights"
    );
    let anchors: Vec<_> = g
        .state()
        .units
        .iter()
        .map(|u| crate::field::unit_anchor(&g, u, u.pos))
        .collect();
    let covered = anchors
        .iter()
        .filter(|p| counters.iter().any(|i| i.rect.inflate(1.).contains(**p)))
        .count();
    assert!(
        covered <= 2,
        "{covered} of ten road positions masked by symbols"
    );
    let tags = content
        .iter()
        .filter(|i| matches!(i.action, Some(Action::Select(_))) && !i.content.is_empty())
        .count();
    assert!(tags <= 3, "{tags} duplicate names on a single road");
    for (i, &anchor) in anchors.iter().enumerate() {
        let id = i as u32 + 1;
        let marker = counters
            .iter()
            .find(|b| {
                b.action == Some(Action::Select(id)) || b.rect.center().distance(anchor) < 0.1
            })
            .unwrap();
        let picked = |p| match hit(&g, p) {
            Some(Action::Select(j)) => Some(j),
            None => g.waypoint(p),
            _ => None,
        };
        assert_eq!(picked(anchor), Some(id));
        assert_eq!(picked(marker.rect.center()), Some(id));
        assert!(marker.rect.center().distance(anchor) <= 36.);
    }
    // Inspecting a compacted row should reveal the name without changing
    // the original icon positions or claiming another click target.
    let icon = counters[4];
    let Some(Action::Select(id)) = icon.action else {
        panic!("missing displaced counter");
    };
    g.cursor = Some(icon.rect.center());
    let mut hovered = Layout::default();
    hovered.markers(&g);
    let name = card_title(g.unit(id).unwrap().kind);
    assert!(
        hovered
            .0
            .iter()
            .any(|i| i.content == name && i.action.is_none())
    );
    assert!(hit(&g, icon.rect.center()) == Some(Action::Select(id)));
    assert!(
        hovered
            .0
            .iter()
            .filter(|i| i.icon.is_some_and(Icon::is_tactical))
            .map(|i| i.rect)
            .eq(counters.iter().map(|i| i.rect))
    );
}

#[test]
fn full_map_keeps_the_capture_ring_visible_inside_a_patrol() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    g.selected.clear();
    g.zoom = 1.;
    let pos = g.map().zones[5].pos;
    g.focus_point(pos);
    let centre = g.project(pos);
    let kind = catalog()
        .units
        .iter()
        .position(|u| u.id == "sdf_trooper")
        .unwrap();
    g.view.state.units = [Vec2::ZERO, vec2(20., -5.), vec2(-19., 1.), vec2(6., 24.)]
        .into_iter()
        .enumerate()
        .map(|(i, offset)| Unit {
            id: i as u32 + 1,
            pos: g.ground(centre + offset),
            hp: 4.,
            morale: 100.,
            kind,
            team: 1,
            owner: 1,
            ..default()
        })
        .collect();
    let mut layout = Layout::default();
    layout.markers(&g);
    let ring = Rect::from_center_size(centre, Vec2::splat(22.));
    let mut contacts = 0;
    for item in layout
        .0
        .iter()
        .filter(|item| item.icon.is_some_and(Icon::is_tactical))
    {
        contacts += 1;
        assert!(
            item.rect.intersect(ring).is_empty(),
            "flag masked by {:?}",
            item.rect
        );
    }
    assert_eq!(contacts, 4);
}

#[test]
fn the_runway_label_never_reads_as_part_of_cathedral() {
    let mut g = Game {
        board: 1,
        ..default()
    };
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    g.selected.clear();
    g.zoom = 1.;
    g.size = vec2(1280., 720.);
    g.focus_point([0., 0.]);
    let p = |name: &str| g.map().zones.iter().find(|z| z.name == name).unwrap().pos;
    let cathedral = g.project(p("Cathedral"));
    let target = p("Airfield");
    let runway = g.project(target);
    g.view.state.units = vec![Unit {
        id: 1,
        pos: g.ground(runway + vec2(22., -17.)),
        kind: catalog()
            .units
            .iter()
            .position(|u| u.id == "sdf_trooper")
            .unwrap(),
        hp: 4.,
        morale: 100.,
        team: 1,
        owner: 1,
        ..default()
    }];
    let mut items = Layout::default();
    items.markers(&g);
    let name = items
        .0
        .iter()
        .find(|item| item.action == Some(Action::Target(target)))
        .unwrap();
    assert!(
        name.rect.min.y > (runway.y + cathedral.y) * 0.5,
        "wrong flag for {:?}, at {runway:?} next to {cathedral:?}",
        name.rect
    );
}

#[test]
fn a_column_near_a_pier_leaves_the_objective_on_its_waterfront() {
    let mut space = MarkerSpace::new(&Game::default());
    let flag = space.field.center();
    // An incoming column lies across the usual upper row. Only the
    // outer edge of the lower row is in use.
    for offset in [
        vec2(-25., -33.),
        vec2(4., -31.),
        vec2(29., -33.),
        vec2(37., 27.),
    ] {
        space
            .symbols
            .push(Rect::from_center_size(flag + offset, vec2(23., 17.)));
    }
    let label = space.zone(flag, 80., flag.y - 42.).unwrap();
    assert!(
        label.center().distance(flag) < 38.,
        "label left the pier by {} pixels",
        label.center().distance(flag)
    );
    assert!(space.symbols.iter().all(|s| label.intersect(*s).is_empty()));
}

#[test]
fn only_rear_area_tows_with_the_same_gun_share_a_counter() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    g.zoom = 1.;
    g.focus_point([0., 0.]);
    let centre = g.field_rect().center() - vec2(140., 87.);
    let unit = |id, name: &str, dx, mounted| {
        let kind = catalog().units.iter().position(|v| v.id == name).unwrap();
        Unit {
            id,
            kind,
            hp: catalog().units[kind].hp,
            morale: 100.,
            pos: g.ground(centre + Vec2::X * dx),
            mounted,
            ..default()
        }
    };
    let mut enemy = unit(20, "sdf_trooper", 70., None);
    enemy.team = 1;
    enemy.owner = 1;
    g.view.state.units = vec![
        unit(1, "sdf_transport_truck", -18., None),
        unit(2, "sdf_transport_truck", 9., None),
        unit(3, "sdf_light_howitzer", -18., Some(1)),
        unit(4, "sdf_light_howitzer", 9., Some(2)),
        unit(5, "sdf_transport_truck", 32., None),
    ];
    g.selected.clear();
    let counter_count = |g: &Game| {
        let mut layout = Layout::default();
        layout.markers(g);
        let count = layout
            .0
            .iter()
            .filter(|i| i.icon.is_some_and(Icon::is_tactical))
            .count();
        (count, layout.0.iter().any(|i| i.content == "TOW ×2"))
    };
    assert_eq!(counter_count(&g), (2, true));
    for id in [1, 2, 5] {
        let u = g.unit(id).unwrap();
        let anchor = crate::field::unit_anchor(&g, u, u.pos);
        assert_eq!(g.waypoint(anchor), Some(id));
    }
    g.selected = vec![2];
    assert_eq!(counter_count(&g), (3, false));
    g.selected.clear();
    g.view.state.units.push(enemy);
    assert_eq!(counter_count(&g), (4, false));
}

#[test]
fn a_supply_unit_at_a_fork_leaves_both_routes_open() {
    let space = MarkerSpace::new(&Game::default());
    let p = space.field.center();
    let roads = Corridors(vec![(p - Vec2::X * 90., Vec2::X, 180.), (p, Vec2::Y, 117.)]);
    let mut theatre = Theatre::new(vec![
        (p, false),
        (p - Vec2::Y * 12., false),
        (p + Vec2::X * 27., false),
    ]);
    assert!(theatre.roadside(&space, &roads, 1, p, 14.));
    let centre = theatre.centre(1, p);
    let offset = (centre - p).abs();
    assert!(
        offset.x > 11. && offset.y > 8. && offset.length() <= 36.,
        "both arms should stay clear at {offset:?}"
    );
}

#[test]
fn a_diagonal_leader_is_one_continuous_stroke_and_an_anchor() {
    let mut ink = Layout::default();
    let start = vec2(88., 50.);
    let end = vec2(109., 78.);
    ink.leader(start, end, GREEN);
    assert_eq!(ink.0.len(), 2);
    let line = &ink.0[0];
    assert!(line.rect.center().distance(start.midpoint(end)) < 0.1);
    assert!((line.rect.width() - start.distance(end)).abs() < 0.1);
    assert!(ink.0.iter().all(|i| i.action.is_none()));
}

#[test]
fn a_detached_tow_label_has_a_leader_that_ends_at_its_near_edge() {
    let anchor = vec2(100., 225.);
    let detached = Rect::new(74., 151., 124., 166.);
    let mut lines = Layout::default();
    lines.caption_leader(anchor, Rect::new(74., 199., 124., 214.), GREEN);
    assert!(lines.0.is_empty());
    lines.caption_leader(anchor, detached, GREEN);
    let line = lines.0.last().unwrap();
    assert!(line.action.is_none());
    assert!((line.rect.width() - 59.).abs() < 0.01);
    assert!(line.rect.center().distance(vec2(100., 195.5)) < 0.01);
}

#[test]
fn a_counter_cannot_crop_the_last_few_metres_before_a_junction() {
    let end = vec2(775., 480.);
    let roads = Corridors(vec![(end - Vec2::X * 170., Vec2::X, 170.)]);
    let label = vec2(40., 17.);
    assert!(roads.shoulder(end + vec2(14., 4.), label).is_some());
    assert!(roads.shoulder(end + vec2(25., 0.), label).is_none());
    let diag = Vec2::new(1., 1.).normalize();
    let diagonal = Corridors(vec![(end - diag * 120., diag, 120.)]);
    assert!(diagonal.shoulder(end + vec2(19., 7.), label).is_some());
    assert!(diagonal.shoulder(end + vec2(0., 14.), label).is_none());
}

#[test]
fn a_passing_recce_counter_leaves_the_occupied_building_visible() {
    let mut g = Game {
        board: 1,
        ..default()
    };
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    g.selected.clear();
    g.zoom = 1.;
    g.focus_point([0., 0.]);
    let home = g.state().building(0).unwrap().pos;
    let guard = Unit {
        id: 1,
        kind: catalog()
            .units
            .iter()
            .position(|u| u.id == "sdf_trooper")
            .unwrap(),
        pos: home,
        hp: 10.,
        team: 1,
        owner: 1,
        morale: 100.,
        building: Some(0),
        ..default()
    };
    let spot = crate::field::unit_anchor(&g, &guard, home);
    let vehicle = Unit {
        id: 2,
        kind: catalog()
            .units
            .iter()
            .position(|u| u.id == "sdf_centurion_apc")
            .unwrap(),
        pos: g.ground(spot + vec2(3., -5.)),
        hp: 10.,
        morale: 100.,
        ..default()
    };
    g.view.state.units = vec![guard, vehicle];
    let mut l = Layout::default();
    l.markers(&g);
    let icon =
        l.0.iter()
            .find(|i| {
                i.icon.is_some_and(Icon::is_tactical)
                    && i.rect.center().distance(spot) < 37.
                    && i.rect.height() >= 15.
            })
            .unwrap();
    assert!(
        !icon.rect.inflate(8.).contains(spot),
        "garrison at {spot} hidden by {:?}",
        icon.rect
    );
    assert!(l.0.iter().any(|i| i.content == "IN"));
}

#[test]
fn full_map_groups_nearby_reserves_before_the_column_fills_a_junction() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    g.selected.clear();
    g.zoom = 1.;
    g.focus_point([0., 0.]);
    let p = g.field_rect().center() - vec2(162., 100.);
    let kind = catalog()
        .units
        .iter()
        .position(|u| u.id == "sdf_trooper")
        .unwrap();
    g.view.state.units = (0..4)
        .map(|j| Unit {
            id: j + 1,
            kind,
            hp: catalog().units[kind].hp,
            morale: 100.,
            pos: g.ground(p + Vec2::X * j as f32 * 26.),
            ..default()
        })
        .collect();
    let mut l = Layout::default();
    l.markers(&g);
    assert!(l.0.iter().any(|i| i.content.contains("×3")));
    g.selected = vec![2];
    let mut selected = Layout::default();
    selected.markers(&g);
    assert!(
        selected
            .0
            .iter()
            .any(|i| i.edge == GOLD && i.icon.is_some_and(Icon::is_tactical))
    );
}

#[test]
fn the_airport_does_not_stack_three_zone_names_over_the_runway_approach() {
    let mut g = Game {
        board: 1,
        ..default()
    };
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    g.view.state.units.clear();
    g.selected.clear();
    g.zoom = 1.;
    for width in [1280., 1600.] {
        g.size = vec2(width, width * 9. / 16.);
        g.focus_point([0., 0.]);
        let mut l = Layout::default();
        l.markers(&g);
        let badge = |zone: &str| {
            l.0.iter()
                .find(|i| i.content.starts_with(zone))
                .unwrap()
                .rect
        };
        let runway = badge("Airfield");
        for other in ["Cathedral", "Market"] {
            let label = badge(other);
            assert!(
                (runway.center().x - label.center().x).abs() > 36.,
                "{other} and Airfield stacked at {width}"
            );
        }
    }
}

#[test]
fn crowded_traffic_leaves_a_clear_margin_along_the_west_fort_diagonal() {
    let space = MarkerSpace::new(&Game::default());
    let p = space.field.center();
    let d = vec2(0.8, -0.6);
    let roads = Corridors(vec![(p - d * 150., d, 300.)]);
    let size = vec2(16.8, 12.);
    let edge = d.perp().abs().dot(size) * 0.5;
    let a = p + d.perp() * (edge + 1.3);
    let mut theatre = Theatre::new(vec![(a, false)]);
    assert!(theatre.roadside(&space, &roads, 2, a, 12.));
    let moved = theatre.centre(2, a);
    assert!((moved - p).dot(d.perp()).abs() >= edge + 4.);
    assert!(a.distance(moved) <= 36.);
}

#[test]
fn detouring_around_a_garrison_does_not_push_a_counter_into_the_road() {
    let space = MarkerSpace::new(&Game::default());
    let p = space.field.center();
    let roads = Corridors(vec![(p + vec2(-100., 19.), Vec2::X, 200.)]);
    let mut theatre = Theatre::new(vec![(p, false)]);
    theatre.garrison(p);
    theatre.place(&space, 1, p, 12., Layer::Map(&roads));
    let icon = theatre.centre(1, p);
    assert_ne!(icon, p);
    assert!(
        roads.shoulder(icon, vec2(16.8, 12.)).is_none(),
        "rerouted onto road at {:?}",
        icon - p
    );
}

#[test]
fn an_overview_leader_is_finer_than_a_minor_road_and_keeps_its_ground_dot() {
    let mut layout = Layout::default();
    let p = vec2(95., 200.);
    layout.leader(p, p + vec2(21., 12.), GREEN);
    assert!(layout.0[0].rect.height() <= 1.1);
    assert_eq!(layout.0[1].rect.center(), p);
    assert!(layout.0[1].rect.width() >= 4.);
}

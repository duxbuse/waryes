//! Local masonry, rooflines and street finishes shared across the blocks
//! of a single city. The lot footprints and heights still come from rules.
use super::*;

#[test]
fn cottage_drives_have_different_offsets_between_yard_and_kerb() {
    let board = Board::new(0);
    let u = board.scale.recip();
    let p = vec2(0., -1.);
    let mut offsets = std::collections::BTreeSet::new();
    for variant in 0..16 {
        let plot = Plot {
            centre: p + vec2(-14., 8.) * u,
            footprint: vec2(34., 24.) * u,
            height: 10. * u,
            kind: b'c',
            variant,
        };
        let mut land = Batch::default();
        board.cottage_lane(&mut land, p, vec2(120., 136.) * u, plot);
        let centre = |z: f32| {
            let mut range = (f32::INFINITY, f32::NEG_INFINITY);
            for &[x, y, depth] in &land.points {
                let q = vec2(x, depth);
                let local = (q - p) / u;
                if ((y - board.surface(q)) / u - 1.02).abs() < 0.01 {
                    assert!(local.abs().cmple(vec2(60.01, 68.01)).all());
                    if (local.y - z).abs() < 0.01 {
                        range.0 = range.0.min(local.x);
                        range.1 = range.1.max(local.x);
                    }
                }
            }
            assert!(range.1 - range.0 >= 4.);
            (range.0 + range.1) * 0.5
        };
        offsets.insert(((centre(68.) - centre(-14.)) / 3.).round() as i32);
    }
    assert!(
        offsets.len() >= 4,
        "repeated driveway alignments {offsets:?}"
    );
}

#[test]
fn barley_cross_has_windblown_linen_clear_of_the_cottages_and_road() {
    let board = Board::new(0);
    let mut lines = 0;
    for (index, block) in board.layout(1).blocks.iter().enumerate() {
        if block.kind != b'r' {
            continue;
        }
        block.plots(board.scale, 41 + index, |p, lot, plot| {
            let mut g = Geometry::default();
            board.yard(&mut g, p, lot, plot);
            let mut moving = 0;
            for (v, c) in g.land.points.iter().zip(&g.land.colors) {
                if c[3] > 0. && c[3] < 1. {
                    let q = Vec3::from(*v).xz();
                    assert!((q - p).abs().cmplt(lot * 0.5).all());
                    assert!((q - plot.centre).abs().cmpgt(plot.footprint * 0.5).any());
                    moving += 1;
                }
            }
            lines += usize::from(moving >= 6);
        });
    }
    assert!(lines >= 2, "found only {lines} washing lines");
}

#[test]
fn shop_and_service_yards_connect_to_the_frontage_inside_their_lot() {
    let board = Board::new(1);
    for kind in *b"mfwto" {
        for rotated in [false, true] {
            let orient = |v: Vec2| if rotated { v.yx() } else { v };
            let lot = orient(vec2(140., 112.)) / board.scale;
            let plot = Plot {
                centre: orient(vec2(-12., -9.)) / board.scale,
                footprint: orient(vec2(48., 30.)) / board.scale,
                height: 10. / board.scale,
                kind,
                variant: 5,
            };
            let mut geo = Geometry::default();
            board.yard(&mut geo, Vec2::ZERO, lot, plot);
            let mut at_kerb = false;
            for &[x, _, z] in &geo.land.points {
                let p = vec2(x, z);
                assert!(p.abs().cmple(lot * 0.5).all());
                let front = orient(p);
                at_kerb |= (front.y - orient(lot).y * 0.5).abs() * board.scale < 0.1
                    && (front.x - orient(plot.centre).x).abs() * board.scale < 12.;
            }
            assert!(at_kerb, "{} front path missing", kind as char);
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Finish {
    Copper,
    Slate,
    Brick,
    Zinc,
    Oxide,
    Harbour,
    Inland,
}

impl Finish {
    pub(super) fn new(name: &str) -> Self {
        match name {
            "Vesper" | "Westhaven" | "Kingsreach" => Self::Copper,
            "Argent" | "Eastmere" | "Sovereign" => Self::Slate,
            "Regent" | "Aurum" | "South Bastion" | "The Ramparts" => Self::Brick,
            "Ferrovale" | "Hammerfall" | "Calder" | "Breakwater" | "Saltquay" | "Ironport"
            | "East Barbican" => Self::Zinc,
            "Port Cinder" | "Redhollow" | "Blackslag" | "Glassford" | "Ashhaven"
            | "Black Rampart" => Self::Oxide,
            "Port Rime" | "High Junction" | "Crownport" | "Lockfast" | "Lantern Hold" => {
                Self::Harbour
            }
            _ => Self::Inland,
        }
    }

    // Wall, flashing and walking surface, in sRGB.
    pub(super) fn palette(self) -> [u32; 3] {
        match self {
            Self::Copper => [0x716358, 0x4b998a, 0x917d6e],
            Self::Slate => [0x34465b, 0x7192ae, 0x465261],
            Self::Brick => [0x915342, 0xc8764e, 0xa7755c],
            Self::Zinc => [0x557080, 0x9eafb2, 0x78878d],
            Self::Oxide => [0x683d36, 0xbf693c, 0x673e33],
            Self::Harbour => [0x30444e, 0x548786, 0x435358],
            Self::Inland => [0x504853, 0xa47d52, 0x78665c],
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct City {
    pub kind: Settlement,
    pub finish: Finish,
    pub landmark: Option<Vec2>,
}

impl City {
    pub(super) fn new(site: &maps::Building, blocks: &[Block], scale: f32, id: usize) -> Self {
        // Pick the tallest occupied parcel once, before selecting a detail
        // tile. Tied heights must choose the same crown at every zoom.
        let landmark = if site.name == "Vesper" {
            blocks
                .iter()
                .enumerate()
                .filter(|(_, b)| b.kind == b'x')
                .flat_map(|(i, b)| b.metropolitan_lots(scale, id * 41 + i, site.settlement))
                .max_by(|a, b| a.height.total_cmp(&b.height))
                .map(|lot| lot.centre)
        } else {
            None
        };
        Self {
            kind: site.settlement,
            finish: Finish::new(site.name),
            landmark,
        }
    }

    #[cfg(test)]
    pub(super) fn sample(kind: Settlement) -> Self {
        Self {
            kind,
            finish: Finish::Inland,
            landmark: None,
        }
    }
}

impl Board {
    // Parked vehicles are scenery only. Keep them on marked hardstanding,
    // away from the unit lanes. Two tapered skins give the cabin a visible
    // windscreen and a roof even at a shallow camera angle.
    pub(super) fn parked(
        &self,
        land: &mut Batch,
        centre: Vec2,
        rotated: bool,
        van: bool,
        key: usize,
    ) {
        let u = self.scale.recip();
        let direction = if key.is_multiple_of(2) { 1. } else { -1. };
        let at = |x: f32, z: f32| {
            let v = vec2(x, z * direction) * u;
            centre + if rotated { v.yx() } else { v }
        };
        let (w, d) = if van { (1.75, 4.6) } else { (1.23, 2.78) };
        let paint = [
            0xcab59c, 0x985233, 0x568089, 0x5c5460, 0xb8b9ad, 0x41556a, 0xb39c63,
        ][key % 7];
        let rim = |width: f32, depth: f32, shift: f32, h: f32| {
            let mut corners = [(-1., -1.), (-1., 1.), (1., 1.), (1., -1.)].map(|(x, z)| {
                let p = at(x * width, z * depth + shift);
                point(p, self.surface(p) + u * h)
            });
            if rotated == (direction > 0.) {
                corners.swap(1, 3);
            }
            corners
        };
        let sill = rim(w, d, 0., if van { 2.5 } else { 2.0 });
        let base = rim(w, d, 0., 0.87);
        let glass = rim(w * 0.95, d * 0.74, -0.15 * d, if van { 2.5 } else { 2.0 });
        let roof = rim(
            w * 0.84,
            d * if van { 0.64 } else { 0.44 },
            -0.15 * d,
            if van { 4.5 } else { 3.1 },
        );
        for i in 0..4 {
            let j = (i + 1) % 4;
            land.gradient(base[i], base[j], sill[j], sill[i], IRON, paint);
            land.quad(glass[i], glass[j], roof[j], roof[i], 0x283745);
        }
        for ([a, b, c, d], paint) in [(sill, paint), (roof, tint(paint, 1.2))] {
            land.quad(a, b, c, d, paint);
        }
    }

    pub(in crate::terrain) fn winter_walk(&self, land: &mut Batch, a: Vec2, b: Vec2) {
        let u = self.scale.recip();
        if a.distance(b) < u {
            return;
        }
        let along = (b - a).normalize() * u;
        let across = along.perp();
        let edge = across * 1.9;
        self.drape(
            land,
            [a - edge, a + edge, b + edge + along, b - edge + along],
            1.05,
            0x758395,
        );
        let steps = (a.distance(b) / (2.6 * u)) as usize;
        for i in 1..steps {
            let side = if i % 2 == 0 { 0.4 } else { -0.4 };
            let at = a.lerp(b, i as f32 / steps as f32) + across * side;
            let x = across * 0.27;
            let z = along * 0.57;
            self.drape(
                land,
                [at - x - z, at + x - z, at + x + z, at - x + z],
                1.12,
                0x566171,
            );
        }
    }

    // Fill the wider side of the front path. Keep the verges clear for
    // the hedge, the row of garden trees and the corner street lamp.
    pub(super) fn front_garden(
        &self,
        land: &mut Batch,
        p: Vec2,
        lot: Vec2,
        plot: Plot,
        drive: bool,
    ) {
        let u = self.scale.recip();
        let half = lot * (self.scale * 0.5);
        let door = plot.centre + Vec2::Y * plot.footprint.y * 0.5;
        let offset = (door - p) * self.scale;
        if self.id == 3 && plot.kind == b'c' && lot.min_element() > 60. * u {
            // Compacted trails from front steps to kerb and between the
            // kitchen door and the wood store at the back of each parcel.
            let entry = vec2(door.x, p.y + lot.y * 0.5);
            if (plot.variant / 7).is_multiple_of(2) {
                self.winter_walk(land, door, entry);
            } else {
                self.ploughed_lane(land, door, entry);
            }
            plot.outbuildings(p, lot, self.scale, |shed| {
                let rear = plot.centre - Vec2::Y * plot.footprint.y * 0.5;
                let q = shed.centre + Vec2::Y * shed.footprint.y * 0.5;
                if q.y + 15. * u < rear.y {
                    if plot.variant.is_multiple_of(2) {
                        self.ploughed_lane(land, rear, q);
                    } else {
                        // A shovel-width path skirts the frozen beds. Carry
                        // a line of darker boot prints into the wood store.
                        let knee = vec2(q.x, rear.y - 10. * u);
                        for (a, b) in [(rear, knee), (knee, q)] {
                            self.winter_walk(land, a, b);
                        }
                    }
                    let apron = q + Vec2::Y * 4. * u;
                    self.slab_at(land, apron, vec2(13., 7.) * u, 1.13, 0x434652);
                }
            });
        }
        let side = if offset.x > 0. { -1. } else { 1. };
        let trees = (side > 0.) == plot.variant.is_multiple_of(2);
        let width = if drive {
            // Keep the table or parked car within the width of the house.
            plot.footprint.x * self.scale * 0.5 - 4.
        } else {
            half.x + offset.x.abs() - if trees { 18. } else { 10. }
        };
        let depth = half.y - offset.y - 8.;
        if width < 10. || depth < 7. {
            return;
        }
        let centre = door + vec2(side * (4. + width * 0.5), 3. + depth * 0.5) * u;
        let mut rect = |x, z, w, d, h, color| {
            self.slab_at(land, centre + vec2(x, z) * u, vec2(w, d) * u, h, color);
        };
        if plot.kind == b'c' {
            // Small paved terraces, planted either side of the seating area.
            if plot.variant.is_multiple_of(3) && width > 14. && depth > 11. {
                // A short driveway beside the front path.
                rect(0., 0., 9., 10., 0.86, 0x5c5956);
                self.parked(land, centre, false, false, plot.variant);
                return;
            }
            let w = width.min(15.);
            let d = depth.min(9.);
            rect(0., 0., w, d, 0.86, [0xab9a80, 0x8c7662][plot.variant % 2]);
            for end in [-1., 1.] {
                rect(
                    end * (w * 0.5 - 1.),
                    0.,
                    1.6,
                    d - 1.,
                    0.95,
                    self.paint.pine[1],
                );
            }
            if width > 14. && depth > 11. && self.id != 3 {
                let table = point(centre, self.surface(centre));
                let canvas = [0xb25743, 0xd0b668, 0x538686][plot.variant % 3];
                land.taper(
                    table + Vec3::Y * 1.7 * u,
                    3.3 * u,
                    0.44 * u,
                    2.6 * u,
                    6,
                    canvas,
                );
                land.block(table + Vec3::Y * 1.4 * u, vec3(2., 2.1, 2.) * u, IRON);
            }
        } else if width >= 32. && depth >= 17. && plot.variant % 3 == 1 {
            // Communal ball court, with a service line on each half.
            rect(0., 0., 32., 17., 0.87, 0x4a6455);
            rect(
                0.,
                0.,
                26.,
                12.,
                0.91,
                if self.id == 3 { 0x899ead } else { 0x416b76 },
            );
            for end in [-1., 1.] {
                rect(0., end * 6., 26.4, 0.4, 0.98, 0xd8ccb0);
                rect(end * 13., 0., 0.4, 11.6, 0.98, 0xd8ccb0);
                rect(end * 7., 0., 0.4, 11.6, 0.98, 0xd8ccb0);
            }
            rect(0., 0., 14., 0.4, 1.01, 0xd8ccb0);
            rect(0., 0., 0.4, 13., 1.04, IRON);
        } else {
            let spaces = ((width - 2.) / 3.6).floor().min(8.);
            let span = spaces * 3.6;
            let front = depth * 0.5;
            rect(0., front - 3.5, span + 2., 7., 0.88, 0x49454a);
            rect(0., front + 1.5, span + 2., 3., 0.88, 0x767074);
            for i in 0..=spaces as usize {
                rect(
                    i as f32 * 3.6 - span * 0.5,
                    front - 3.5,
                    0.35,
                    6.,
                    0.98,
                    0xb4a788,
                );
            }
            for i in 0..spaces as usize {
                let key = woods::pattern(ivec2(plot.variant as i32, i as i32)) as usize;
                if i == 0 || (i > 1 && key % 5 < 2) {
                    let x = (i as f32 + 0.5) * 3.6 - span * 0.5;
                    self.parked(land, centre + vec2(x, front - 3.5) * u, false, false, key);
                }
            }
        }
    }

    // The meter is on the side opposite the registered pump shed.
    // Align its entrance, rear wall opening and loading deck on that axis.
    pub(super) fn tank_gate(&self, p: Vec2, lot: Vec2, plot: Plot) -> Option<Vec2> {
        if self.id != 2 || plot.kind != b't' {
            return None;
        }
        let u = self.scale.recip();
        let dx = plot.centre.x - p.x;
        let dir = if dx > 0. { -1. } else { 1. };
        let clear = (lot.x - plot.footprint.min_element()) * 0.5 + dx.abs() - 9. * u;
        (clear > 13. * u && clear <= 53. * u && plot.centre.y - p.y + lot.y * 0.5 > 31. * u)
            .then_some(p + vec2(dir * (lot.x * 0.5 - 12. * u), -lot.y * 0.5))
    }

    pub(super) fn meter_entrance(&self, land: &mut Batch, block: &Block, gate: Vec2) {
        let u = self.scale.recip();
        if gate.y > block.centre.y - block.size.y * 0.5 + 12.1 * u {
            return;
        }
        let [a, _, _, d] = block.edge;
        let across = (d - a) / (d.x - a.x);
        let street = a + across * (gate.x - a.x);
        let end = street
            + Vec2::Y
                * if self.map.paved(self.pos(street)) {
                    6.25 * u
                } else {
                    2.35 * u
                };
        for (x, width, flare, lift, paint) in [
            (0., 4.7, 2.4, 0.96, 0x554e49),
            (-2.25, 0.53, 0., 1.02, 0x39383d),
            (2.25, 0.53, 0., 1.02, 0x39383d),
        ] {
            let near = |s: f32| gate + Vec2::X * (x + s * width) * u;
            let far = |s: f32| end + across * (x + s * (width + flare)) * u;
            self.drape(land, [near(-1.), near(1.), far(1.), far(-1.)], lift, paint);
        }
    }

    // Paired feed and return lines connect the bund to a metering cabinet
    // in the yard. On a hillside each end sits on its own concrete support.
    fn tank_lines(&self, land: &mut Batch, lot: Vec2, p: Vec2, plot: Plot) {
        let u = self.scale.recip();
        let half = plot.footprint.min_element() * 0.5;
        let left = plot.centre.x - p.x;
        let dir: f32 = if left > 0. { -1. } else { 1. };
        let run = lot.x * 0.5 + left.abs() - 9. * u;
        if run - half < 10. * u {
            return;
        }
        let tint = [0xba7b4d, 0x60a0a1, 0xe69e4a, 0xc05539, 0x849a9e][self.id];
        let at = |x: f32, z: f32| {
            let xy = plot.centre + vec2(x * dir, z);
            point(xy, self.surface(xy))
        };
        // In the Basin the deeper industrial lots have a transfer
        // house and a pair of vertical separators beside the return line.
        let plant = self.id == 2
            && run - half > 53. * u
            && 0.5 * lot.y - (plot.centre.y - p.y).abs() > 24. * u;
        let run = if plant { run - 22. * u } else { run };
        let n = (((run - half) / (14. * u)).ceil() as usize).clamp(1, 10);
        for i in 0..n {
            let span = |j: usize| half * 0.9 + (run - half * 0.9) * j as f32 / n as f32;
            let (a, b) = (span(i), span(i + 1));
            for (z, paint) in [(-1.5_f32, tint), (1.5, 0x7b8a93)] {
                let span = |x| at(x, z * u) + Vec3::Y * 4.5 * u;
                let (l, r) = (span(a), span(b));
                let edge = Vec3::Z * (dir * 0.82 * u);
                let down = Vec3::Y * 1.62 * u;
                land.quad(l - edge, l + edge, r + edge, r - edge, paint);
                land.quad(l + edge, l + edge - down, r + edge - down, r + edge, IRON);
                land.quad(r - edge, r - edge - down, l - edge - down, l - edge, IRON);
            }
            if i > 0 {
                land.block(at(a, 0.) + Vec3::Y * 1.4 * u, vec3(2., 3.8, 6.) * u, STONE);
            }
        }
        if plant {
            let bay = at(run + 12. * u, 0.);
            let block = |land: &mut Batch, y, size: Vec3, ink| {
                land.block(bay + Vec3::Y * y * u, size * u, ink)
            };
            block(land, 4., vec3(24., 17., 32.), 0x605757);
            block(land, 11., vec3(24.4, 1.6, 32.4), 0x293f4d);
            block(land, 12.8, vec3(25., 1.2, 33.), tint);
            block(land, 13.6, vec3(23.8, 0.8, 31.), 0x495461);
            for z in [-9., 1.] {
                land.block(
                    bay + vec3(0., 14.7, z) * u,
                    vec3(17., 1.6, 5.8) * u,
                    0x82939b,
                );
            }
            let sign = if plot.variant.is_multiple_of(2) {
                1.
            } else {
                -1.
            };
            for (x, h) in [(8., 19.), (20., 15.)] {
                let base = at(run - x * u, sign * 10. * u);
                land.taper(base, 5. * u, 4.6 * u, h * u, 10, 0x957961);
                let rim = base + Vec3::Y * (h * u);
                land.taper(
                    rim - Vec3::Y * 3. * u,
                    4.95 * u,
                    4.95 * u,
                    1.8 * u,
                    10,
                    tint,
                );
                land.taper(rim, 4.6 * u, 1.7 * u, 1.9 * u, 10, 0xb6b29d);
                // Each feed drops to the same side of the service rack.
                let q = at(run - x * u, sign * 1.5 * u);
                let low = q.y + 3.5 * u;
                let high = base.y + 8. * u;
                land.block(
                    q.with_y((low + high) * 0.5),
                    vec3(1.3 * u, high - low, 1.4 * u),
                    IRON,
                );
                land.block(q.midpoint(base).with_y(high), vec3(1.5, 1.6, 9.5) * u, tint);
            }
        }
        if let Some(gate) = self.tank_gate(p, lot, plot) {
            let stand = at(run - 3. * u, -17. * u);
            let lane = stand.xz().midpoint(gate);
            let depth = stand.z - gate.y;
            self.slab_at(land, lane, vec2(9.4 * u, depth), 0.96, 0x554e49);
            for hand in [-1., 1.] {
                self.slab_at(
                    land,
                    lane + Vec2::X * hand * 2.25 * u,
                    vec2(1.06 * u, depth),
                    1.02,
                    0x39383d,
                );
            }
            let part = |land: &mut Batch, x, y, z, size: Vec3, paint| {
                land.block(stand + vec3(x * dir, y, z) * u, size * u, paint)
            };
            if dir > 0. {
                // Drive under the transfer bridge to fill a road tanker.
                self.slab_at(land, stand.xz(), vec2(15., 22.) * u, 0.89, 0x474346);
                for sign in [-1., 1.] {
                    self.slab_at(
                        land,
                        stand.xz() + Vec2::X * sign * 6.4 * u,
                        vec2(0.8, 21.) * u,
                        0.98,
                        0xc59d5a,
                    );
                    for z in [-6., 6.] {
                        part(land, sign * 5.8, 4.1, z, vec3(1.4, 10., 1.6), IRON);
                    }
                    part(land, 0., 9.1, sign * 6., vec3(14., 1.35, 1.9), tint);
                }
                part(land, 0., 10.1, 0., vec3(15., 1.18, 15.), 0x53757a);
                for x in [-5., 5.] {
                    part(land, x, 10.75, 0., vec3(1.1, 0.32, 15.), 0xd5b470);
                }
                part(land, 3., 6., 11., vec3(1.5, 1.5, 8.), tint);
                part(land, 3., 7.5, 7., vec3(1.5, 4., 1.5), tint);
                part(land, 0., 1.65, -3., vec3(5., 2.1, 17.), IRON);
                part(land, 0., 3.4, -10., vec3(4.9, 4.2, 4.7), 0xaf5837);
                part(land, 0., 4.3, -12.4, vec3(4.4, 1.4, 0.45), 0x303e42);
                part(land, 0., 3.8, -1., vec3(4.2, 3., 12.), 0xb6b4ac);
            } else {
                // The opposite yard decants into drums. Use a wide grated
                // loading deck with a side manifold and a clear pickup bay.
                let deck = stand.xz() + Vec2::X * 2. * u;
                self.slab_at(land, deck, vec2(19., 23.) * u, 0.89, 0x726456);
                part(land, 7., 3.8, 6., vec3(1.6, 1.45, 15.), tint);
                part(land, 5., 3.8, 13., vec3(5., 1.45, 1.6), tint);
                for z in [0., 6.] {
                    part(land, 0., 1., z, vec3(12., 1.9, 5.), 0x574a3e);
                    for x in [-4., 0., 4.] {
                        let root = stand + vec3(x, 1.95, z) * u;
                        land.taper(root, 1.78 * u, 1.78 * u, 4.9 * u, 9, 0x8c452d);
                        land.taper(
                            root + Vec3::Y * 4.9 * u,
                            1.85 * u,
                            1.75 * u,
                            0.57 * u,
                            9,
                            0xd49c56,
                        );
                    }
                }
                for i in 0..5 {
                    self.slab_at(
                        land,
                        deck + vec2(5.6, -10. + i as f32 * 1.7) * u,
                        vec2(4., 0.72) * u,
                        0.99,
                        0xd7b268,
                    );
                }
            }
        }
        let end = at(run, 0.);
        land.block(end + Vec3::Y * 2.7 * u, vec3(6., 6.2, 10.) * u, IRON);
        land.block(end + Vec3::Y * 6. * u, vec3(6.6, 0.7, 10.8) * u, tint);
    }

    // The market awnings and freight doors turn with the long side of the
    // building. Measure both verges from its actual setback in that frame.
    pub(super) fn frontage(&self, land: &mut Batch, p: Vec2, lot: Vec2, plot: Plot) {
        let u = self.scale.recip();
        let orient = |v: Vec2| {
            if plot.footprint.y > plot.footprint.x {
                v.yx()
            } else {
                v
            }
        };
        let half = orient(plot.footprint) * (0.5 * self.scale);
        let lo = orient(p - lot * 0.5 - plot.centre) * self.scale;
        let hi = orient(p + lot * 0.5 - plot.centre) * self.scale;
        let at = |v| plot.centre + orient(v) * u;
        let seed = woods::pattern((p * self.scale).round().as_ivec2()) as usize;
        let stone = mix(0xa18e78, self.paint.road, 0.30);
        let asphalt = mix(0x38393e, self.paint.road, 0.12);
        let mut patch = |a: Vec2, b: Vec2, lift, paint| {
            // Keep a small inset so round-off in the local transform can
            // never spill over the shared parcel edge at large coordinates.
            let start = a.max(lo + 0.05);
            let end = b.min(hi - 0.05);
            if (end - start).min_element() > 0.5 {
                self.slab_at(
                    land,
                    at(start.midpoint(end)),
                    orient(end - start) * u,
                    lift,
                    paint,
                );
            }
        };
        let public = matches!(plot.kind, b'm' | b'o');
        let width = if public { 4.5 } else { 8. };
        // Leave a continuous pedestrian aisle through the stalls, or a
        // lorry entrance wide enough for the loading apron.
        patch(
            vec2(-width, half.y * 0.6),
            vec2(width, hi.y),
            0.94,
            if public { 0xb29e85 } else { asphalt },
        );
        if public {
            let market = plot.kind == b'm';
            let back = -half.y - 7.;
            let depth = if market { 33. } else { 12. };
            let span = if market {
                half.x.max(47.) + 8.
            } else {
                half.x + 9.
            };
            patch(vec2(-span, back), vec2(span, half.y + depth), 0.78, stone);
            patch(vec2(lo.x, -3.5), vec2(hi.x, 3.5), 0.86, 0x9c8871);
            // Back green and a cross walk beneath the existing office trees.
            let margin = 6. + (seed % 3) as f32 * 2.;
            if -lo.y + back > 16. {
                patch(
                    vec2(lo.x + margin, lo.y + 5.),
                    vec2(hi.x - margin, back - 3.),
                    0.78,
                    self.lawn(seed),
                );
            }
            for (a, b) in [(lo.x + 4., -span - 3.), (span + 3., hi.x - 4.)] {
                if b - a > 6. {
                    patch(vec2(a, back), vec2(b, hi.y - margin), 0.78, self.lawn(seed));
                }
            }
            // Leave the pedestrian island clear. Couriers use the service
            // side of an arcade, office workers park behind the tower.
            let limit = hi.x.max(-lo.x);
            let side = if hi.x > -lo.x { 1. } else { -1. };
            if limit - half.x > 17. && half.y > 9. {
                let x = side * (half.x + 6.);
                let z = if market { -half.y * 0.4 } else { half.y * 0.43 };
                patch(vec2(x - 4., z - 7.), vec2(x + 4., z + 7.), 0.93, asphalt);
                self.parked(
                    land,
                    at(vec2(x, z)),
                    plot.footprint.y > plot.footprint.x,
                    market,
                    seed,
                );
            }
            return;
        }
        if plot.kind == b't' {
            self.tank_lines(land, lot, p, plot);
            // Bund and inspection walk around the octagonal tank.
            let r = half.min_element();
            let outer = (r + 12.).min(hi.min(-lo).min_element() - 1.);
            for i in 0..8 {
                let dir = |j: usize| Vec2::from_angle(j as f32 * std::f32::consts::FRAC_PI_4);
                let (a, b) = (dir(i), dir((i + 1) % 8));
                for (inner, edge, paint) in [(r, outer - 2., asphalt), (outer - 2., outer, stone)] {
                    if inner < edge {
                        self.drape(
                            land,
                            [a * inner, b * inner, b * edge, a * edge].map(at),
                            0.8,
                            paint,
                        );
                    }
                }
            }
            return;
        }
        let reach = (half.y + 17.).min(hi.y - 3.);
        patch(
            vec2(-half.x - 6., 0.),
            vec2(half.x + 6., reach),
            0.78,
            0x766b63,
        );
        // Side access to the wider service alley. Keep the stop bars on
        // either side of the entrance and below painted depot markings.
        let side = if hi.x > -lo.x { 1. } else { -1. };
        let x = side * (half.x + 5.);
        let edge = if side > 0. { hi.x } else { lo.x };
        patch(
            vec2(x.min(edge), reach - 10.),
            vec2(x.max(edge), reach),
            0.84,
            asphalt,
        );
        for sign in [-1., 1.] {
            let x = sign * (half.x + width) * 0.5;
            let w = (half.x - width) * 0.5;
            patch(
                vec2(x - w, reach - 2.),
                vec2(x + w, reach - 0.75),
                0.89,
                0xb89b69,
            );
        }
        // A delivery van on the side apron, separated from the through aisle
        // and from the crates at the outermost corner of a warehouse yard.
        let van = edge.abs() - half.x > 23. && half.y > 12. && !seed.is_multiple_of(3);
        let bay = side * (half.x + 9.);
        if van {
            patch(
                vec2(bay - 4., -11.),
                vec2(bay + 4., reach - 6.),
                0.87,
                asphalt,
            );
        }
        if self.id == 1 && edge.abs() - half.x > 32. && half.y > 15. {
            // Glassworks has deep service alleys. Break the line of
            // identical aprons with delivery courts and planted swales.
            // Stay inside the ends of the shed, clear of the rear store.
            let depth = (half.y - 5.).min(22.);
            let x = side * (half.x + 15.);
            let y = edge - side * 4.;
            let a = x.min(y);
            let b = x.max(y);
            if plot.variant.is_multiple_of(2) {
                patch(vec2(a, -depth), vec2(b, depth), 0.81, asphalt);
                for i in -1..=1 {
                    let z = i as f32 * depth * 0.60;
                    patch(vec2(a, z - 2.6), vec2(b, z + 2.6), 0.89, 0x84786c);
                    patch(vec2(a, z - 2.6), vec2(b, z - 2.), 0.96, 0xd5a553);
                }
                // Keep a turning bay free between deliveries. Park across
                // the frontage, with a pair of low freight dollies awaiting
                // pickup at wider warehouses.
                let shift = plot.variant / 2;
                let slot = |i: usize| (i as f32 - 1.) * depth * 0.60;
                let loading = shift % 3;
                let mid = (a + b) * 0.5;
                self.parked(
                    land,
                    at(vec2(mid, slot(loading))),
                    plot.footprint.x >= plot.footprint.y,
                    true,
                    seed + shift,
                );
                if b - a > 16. && shift.is_multiple_of(2) {
                    let z = slot((loading + 1) % 3);
                    for dx in [-3.6, 3.6] {
                        let q = at(vec2(mid + dx, z));
                        let base = point(q, self.surface(q));
                        for (h, w, d, thickness, ink) in [
                            (1.35, 6.6, 3.5, 1.1, IRON),
                            (2.3, 5.8, 3.2, 1.2, 0xae793e),
                            (3., 5.9, 3.3, 0.3, 0xd4ba85),
                            (3.19, 0.7, 3.4, 0.19, IRON),
                        ] {
                            land.block(
                                base + Vec3::Y * h * u,
                                point(orient(vec2(w, d)), thickness) * u,
                                ink,
                            );
                        }
                    }
                }
            } else {
                patch(vec2(a, -depth), vec2(b, depth), 0.81, 0x525e40);
                patch(
                    vec2(a + 3., -depth + 2.),
                    vec2(b - 3., depth - 2.),
                    0.89,
                    0x3b5141,
                );
                for i in -1..=1 {
                    let q = at(vec2((a + b) * 0.5, i as f32 * depth * 0.62));
                    self.plant_tree(land, q, 3.2 * u, 2.9 * u, 0x8b913e, Species::Apple);
                }
            }
        }
        // Keep the marshalling lane open. Deep rear aprons have a run
        // of pallets waiting for collection on one side and a swept
        // turning area on the other. Leave both corners to the sheds.
        let apron = -half.y - lo.y;
        if matches!(self.id, 1 | 3) && apron > 21. && half.x >= 20. {
            let z = -half.y - (apron * 0.48).min(18.);
            let x = half.x * 0.55;
            let end = z - 6.;
            let shade = if self.id == 3 { 0x82929b } else { 0x595251 };
            self.slab_at(
                land,
                at(vec2(0., (end - half.y) * 0.5)),
                orient(vec2(half.x * 2. - 4., -half.y - end)) * u,
                0.84,
                shade,
            );
            let count = 2 + seed % 3;
            let span = (x * 1.48 / count as f32).min(9.);
            for i in 0..count {
                let centre = vec2(side * (x * 0.29 + (i as f32 + 0.5) * span), z);
                let q = at(centre);
                let mut clear = true;
                plot.outbuildings(p, lot, self.scale, |shed| {
                    if (q - shed.centre)
                        .abs()
                        .cmplt(shed.footprint * 0.5 + Vec2::splat(5. * u))
                        .all()
                    {
                        clear = false;
                    }
                });
                if !clear {
                    continue;
                }
                let base = self.surface(q);
                let size = orient(vec2(span * 0.87, 7.8));
                // Stacked crates under a strapped canvas sheet or a
                // snow cap. The heights vary with the incoming loads.
                let top = 3.2 + ((seed >> (2 * i)) % 3) as f32 * 1.36;
                let mut layer = |pos: Vec2, depth: Vec2, low: f32, high: f32, colour| {
                    land.block(
                        point(pos, base + (low + high) * 0.5 * u),
                        point(depth, high - low) * u,
                        colour,
                    );
                };
                layer(q, size, 0.05, top, 0x926945);
                let tarp = if self.id == 3 {
                    0xc2d2d6
                } else {
                    [0x487774, 0x994834, 0xc79857][(i + seed) % 3]
                };
                layer(q, size * 1.04, top - 0.55, top + 0.21, tarp);
                for dz in [-2.45, 2.45] {
                    layer(
                        at(centre + Vec2::Y * dz),
                        orient(vec2(span * 0.93, 0.58)),
                        top + 0.21,
                        top + 0.32,
                        IRON,
                    );
                }
            }
        }
        if van {
            self.parked(
                land,
                at(vec2(bay, 0.)),
                plot.footprint.y > plot.footprint.x,
                true,
                seed,
            );
        }
    }

    pub(super) fn service_bay(&self, land: &mut Batch, block: &Block, seed: usize, finish: Finish) {
        let half = block.size * self.scale * 0.5 - Vec2::splat(9.);
        let strip = |mesh: &mut Batch, a: Vec2, b: Vec2, width: f32, ink: u32| {
            let n = (b - a).normalize().perp() * (width * 0.5);
            self.drape(
                mesh,
                [a + n, a - n, b - n, b + n].map(|q| block.centre + q / self.scale),
                0.56,
                ink,
            );
        };
        if half.min_element() < 24. {
            return;
        }
        let sign = if seed.is_multiple_of(2) { 1. } else { -1. };
        let z = sign * (half.y - 6.);
        let len = half.x * 0.75;
        if block.kind == b'x' {
            strip(land, vec2(-len, z), vec2(len, z), 6., finish.palette()[2]);
            strip(
                land,
                vec2(-len, z + sign * 4.),
                vec2(len, z + sign * 4.),
                1.1,
                0xb09870,
            );
        } else {
            let offset = if seed.is_multiple_of(3) {
                0.
            } else {
                -0.45 * len
            };
            let line = 0xb6a070;
            let end = vec2(offset + 24., z);
            strip(land, vec2(offset - 24., z), end, 1.2, line);
            for i in -3..=3 {
                let a = vec2(offset + 8. * i as f32, z);
                strip(land, a, a + vec2(-2., sign * 6.), 0.9, line);
            }
        }
    }
}

#[test]
fn apartment_parking_has_both_occupied_and_vacant_bays() {
    let board = Board::new(1);
    let u = board.scale.recip();
    let plot = Plot {
        centre: vec2(18., -15.) * u,
        footprint: vec2(44., 30.) * u,
        height: 28. * u,
        kind: b'b',
        variant: 5,
    };
    let mut land = Batch::default();
    board.front_garden(&mut land, Vec2::ZERO, Vec2::splat(160.) * u, plot, false);
    let mut parked = [false; 8];
    for [x, y, z] in land.points {
        if (y - board.surface(vec2(x, z))) / u > 1.5 {
            assert!((67.9..75.1).contains(&(z / u)));
            let lane = ((x / u + 40.4) / 3.6).floor() as usize;
            parked[lane] = true;
        }
    }
    assert!(parked.contains(&true) && parked.contains(&false));
}

impl Board {
    // Pegged edge stays on the rope, while the two lower corners share
    // the flexible vertex mask used by the pennants across the square.
    fn linen(&self, land: &mut Batch, centre: Vec2, key: usize) {
        let u = self.scale.recip();
        let start = land.points.len();
        let ends = [-1., 1.].map(|sign| {
            let p = centre + vec2(12., 2.5) * u * sign;
            let base = point(p, self.surface(p));
            land.block(
                base + Vec3::Y * 2.8 * u,
                vec3(0.55, 6.3, 0.55) * u,
                0x564436,
            );
            base + Vec3::Y * 5.6 * u
        });
        let peg = |t: f32| ends[0].lerp(ends[1], t) - Vec3::Y * (4. * t * (1. - t) * u);
        for i in 0..5 {
            let t = i as f32 / 5.;
            let l = peg(t);
            let r = peg(t + 0.2);
            let hem = Vec3::Y * 0.22 * u;
            land.quad(l, r, r + hem, l + hem, IRON);
            if i == key % 5 {
                continue;
            }
            let ink = [0xe4d5ac, 0x527c85, 0xb95039, 0xf2e9d2, 0xc8b064][(i + key) % 5];
            let left = l.lerp(r, 0.10);
            let right = l.lerp(r, 0.84);
            let bottom = vec3(0.75, -2.48, 1.42) * u;
            let a = left + bottom;
            let b = right + bottom + vec3(0.14, 0.34, 0.24) * u;
            let first = land.points.len();
            land.quad(left, a, b, right, ink);
            land.quad(right, b, a, left, ink);
            for (v, tint) in land.points[first..].iter().zip(&mut land.colors[first..]) {
                if *v == a.to_array() || *v == b.to_array() {
                    tint[3] = 1. - 4.2 * u;
                }
            }
        }
        land.root(start, centre);
    }

    // Follow the empty side of a cottage out to the garden gate. The
    // kitchen beds, street trees and shed are fixed by the shared plan.
    pub(super) fn cottage_lane(
        &self,
        land: &mut Batch,
        p: Vec2,
        lot: Vec2,
        plot: Plot,
    ) -> Option<streets::Driveway> {
        let u = self.scale.recip();
        let h = lot * (self.scale * 0.5);
        let half = plot.footprint * (self.scale * 0.5);
        let house = (plot.centre - p) * self.scale;
        let hand = if house.x < 0. { 1. } else { -1. };
        let back = house.y - half.y;
        let left = house.x * hand + half.x + 3.;
        let right = h.x - 12.;
        if back < -h.y + 42. || right - left < 17. {
            return None;
        }
        let key = plot.variant;
        let seed = woods::pattern((p * self.scale).round().as_ivec2() + ivec2(key as i32, 71));
        let at = |x, z| p + vec2(x * hand, z) * u;
        let gravel = mix(
            [0xac8964, 0x978774, 0xaf7248, 0x748592, 0xaf956b][self.id],
            self.paint.road,
            0.08 + 0.30 * woods::byte(seed, 3),
        );
        // Choose a turning space by the kitchen door and a separate opening
        // at the kerb. Some households keep a straight gravel run, others
        // turn early past the shed or jog around a garden halfway up.
        let span = right - left;
        let (start, end, turn) = match seed % 5 {
            0 => (0.44, 0.44, 0.44),
            1 => (0.26, 0.72, 0.26),
            2 => (0.76, 0.22, 0.22),
            3 => (0.61, 0.36, 0.86),
            _ => (0.33, 0.56, 0.11),
        };
        // Opposite halves of the cottage pair take different traffic. One
        // has a narrow garden drive, the other a widening cart yard with
        // a load set down to one side of the clear route to the kitchen.
        let court = self.id == 0 && key.is_multiple_of(2) && span > 24. && h.y - back > 30.;
        let (start, end, turn) = if court {
            (0.48, [0.24, 0.68, 0.46][(key / 13) % 3], 0.48)
        } else {
            (start, end, turn)
        };
        let head = left + span * start;
        let gate = left + span * end;
        let path = |t: f32| {
            let x = if court {
                head + (gate - head) * blend((t - 0.52) / 0.38)
            } else if seed % 5 == 1 {
                head + (gate - head) * blend((t - 0.18) / 0.65)
            } else {
                let mid = left + span * turn;
                head * (1. - t).powi(2) + mid * 2. * t * (1. - t) + gate * t * t
            };
            vec2(x, back - 10. + (h.y - back + 10.) * t)
        };
        let width = 2.35 + woods::byte(seed, 2) * 0.82;
        let section = |t: f32, shift: f32| {
            let q = path(t);
            at(q.x + shift, q.y)
        };
        for i in 0..8 {
            let a = i as f32 / 8.;
            let b = a + 0.125;
            let mut strip = |offset: f32, radius: f32, flare: f32, lift, ink| {
                let l = offset - radius;
                let r = offset + radius;
                self.drape(
                    land,
                    [
                        section(a, l),
                        section(b, l - flare),
                        section(b, r + flare),
                        section(a, r),
                    ],
                    lift,
                    ink,
                );
            };
            if court {
                let radius = |t: f32| {
                    let shoulder = blend((0.82 - t) * 4.) * blend(0.32 + t * 5.);
                    width
                        + (12.6_f32.min(span * 0.43) - width) * shoulder
                        + if t == 1. { 1.2 } else { 0. }
                };
                strip(0., radius(a), radius(b) - radius(a), 1.02, gravel);
            } else {
                strip(0., width, if i == 7 { 1.2 } else { 0. }, 1.02, gravel);
            }
            let ruts = if court { i >= 5 } else { seed % 5 != 3 };
            if ruts {
                for side in [-1., 1.] {
                    strip(side * 1.3, 0.44, 0., 1.10, tint(gravel, 0.75));
                }
            }
        }
        // Cluster shrubs in a single pocket, leaving some yards open.
        let garden = (seed >> 8) % 4;
        if court {
            let bay = section(0.34, if gate < head { 6.4 } else { -6.4 });
            match (key / 13) % 3 {
                0 => self.hay_cart(land, bay, Vec2::Y),
                1 => {
                    self.parked(land, bay, false, true, key);
                    for i in 0..3 {
                        let q = bay + vec2(-3. + i as f32 * 3., -7.5) * u;
                        land.block(
                            point(q, self.surface(q) + 2.1 * u),
                            vec3(2.6, 2.5, 3.) * u,
                            0xb58a55,
                        );
                    }
                }
                _ => {
                    for (x, z) in [(-1.9, -4.5), (2., 0.), (-1.9, 5.)] {
                        let q = bay + vec2(x, z) * u;
                        let base = point(q, self.surface(q) + u);
                        land.taper(base, 2.65 * u, 2.55 * u, 3.7 * u, 9, 0xbe9043);
                        land.taper(
                            base + Vec3::Y * 3.7 * u,
                            2.55 * u,
                            2.2 * u,
                            0.5 * u,
                            9,
                            0xe2bd6b,
                        );
                    }
                }
            }
        } else if garden != 0 {
            let side = if garden == 1 { -1. } else { 1. };
            for i in 0..=garden {
                let hash = woods::pattern(ivec2(seed as i32, i as i32));
                let t = 0.23 + 0.22 * woods::byte(seed, 1) + 0.09 * i as f32;
                let q = section(t, (6.7 + woods::byte(hash, 1) * 2.) * side);
                let clear = ((q - plot.centre).abs() - plot.footprint * 0.5).max_element();
                if clear < 4. * u || (q.x - p.x).abs() > (h.x - 14.) * u {
                    continue;
                }
                let radius = (1.4 + 1.25 * woods::byte(hash, 0)) * u;
                if matches!(self.id, 0 | 4) {
                    let leaf = mix(0x3c562e, 0x8f9c42, woods::byte(hash, 2));
                    self.plant_tree(land, q, radius * 1.4, radius, leaf, Species::Apple);
                } else {
                    self.thicket(land, q, radius, hash);
                }
            }
        }
        for sign in [-1., 1.] {
            let q = at(gate + sign * 5.2, h.y - 3.);
            land.block(
                point(q, self.surface(q) + 1.9 * u),
                vec3(1.6, 4.7, 1.6) * u,
                STONE,
            );
            land.block(
                point(q, self.surface(q) + 4.35 * u),
                vec3(2., 0.55, 2.) * u,
                0xc0a57a,
            );
        }
        let corner = at(head, back - 10.);
        let step = plot.centre - Vec2::Y * half.y * u;
        let side = (step - corner).normalize().perp() * 1.55 * u;
        self.drape(
            land,
            [corner - side, corner + side, step + side, step - side],
            1.15,
            gravel,
        );
        // The rear track ends at the outbuilding door. The nearest
        // vegetable rows are set each side of that connection.
        plot.outbuildings(p, lot, self.scale, |shed| {
            let q = shed.centre + Vec2::Y * shed.footprint.y * 0.5;
            let elbow = vec2(q.x, corner.y);
            let width = if court { 2.55 } else { 1.8 } * u;
            // Some entrances cut the corner behind the wash line.
            // The cut stays within the clear strip behind the beds.
            let mut path = [q, elbow, elbow, corner];
            if court && corner.y - q.y > 17. * u {
                // The delivery yard has a broader splayed approach.
                // Keep its elbow on the house side of the vegetable beds.
                path[1].y -= 9. * u;
                path[2] = corner.lerp(path[1], 0.34);
                path[2].y = corner.y;
            } else if matches!(self.id, 0 | 1 | 4)
                && key.is_multiple_of(2)
                && corner.y - q.y > 17. * u
                && (corner.x - q.x).abs() > 11. * u
            {
                path[1].y -= 8. * u;
                path[2].x += (corner.x - q.x) * 0.64;
            }
            for &[start, end] in path.array_windows() {
                if start == end {
                    continue;
                }
                let d = (end - start).normalize_or_zero() * width;
                let n = d.perp();
                self.drape(
                    land,
                    [start + n, start - n, end - n + d, end + n + d],
                    1.19,
                    gravel,
                );
            }
            let apron = q + Vec2::Y * 4. * u;
            let size = if court { vec2(18., 10.) } else { vec2(11., 8.) };
            self.slab_at(land, apron, size * u, 1.24, tint(gravel, 0.84));
        });
        if !key.is_multiple_of(3) {
            let line = vec2(plot.centre.x, p.y + (back - 16.) * u);
            self.linen(land, line, key);
        } else {
            let q = at(house.x * hand, back - 17.);
            self.slab_at(land, q, vec2(19., 10.) * u, 1.04, tint(gravel, 0.74));
            self.parked(land, q, true, true, key);
        }
        Some(streets::Driveway {
            gate: at(gate, h.y),
            half: width + 1.2,
            paint: gravel,
        })
    }
}

#[test]
fn isle_cottage_pairs_mix_cart_yards_with_narrow_garden_lanes() {
    let board = Board::new(0);
    for site in [1, 9] {
        let mut yards = 0;
        for (index, block) in board.layout(site).blocks.iter().enumerate() {
            if block.kind != b'r' {
                continue;
            }
            let mut widths = Vec::new();
            block.plots(board.scale, site * 41 + index, |p, lot, plot| {
                let mut land = Batch::default();
                if board.cottage_lane(&mut land, p, lot, plot).is_none() {
                    return;
                }
                let mut span = 0_f32;
                for tri in land.points.as_chunks::<3>().0 {
                    for i in 0..3 {
                        let a = Vec3::from(tri[i]);
                        let b = Vec3::from(tri[(i + 1) % 3]);
                        if (a.z - b.z).abs() < 0.0001
                            && (a.z - p.y).abs() < lot.y * 0.28
                            && ((a.y - board.surface(a.xz())) * board.scale - 1.02).abs() < 0.01
                        {
                            span = span.max((a.x - b.x).abs() * board.scale);
                        }
                    }
                }
                widths.push(span);
            });
            if widths.len() == 2 {
                assert!(
                    widths.iter().any(|&w| w > 12.) && widths.iter().any(|&w| w < 8.),
                    "{} pair {index} lacks a distinct turning court: {widths:?}",
                    board.map.buildings[site].name
                );
                yards += 1;
            }
        }
        assert!(yards > 1);
    }
}

#[test]
fn basin_pipe_racks_feed_a_processing_house_on_large_tank_aprons() {
    let board = Board::new(2);
    let u = board.scale.recip();
    for side in [-1., 1.] {
        let mut land = Batch::default();
        let plot = Plot {
            kind: b't',
            variant: 3,
            footprint: Vec2::splat(42.) * u,
            centre: Vec2::X * side * 27. * u,
            height: 26. * u,
        };
        board.tank_lines(&mut land, vec2(170., 114.) * u, Vec2::ZERO, plot);
        let mut plant = false;
        for [x, y, z] in land.points {
            let pos = vec2(x, z);
            let h = (y - board.surface(pos)) / u;
            assert!(x.abs() < 82. * u && z.abs() < 50. * u);
            if h > 11. && -x * side > 52. * u {
                plant = true;
            }
        }
        assert!(plant, "pipe ends without a transfer house");
    }
}

#[test]
fn the_small_basin_tanks_have_a_loading_stand_beside_the_meter() {
    let board = Board::new(2);
    let u = board.scale.recip();
    let mut land = Batch::default();
    board.tank_lines(
        &mut land,
        vec2(100., 114.) * u,
        Vec2::ZERO,
        Plot {
            centre: vec2(-8., 0.) * u,
            footprint: Vec2::splat(42.) * u,
            height: 25. * u,
            kind: b't',
            variant: 2,
        },
    );
    assert!(
        land.points
            .iter()
            .any(|&[x, y, z]| z.abs() > 12. * u && y - board.surface(vec2(x, z)) > 2. * u)
    );
}

#[test]
fn basin_tank_aprons_have_distinct_loading_bays_and_clear_gate_tracks() {
    let board = Board::new(2);
    let u = board.scale.recip();
    let mut profiles = [0; 2];
    for (i, side) in [-1., 1.].into_iter().enumerate() {
        let mut land = Batch::default();
        let plot = Plot {
            centre: vec2(side * 8., 8.) * u,
            footprint: Vec2::splat(40.) * u,
            height: 25. * u,
            kind: b't',
            variant: 2 + i,
        };
        board.tank_lines(&mut land, vec2(100., 114.) * u, Vec2::ZERO, plot);
        let mut tracks = [false; 2];
        for [x, y, z] in land.points {
            let p = vec2(x, z);
            let h = (y - board.surface(p)) / u;
            if z / u < -55. && h > 0.96 {
                tracks[usize::from(-side * x / u > 38.)] = true;
            }
            if z / u < -5. && h > 9. {
                profiles[i] += 1;
            }
        }
        assert_eq!(tracks, [true; 2]);
    }
    assert_ne!(profiles[0], profiles[1]);
}

#[test]
fn glassworks_keeps_a_free_bay_beside_parked_cargo_on_either_frontage() {
    let board = Board::new(1);
    let u = board.scale.recip();
    for rotated in [false, true] {
        let orient = |v: Vec2| if rotated { v.yx() } else { v };
        let mut patterns = std::collections::BTreeSet::new();
        for variant in [0, 2, 4, 6] {
            let plot = Plot {
                centre: orient(vec2(-8., 0.)) * u,
                footprint: orient(vec2(50., 40.)) * u,
                height: 15. * u,
                kind: b'w',
                variant,
            };
            let mut land = Batch::default();
            board.frontage(&mut land, Vec2::ZERO, orient(vec2(150., 116.)) * u, plot);
            let mut bays = 0u8;
            for &[x, y, z] in &land.points {
                let p = vec2(x, z);
                let q = orient(p - plot.centre) / u;
                if q.x > 39. && q.y.abs() < 15. && y - board.surface(p) > 1.5 * u {
                    assert!(q.x < 79.1);
                    bays |= 1 << (1. + q.y / 9.).round() as i32;
                }
            }
            assert!(
                (1..3).contains(&bays.count_ones()),
                "cargo layout {bays:03b}"
            );
            patterns.insert(bays);
        }
        assert!(patterns.len() >= 3);
    }
}

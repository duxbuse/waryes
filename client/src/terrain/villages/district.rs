//! Local masonry, rooflines and street finishes shared across the blocks
//! of a single city. The lot footprints and heights still come from rules.
use super::*;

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
            return;
        }
        if plot.kind == b't' {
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

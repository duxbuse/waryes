//! Each row is a sequence of blocks. The halves run from each
//! edge to the through street (|). Their differing lengths create short
//! lanes, staggered junctions and deep industrial sites. The centre (+)
//! is the shared garrison. Blanks (.) leave the original hillside visible.
//!
//! c cottages, b tenements, o offices, m shops, h public hall, s bus depot,
//! p gardens, k towers, w workshops, f factories, t storage tanks,
//! r farm cottages, v village store, a co-op, x skyscrapers, i heavy industry.
mod farms;
mod planting;
pub mod station;
mod suburbs;
use super::{Building, Map, Point, Settlement, Style};
pub use farms::{Farmland, Farmyard, Field, fit_parcel};
use glam::{Vec2, Vec2Swizzles, vec2};

/// Local dimensions are in hundredths of the map width. Building and
/// structure queries convert them back to metres for the host.
pub struct Districts<'a> {
    map: &'a Map,
    id: usize,
    scale: f32,
}

#[derive(Clone, Copy)]
pub struct Plot {
    pub kind: u8,
    pub centre: Vec2,
    pub footprint: Vec2,
    pub height: f32,
    pub variant: usize,
}

pub type Plan = [&'static [u8]; 7];

// In the villages there is a short built-up street at the junction.
// The outer lanes run through fields all the way to the road entrances.
const GRAIN: Plan = [
    b"...|....",
    b"...|....",
    b"..r|a...",
    b"..v|+r..",
    b"...|r...",
    b"...|....",
    b"...|....",
];
const HARVEST: Plan = [
    b"...|....",
    b"...|....",
    b"...|rr..",
    b"..a|+v..",
    b"..r|....",
    b"...|....",
    b"...|....",
];
const ORCHARD: Plan = [
    b"...|....",
    b"...|....",
    b"..r|v...",
    b"..r|+a..",
    b"..r|.r..",
    b"...|....",
    b"...|....",
];
const DAIRY: Plan = [
    b"...|....",
    b"...|....",
    b"..a|....",
    b"..v|+r..",
    b"...|r...",
    b"...|....",
    b"...|....",
];
const PASTURE: Plan = [
    b"...|....",
    b"...|....",
    b"..r|....",
    b"..r|+v..",
    b"..a|.r..",
    b"...|....",
    b"...|....",
];

// Each metropolis has its own orientation of commerce and industry. The
// last row is reserved for the station, marshalling tracks and loading yards.
const EXCHANGE: Plan = [
    b"..bc|bbpb..",
    b".box|xxoob",
    b"bmoox|xxhmo.",
    b"cspm|+ooomb",
    b".wff|smmwtt",
    b".wii|ffitt",
    b".|.",
];
const BOURSE: Plan = [
    b".bbb|opmc..",
    b"cbpm|ooxxb.",
    b".ohh|xxxoob",
    b"cbms|+moxbb",
    b"tif|wwsbbc",
    b"iti|fffw.",
    b".|.",
];
const SMELTER: Plan = [
    b"..cb|bbc..",
    b".bbo|xxmob.",
    b"ttsp|oxhhbb",
    b"tif|+mmwb.",
    b"iiff|fsfwtt",
    b"ifi|iffwt",
    b".|.",
];
const FURNACES: Plan = [
    b".bbw|wft..",
    b".mxo|mfii",
    b"bxxh|owit",
    b"cobm|+sfit",
    b".cpb|wfiti",
    b".bsw|fiitt",
    b".|.",
];
const QUAYS: Plan = [
    b".cbb|mpb..",
    b".bom|mhoxb.",
    b"bboo|oxxhb.",
    b"cspm|+mfwt",
    b".tff|wsifw",
    b"tii|iifft",
    b".|.",
];
const GOODS: Plan = [
    b".bcc|cpb..",
    b"twmh|mmobc.",
    b"iif|obxxb.",
    b"tfi|+somp",
    b"twfi|wfwbb.",
    b"iif|ffsw.",
    b".|.",
];

const FAIR: Plan = [
    b"...|...",
    b"..c|cp.",
    b".pm|mbh.",
    b"ccm|+msw",
    b"cc|bwm..",
    b".cp|f..",
    b"..|c...",
];
const COACHWORKS: Plan = [
    b"....|..w.",
    b"....|cwfw",
    b".ch|msww",
    b"ccm|+bb.",
    b"..cp|cc.",
    b"...|c..",
    b"...|...",
];
const TENEMENTS: Plan = [
    b"..c|cp..",
    b".cb|bbc.",
    b"bsm|mhbb.",
    b"bbp|+momc",
    b".bf|pwb.",
    b"..w|bf.",
    b"...|ww.",
];
const ARCADE: Plan = [
    b"..b|b..",
    b".bc|bpc.",
    b".bo|hmmc",
    b"ccms|+mbbw",
    b".bwp|cmf.",
    b".wf|cb..",
    b"...|...",
];
const HIGH_STREET: Plan = [
    b"..p|...",
    b".bc|bpc.",
    b"cbbm|bbom.",
    b"wms|+hmmc",
    b".wf|bcmc",
    b".cp|bc..",
    b".c.|...",
];
const ABBEY: Plan = [
    b"..k|p..",
    b".cp|hcp.",
    b".cm|pmhcc",
    b"ccs|+mp.",
    b".bp|ccp.",
    b"..c|bw.",
    b"...|.c..",
];
const CATHEDRAL: Plan = [
    b"..|bc.",
    b".ph|obbc",
    b"bbm|hpmob",
    b"bso|+mpbb",
    b".mm|pow.",
    b"c.|hc..",
    b"..|...",
];
const FORT: Plan = [
    b"..|.k.",
    b".kb|wfk",
    b"cbh|pbw.",
    b".ks|+mw.",
    b"..b|hbp.",
    b"...|ck.",
    b"...|..c.",
];
const CITADEL: Plan = [
    b".k|hc.",
    b".bp|kbpk",
    b"bkm|bsmw",
    b"cbc|+hpw",
    b".wk|pbk.",
    b".w.|oh.",
    b"...|...",
];
const STEEL: Plan = [
    b"...|tf.",
    b".w|ftfw",
    b"cbm|ffts",
    b"bhw|+wt",
    b".pp|fwtt",
    b"...|fw.",
    b"...|ww.",
];
const TEXTILES: Plan = [
    b".cc|bb..",
    b"bcms|bw.",
    b".bp|wmh.",
    b".wf|+www",
    b"wtf|fw.",
    b"fw|ft..",
    b"...|...",
];
const REFINERY: Plan = [
    b"...|t..",
    b".tt|ttw",
    b".tw|tfw",
    b"ft|+hf.",
    b"wws|pbb.",
    b".fm|cb..",
    b"...|...",
];
const DEPOT: Plan = [
    b"...|...",
    b".kw|h..",
    b".sf|fw..",
    b"cm|+ftw",
    b"cbb|ttkf",
    b"..p|tft",
    b"...|.tw.",
];

impl Districts<'_> {
    pub fn plan(&self, id: usize) -> Plan {
        use Settlement::*;
        let site = &self.map.buildings[id];
        let [x, z] = site.pos;
        match site.settlement {
            Grain if x * z > 0. => GRAIN,
            Grain => HARVEST,
            Orchard => ORCHARD,
            Dairy if z < 0. => PASTURE,
            Dairy => DAIRY,
            Market if site.style == Style::Hamlet => FAIR,
            Market if x.abs() < 10000. || x < 0. && z > 0. => HIGH_STREET,
            Market if z < 0. => ARCADE,
            Market => TENEMENTS,
            Mill if site.style == Style::Hamlet => COACHWORKS,
            Mill => TENEMENTS,
            Abbey if self.id == 1 || self.id == 4 && x.abs() < 12000. => CATHEDRAL,
            Abbey => ABBEY,
            Fortress if x.abs() < 12000. || z > 0. => CITADEL,
            Fortress => FORT,
            Works if x < 0. => STEEL,
            Works => TEXTILES,
            Depot if self.id == 3 || x < 0. => DEPOT,
            Depot => REFINERY,
            Exchange if x < 0. => EXCHANGE,
            Exchange => BOURSE,
            Steelworks if x < 0. => SMELTER,
            Steelworks => FURNACES,
            Port if x < 0. => QUAYS,
            Port => GOODS,
        }
    }
}

pub struct Layout {
    pub suburbs: Vec<Block>,
    pub blocks: Vec<Block>,
    pub avenue: [Vec2; 8],
    pub cross: [Vec2; 2],
}

pub struct Block {
    pub kind: u8,
    pub edge: [Vec2; 4],
    pub centre: Vec2,
    pub size: Vec2,
}

impl Districts<'_> {
    pub fn layout(&self, id: usize) -> Layout {
        let site = &self.map.buildings[id];
        let centre = Vec2::from(site.pos) / self.scale;
        let unit = Vec2::from(site.size) / (7. * self.scale);
        let kind = site.settlement;
        let transpose = !kind.is_city() && (id + self.id) % 4 < 2;
        let orient = |v: Vec2| if transpose { v.yx() } else { v };
        let at = |x, y| centre + orient(vec2(x, y)) * unit;

        // The avenue bends with the blocks but the four gates and central
        // courtyard stay fixed. Re-use these vertices for the paving too.
        let [west, east, north, south] = site.portals().map(|p| Vec2::from(p) / self.scale);
        let (cross, [start, end]) = if transpose {
            ([north, south], [west, east])
        } else {
            ([west, east], [north, south])
        };
        let mut z: [f32; 8] = match (id + self.id) % 3 {
            0 => [-3.5, -2.28, -1.24, -0.5, 0.5, 1.37, 2.46, 3.5],
            1 => [-3.5, -2.59, -1.62, -0.5, 0.5, 1.28, 2.21, 3.5],
            _ => [-3.5, -2.65, -1.37, -0.5, 0.5, 1.65, 2.51, 3.5],
        };
        let mut bend = match (id + 2 * self.id) % 4 {
            0 => [0., 0.25, 0.16, 0., 0., -0.23, -0.2, 0.],
            1 => [0., -0.16, -0.25, 0., 0., 0.18, 0.29, 0.],
            2 => [0., -0.2, -0.11, 0., 0., -0.2, -0.3, 0.],
            _ => [0., 0.13, 0.25, 0., 0., 0.08, 0.18, 0.],
        };
        if kind.is_city() {
            // Rail crossings require a straight stretch of the north-south
            // avenue. The track bed starts at the last boundary.
            z[6] = 2.5;
            bend[6] = 0.;
        } else if kind.is_farm() {
            // A farm co-op needs one generous parcel beside the store.
            z[2] = -1.5;
            z[5] = 1.5;
            bend[2] *= 0.32;
            bend[5] *= 0.32;
        } else {
            // Fit the retail strip around the fixed centre. The end
            // stretches run straight out to the original road junctions.
            let spacing = ((800. / (orient(unit).y * self.scale) - 0.5) / 3.).clamp(0.57, 1.);
            for row in &mut z {
                *row = row.signum() * (0.5 + (row.abs() - 0.5) * spacing);
            }
            // Tight curves squeeze the usable frontages of small towns.
            // Ease the bends where the blocks are less than 180 m across.
            let bend_scale = (orient(unit).x * self.scale / 180.).min(1.);
            for offset in &mut bend {
                *offset *= bend_scale;
            }
            bend[1] = 0.;
            bend[6] = 0.;
        }
        let mut avenue = std::array::from_fn(|i| at(-0.5 + bend[i], z[i]));
        avenue[0] = start;
        avenue[7] = end;
        // Regional centres grow along one main street. Limit the depth
        // of their side streets without moving the through-road entrances.
        let radius = if kind.is_city() || kind.is_farm() {
            3.5
        } else {
            (730. / (orient(unit).x * self.scale)).clamp(2.1, 3.25)
        };
        // Vary the lengths of successive streets on both sides of the
        // through road. The railway and central square keep their width.
        let (west_inset, east_inset) = match kind {
            Settlement::Exchange => (
                [0.52, 0.23, 0.09, 0., 0.24, 0.12, 0., 0.],
                [0.68, 0.39, 0.14, 0.12, 0., 0.27, 0.05, 0.],
            ),
            Settlement::Steelworks => (
                [0.7, 0.34, 0.23, 0., 0.08, 0.15, 0., 0.],
                [0.22, 0.1, 0., 0.28, 0.15, 0., 0.18, 0.],
            ),
            Settlement::Port => (
                [0.35, 0.12, 0., 0.21, 0.1, 0.23, 0., 0.],
                [0.78, 0.42, 0.24, 0., 0.17, 0.07, 0., 0.],
            ),
            _ => ([0.; 8], [0.; 8]),
        };
        let mut blocks = Vec::with_capacity(if kind.is_farm() { 8 } else { 55 });
        for (row, uses) in self.plan(id).iter().enumerate() {
            let pivot = uses.iter().position(|&b| b == b'|').unwrap();
            let mut section = |left: f32, right: f32, kinds: &[u8]| {
                let weight = |k| match k {
                    b'm' | b'c' | b'k' => 0.87,
                    b'f' | b's' | b'h' => 1.24,
                    b'x' | b'i' => 1.15,
                    _ => 1.,
                };
                let sum = kinds.iter().map(|&k| weight(k)).sum::<f32>();
                let mark = |i: usize, n: f32| {
                    let x = left + (right - left) * (n / sum);
                    let taper = if x < -0.5 {
                        (3.5 + x) / 3.
                    } else {
                        (3.5 - x) / 4.
                    };
                    let shift = if x < -0.5 {
                        west_inset[i] * (-0.5 - x) / 3.
                    } else {
                        -east_inset[i] * ((x - 0.5) / 3.).max(0.)
                    };
                    x + taper * bend[i] + shift
                };
                let mut n = 0.;
                for &kind in kinds {
                    let l = [row, row + 1].map(|i| mark(i, n));
                    n += weight(kind);
                    if kind == b'.' {
                        continue;
                    }
                    let r = [row, row + 1].map(|i| mark(i, n));
                    let (y, bottom) = (z[row], z[row + 1]);
                    let mut edge = [at(l[0], y), at(l[1], bottom), at(r[1], bottom), at(r[0], y)];
                    if transpose {
                        edge.swap(1, 3);
                    }
                    // Fit buildings to the common interior of both ends of
                    // the block. Street trees can use its angled verges.
                    let min = l[0].max(l[1]);
                    let max = r[0].min(r[1]);
                    blocks.push(Block {
                        kind,
                        edge,
                        centre: at((min + max) * 0.5, (y + bottom) * 0.5),
                        size: orient(vec2(max - min, bottom - y)) * unit,
                    });
                }
            };
            section(-radius, -0.5, &uses[..pivot]);
            let east = &uses[pivot + 1..];
            if row == 3 {
                section(-0.5, 0.5, &east[..1]);
                section(0.5, radius, &east[1..]);
            } else {
                section(-0.5, radius, east);
            }
        }
        Layout {
            suburbs: self.suburbs(id),
            blocks,
            avenue,
            cross,
        }
    }
}

impl Block {
    /// The longest block edge gets the frontage. Most residential blocks
    /// have two rows facing streets, with a shared open yard in the middle.
    pub fn plots(&self, scale: f32, seed: usize, mut visit: impl FnMut(Vec2, Vec2, Plot)) {
        let kind = self.kind;
        if matches!(kind, b'+' | b'p' | b'a' | b'i' | b'x') {
            // These blocks have their own whole-block rendering.
            return;
        }
        let available = self.size * scale - Vec2::splat(24.);
        let orient = |v: Vec2| if available.x < available.y { v.yx() } else { v };
        let span = orient(available);
        // Cap sites per block so a large outer parcel stays low-density.
        let (spacing, rows) = match kind {
            b'c' => (58., 3),
            b'r' => (78., 2),
            b'v' => (116., 1),
            b'b' => (84., 2),
            b'w' | b't' => (117., 2),
            b'm' => (100., 2),
            b'f' => (142., 2),
            b'o' => (95., 2),
            b'k' | b's' | b'h' => (f32::MAX, 1),
            _ => (130., 2),
        };
        let nx = (span.x / spacing)
            .floor()
            .clamp(1., if kind == b'c' { 5. } else { 4. }) as usize;
        let ny = (span.y / (spacing * 0.78)).floor().clamp(1., rows as f32) as usize;
        let lot = orient(span / vec2(nx as f32, ny as f32)) / scale;
        for j in 0..nx * ny {
            let variant = seed * 13 + j * 7;
            let fraction = vec2(
                (j % nx) as f32 - (nx - 1) as f32 * 0.5,
                (j / nx) as f32 - (ny - 1) as f32 * 0.5,
            );
            let p = self.centre + orient(fraction) * lot;
            let band = (variant % 5) as f32;
            let (width, depth, height) = match kind {
                b'v' => (32. + band * 3., 19. + band, 5. + band * 0.6),
                b'c' | b'r' => (18. + band * 2., 14. + band, 6. + band),
                b'w' => (64. + band * 5., 47. + band * 4., 14. + band * 2.),
                b't' => (40., 40., 19. + band * 3.),
                b'k' => (42., 42., 34. + band * 5.),
                b'b' => (49. + band * 4., 29. + band * 4., 18. + band * 8.),
                b'm' => (55. + band * 7., 30. + band * 3., 5. + band * 0.75),
                b'h' => (75. + band * 5., 45. + band * 6., 13. + band),
                b's' => (92. + band * 12., 53. + band * 4., 9. + band * 0.75),
                b'f' => (75. + band * 15., 50. + band * 8., 10. + band),
                b'o' => (40. + band * 5., 35. + band * 4., 36. + band * 12.),
                _ => unreachable!(),
            };
            let dims = if lot.x < lot.y {
                vec2(depth, width)
            } else {
                vec2(width, depth)
            };
            let footprint = (dims / scale).min(lot - Vec2::splat(12. / scale));
            let setback = match kind {
                b'k' | b'h' | b's' => Vec2::ZERO,
                b'c' | b'b' | b'r' => orient(fraction).signum() * 0.25,
                _ => vec2(
                    if variant & 1 == 0 { -0.17 } else { 0.17 },
                    if variant & 2 == 0 { 0.12 } else { -0.12 },
                ),
            };
            let centre = p + setback * (lot - footprint);
            visit(
                p,
                lot,
                Plot {
                    kind: match kind {
                        b'r' => b'c',
                        b'v' => b'm',
                        _ => kind,
                    },
                    centre,
                    footprint,
                    height: height / scale,
                    variant,
                },
            );
        }
    }
}

impl Plot {
    /// Forecourt wings and small sheds share the street-facing lot.
    pub fn outbuildings(&self, p: Vec2, lot: Vec2, scale: f32, mut emit: impl FnMut(Plot)) {
        let u = scale.recip();
        if matches!(self.kind, b'h' | b's' | b'k') {
            let orient = |x, y| {
                if lot.y > lot.x {
                    vec2(y, x)
                } else {
                    vec2(x, y)
                }
            };
            let at = |x, y| self.centre + orient(x, y) * u;
            let edge = orient(lot.x, lot.y) * scale * 0.5;
            let half = orient(self.footprint.x, self.footprint.y) * scale * 0.5;
            let terminal = self.kind == b's';
            let side = edge.x - half.x;
            if side < 34. {
                return;
            }
            for sign in [-1., 1.] {
                let x = sign * (half.x + side * 0.5);
                let n = (side / 52.).floor().max(1.) as usize;
                let width = (side * 0.76 / n as f32).min(54.);
                for i in 0..n {
                    let px = x + (i as f32 - (n - 1) as f32 * 0.5) * width;
                    let support = Plot {
                        centre: at(px, -edge.y * 0.47),
                        footprint: orient(width * 0.82, (edge.y * 0.45).min(44.)) * u,
                        kind: if terminal {
                            b'w'
                        } else if self.kind == b'k' {
                            b'b'
                        } else {
                            b'c'
                        },
                        height: (9. + 3. * (i % 3) as f32) * u,
                        variant: self.variant + i + 1,
                    };
                    emit(support);
                }
            }
            return;
        }
        if matches!(self.kind, b'o' | b'm' | b'f') {
            return;
        }
        let v = self.variant;
        let side = if v & 1 == 0 { 1. } else { -1. };
        let h = lot * 0.5;
        if lot.min_element() > 62. * u {
            let ext = vec2(14., 10.) * u;
            let site = p + vec2(-side * (h.x - 14. * u), -h.y + 12. * u);
            if (site - self.centre)
                .abs()
                .cmple((ext + self.footprint) * 0.5 + Vec2::splat(2. * u))
                .all()
            {
                return;
            }
            emit(Plot {
                kind: b'c',
                centre: site,
                footprint: ext,
                height: 5.5 * u,
                variant: v + 1,
            });
        }
    }
}

pub struct MetropolitanLot {
    pub centre: Vec2,
    pub half: Vec2,
    pub variant: usize,
    pub height: f32,
    pub annex: bool,
}

impl Block {
    pub fn metropolitan_lots(
        &self,
        scale: f32,
        seed: usize,
        kind: Settlement,
    ) -> impl Iterator<Item = MetropolitanLot> {
        let office = self.kind == b'x';
        let span = self.size * scale - Vec2::splat(28.);
        let pitch = if office { 82. } else { 112. };
        let cols = (span.x / pitch)
            .round()
            .clamp(1., if office { 3. } else { 2. }) as usize;
        let rows = (span.y / pitch).round().clamp(1., 2.) as usize;
        let lot = span / vec2(cols as f32, rows as f32);
        let tallest = seed % cols; // North row, leaving the shorter towers in front.
        (0..cols * rows).map(move |n| {
            let variant = seed * 11 + 17 * n;
            let parcel = vec2((n % cols) as f32, (n / cols) as f32) + Vec2::splat(0.5);
            let half = (lot * 0.44).min(if office {
                vec2(51., 45.)
            } else {
                vec2(87., 75.)
            });
            let setback = vec2(
                if variant & 1 == 0 { -0.3 } else { 0.3 },
                if variant & 2 == 0 { 0.26 } else { -0.26 },
            );
            let offset = parcel * lot - span * 0.5 + (lot - half * 2.) * setback;
            let centre = self.centre + offset / scale;
            let height = if n == tallest {
                match kind {
                    Settlement::Exchange => 191.,
                    Settlement::Port => 145.,
                    _ => 132.,
                }
            } else if n < cols {
                108.
            } else {
                65.
            };

            let annex = n != tallest && !variant.is_multiple_of(3);
            let height = if office {
                height + ((variant / 3) % 7) as f32 * 7.
            } else if annex {
                15.
            } else {
                32.
            };
            MetropolitanLot {
                centre,
                half,
                height,
                variant,
                annex,
            }
        })
    }
}

impl Building {
    pub fn landmark_scale(&self) -> f32 {
        match self.style {
            Style::Keep => 22.,
            Style::Foundry => 21.,
            Style::Tank => 14.,
            Style::Block => 16.,
            Style::Hamlet => 11.,
            Style::Shrine => 17.,
        }
    }

    /// Bounds for streaming and for keeping tree stands off the streets.
    pub fn clearing(&self) -> Point {
        if self.settlement.is_city() {
            self.size.map(|x| x * 3.)
        } else {
            self.size
        }
    }
}

impl Map {
    pub fn districts(&self, index: usize) -> Districts<'_> {
        Districts {
            map: self,
            id: index,
            scale: self.size / 100.,
        }
    }

    /// Physical building extents, shared between the simulation and the
    /// rendered street plan. Emit centre, full width/depth and height in metres.
    pub fn visit_structures(&self, index: usize, mut emit: impl FnMut(usize, Point, Point, f32)) {
        let district = self.districts(index);
        let scale = district.scale;
        for (id, site) in self.buildings.iter().enumerate() {
            if site.settlement.is_farm() {
                for yard in district.farmland(id).yards {
                    for p in yard.buildings() {
                        emit(id, p.centre.into(), p.footprint.into(), p.height);
                    }
                    let (p, n, r, h) = yard.bins();
                    for row in [-1., 1.] {
                        for col in 0..n {
                            let x = (col as f32 - (n - 1) as f32 * 0.5) * (r * 2. + 3.);
                            emit(
                                id,
                                (p + vec2(x, row * (r + 4.5))).into(),
                                [r * 2.; 2],
                                h + 3.,
                            );
                        }
                    }
                }
            }
            if site.settlement.is_city() {
                site.station(|p, size, h| emit(id, p, size, h));
            }
            let unit = site.landmark_scale();
            let height = match site.style {
                Style::Keep => 2.1,
                Style::Foundry => 1.7,
                Style::Tank => 2.2,
                Style::Block => 1.9,
                Style::Hamlet => 1.4,
                Style::Shrine => 2.7,
            };
            emit(
                id,
                site.pos,
                site.size.map(|x| x * unit / scale),
                height * unit,
            );
            let layout = district.layout(id);
            for (i, block) in layout.blocks.iter().chain(&layout.suburbs).enumerate() {
                let seed = id * 41 + i;
                match block.kind {
                    b'x' | b'i' => {
                        for lot in block.metropolitan_lots(scale, seed, site.settlement) {
                            emit(
                                id,
                                (lot.centre * scale).into(),
                                (lot.half * 2.).into(),
                                lot.height,
                            );
                        }
                    }
                    b'a' => {
                        let centre = block.centre * scale;
                        let dairy = site.settlement == Settlement::Dairy;
                        emit(id, (centre + vec2(-33., 34.)).into(), [33., 22.], 8.);
                        emit(
                            id,
                            (centre + vec2(-31., -29.)).into(),
                            [if dairy { 66. } else { 53. }, 35.],
                            13.,
                        );
                        let (size, height) = match site.settlement {
                            Settlement::Grain => ([51., 39.], 30.),
                            Settlement::Orchard => ([51., 38.], 7.),
                            _ => ([23., 29.], 14.),
                        };
                        emit(id, (centre + vec2(36., -30.)).into(), size, height);
                    }
                    _ => block.plots(scale, seed, |p, lot, plot| {
                        let mut building = |b: Plot| {
                            emit(
                                id,
                                (b.centre * scale).into(),
                                (b.footprint * scale).into(),
                                b.height * scale,
                            )
                        };
                        building(plot);
                        plot.outbuildings(p, lot, scale, building);
                    }),
                }
            }
        }
    }
}

#[test]
fn outskirts_and_field_yards_connect_to_usable_town_entrances() {
    for index in 0..crate::maps::COUNT {
        let map = crate::maps::scenery(index);
        let districts = map.districts(index);
        let mut checked = 0;
        for (id, site) in map.buildings.iter().enumerate() {
            let check = |p: Vec2| {
                let entrance = site
                    .portals()
                    .into_iter()
                    .min_by(|a, b| p.distance((*a).into()).total_cmp(&p.distance((*b).into())))
                    .unwrap();
                let route = map.route(entrance, p.into(), false);
                assert_eq!(
                    route.last(),
                    Some(&p.to_array()),
                    "{} no route from {entrance:?} to {p}",
                    site.name
                );
                let mut prev = entrance;
                for q in route {
                    assert!(
                        map.segment_open(prev, q),
                        "{} crossing obstruction between {prev:?} and {q:?}",
                        site.name
                    );
                    prev = q;
                }
            };
            if site.settlement.is_farm() {
                for yard in districts.farmland(id).yards {
                    check(yard.centre);
                    checked += 1;
                }
            } else if site.settlement.is_city() {
                let blocks = districts.layout(id).suburbs;
                for axis in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
                    let end = blocks
                        .iter()
                        .max_by(|a, b| a.centre.dot(axis).total_cmp(&b.centre.dot(axis)))
                        .unwrap();
                    check(end.edge[0] * districts.scale);
                    checked += 1;
                }
            }
        }
        println!(
            "{} • {checked} tested routes to outlying neighbourhoods and farmyards",
            map.name
        );
    }
}

#[test]
fn garrisons_are_reachable_from_every_town_entrance() {
    for index in 0..crate::maps::COUNT {
        let map = crate::maps::scenery(index);
        for site in &map.buildings {
            let entry = map.nearby_ground(site.pos).expect("accessible entrance");
            assert!(map.walkable(entry));
            for start in site.portals() {
                let route = map.route(start, entry, false);
                assert_eq!(
                    route.last(),
                    Some(&entry),
                    "{} no route from {start:?} to {entry:?}",
                    site.name
                );
                let mut prev = start;
                for q in route {
                    assert!(
                        map.segment_open(prev, q),
                        "{} obstruction between {prev:?} and {q:?}",
                        site.name
                    );
                    prev = q;
                }
            }
        }
    }
}

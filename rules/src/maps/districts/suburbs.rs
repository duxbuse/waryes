//! Outer neighbourhoods. Each plate surrounds the original seven-row
//! city centre and its rail terminal. Reading north to south, the dots
//! are open land and the central blanks are filled by the old town.
use super::*;

type Belt = [&'static [u8; 21]; 21];

// Financial centre. Two secondary office districts, a parkway, university
// quarter, workers' housing and a mixed trade strip along the tracks.
const CAPITAL: Belt = [
    b".....ccc...ccc.......",
    b"..ccccmpcccpbccc.....",
    b"..ccpbbbbbmbbpcccc...",
    b".ccbbmmphhbbbbsccc...",
    b".ccpbooohpbmoobbpc...",
    b".cbmbbmoosbmoombbcc..",
    b"ccbpbbhhpbbbmmopbbb..",
    b"cbbmbbo       bbhmbc.",
    b"cbboomo       oombccc",
    b".cbmboo       obhpccc",
    b".cbhsmo       ombbcc.",
    b"ccmbbbw       mmsbcc.",
    b"ccbbmww       ffwwmmm",
    b".bbwffw       wwwwffw",
    b".bptwwwfftfwwbpmfffw.",
    b".bmbbwspbmmbbcbmmfw..",
    b".ccbbbbbbpbcccbccfw..",
    b".cpcccmbmhbccccc.....",
    b"..ccc..ccbcpcc.......",
    b"..cc...cccccc........",
    b"..........cc.........",
];

// Steel city. Long mill estates, tank farms and repair sheds to the
// south-east. Public halls and a green buffer separate the shift housing.
const MILL_BELT: Belt = [
    b".......ccc...........",
    b".....cccmcc....cc....",
    b"...ccccbpbbcccccc....",
    b".cccbmbbbbbbhbcpcc...",
    b".ccpbbbbmhmbbbccww...",
    b".cbbmsbhpoohbbwwwww..",
    b".cbbbpbbbbbbpbfwfww..",
    b".cpbhmb       fwfwtt.",
    b"ccbbbbo       wfffit.",
    b"cbmhbbo       wwwtit.",
    b"cbpbbhm       ffwittt",
    b"..wwbsm       wfiitt.",
    b".wwffww       wfwiww.",
    b".fffttt       wwtww..",
    b"wwwttffwffwwfftwwww..",
    b".wttiffwwswffftttw...",
    b".wffiifwbbwffifftt...",
    b"..wwffwbpbwwwfff.....",
    b".....wwbbmbb.www.....",
    b"......cbcbb..........",
    b".......ccc...........",
];

// Inland freight exchange. Consolidation yards run along both sides of the
// rail approach. Separate residential quarters sit at either end.
const FREIGHT: Belt = [
    b"......cc......cc.....",
    b"....ccccc...ccpc.....",
    b"..cccpbbbmccbbcc.....",
    b"..ccbhbmmbbbhbbccc...",
    b".cccbmbbsphbbbmbpc...",
    b".cbbpsbooobpbccbbc...",
    b".cbbbhboommmcbbbbb...",
    b".cbbmmb       bhbbcc.",
    b".bbhboo       bmmmbc.",
    b"..wbmom       oomsmw.",
    b".wwfwww       wfwwwfw",
    b"wwwwwff       wwwffww",
    b"wwfttww       wfftttw",
    b"wwffwww       wwwifw.",
    b".wfffwwwwffwwfwffffw.",
    b"..wwwwfftttwfwffwwf..",
    b"...wffwpbwwwwpbmbw...",
    b"....wbbhbbcccmbbbb...",
    b"....ccpbcbcccccpcc...",
    b"....ccc.......ccc....",
    b"..............cc.....",
];

// Street spacing changes from quarter to quarter. Keep all boundaries
// shared by adjacent blocks so the four-way intersections stay open.
const LINKS: [f32; 22] = [
    -10.5, -9.31, -8.42, -7.35, -6.22, -5.25, -4.42, -3.5, -2.43, -1.59, -0.5, 0.5, 1.24, 2.39,
    3.5, 4.25, 5.13, 6.57, 7.37, 8.63, 9.72, 10.5,
];

impl Districts<'_> {
    pub(super) fn suburbs(&self, id: usize) -> Vec<Block> {
        let site = &self.map.buildings[id];
        let belt = match site.settlement {
            Settlement::Exchange => CAPITAL,
            Settlement::Port => FREIGHT,
            Settlement::Steelworks => MILL_BELT,
            _ => return Vec::new(),
        };
        let centre = Vec2::from(site.pos);
        let unit = Vec2::from(site.size) / 7.;
        let mut blocks = Vec::with_capacity(300);
        // A suburb cannot grow through an intercity road or across the
        // halfway line to another town's fields. Trim the intersected
        // frontages into shorter blocks instead of erasing whole streets.
        let clear = |p: Vec2, half: Vec2| {
            if self.map.railway().intersects(p, half, 18.)
                || self.map.water_lane_intersects(p, half)
            {
                return false;
            }
            let margin = half + Vec2::splat(17.);
            if self
                .map
                .roads
                .iter()
                .chain(&self.map.secondary_roads)
                .any(|line| {
                    let [a, b] = line.map(Vec2::from);
                    let n = (b - a).perp();
                    a.min(b).cmple(p + margin).all()
                        && a.max(b).cmpge(p - margin).all()
                        && n.dot(p - a).abs() <= n.abs().dot(margin)
                })
            {
                return false;
            }
            if self.map.buildings.iter().enumerate().any(|(n, other)| {
                if n == id {
                    return false;
                }
                let other_centre = Vec2::from(other.pos);
                if other.settlement.is_city() || other.settlement.is_farm() {
                    let to = other_centre - centre;
                    (p - centre - to * 0.5).dot(to) + margin.dot(to.abs()) > 0.
                } else {
                    // A regional town has no outlying fields or suburbs.
                    // Neighbouring blocks can extend to the town boundary.
                    (p - other_centre)
                        .abs()
                        .cmplt(Vec2::from(other.size) * 0.5 + margin)
                        .all()
                }
            }) {
                return false;
            }
            [Vec2::ONE, Vec2::NEG_ONE, vec2(-1., 1.), vec2(1., -1.)]
                .iter()
                .all(|&d| {
                    let q = (p + half * d).to_array();
                    self.map.shore(q) > 125. && self.map.park_at(q).is_none()
                })
        };
        let push = |blocks: &mut Vec<Block>, kind: u8, p: Vec2, half: Vec2| {
            let edge = [vec2(-1., -1.), vec2(-1., 1.), vec2(1., 1.), vec2(1., -1.)]
                .map(|v| (p + half * v) / self.scale);
            blocks.push(Block {
                kind,
                edge,
                centre: p / self.scale,
                size: half * 2. / self.scale,
            });
        };
        for (j, row) in belt.iter().enumerate() {
            for (i, &kind) in row.iter().enumerate() {
                if matches!(kind, b'.' | b' ') {
                    continue;
                }
                let x = if site.pos[0] < 0. { 20 - i } else { i };
                let start = centre + vec2(LINKS[x], -LINKS[21 - j]) * unit;
                let end = centre + vec2(LINKS[x + 1], -LINKS[20 - j]) * unit;
                let p = (start + end) * 0.5;
                let half = (end - start) * 0.5;
                if clear(p, half) {
                    push(&mut blocks, kind, p, half);
                    continue;
                }
                let quarter = half * 0.5;
                if quarter.min_element() < 46. {
                    continue;
                }
                for dir in [Vec2::ONE, Vec2::NEG_ONE, vec2(-1., 1.), vec2(1., -1.)] {
                    let q = p + dir * quarter;
                    if clear(q, quarter) {
                        push(&mut blocks, kind, q, quarter);
                    }
                }
            }
        }
        blocks
    }
}

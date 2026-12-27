//! Local surface details. Plan coordinates are in playable metres.
//! Lift uses the same art metres as the fields and roads it sits between.
use super::*;
use water::METRES;

mod basin;
mod crown;
mod isle;
mod sound;
mod ward;

struct Inlay<'a> {
    board: &'a Board,
    land: &'a mut Batch,
}

pub(super) fn draw(board: &Board, land: &mut Batch) {
    let mut art = Inlay { board, land };
    match board.id {
        0 => isle::draw(&mut art),
        1 => ward::draw(&mut art),
        2 => basin::draw(&mut art),
        3 => sound::draw(&mut art),
        4 => crown::draw(&mut art),
        _ => (),
    }
}

pub(super) fn heath(board: usize, p: Vec2, colour: u32) -> u32 {
    match board {
        0 => isle::heath(p * METRES, colour),
        1 => ward::heath(p * METRES, colour),
        2 => basin::heath(p * METRES, colour),
        3 => sound::heath(p * METRES, colour),
        4 => crown::heath(p * METRES, colour),
        _ => colour,
    }
}

pub(super) fn ground(board: usize, p: Vec2, shore: f32, height: f32, colour: u32) -> u32 {
    match board {
        2 => basin::mineral(p * METRES, shore * METRES, colour),
        0 | 1 => heath(board, p, colour),
        3 => sound::mineral(p * METRES, shore * METRES, height * METRES, colour),
        4 => crown::mineral(p * METRES, shore * METRES, height * METRES, colour),
        _ => colour,
    }
}

pub(super) fn prepared(board: usize, p: Vec2) -> bool {
    match board {
        0 => isle::prepared(p * METRES),
        1 => ward::prepared(p * METRES),
        2 => basin::prepared(p * METRES),
        3 => sound::prepared(p * METRES),
        4 => crown::prepared(p * METRES),
        _ => false,
    }
}

impl Inlay<'_> {
    fn quad(&mut self, corners: [Vec2; 4], lift: f32, ink: u32) {
        let start = self.land.points.len();
        let board = self.board;
        board.drape_surface(corners.map(|p| p / METRES), lift, |tri| {
            // Shore triangles use a different tessellation. Stop on the dry
            // side of the last uncut cell instead of bridging the shoreline.
            if tri
                .iter()
                .all(|v| v.xz().abs().max_element() <= 50. && board.shore(v.xz()) > 0.08)
            {
                let [a, b, c] = tri;
                self.land.tri(a, b, c, ink);
            }
        });
        self.land.paving(start, board.id);
    }

    fn strip(&mut self, a: Vec2, b: Vec2, width: f32, lift: f32, ink: u32) {
        let side = (b - a).normalize_or_zero().perp() * (width * 0.5);
        self.quad([a - side, a + side, b + side, b - side], lift, ink);
    }

    fn rect(&mut self, centre: Vec2, size: Vec2, lift: f32, ink: u32) {
        let dx = Vec2::X * size.x * 0.5;
        self.strip(centre - dx, centre + dx, size.y, lift, ink);
    }
}

#[test]
fn local_surfaces_follow_land_and_stay_below_the_roads() {
    for id in 0..5 {
        let board = Board::new(id);
        let mut land = Batch::default();
        draw(&board, &mut land);
        assert!(!land.points.is_empty(), "missing surface work on map {id}");
        for &[x, y, z] in &land.points {
            let p = vec2(x, z);
            assert!(
                p.abs().max_element() <= 50.001 && board.shore(p) >= -0.001,
                "map {id} at {p}"
            );
            let lift = (y - board.surface(p)) * board.scale;
            assert!(
                (0.03..0.23).contains(&lift),
                "map {id} at {p} height {lift}"
            );
        }
    }
}

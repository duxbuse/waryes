//! Fixed spatial noise for baking the atlas.
use super::smooth;
use glam::{IVec2, Vec2, ivec2};

pub(super) fn pattern(cell: IVec2) -> u32 {
    let key = (cell.x as u32).wrapping_mul(0x9e37_79b9) ^ (cell.y as u32).wrapping_mul(0x85eb_ca77);
    let n = (key ^ (key >> 16)).wrapping_mul(0x7feb_352d);
    n ^ (n >> 15)
}
pub(super) fn byte(seed: u32, index: u32) -> f32 {
    ((seed >> (index * 8)) & 255) as f32 / 255.
}

pub(super) fn noise(at: Vec2) -> f32 {
    let grid = at.floor();
    let cell = grid.as_ivec2();
    let [x, z] = (at - grid).to_array().map(smooth);
    let row = |j| {
        let left = byte(pattern(cell + ivec2(0, j)), 1);
        let right = byte(pattern(cell + ivec2(1, j)), 1);
        left + x * (right - left)
    };
    (row(0) * (1. - z) + row(1) * z) * 2. - 1.
}

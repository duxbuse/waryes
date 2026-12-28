//! Cinder Airport's runway and taxiways. The navigation graph and the terrain
//! renderer share the surveyed lines and apron limits in playable metres.
use super::{PLAYABLE_SIZE, Point};

pub const BOARD: usize = 1;
pub const RUNWAY: f32 = 2000.;
pub const LENGTH: f32 = 4080.;
pub const WIDTH: f32 = 84.;
pub const TAXIWAY: f32 = 1710.;
pub const TAXI_WIDTH: f32 = 42.;
pub const THRESHOLD: f32 = LENGTH * 0.5;
pub const PERIMETER: f32 = 2200.;
pub const NORTH: f32 = 1200.;
pub const SOUTH: f32 = 2400.;
pub const SERVICE: f32 = 1400.;
pub const DISPERSAL: f32 = 1105.;

/// Signed distance along the most distant axis of the graded field.
pub fn outside([x, z]: Point) -> f32 {
    (x.abs() - PERIMETER).max(NORTH - z).max(z - SOUTH)
}

/// The outer turnoffs meet the perimeter roads on both flanks. Diagonal
/// exits let a convoy peel off toward the hangars before reaching the end.
pub fn taxiways() -> impl Iterator<Item = [Point; 2]> {
    [
        [[-PERIMETER, TAXIWAY], [PERIMETER, TAXIWAY]],
        [[-SERVICE, 1580.], [SERVICE, 1580.]],
        [[0., NORTH], [0., TAXIWAY]],
    ]
    .into_iter()
    .chain([-1., 1.].into_iter().flat_map(|sign| {
        [
            [[sign * THRESHOLD, RUNWAY], [sign * THRESHOLD, TAXIWAY]],
            [[sign * 720., RUNWAY], [sign * 1180., TAXIWAY]],
            [[sign * 350., RUNWAY], [sign * 350., TAXIWAY]],
            [[sign * SERVICE, NORTH], [sign * SERVICE, TAXIWAY]],
            [[sign * DISPERSAL, RUNWAY], [sign * DISPERSAL, SOUTH]],
        ]
    }))
}

/// The three parking areas beyond the taxiway centre lines.
pub const APRONS: [[Point; 2]; 3] = [
    [[-1450., 1260.], [1450., 1620.]],
    [[-1310., 2100.], [-900., 2320.]],
    [[900., 2100.], [1310., 2320.]],
];

pub(super) fn apron([x, z]: Point, size: f32) -> bool {
    let unit = size / PLAYABLE_SIZE as f32;
    APRONS.iter().any(|&[[left, top], [right, bottom]]| {
        (left * unit..=right * unit).contains(&x) && (top * unit..=bottom * unit).contains(&z)
    })
}

pub(super) fn intersects(lo: Point, hi: Point, size: f32) -> bool {
    let unit = size / PLAYABLE_SIZE as f32;
    lo[0] < PERIMETER * unit
        && hi[0] > -PERIMETER * unit
        && lo[1] < SOUTH * unit
        && hi[1] > NORTH * unit
}

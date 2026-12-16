//! Client adapters for the street plans used by both the host and the renderer.
use super::*;
pub(super) use maps::districts::{Block, Plot};

impl Board {
    #[cfg(test)]
    pub(super) fn plan(&self, id: usize) -> maps::districts::Plan {
        self.map.districts(self.id).plan(id)
    }

    pub(in crate::terrain) fn layout(&self, id: usize) -> maps::districts::Layout {
        self.map.districts(self.id).layout(id)
    }

    #[cfg(test)]
    pub(in crate::terrain) fn site_reservations(&self, id: usize) -> (Rect, [Vec2; 8], [Vec2; 2]) {
        let layout = self.layout(id);
        let site = &self.map.buildings[id];
        let mut core = Rect::from_center_size(site.pos.into(), Vec2::ZERO);
        if site.settlement.is_city() {
            // The full-width station and sidings sit below the last row.
            core = Rect::from_center_size(site.pos.into(), site.size.into());
        }
        for block in layout.blocks.into_iter().chain(layout.suburbs) {
            for p in block.edge {
                core.min = core.min.min(p * self.scale);
                core.max = core.max.max(p * self.scale);
            }
        }
        (
            core.inflate(9.),
            layout.avenue.map(|p| p * self.scale),
            layout.cross.map(|p| p * self.scale),
        )
    }
}

#[test]
fn cities_taper_toward_the_outer_suburbs_without_moving_the_railway() {
    for map in 0..maps::COUNT {
        let board = Board::new(map);
        for (id, site) in board.map.buildings.iter().enumerate() {
            if !site.settlement.is_city() {
                continue;
            }
            let layout = board.layout(id);
            let bounds = |row: f32| {
                let mut left = f32::INFINITY;
                let mut right = f32::NEG_INFINITY;
                for point in layout.blocks.iter().flat_map(|b| b.edge) {
                    let p = (point * board.scale - Vec2::from(site.pos)) / Vec2::from(site.size);
                    if (p.y - row).abs() < 0.0001 {
                        left = left.min(p.x);
                        right = right.max(p.x);
                    }
                }
                right - left
            };
            let suburb = bounds(-0.5);
            let core = bounds(-0.5 / 7.);
            let workshops = bounds(2.5 / 7.);
            assert!(
                suburb > 0.3 && suburb < core * 0.83,
                "{} has suburb width {suburb} and core {core}",
                site.name
            );
            assert!(workshops > 0.7 && workshops <= 1.0001);
        }
    }
}

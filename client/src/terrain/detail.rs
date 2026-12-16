//! Only load metre-sized scenery beneath the active camera. Keep nearby
//! tiles while panning. The same grove and district IDs are used at each LOD.
use super::*;
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Tiles {
    loaded: HashMap<IVec2, Vec<Entity>>,
    fine: bool,
}

impl Tiles {
    pub(super) fn update(
        &mut self,
        g: &Game,
        b: &Board,
        changed: bool,
        mut replace: impl FnMut(Vec<Entity>, Geometry) -> Vec<Entity>,
    ) {
        let title = g.room == crate::Room::Home;
        let width = if g.field_open() || title {
            g.metres_per_pixel() * g.field_rect().width()
        } else {
            f32::INFINITY
        };
        let fine = width <= 6_000.;
        let enabled = width <= 20_000.;
        let (mut lo, mut hi) = (IVec2::ONE, IVec2::ZERO);
        if enabled {
            let rect = if title {
                Rect::from_center_size(g.landmark(), Vec2::splat(0.8))
            } else {
                g.visible_world()
            };
            lo = ((rect.min - 0.4) / 2.)
                .floor()
                .as_ivec2()
                .max(IVec2::splat(-25));
            hi = ((rect.max + 0.4) / 2.)
                .floor()
                .as_ivec2()
                .min(IVec2::splat(24));
        }
        let clear = changed || self.fine != fine || !enabled;
        self.fine = fine;
        self.loaded.retain(|&key, ids| {
            if clear || key.cmplt(lo - IVec2::ONE).any() || key.cmpgt(hi + IVec2::ONE).any() {
                replace(std::mem::take(ids), Geometry::default());
                return false;
            }
            true
        });
        for y in lo.y..=hi.y {
            for x in lo.x..=hi.x {
                let tile = ivec2(x, y);
                self.loaded.entry(tile).or_insert_with(|| {
                    let mut geo = Geometry::default();
                    b.trees(&mut geo.land, tile, fine);
                    b.scrub(&mut geo.land, tile, fine);
                    if fine {
                        b.sleepers(&mut geo.land, tile);
                        b.main_detail(&mut geo.land, tile);
                        b.town_details(&mut geo, tile, |i| g.destroyed(i));
                    }
                    replace(Vec::new(), geo)
                });
            }
        }
    }
}

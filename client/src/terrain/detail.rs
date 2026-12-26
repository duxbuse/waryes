//! Only load metre-sized scenery beneath the active camera. Keep nearby
//! tiles while panning. The same grove and district IDs are used at each LOD.
use super::*;
use std::collections::HashMap;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_jump_to_sector_zoom_never_uploads_every_tile_at_once() {
        bevy::tasks::AsyncComputeTaskPool::get_or_init(bevy::tasks::TaskPool::default);
        let mut game = Game::default();
        game.launch(crate::Room::Practice);
        game.zoom = game.zoom_for_width(12_000.);
        let board = Board::new(game.map_id());
        let mut tiles = Tiles::default();
        let start = std::time::Instant::now();
        let mut changed = true;
        while tiles.complete.is_none() {
            let mut uploaded = 0;
            tiles.update(&game, &board, changed, |_, _| {
                uploaded += 1;
                vec![]
            });
            assert!(uploaded <= 8, "uploaded {uploaded} tiles in one update");
            assert!(tiles.pending.len() <= 16);
            changed = false;
            assert!(
                start.elapsed().as_secs() < 5,
                "sector did not finish loading"
            );
            std::thread::yield_now();
        }
        assert!(tiles.loaded.len() > 8 && tiles.pending.is_empty());
        tiles.update(&game, &board, false, |_, _| panic!("rebuilt a static view"));
        game.zoom = game.zoom_for_width(1050.);
        tiles.update(&game, &board, false, |_, _| vec![]);
        assert!(!tiles.pending.is_empty());
        game.zoom = 1.;
        tiles.update(&game, &board, false, |_, _| vec![]);
        assert!(tiles.pending.is_empty() && tiles.loaded.is_empty());
    }
}

#[derive(Clone, Copy, PartialEq)]
struct TileView {
    center: Vec2,
    width: f32,
    field: Rect,
    size: Vec2,
    title: bool,
}

#[derive(Default)]
pub(super) struct Tiles {
    loaded: HashMap<IVec2, (Vec<Entity>, bool)>,
    pending: HashMap<IVec2, Task<Geometry>>,
    complete: Option<TileView>,
    fine: bool,
    close_detail: bool,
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
        // Build individual boughs and full fence rails only at close zoom.
        // Leave room on either side of the switch for small wheel movements.
        let close_detail = width <= if self.close_detail { 560. } else { 440. };
        let enabled = width <= 20_000.;
        let view = TileView {
            center: g.center(),
            width,
            field: g.field_rect(),
            size: g.size,
            title,
        };
        if !changed && self.complete == Some(view) {
            return;
        }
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
        if self.close_detail != close_detail {
            // Keep the current tile drawn until its replacement is ready.
            self.pending.clear();
        }
        self.fine = fine;
        self.close_detail = close_detail;
        self.loaded.retain(|&key, (ids, _)| {
            if clear || key.cmplt(lo - IVec2::ONE).any() || key.cmpgt(hi + IVec2::ONE).any() {
                replace(std::mem::take(ids), Geometry::default());
                return false;
            }
            true
        });
        // Dropping work on a board or quality change also prevents a delayed
        // tile from restoring an intact building after it was destroyed.
        self.pending
            .retain(|&p, _| !clear && p.cmpge(lo).all() && p.cmple(hi).all());
        let mut missing = vec![];
        for y in lo.y..=hi.y {
            for x in lo.x..=hi.x {
                let tile = ivec2(x, y);
                if self
                    .loaded
                    .get(&tile)
                    .is_none_or(|(_, close)| *close != close_detail)
                {
                    missing.push(tile);
                }
            }
        }
        self.complete = missing.is_empty().then_some(view);
        missing.sort_unstable_by_key(|&p| (2 * p - lo - hi).length_squared());
        // Build detail away from the input and drawing thread. Limit pending
        // meshes as well as uploads, with the nearest tiles taking precedence.
        let budget = if fine { 2 } else { 8 };
        let mut uploads = 0;
        for tile in missing {
            if uploads < budget
                && let Some(geo) = self.pending.get_mut(&tile).and_then(check_ready)
            {
                self.pending.remove(&tile);
                let (previous, _) = self.loaded.remove(&tile).unwrap_or_default();
                self.loaded
                    .insert(tile, (replace(previous, geo), close_detail));
                uploads += 1;
            } else if self.pending.len() < 2 * budget {
                self.pending.entry(tile).or_insert_with(|| {
                    let map = b.id;
                    let destroyed = if fine {
                        (0..b.map.site_count())
                            .map(|i| g.destroyed(i))
                            .collect::<Vec<_>>()
                    } else {
                        vec![]
                    };
                    AsyncComputeTaskPool::get().spawn(async move {
                        let mut b = Board::new(map);
                        b.ruins = destroyed;
                        b.close_detail = close_detail;
                        let mut geo = Geometry::default();
                        b.trees(&mut geo.land, tile, fine);
                        b.scrub(&mut geo.land, tile, fine);
                        if fine {
                            b.undergrowth(&mut geo.land, tile);
                            b.sleepers(&mut geo.land, tile);
                            b.meadow_fences(&mut geo.land, tile);
                            b.town_details(&mut geo, tile, |i| b.ruins[i]);
                        }
                        geo
                    })
                });
            }
        }
    }
}

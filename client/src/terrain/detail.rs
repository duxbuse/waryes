//! Only load metre-sized scenery beneath the active camera. Keep nearby
//! tiles while panning. The same grove and district IDs are used at each LOD.
use super::*;
use std::collections::HashMap;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_razed_roof_keeps_the_village_visible_until_each_tile_is_replaced() {
        bevy::tasks::AsyncComputeTaskPool::get_or_init(bevy::tasks::TaskPool::default);
        let mut g = Game::default();
        g.launch(crate::Room::Practice);
        g.size = vec2(1600., 900.);
        g.zoom = g.zoom_for_width(180.);
        g.focus_point([-5000., -4000.]);
        let board = Board::new(g.map_id());
        let mut tiles = Tiles::default();
        let start = std::time::Instant::now();
        while tiles.complete.is_none() {
            tiles.update(&g, &board, false, |_, _| vec![Entity::PLACEHOLDER]);
            assert!(start.elapsed().as_secs() < 5);
            std::thread::yield_now();
        }
        let before = tiles.scenery.loaded.len();
        assert!(before > 0);
        let id = g.state().building_at([-5000., -4000.]).unwrap();
        g.view.state.buildings[id] = 0.;
        tiles.update(&g, &board, true, |_, _| vec![Entity::PLACEHOLDER]);
        assert_eq!(tiles.scenery.loaded.len(), before);
        let mut replaced = 0;
        while tiles.complete.is_none() {
            tiles.update(&g, &board, false, |old, _| {
                assert_eq!(old, [Entity::PLACEHOLDER]);
                replaced += 1;
                vec![Entity::PLACEHOLDER]
            });
            assert_eq!(tiles.scenery.loaded.len(), before);
            assert!(start.elapsed().as_secs() < 5);
            std::thread::yield_now();
        }
        assert_eq!(replaced, before);
    }

    #[test]
    fn exposed_banks_have_stone_on_both_sides_of_the_waterline() {
        let board = Board::new(0);
        let mut mesh = Batch::default();
        // West bank of Upper Weir. Use the same detail path as a streamed tile.
        let tile = ivec2(1, -9);
        board.foreshore(&mut mesh, tile);
        let mut feet = 0;
        let mut tops = 0;
        for [x, y, z] in mesh.points {
            let p = vec2(x, z);
            if board.shore(p) >= 0. {
                continue;
            }
            assert!(board.shore(p) * water::METRES > -22.);
            if y < -7. / board.scale {
                feet += 1;
            } else {
                tops += 1;
            }
        }
        assert!(feet > 100 && tops > 100, "{feet} submerged, {tops} exposed");
    }

    #[test]
    fn opposite_camera_angles_refresh_the_visible_tile_bounds() {
        bevy::tasks::AsyncComputeTaskPool::get_or_init(bevy::tasks::TaskPool::default);
        let mut game = Game::default();
        game.launch(crate::Room::Practice);
        game.yaw = 0.52;
        game.zoom = game.zoom_for_width(7000.);
        game.focus = vec2(-13., -12.);
        let board = Board::new(game.map_id());
        let mut tiles = Tiles::default();
        let initial = game.visible_world();
        let start = std::time::Instant::now();
        while tiles.complete.is_none() {
            tiles.update(&game, &board, false, |_, _| vec![]);
            assert!(start.elapsed().as_secs() < 5);
            std::thread::yield_now();
        }
        // The projected centre, span and viewport match exactly. The
        // terrain under the viewport has changed with the bearing.
        game.yaw = -game.yaw;
        assert_ne!(game.visible_world(), initial);
        tiles.update(&game, &board, false, |_, _| vec![]);
        assert!(!tiles.scenery.pending.is_empty());
    }

    #[test]
    fn crossing_sector_zoom_keeps_visible_tiles_until_replaced() {
        bevy::tasks::AsyncComputeTaskPool::get_or_init(bevy::tasks::TaskPool::default);
        let mut game = Game::default();
        game.launch(crate::Room::Practice);
        let board = Board::new(game.map_id());
        let mut tiles = Tiles::default();
        let start = std::time::Instant::now();
        for width in [5900., 6100., 5900.] {
            game.zoom = game.zoom_for_width(width);
            tiles.update(&game, &board, false, |_, _| {
                panic!("removed visible tile before its replacement at {width} m")
            });
            assert!(!tiles.scenery.pending.is_empty());
            let mut uploaded = false;
            while !uploaded {
                tiles.update(&game, &board, false, |_, _| {
                    uploaded = true;
                    vec![]
                });
                assert!(start.elapsed().as_secs() < 5);
                std::thread::yield_now();
            }
        }
    }

    #[test]
    fn distant_treetops_stream_only_while_they_can_be_seen() {
        bevy::tasks::AsyncComputeTaskPool::get_or_init(bevy::tasks::TaskPool::default);
        let mut game = Game::default();
        game.launch(crate::Room::Practice);
        game.size = vec2(1920., 1080.);
        let board = Board::new(game.map_id());
        let mut tiles = Tiles::default();
        // An adjacent sector and a rebuilt town reuse the same crown
        // meshes. Neither change should clear the whole forest.
        for (width, changed, visible) in [
            (6600., false, true),
            (5900., true, true),
            (12_000., false, false),
        ] {
            game.zoom = game.zoom_for_width(width);
            game.focus_point([-8000., -8000.]);
            let mut refresh = changed;
            let mut crowns = 0;
            let start = std::time::Instant::now();
            loop {
                tiles.update(&game, &board, refresh, |_, geo| {
                    crowns += geo
                        .land
                        .colors
                        .iter()
                        .filter(|c| (10.0..11.0).contains(&c[3]))
                        .count();
                    vec![]
                });
                refresh = false;
                if tiles.complete.is_some() {
                    break;
                }
                assert!(start.elapsed().as_secs() < 5);
                std::thread::yield_now();
            }
            assert_eq!(!tiles.crowns.loaded.is_empty(), visible);
            assert_eq!(
                crowns > 0,
                visible && !changed,
                "{crowns} treetop vertices at {width} m"
            );
        }
    }

    #[test]
    fn a_jump_from_the_street_prefetches_a_full_ring_of_nearby_tiles() {
        bevy::tasks::AsyncComputeTaskPool::get_or_init(bevy::tasks::TaskPool::default);
        let mut game = Game::default();
        game.launch(crate::Room::Practice);
        game.size = vec2(1920., 1080.);
        let board = Board::new(game.map_id());
        let mut tiles = Tiles::default();
        game.zoom = game.zoom_for_width(3450.);
        tiles.update(&game, &board, true, |_, _| vec![]);
        assert!((8..=16).contains(&tiles.scenery.pending.len()));
    }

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
            assert!(tiles.scenery.pending.len() <= 16);
            changed = false;
            assert!(
                start.elapsed().as_secs() < 5,
                "sector did not finish loading"
            );
            std::thread::yield_now();
        }
        assert!(tiles.scenery.loaded.len() > 8 && tiles.scenery.pending.is_empty());
        tiles.update(&game, &board, false, |_, _| panic!("rebuilt a static view"));
        game.zoom = game.zoom_for_width(1050.);
        tiles.update(&game, &board, false, |_, _| vec![]);
        assert!(!tiles.scenery.pending.is_empty());
        game.zoom = 1.;
        tiles.update(&game, &board, false, |_, _| vec![]);
        assert!(tiles.scenery.pending.is_empty() && tiles.scenery.loaded.is_empty());
    }
}

#[derive(Clone, Copy, PartialEq)]
struct TileView {
    center: Vec2,
    yaw: f32,
    width: f32,
    field: Rect,
    size: Vec2,
    title: bool,
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Detail {
    #[default]
    Sector,
    Treetops,
    Canopy,
    Fine,
    Close,
}

impl Detail {
    fn headlands(self) -> bool {
        matches!(self, Self::Close | Self::Fine)
    }
}

#[derive(Default)]
pub(super) struct Tiles {
    complete: Option<TileView>,
    map: Option<usize>,
    scenery: TileCache,
    crowns: TileCache,
}

#[derive(Default)]
struct TileCache {
    loaded: HashMap<IVec2, (Vec<Entity>, Option<Detail>)>,
    pending: HashMap<IVec2, Task<Geometry>>,
    detail: Detail,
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
        // Build individual boughs and full fence rails only at close zoom.
        // Leave room on either side of the switch for small wheel movements.
        let close_limit = if self.scenery.detail == Detail::Close {
            560.
        } else {
            440.
        };
        let detail = if width <= close_limit {
            Detail::Close
        } else if width <= 6_000. {
            // Prefetch individual boughs before they replace the sparse
            // raised crowns near 1 m/px.
            if g.metres_per_pixel() > 2.0 {
                Detail::Canopy
            } else {
                Detail::Fine
            }
        } else {
            Detail::Sector
        };
        let fine = detail != Detail::Sector;
        let enabled = width <= 20_000.;
        let view = TileView {
            center: g.center(),
            yaw: g.yaw,
            width,
            field: g.field_rect(),
            size: g.size,
            title,
        };
        let map_changed = self.map.replace(b.id) != Some(b.id);
        if !changed && !map_changed && self.complete == Some(view) {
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
        // Fetch the raised crowns independently of town and undergrowth
        // detail. A change of scenery level must not cancel their uploads.
        // Group four neighbouring tiles so a quick zoom can fill the view
        // without exceeding the eight uploads per frame used by the sector.
        let treetops = detail != Detail::Close
            && g.metres_per_pixel() < woods::CROWN_LIMIT + 1.2
            && width < woods::CROWN_SPAN + 1_500.;
        let blocks = if treetops {
            [lo, hi].map(|v| v.div_euclid(IVec2::splat(2)))
        } else {
            [IVec2::ONE, IVec2::ZERO]
        };
        let crowns = self.crowns.update(
            blocks,
            Detail::Treetops,
            map_changed || !treetops,
            4,
            &mut replace,
            |block| {
                let map = b.id;
                AsyncComputeTaskPool::get().spawn(async move {
                    let board = Board::new(map);
                    let mut geo = Geometry::default();
                    for offset in [IVec2::ZERO, IVec2::X, IVec2::Y, IVec2::ONE] {
                        board.trees(&mut geo.land, block * 2 + offset, false);
                    }
                    geo
                })
            },
        );
        // Sector views need many more roadside cells than street views.
        // Reuse the canopy's spare slots once its treetops have arrived.
        let budget = if detail == Detail::Close || detail == Detail::Fine && width < 1_500. {
            2
        } else if crowns {
            8
        } else {
            4
        };
        // A lost roof invalidates the fine detail baked into existing tiles.
        // Keep the old meshes on screen until their replacements can be
        // swapped in the same frame. Discard work using the old roof mask.
        if changed && !map_changed {
            self.scenery.pending.clear();
            for (_, quality) in self.scenery.loaded.values_mut() {
                *quality = None;
            }
        }
        let scenery = self.scenery.update(
            [lo, hi],
            detail,
            map_changed || !enabled,
            budget,
            &mut replace,
            |tile| {
                let map = b.id;
                let cuts = b.cuts.clone();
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
                    b.cuts = cuts;
                    b.close_detail = detail == Detail::Close;
                    let mut geo = Geometry::default();
                    if matches!(detail, Detail::Fine | Detail::Close) {
                        b.trees(&mut geo.land, tile, true);
                        b.undergrowth(&mut geo.land, tile);
                        geo.land.stand(0);
                    }
                    b.scrub(&mut geo.land, tile, fine);
                    if fine {
                        b.foreshore(&mut geo.land, tile);
                        b.sleepers(&mut geo.land, tile);
                        b.meadow_fences(&mut geo.land, tile);
                        // Hedge silhouettes and field entrances stay visible
                        // when individual boughs drop to the lighter mesh.
                        if detail.headlands() {
                            b.headlands(&mut geo.land, tile);
                        }
                        b.roadside_details(&mut geo, tile);
                        b.town_details(&mut geo, tile, |i| b.ruins[i]);
                    }
                    geo
                })
            },
        );
        self.complete = (scenery && crowns).then_some(view);
    }
}

impl TileCache {
    fn update(
        &mut self,
        [lo, hi]: [IVec2; 2],
        detail: Detail,
        clear: bool,
        budget: usize,
        replace: &mut impl FnMut(Vec<Entity>, Geometry) -> Vec<Entity>,
        mut build: impl FnMut(IVec2) -> Task<Geometry>,
    ) -> bool {
        if self.detail != detail {
            // Cancel stale work, but keep each visible tile until its replacement arrives.
            self.pending.clear();
        }
        self.detail = detail;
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
                    .is_none_or(|(_, loaded)| *loaded != Some(detail))
                {
                    missing.push(tile);
                }
            }
        }
        if missing.is_empty() {
            return true;
        }
        missing.sort_unstable_by_key(|&p| (2 * p - lo - hi).length_squared());
        // Build detail away from the input and drawing thread. Limit pending
        // meshes as well as uploads, with the nearest tiles taking precedence.
        let mut uploads = 0;
        for tile in missing {
            if uploads < budget
                && let Some(geo) = self.pending.get_mut(&tile).and_then(check_ready)
            {
                self.pending.remove(&tile);
                let (previous, _) = self.loaded.remove(&tile).unwrap_or_default();
                self.loaded
                    .insert(tile, (replace(previous, geo), Some(detail)));
                uploads += 1;
            } else if self.pending.len() < 2 * budget {
                self.pending.entry(tile).or_insert_with(|| build(tile));
            }
        }
        false
    }
}

#[test]
fn an_east_bank_pullback_keeps_the_tree_line_and_tractor_tracks() {
    assert!(Detail::Close.headlands());
    assert!(Detail::Fine.headlands());
    assert!(!Detail::Canopy.headlands());
    assert!(!Detail::Sector.headlands());
}

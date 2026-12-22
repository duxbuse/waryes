//! Ground and strategic rendering share the exact running lines and stop locations.
use super::*;
mod loading;
mod tracks;
pub(crate) use maps::Route;
use maps::{Railway, Stop};

pub(crate) fn railway(map: usize) -> &'static Railway {
    maps::scenery(map).railway()
}

impl Board {
    pub(super) fn freight(&self, geo: &mut Geometry) {
        let rail = railway(self.id);
        for path in rail.paths() {
            self.tracks(geo, path);
        }
        for stop in &rail.stops {
            if !self.map.buildings[stop.id].settlement.is_city() {
                self.tracks(geo, &stop.span());
            }
        }
    }
    pub(super) fn freight_yards(&self, geo: &mut Geometry) {
        for stop in &self.map.railway().stops {
            loading::loading(self, geo, stop);
        }
    }
    pub(super) fn rail_intersects(&self, area: Rect, margin: f32) -> bool {
        self.map
            .railway()
            .intersects(area.center(), area.half_size(), margin)
    }
}
#[test]
fn every_city_has_an_outbound_rail_connection() {
    for map in 0..maps::COUNT {
        let b = Board::new(map);
        for city in b.map.buildings.iter().filter(|s| s.settlement.is_city()) {
            let [x, z] = city.pos;
            let [w, d] = city.size;
            assert!(
                [-1., 1.].into_iter().any(|s| b.rail_intersects(
                    Rect::from_center_size(
                        vec2(x + s * (w * 0.5 + 44.), z + 3. * d / 7.),
                        vec2(5., 44.)
                    ),
                    0.
                )),
                "{} still has a disconnected terminus",
                city.name
            );
        }
    }
}
#[test]
fn freight_lines_are_connected_and_clear_of_towns_and_reserves() {
    let mut issues = std::collections::BTreeSet::new();
    for map in 0..maps::COUNT {
        let b = Board::new(map);
        let railway = railway(map);
        let mut seen = vec![railway.stops[0].id];
        for _ in &railway.stops {
            for Route { from, to, .. } in &railway.routes {
                if seen.contains(from) && !seen.contains(to) {
                    seen.push(*to);
                }
                if seen.contains(to) && !seen.contains(from) {
                    seen.push(*from);
                }
            }
        }
        assert_eq!(seen.len(), railway.stops.len());
        assert!(
            seen.iter()
                .any(|&i| b.map.buildings[i].settlement.is_farm())
        );
        assert!(
            seen.iter()
                .any(|&i| b.map.buildings[i].settlement.is_city())
        );
        for stop in &railway.stops {
            let site = &b.map.buildings[stop.id];
            // The loop's two branches depart 100 m outside a shed, so
            // each station still has exactly one track pair at each end.
            for end in stop.span() {
                assert_eq!(
                    railway
                        .paths()
                        .filter(|path| path[0] == end || path.last() == Some(&end))
                        .count(),
                    1,
                    "missing or duplicate track at {}",
                    site.name
                );
            }
            for p in stop.span() {
                assert!(b.map.shore(p.into()) > 60. && b.map.park_at(p.into()).is_none());
            }
        }
        let mut km = 0.;
        let mut water = 0.;
        let legs = railway
            .routes
            .iter()
            .map(|r| (r.from, r.to, r.goods, &r.path))
            .chain(
                railway
                    .extensions
                    .iter()
                    .map(|e| (e.from, e.from, e.line, &e.path)),
            );
        for (from, to, label, path) in legs {
            let name = format!("{map} {from}-{to} {label}");
            assert!(!label.is_empty());
            for w in path.windows(3) {
                let turn = (w[1] - w[0]).angle_to(w[2] - w[1]).abs();
                if turn > 0.22 {
                    issues.insert(format!(
                        "{name} sharp turn {:.2} at {:?}",
                        turn,
                        w[1] / b.scale
                    ));
                }
            }
            let mut last = None;
            for &[a, z] in path.array_windows::<2>() {
                let n = (a.distance(z) / 20.).ceil() as usize;
                km += a.distance(z) / 1000.;
                for i in 0..n {
                    let p = a.lerp(z, i as f32 / n as f32);
                    if b.map.shore(p.into()) < 0. {
                        water += a.distance(z) / n as f32 / 1000.;
                    }
                    let block = b
                        .map
                        .buildings
                        .iter()
                        .enumerate()
                        .find(|(k, site)| {
                            let margin = if [from, to].contains(k) { -45. } else { 50. };
                            (p - Vec2::from(site.pos))
                                .abs()
                                .cmplt(Vec2::from(site.size) * 0.5 + Vec2::splat(margin))
                                .all()
                        })
                        .map(|(_, x)| x.name)
                        .or_else(|| b.map.park_at(p.into()).map(|s| s.name))
                        .or_else(|| {
                            b.map
                                .reservoirs
                                .iter()
                                .find(|s| s.contains(p.into(), b.scale))
                                .map(|s| s.name)
                        });
                    if let Some(o) = block
                        && last != block
                    {
                        issues.insert(format!("{name} crosses {o} near {:?}", p / b.scale));
                    }
                    last = block;
                }
            }
        }
        println!(
            "{} | {} stops, {} links, {} exits | {km:.1} km of open line | {water:.1} km over open water",
            b.map.name,
            railway.stops.len(),
            railway.routes.len(),
            railway.extensions.len()
        );
    }
    assert!(
        issues.is_empty(),
        "{}",
        issues.into_iter().collect::<Vec<_>>().join("\n")
    );
}

#[test]
fn both_rails_continue_through_station_throats_and_cross_water_on_decks() {
    for id in 0..maps::COUNT {
        let b = Board::new(id);
        let mut g = Geometry::default();
        b.freight(&mut g);
        let mesh = &g.land.points;
        for path in railway(id).paths() {
            let n = path.len();
            for (end, inner) in [(path[0], path[1]), (path[n - 1], path[n - 2])] {
                for z in [-10., 10.] {
                    let p = end + (inner - end).normalize().perp() * z;
                    assert!(
                        mesh.iter()
                            .any(|&v| Vec3::from(v).xz().distance(p / b.scale) * b.scale < 1.),
                        "{} disconnected tracks at {p}",
                        b.map.name
                    );
                }
            }
        }
        if id == 0 {
            let bridge = vec2(-10., -1.7);
            assert!(!b.map.walkable((bridge * b.scale).into()));
            assert!(
                mesh.iter()
                    .any(|&v| Vec3::from(v).xz().distance(bridge) * b.scale < 100.
                        && v[1] * b.scale > 5.)
            );
        }
    }
}

#[test]
fn all_rail_corridors_continue_past_the_map_edge() {
    for index in 0..maps::COUNT {
        let b = Board::new(index);
        let mut geo = Geometry::default();
        b.freight(&mut geo);
        let edges = [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y]
            .iter()
            .filter(|&&axis| {
                geo.land
                    .points
                    .iter()
                    .any(|&p| Vec3::from(p).xz().dot(axis) > 50.)
            })
            .count();
        assert!(
            edges >= 2,
            "{} has only {edges} through connections",
            b.map.name
        );
        let rail = railway(index);
        for exit in &rail.extensions {
            let edge = *exit.path.last().unwrap();
            assert!(edge.abs().max_element() > b.map.size * 0.5);
            assert!(
                b.map.shore(edge.into()) > 80.,
                "{} {} exits into sea",
                b.map.name,
                exit.line
            );
            let start = exit.path[0];
            let stop = rail.stops.iter().find(|s| s.id == exit.from).unwrap();
            assert!(
                stop.span().contains(&start)
                    || rail
                        .routes
                        .iter()
                        .any(|r| r.path.array_windows::<2>().any(|&[a, z]| {
                            let v = z - a;
                            let p = a + v * (v.dot(start - a) / v.length_squared()).clamp(0., 1.);
                            p.distance(start) < 1.
                        })),
                "{} branch misses the running line",
                exit.line
            );
        }
        for s in &rail.stops {
            assert_eq!(
                s.linked, [true; 2],
                "{} ends at {}",
                b.map.name, b.map.buildings[s.id].name
            );
        }
    }
}

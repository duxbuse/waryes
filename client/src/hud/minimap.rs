//! The terrain, roads and town footprints are static for a whole match.
//! Bake them once per board and keep units, flags and the view rectangle live.
use super::*;
use bevy::{
    asset::RenderAssetUsages,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

const SIDE: usize = 416;
const LAKE: u32 = 0x51acce;
const RAIL: u32 = 0xe19872;
const WATER: u32 = 0x315777;
const HIGHWAY: u32 = 0x899795;
const LOCAL: u32 = 0x7b7166;
const VILLAGE: u32 = 0x96bd92;
const CITY: u32 = 0xf0c674;
const TOWN: u32 = 0xb09c7c;

fn rgb(paint: u32) -> [u8; 4] {
    let [_, r, g, b] = paint.to_be_bytes();
    [r, g, b, 255]
}

pub(super) fn image(id: usize) -> Image {
    let map = maps::get(id);
    let size = SIDE as f32;
    let scale = size / map.size;
    let project = |p| Vec2::from(p) * scale + Vec2::splat(size * 0.5);
    let mut pixels = vec![[0; 4]; SIDE * SIDE];
    for (i, px) in pixels.iter_mut().enumerate() {
        let p = vec2((i % SIDE) as f32, (i / SIDE) as f32);
        let site = (p + Vec2::splat(0.5 - size * 0.5)) / scale;
        let p = site.to_array();
        *px = rgb(if !map.ground(p) {
            if map
                .reservoirs
                .iter()
                .any(|r| r.contains(p, map.size / 100.))
            {
                LAKE
            } else {
                WATER
            }
        } else if let Some(park) = map.park_at(p) {
            if park.is_national() {
                0x467c62
            } else {
                0x325f4c
            }
        } else {
            NAVY
        });
    }
    let mut plot = |center: Vec2, half: Vec2, paint| {
        let [lo, hi] = [center - half, center + half]
            .map(|v| v.round().clamp(Vec2::ZERO, Vec2::splat(size)).as_uvec2());
        for row in lo.y..hi.y {
            let k = row as usize * SIDE;
            pixels[k + lo.x as usize..k + hi.x as usize].fill(rgb(paint));
        }
    };
    let towns = map.buildings.iter().map(|b| {
        let (radius, paint) = if b.settlement.is_farm() {
            (2., VILLAGE)
        } else if b.settlement.is_city() {
            (6., CITY)
        } else {
            (3.75, TOWN)
        };
        (project(b.pos), radius, paint)
    });
    // The dark town outline must sit under the roads or it cuts every approach.
    for (center, radius, _) in towns.clone() {
        plot(center, Vec2::splat(radius + 1.), NAVY);
    }
    let mut stroke = |[a, b]: [Vec2; 2], radius, ink| {
        let steps = (b - a).abs().max_element().ceil().max(1.) as usize;
        for i in 0..=steps {
            plot(a.lerp(b, i as f32 / steps as f32), Vec2::splat(radius), ink);
        }
    };
    crate::terrain::chart_streets(map, |street| {
        stroke(
            street.map(|p| (p / 100. + Vec2::splat(0.5)) * size),
            1.,
            LOCAL,
        );
    });
    for (roads, radius, ink) in [
        (&map.secondary_roads, 1., LOCAL),
        (&map.roads, 1.65, HIGHWAY),
    ] {
        for &line in roads {
            stroke(line.map(project), radius, ink);
        }
    }
    if id == maps::airfield::BOARD {
        use maps::airfield::*;
        for lane in taxiways() {
            stroke(lane.map(project), 0.8, LOCAL);
        }
        stroke(
            [-THRESHOLD, THRESHOLD].map(|x| project([x, RUNWAY])),
            1.6,
            HIGHWAY,
        );
    }
    let railway = map.railway();
    let links = railway
        .paths()
        .flat_map(|p| p.array_windows::<2>().copied());
    for segment in links.chain(railway.stops.iter().map(|s| s.span())) {
        let [a, b] = segment.map(|p| project(p.into()));
        let count = a.distance(b).ceil().max(1.) as usize;
        for i in 0..=count {
            plot(a.lerp(b, i as f32 / count as f32), Vec2::splat(1.4), RAIL);
        }
    }
    for (center, radius, paint) in towns {
        plot(center, Vec2::splat(radius), paint);
    }
    Image::new(
        Extent3d {
            width: SIDE as u32,
            height: SIDE as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels.into_flattened(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runway_and_taxiway_are_separate_on_the_minimap() {
        use maps::airfield::*;
        let data = image(BOARD).data.unwrap();
        let project =
            |coord: f32| ((coord / maps::PLAYABLE_SIZE as f32 + 0.5) * SIDE as f32) as usize;
        let pixel = |x, z| data.as_chunks::<4>().0[project(z) * SIDE + project(x)];
        for x in [-1600., 1600.] {
            assert_eq!(pixel(x, RUNWAY), rgb(HIGHWAY));
            assert_eq!(pixel(x, TAXIWAY), rgb(LOCAL));
            assert_eq!(pixel(x, (TAXIWAY + RUNWAY) * 0.5), rgb(NAVY));
        }
    }

    #[test]
    fn roads_reach_the_town_markers_without_a_gap() {
        let route = [LOCAL, HIGHWAY, RAIL, VILLAGE, TOWN, CITY].map(rgb);
        for id in 0..maps::COUNT {
            let map = maps::get(id);
            let data = image(id).data.unwrap();
            let pixels = data.as_chunks::<4>().0;
            let project = |p: Vec2| (p / 100. + Vec2::splat(0.5)) * SIDE as f32;
            for (town, plan) in map.buildings.iter().zip(&map.town_streets) {
                let junction = project(plan.avenue[3]);
                let gates = town
                    .portals()
                    .into_iter()
                    .filter(|p| map.secondary_roads.iter().any(|road| road.contains(p)))
                    .map(|p| Vec2::from(p) * (100. / map.size));
                for gate in gates.chain(plan.extensions.iter().map(|line| line[1])) {
                    let start = project(gate);
                    let steps = (start.distance(junction) * 2.).ceil() as usize;
                    for i in 0..=steps {
                        let p = start.lerp(junction, i as f32 / steps as f32).as_uvec2();
                        assert!(
                            route.contains(&pixels[p.y as usize * SIDE + p.x as usize]),
                            "{} gap at {p} approaching {} from {gate:?}",
                            map.name,
                            town.name
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn the_water_junction_south_of_stave_dam_is_unmarked() {
        let map = maps::scenery(1);
        let lake = map
            .reservoirs
            .iter()
            .find(|r| r.name == "Stave Dam")
            .unwrap();
        let outlet = Vec2::from(lake.dam(map.size / 100.)) + vec2(28., 206.);
        let pixel = ((outlet / map.size + Vec2::splat(0.5)) * SIDE as f32).as_uvec2();
        let offset = (pixel.y as usize * SIDE + pixel.x as usize) * 4;
        assert_eq!(&image(1).data.unwrap()[offset..offset + 4], rgb(NAVY));
    }

    #[test]
    fn minimap_colours_the_fjord_and_keeps_the_crossing_clear() {
        let tex = image(3);
        let data = tex.data.unwrap();
        let at = |p: Vec2| {
            let q = ((p / maps::get(3).size + Vec2::splat(0.5)) * SIDE as f32).as_uvec2();
            let offset = 4 * (q.x as usize + q.y as usize * SIDE);
            &data[offset..offset + 4]
        };
        let map = maps::get(3);
        let scale = map.size / 100.;
        for park in map.parks {
            assert_ne!(at(park.centre(scale).into()), rgb(NAVY));
        }
        for r in map.reservoirs {
            assert_ne!(at(r.centre(scale).into()), rgb(WATER));
        }
        assert_eq!(at(vec2(0., 7. * scale)), rgb(WATER));
        assert_eq!(at(vec2(0., -4. * scale)), rgb(HIGHWAY));
        for b in &maps::get(3).buildings {
            let kind = b.settlement;
            let ink = if kind.is_city() {
                CITY
            } else if kind.is_farm() {
                VILLAGE
            } else {
                TOWN
            };
            assert_eq!(at(b.pos.into()), rgb(ink));
        }
        assert!(
            data.as_chunks::<4>()
                .0
                .iter()
                .filter(|p| **p == rgb(LOCAL))
                .count()
                > 500
        );
    }
}

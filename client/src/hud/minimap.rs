//! The terrain, roads and town footprints are static for a whole match.
//! Bake them once per board and keep units, flags and the view rectangle live.
use super::*;
use bevy::{
    asset::RenderAssetUsages,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

const SIDE: usize = 416;
const LAKE: u32 = 0x51acce;
const MAIN: u32 = 0x528e9c;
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
    // Water services form a fine dashed layer beneath the transport map.
    for main in crate::terrain::water_mains(id) {
        for &span in main.path.array_windows::<2>() {
            let [a, b] = span.map(|p| project((p * map.size / maps::scenery(id).size).into()));
            let count = a.distance(b).ceil().max(1.) as usize;
            for i in 0..count {
                if i % 5 < 3 {
                    plot(a.lerp(b, i as f32 / count as f32), Vec2::splat(0.64), MAIN);
                }
            }
        }
    }
    for (roads, radius, ink) in [
        (&map.secondary_roads, 1., LOCAL),
        (&map.roads, 1.65, HIGHWAY),
    ] {
        for &line in roads {
            let [a, b] = line.map(project);
            let steps = (b - a).abs().max_element().ceil().max(1.) as usize;
            for i in 0..=steps {
                plot(a.lerp(b, i as f32 / steps as f32), Vec2::splat(radius), ink);
            }
        }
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
    for b in &map.buildings {
        let (radius, paint) = if b.settlement.is_farm() {
            (2., VILLAGE)
        } else if b.settlement.is_city() {
            (6., CITY)
        } else {
            (3.75, TOWN)
        };
        plot(project(b.pos), Vec2::splat(radius + 1.), NAVY);
        plot(project(b.pos), Vec2::splat(radius), paint);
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

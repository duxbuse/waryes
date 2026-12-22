//! Metre coordinates relative to the road crossing. Keep the track beds
//! and the gap under the overhead walk open to ground movement.
use super::*;

pub fn west_sheds(west: f32) -> impl Iterator<Item = (f32, f32, f32)> {
    [-76., -45., 76.].into_iter().flat_map(move |z| {
        let end = if z > 0. { -430. } else { -484. };
        let width = (end - west - 65.) / 3.;
        (0..3).map(move |i| (west + 30. + (i as f32 + 0.5) * width, z, width))
    })
}

pub fn loading_bays(east: f32) -> impl Iterator<Item = (usize, f32)> {
    (0..((east - 385.) / 120.) as usize).map(|i| (i, 350. + i as f32 * 120.))
}

pub fn hall_half_width(kind: Settlement) -> f32 {
    if kind == Settlement::Exchange {
        140.
    } else {
        75.
    }
}

impl Building {
    pub(super) fn station(&self, mut emit: impl FnMut(Point, Point, f32)) {
        let [w, d] = self.size;
        let crossing = Vec2::from(self.pos) + vec2(-w / 14., d * 3. / 7.);
        let at = |x, y| (crossing + vec2(x, y)).to_array();
        let half = hall_half_width(self.settlement);
        // The central pavilion and both wings are parts of one hall.
        // Give it one door and one damage record at its centre.
        emit(at(-235., -50.), [half * 2. + 10., 41.], 27.);
        for x in [-3. * w / 7. + 76., 4. * w / 7. - 76.] {
            for z in [-16., 4.] {
                emit(at(x, z), [108., 19.], 12.);
            }
        }
        for (x, z, width) in west_sheds(-3. * w / 7. + 22.) {
            emit(at(x, z), [width - 12., 24.], 14.);
        }
        for (i, x) in loading_bays(4. * w / 7. - 22.) {
            if self.settlement == Settlement::Steelworks && i % 2 == 0 {
                for j in -2..=2 {
                    emit(at(x + j as f32 * 20., -87.), [16.; 2], 32.);
                }
            } else {
                emit(at(x, -87.), [104., 24.], 17.);
            }
        }
    }
}

#[test]
fn freight_buildings_fit_in_the_reserved_row() {
    for index in 0..crate::maps::COUNT {
        let map = crate::maps::scenery(index);
        for site in map.buildings.iter().filter(|s| s.settlement.is_city()) {
            let [width, depth] = site.size;
            site.station(|[x, y], [w, d], _| {
                let [cx, cy] = site.pos;
                assert!((x - cx).abs() + w / 2. <= width / 2., "{}", site.name);
                assert!(
                    y - cy - d / 2. >= depth * 2.5 / 7. && y - cy + d / 2. <= depth / 2.,
                    "{} freight building extends beyond the yard",
                    site.name
                );
            });
        }
    }
}

//! The model datum is the highest corner of each footprint. On steep
//! streets a building can expose several extra storeys on the downhill
//! side. Step the window bays to grade, with an entrance on the front path.
use super::*;

impl Board {
    pub(super) fn walkouts(&self, geo: &mut Geometry, plot: Plot, grade: f32) {
        let u = self.scale.recip();
        let half = plot.footprint * 0.5;
        let trim = rooflines::StreetPaint::for_plot(self, plot).trim;
        let headers = [0x87766a, 0xb8a889, 0x938680, 0x9aabae, 0xc2986c][self.id];
        let domestic = matches!(plot.kind, b'b' | b'k' | b'c');
        let up = Vec3::Y * u;
        for face in [Vec2::Y, Vec2::X, Vec2::NEG_Y, Vec2::NEG_X] {
            let along = -face.perp();
            let forward = point(face, 0.) * u;
            let span = (along * half).length() * self.scale;
            let bays = ((span / 8.).floor() as usize) * 2 + 1;
            let dx = span / bays as f32;
            let mid = plot.centre + face * half;
            let across = point(along, 0.) * u;
            for bay in 0..bays {
                let p = mid + along * u * (dx * (2 * bay + 1) as f32 - span);
                let curb = self.surface(p);
                let level = point(p, grade);
                let rise = (grade - curb) * self.scale;
                let door = domestic && face == Vec2::Y && bay == bays / 2;
                let floors = ((rise - 1.) / 4.6).floor().clamp(0., 15.) as usize;
                if door && (rise >= 5. || plot.kind != b'c') {
                    let step = point(p, curb + u) + forward * 0.24;
                    let width = dx.min(2.5);
                    let a = step - across * width;
                    let b = step + across * width;
                    geo.land.quad(a, b, b + up * 3.6, a + up * 3.6, 0x2a3541);
                    let canopy = (width + 1.).min(dx);
                    let [l, r] = [-canopy, canopy].map(|x| step + across * x + up * 3.8);
                    let tilt = forward * 2.6 - up * 0.5;
                    geo.land.quad(l, l + tilt, r + tilt, r, trim);
                    geo.land.quad(
                        l + tilt - up * 0.5,
                        r + tilt - up * 0.5,
                        r + tilt,
                        l + tilt,
                        headers,
                    );
                }
                // Omit the lowest bay where its sill would cross the
                // small canopy. Adjacent bays may begin one floor higher.
                for j in 0..floors.saturating_sub(usize::from(door)) {
                    let key = plot.variant + bay * 3 + j;
                    let sill = level + forward * 0.18 - up * (j as f32 * 4.6 + 3.3);
                    let [a, b] = [-1., 1.].map(|s| sill + across * (dx * 0.74 * s));
                    let glass = [0x263345, 0x344756, 0x485c67][key % 3];
                    geo.land
                        .gradient(a, b, b + up * 2.45, a + up * 2.45, 0x25303a, glass);
                    if key.is_multiple_of(9) {
                        let light = sill + forward * 0.075;
                        geo.fire.quad(
                            light - across,
                            light + across,
                            light + across + up * 1.6,
                            light - across + up * 1.6,
                            LIGHT,
                        );
                    }
                    if j.is_multiple_of(2) && domestic {
                        let lip = forward * 1.1;
                        geo.land.quad(a, a + lip, b + lip, b, headers);
                        geo.land.quad(
                            a + lip - up * 0.5,
                            b + lip - up * 0.5,
                            b + lip,
                            a + lip,
                            trim,
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn airport_hillside_apartments_have_walkouts_down_to_the_front_path() {
    let b = Board::new(1);
    let u = b.scale.recip();
    let plot = Plot {
        centre: vec2(555.15, 381.56) / 200.,
        footprint: vec2(45., 65.) * u,
        height: 50. * u,
        kind: b'b',
        variant: 18759,
    };
    let mut g = Geometry::default();
    b.structure(&mut g, plot, false, false);
    b.structure(&mut g, plot, false, true);
    let door = plot.centre + Vec2::Y * plot.footprint.y * 0.5;
    let mut lamp_heights = g.fire.points.iter().filter_map(|&[x, y, z]| {
        let d = vec2(x, z) - door;
        (d.x.abs() < 2. * u && d.y > 0.).then_some((y - b.surface(door)) / u)
    });
    assert!(lamp_heights.any(|h| (2.5..4.5).contains(&h)));
    let mut rubble = Geometry::default();
    b.structure(&mut rubble, plot, true, true);
    assert!(rubble.fire.points.is_empty() && rubble.land.points.is_empty());
}

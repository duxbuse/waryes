//! The strategic chart and the ground-level tracks use the same centreline.
//! Only sleeper geometry is streamed, and only in near-camera tiles.
use super::*;

const RUST: u32 = 0x925343;
const GIRDER: u32 = 0x524450;
const DECK: u32 = 0x5d5960;

// A common bisector for adjoining strips keeps curved rails continuous.
fn strips(path: &[Vec2], mut visit: impl FnMut(Vec2, Vec2, Vec2, Vec2)) {
    let tangent = |i: usize| (path[i + 1] - path[i]).normalize().perp();
    let mut left = tangent(0);
    for (i, &[a, b]) in path.array_windows::<2>().enumerate() {
        let normal = tangent(i);
        let right = if i + 2 == path.len() {
            normal
        } else {
            let bisector = normal + tangent(i + 1);
            bisector / normal.dot(bisector)
        };
        visit(a, b, left, right);
        left = right;
    }
}

impl Board {
    pub(super) fn tracks(&self, geo: &mut Geometry, path: &[Vec2]) {
        let u = 1. / self.scale;
        strips(path, |a, b, across_start, across_end| {
            let mut band = |offset: f32, width: f32, y, colour| {
                let (lo, hi) = (offset - width * 0.5, offset + width * 0.5);
                self.drape(
                    &mut geo.land,
                    [
                        (a + across_start * lo) * u,
                        (a + across_start * hi) * u,
                        (b + across_end * hi) * u,
                        (b + across_end * lo) * u,
                    ],
                    y,
                    colour,
                );
            };
            band(0., 32., 0.28, DECK);
            for track in [-10., 10.] {
                band(track, 5.6, 0.45, 0x2e2c34);
                for rail in [-0.72, 0.72] {
                    band(track + rail, 0.22, 0.76, 0xbcae97);
                }
            }
            // Retaining girders and stone supports stay above open water.
            // Nothing here is entered in the navigation graph as a road.
            let spans = (a.distance(b) / 84.).ceil() as usize;
            for i in 0..spans {
                let [l, r] = [i, i + 1].map(|k| a.lerp(b, k as f32 / spans as f32) * u);
                let p = l.midpoint(r);
                if self.shore(p) < 0. && self.distance_to_road(p) > maps::ROAD_RADIUS {
                    self.rail_span(geo, l, r);
                }
            }
        });
    }

    fn rail_span(&self, geo: &mut Geometry, a: Vec2, b: Vec2) {
        let u = 1. / self.scale;
        let n = (b - a).normalize().perp() * u;
        let h = Vec3::Y * u;
        let up = |p: Vec2, y: f32| point(p, self.surface(p)) + h * y;
        for side in [-1., 1.] {
            let l = a + n * side * 15.;
            let r = b + n * side * 15.;
            let mid = l.midpoint(r);
            geo.land
                .taper(up(l, -8.), 3. * u, 2.1 * u, 8. * u, 8, 0x514a4a);
            let width = point(n, 0.);
            let mut beam = |x: Vec3, y: Vec3, w: f32, ink| {
                let half = width * w * 0.5;
                let down = h * w;
                geo.land.quad(x - half, x + half, y + half, y - half, ink);
                geo.land
                    .quad(x - half - down, x - half, y - half, y - half - down, ink);
                geo.land
                    .quad(y + half - down, y + half, x + half, x + half - down, ink);
            };
            let (width, paint) = if self.id == 1 {
                (2.1, 0xc7865e)
            } else {
                (1.25, RUST)
            };
            beam(up(l, 0.4), up(r, 0.4), 3.4, GIRDER);
            beam(up(l, 9.), up(r, 9.), width, paint);
            for j in 0..6 {
                let [p, q] = [j, j + 1].map(|k| l.lerp(r, k as f32 / 6.));
                let (bottom, top) = if j % 2 == 0 { (0., 9.) } else { (9., 0.) };
                beam(up(p, bottom), up(q, top), 0.93, RUST);
            }
            for p in [l, mid] {
                beam(up(p, 0.), up(p, 9.), 1.6, GIRDER);
                geo.fire
                    .block(up(p, 9.4), vec3(0.65, 0.8, 0.65) * u, 0xf77e45);
            }
        }
    }

    pub(in crate::terrain) fn rail_chart(&self, geo: &mut Geometry, pixel: f32) {
        let rail = railway(self.id);
        let mut chart = |path: &[Vec2]| {
            let width = (pixel * 2.15).clamp(27., 440.);
            let u = 1. / self.scale;
            strips(path, |a, b, l, r| {
                let mut stripe = |width: f32, lift, paint| {
                    let offset = width * 0.5;
                    self.drape(
                        &mut geo.land,
                        [
                            (a - l * offset) * u,
                            (a + l * offset) * u,
                            (b + r * offset) * u,
                            (b - r * offset) * u,
                        ],
                        lift,
                        paint,
                    );
                };
                stripe(width + pixel, 2.3, 0x31282f);
                stripe(width, 2.55, 0xf19b64);
            });
            // Dark cross ties keep the freight line distinct from a highway.
            let mut next = pixel * 2.;
            for &[a, b] in path.array_windows::<2>() {
                let length = a.distance(b);
                let dir = (b - a) / length;
                let along = dir * pixel * 0.56;
                let cross = dir.perp() * width * 0.66;
                while next < length {
                    let p = a + dir * next;
                    self.drape(
                        &mut geo.land,
                        [
                            (p - along - cross) * u,
                            (p - along + cross) * u,
                            (p + along + cross) * u,
                            (p + along - cross) * u,
                        ],
                        2.85,
                        0x422f30,
                    );
                    next += pixel * 6.5;
                }
                next -= length;
            }
        };
        for path in rail.paths() {
            chart(path);
        }
        for s in &rail.stops {
            chart(&s.span());
        }
    }

    pub(in crate::terrain) fn sleepers(&self, mesh: &mut Batch, tile: IVec2) {
        let u = self.scale.recip();
        let low = tile.as_vec2() * (self.scale * 2.);
        let high = low + Vec2::splat(self.scale * 2.);
        let draw = |mesh: &mut Batch, path: &[Vec2]| {
            for &[a, b] in path.array_windows::<2>() {
                if a.max(b).cmplt(low).any() || a.min(b).cmpgt(high).any() {
                    continue;
                }
                let dir = (b - a).normalize();
                let across = dir.perp();
                let count = (a.distance(b) / 1.6).ceil() as usize;
                for i in 0..count {
                    let p = a + dir * (i as f32 * 1.6);
                    if p.cmplt(low).any() || p.cmpge(high).any() {
                        continue;
                    }
                    for sign in [-1., 1.] {
                        let mid = p + across * 10. * sign;
                        let l = dir * 0.14;
                        let n = across * 1.46;
                        let [v, w, x, y] = [mid - l - n, mid - l + n, mid + l + n, mid + l - n]
                            .map(|v| point(v * u, self.surface(v * u) + 0.62 * u));
                        mesh.quad(v, w, x, y, 0x856d5b);
                    }
                }
            }
        };
        let rail = railway(self.id);
        for path in rail.paths() {
            draw(mesh, path);
        }
        for s in &rail.stops {
            if !self.map.buildings[s.id].settlement.is_city() {
                draw(mesh, &s.span());
            }
        }
    }
}

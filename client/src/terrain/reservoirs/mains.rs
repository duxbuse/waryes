//! Exposed fittings at the pumping station and the town end of the buried supply.
use super::*;

const BLUE: u32 = 0x4e9eb0;
const RIM: u32 = 0xb1d0c8;

fn pipe(land: &mut Batch, a: Vec3, b: Vec3, radius: f32, colour: u32) {
    let axis = (b - a).normalize();
    let side = axis.cross(Vec3::Y).normalize();
    let up = side.cross(axis);
    let mut prev = side * radius;
    for i in 1..=8 {
        let (s, c) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
        let next = (side * c + up * s) * radius;
        land.quad(a + prev, b + prev, b + next, a + next, colour);
        prev = next;
    }
}

impl Board {
    pub(super) fn discharge(&self, land: &mut Batch, lake: &maps::Reservoir, height: f32) {
        let u = self.scale.recip();
        let dam = Vec2::from(lake.dam(self.scale));
        let dir = (dam.y - lake.centre(self.scale)[1]).signum();
        let pad = |x, z, h| point((dam + vec2(x, dir * z)) * u, (height + h) * u);
        let junction = (dam + vec2(28., 206. * dir)) * u;
        let base = point(junction, self.surface(junction));
        for x in [28., 39.] {
            let at = |z| pad(x, z, 5.3);
            pipe(land, at(121.), at(154.), 2.6 * u, BLUE);
            for z in [126., 142., 151.] {
                pipe(land, at(z - 0.65), at(z + 0.65), 3. * u, BRASS);
            }
            land.taper(at(134.), 2.8 * u, 1.8 * u, 5. * u, 8, METAL);
            land.taper(
                at(134.) + Vec3::Y * 5. * u,
                3. * u,
                3. * u,
                0.9 * u,
                10,
                BRASS,
            );
            let end = base + vec3(x - 28., 1.8, 0.) * u;
            pipe(land, at(154.), end, 2.6 * u, BLUE);
            let mid = at(154.).midpoint(end);
            let tangent = (end - at(154.)).normalize() * u;
            pipe(land, mid - tangent, mid + tangent, 3. * u, RIM);
        }
        if self.draw_ruin(land, junction + vec2(5.5, 0.) * u) {
            return;
        }
        land.block(base + vec3(5.5, 1., 0.) * u, vec3(23., 7., 11.) * u, METAL);
        land.block(base + vec3(5.5, 4.8, 0.) * u, vec3(24., 1., 12.) * u, BLUE);
        for x in [0., 11.] {
            land.taper(
                base + vec3(x, 5., 0.) * u,
                3. * u,
                2.5 * u,
                1.8 * u,
                10,
                BRASS,
            );
        }
    }

    pub(super) fn street_meters(&self, land: &mut Batch) {
        let u = self.scale.recip();
        for (town, building) in self.map.buildings.iter().enumerate() {
            let lake = self.map.supply(town);
            let dam = Vec2::from(lake.dam(self.scale));
            let dir = (dam.y - lake.centre(self.scale)[1]).signum();
            let outlet = dam + vec2(28., 206. * dir);
            let p = building
                .portals()
                .map(Vec2::from)
                .into_iter()
                .min_by(|a, b| {
                    a.distance_squared(outlet)
                        .total_cmp(&b.distance_squared(outlet))
                })
                .unwrap()
                * u;
            let cap = point(p, self.surface(p));
            // A flush inspection cover, small enough to leave the lane legible.
            land.taper(cap, 1.2 * u, 1.2 * u, 0.62 * u, 12, BRASS);
            land.taper(cap + Vec3::Y * 0.62 * u, u, u, 0.04 * u, 12, METAL);
        }
    }
}

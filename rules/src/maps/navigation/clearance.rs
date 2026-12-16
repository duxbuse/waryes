//! The ground is the union of dry terrain and roads (including bridges).
//! A shortcut must stay inside that union for its entire length. Sampling at
//! regular intervals can skip the sliver of water beside a bridge abutment.
use super::*;

/// Signed clearance along the part of a line inside one bilinear terrain cell.
/// Positive values are passable. Substitution of x(t), z(t) gives a quadratic.
#[derive(Clone, Copy)]
struct Clearance {
    a: f64,
    b: f64,
    c: f64,
}

impl Clearance {
    fn along([nw, ne, sw, se]: [f64; 4], [x, z]: [f64; 2], [dx, dz]: [f64; 2]) -> Self {
        let east = ne - nw;
        let south = sw - nw;
        let cross = nw + se - ne - sw;
        Self {
            a: cross * dx * dz,
            b: east * dx + south * dz + cross * (x * dz + z * dx),
            c: nw + x * east + z * south + cross * x * z,
        }
    }
    fn at(self, t: f64) -> f64 {
        (self.a * t + self.b) * t + self.c
    }

    /// The minimum of max(land, road) occurs at a cell endpoint, an
    /// extremum of either curve, or an intersection of the two curves.
    fn covered(self, road: Self) -> bool {
        let open = |t: f64| !(0.0..=1.0).contains(&t) || self.at(t).max(road.at(t)) >= -1e-7;
        if !open(0.) || !open(1.) {
            return false;
        }
        for line in [self, road] {
            if line.a > 0. && !open(-line.b / (2. * line.a)) {
                return false;
            }
        }
        let a = self.a - road.a;
        let b = self.b - road.b;
        let c = self.c - road.c;
        if a == 0. {
            return b == 0. || open(-c / b);
        }
        let discriminant = b * b - 4. * a * c;
        if discriminant < 0. {
            return true;
        }
        // Use the larger numerator to avoid cancellation near a grid edge.
        let q = -0.5 * (b + discriminant.sqrt().copysign(b));
        open(q / a) && (q == 0. || open(c / q))
    }
}

/// Parameter of the next vertical or horizontal cell boundary.
fn cuts(origin: f64, delta: f64) -> (f64, f64) {
    if delta == 0. {
        return (f64::INFINITY, f64::INFINITY);
    }
    let line = if delta > 0. {
        origin.floor() + 1.
    } else {
        origin.ceil() - 1.
    };
    ((line - origin) / delta, delta.abs().recip())
}

impl Map {
    pub(crate) fn ground_segment(&self, from: Point, to: Point) -> bool {
        if !self.ground(from) || !self.ground(to) {
            return false;
        }
        if self.shore(from) > self.size * 0.02 && length(from, to) < self.size * 0.005 {
            return true;
        }
        let grid = |p: Point| {
            p.map(|x| f64::from(x) * ((SIDE - 1) as f64 / self.size as f64) + MID as f64)
        };
        let [x, z] = grid(from);
        let [u, v] = grid(to);
        let (dx, dz) = (u - x, v - z);
        let (mut tx, sx) = cuts(x, dx);
        let (mut tz, sz) = cuts(z, dz);
        let mut t = 0.;
        let radius = f64::from(self.size / 100. * ROAD_RADIUS);
        loop {
            let end = tx.min(tz).min(1.);
            let mid = (t + end) * 0.5;
            let i = ((x + mid * dx) as usize).min(SIDE - 2);
            let j = ((z + mid * dz) as usize).min(SIDE - 2);
            let k = j * SIDE + i;
            let cell = [k, k + 1, k + SIDE, k + SIDE + 1].map(|id| &self.samples[id]);
            // A bilinear interpolation stays between the corner values.
            if !cell.iter().all(|s| s.shore >= 0.)
                && !cell.iter().all(|s| f64::from(s.road) <= radius)
            {
                let start = [x + t * dx - i as f64, z + t * dz - j as f64];
                let delta = [(end - t) * dx, (end - t) * dz];
                let land = Clearance::along(cell.map(|s| f64::from(s.shore)), start, delta);
                let road = Clearance::along(cell.map(|s| radius - f64::from(s.road)), start, delta);
                if !land.covered(road) {
                    return false;
                }
            }
            if end >= 1. {
                return true;
            }
            if tx <= end {
                tx += sx;
            }
            if tz <= end {
                tz += sz;
            }
            t = end;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shoreline_must_overlap_the_bridge() {
        let land = Clearance {
            a: 0.,
            b: -1.,
            c: 0.4,
        };
        let road = Clearance {
            a: 0.,
            b: 1.,
            c: -0.4,
        };
        assert!(land.covered(road));
        assert!(!land.covered(Clearance { c: -0.4001, ..road }));
    }
    #[test]
    fn dry_endpoints_can_still_hide_a_dip() {
        let shore = Clearance::along([1., -1.01, -1.01, 1.], [0., 0.], [1., 1.]);
        let no_road = Clearance {
            a: 0.,
            b: 0.,
            c: -5.,
        };
        assert!(!shore.covered(no_road));
    }
}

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
    // Squared clearance to a straight deck. The closest points at the
    // two ends of the step define a line on the roadway, so the full step
    // stays supported wherever this polynomial is nonnegative.
    fn deck(radius: f64, from: Point, to: Point, edge: [Point; 2]) -> Self {
        let [a, b] = [from, to].map(|p| {
            let [x, z] = project(p, edge);
            [f64::from(p[0] - x), f64::from(p[1] - z)]
        });
        let [u, v] = [b[0] - a[0], b[1] - a[1]];
        Self {
            a: -u * u - v * v,
            b: -2. * (a[0] * u + a[1] * v),
            c: radius * radius - a[0] * a[0] - a[1] * a[1],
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

// Visit each cell crossed by the segment, with the part of the line
// inside that cell expressed in local coordinates.
fn across_cells(
    [x, z]: [f64; 2],
    [dx, dz]: [f64; 2],
    count: usize,
    mut open: impl FnMut(usize, usize, [f64; 2], [f64; 2], f64, f64) -> bool,
) -> bool {
    let (mut tx, sx) = cuts(x, dx);
    let (mut tz, sz) = cuts(z, dz);
    let mut t = 0.;
    loop {
        let end = tx.min(tz).min(1.);
        let mid = (t + end) * 0.5;
        let i = ((x + mid * dx) as usize).min(count - 1);
        let j = ((z + mid * dz) as usize).min(count - 1);
        let start = [x + t * dx - i as f64, z + t * dz - j as f64];
        let delta = [(end - t) * dx, (end - t) * dz];
        if !open(i, j, start, delta, t, end - t) {
            return false;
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

impl water::Bank {
    // Keep roads on the original lattice. Restrict the road quadratic
    // to each finer interval crossed by the line.
    fn passable(&self, start: [f64; 2], delta: [f64; 2], road: Clearance, scale: f64) -> bool {
        let fine = |v| v * BANK_STEPS as f64;
        across_cells(
            start.map(fine),
            delta.map(fine),
            BANK_STEPS,
            |x, z, uv, step, t, dt| {
                let corners = self.corners(x, z);
                if corners.iter().all(|&d| d >= 0.) {
                    return true;
                }
                let land = Clearance::along(corners.map(|d| f64::from(d) * scale), uv, step);
                land.covered(Clearance {
                    a: road.a * dt * dt,
                    b: (2. * road.a * t + road.b) * dt,
                    c: road.at(t),
                })
            },
        )
    }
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
        let radius = self.bridge_radius();
        across_cells(
            [x, z],
            [u - x, v - z],
            SIDE - 1,
            |i, j, start, delta, t, dt| {
                let k = j * SIDE + i;
                let cell = [k, k + 1, k + SIDE, k + SIDE + 1].map(|id| &self.samples[id]);
                let bank = self.banks[k].as_ref().filter(|bank| bank.mixed);
                if bank.is_none() && cell.iter().all(|s| s.shore >= 0.) {
                    return true;
                }
                // Each wet atlas cell meets at most one highway. Far
                // from it, use land clearance alone.
                let mut road = Clearance {
                    a: 0.,
                    b: 0.,
                    c: -1.,
                };
                if cell.iter().any(|s| s.road <= radius + self.size * 0.00354)
                    && let Some(edge) =
                        self.nearest_highway(interpolate(from, to, (t + dt * 0.5) as f32))
                {
                    road = Clearance::deck(
                        f64::from(radius),
                        interpolate(from, to, t as f32),
                        interpolate(from, to, (t + dt) as f32),
                        edge,
                    );
                }
                if let Some(bank) = bank {
                    return bank.passable(start, delta, road, f64::from(self.size / 100.));
                }
                Clearance::along(cell.map(|s| f64::from(s.shore)), start, delta).covered(road)
            },
        )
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

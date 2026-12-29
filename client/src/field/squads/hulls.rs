//! A squad's anchor can cross a wreck. Individual models keep their boots
//! clear of the hull, even when a snapshot skips part of the walk around it.
use super::*;

struct Hull {
    centre: Vec2,
    radius: f32,
}

pub(super) struct Hulls(Vec<Hull>);

impl Hulls {
    pub(super) fn near(state: &State, anchor: Vec2) -> Self {
        let near = isle_rules::SHELTER_RANGE + 16.;
        Self(
            state
                .wrecks
                .iter()
                .filter_map(|w| {
                    let centre = Vec2::from(w.pos);
                    (anchor.distance_squared(centre) < near * near).then(|| Hull {
                        centre,
                        radius: w.foot_clearance(),
                    })
                })
                .collect(),
        )
    }

    pub(super) fn outside(&self, mut p: Vec2, side: Vec2) -> Vec2 {
        for hull in &self.0 {
            let v = p - hull.centre;
            if v.length_squared() < hull.radius.powi(2) {
                p = hull.centre + v.normalize_or(side) * (hull.radius + 0.1);
            }
        }
        p
    }

    fn obstruction(&self, from: Vec2, to: Vec2) -> Option<&Hull> {
        let d = to - from;
        self.0
            .iter()
            .filter(|hull| {
                let v = hull.centre - from;
                // A fresh kill can overlap someone. Always let them step out.
                let along = v.dot(d);
                if along <= 0. {
                    return false;
                }
                let t = (along / d.length_squared()).min(1.);
                (v - d * t).length_squared() < (hull.radius - 0.005).powi(2)
            })
            .min_by(|a, b| {
                from.distance_squared(a.centre)
                    .total_cmp(&from.distance_squared(b.centre))
            })
    }

    pub(super) fn pass(&self, map: &maps::Map, from: Vec2, to: Vec2) -> Vec2 {
        let Some(hull) = self.obstruction(from, to) else {
            return to;
        };
        // Advance along the tangent on the shorter side. A turn is legal
        // only if the whole step clears the other wrecks and static map.
        let radial = (from - hull.centre).normalize_or(Vec2::X);
        let side = radial.perp_dot(to - hull.centre).signum();
        for turn in [side, -side] {
            let corner =
                hull.centre + (radial * 1.04 + radial.perp() * (turn * 0.56)) * hull.radius;
            if self.obstruction(from, corner).is_none()
                && map.segment_open(from.into(), corner.into())
            {
                return corner;
            }
        }
        from
    }
}

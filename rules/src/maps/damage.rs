//! Sparse, match-local changes to the shared atlas. Only the circles cross
//! the wire. Navigation, visibility and rendering query the same footprints.
use super::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Crater {
    pub pos: Point,
    pub radius: f32,
}

impl Crater {
    pub const MAX_RADIUS: f32 = 24.;

    pub fn contains(self, p: Point) -> bool {
        (p[0] - self.pos[0]).powi(2) + (p[1] - self.pos[1]).powi(2) < self.radius.powi(2)
    }

    pub fn depth(self, p: Point) -> f32 {
        let d = length(p, self.pos) / self.radius;
        (self.radius * 0.18).min(2.4) * smooth((1. - d) / 0.65)
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Terrain {
    holes: Vec<Crater>,
    #[serde(skip)]
    map: OnceLock<Map>,
    // Host only. A team retains its last survey, including the old radius
    // when further bombardment occurs outside its sight.
    #[serde(skip)]
    known: Vec<[f32; 2]>,
}

impl std::fmt::Debug for Terrain {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(&self.holes).finish()
    }
}

impl From<Vec<Crater>> for Terrain {
    fn from(holes: Vec<Crater>) -> Self {
        Self {
            holes,
            ..Default::default()
        }
    }
}

impl PartialEq for Terrain {
    fn eq(&self, other: &Self) -> bool {
        self.holes == other.holes
    }
}

impl Terrain {
    pub fn craters(&self) -> &[Crater] {
        &self.holes
    }

    pub(crate) fn invalidate_map(&mut self) {
        self.map.take();
    }

    pub(crate) fn map_for(&self, id: usize, shift: i8) -> &Map {
        let base = match_map(id, shift);
        if self.holes.is_empty() || self.map.get().is_some_and(|m| m.index != Some(id)) {
            return base;
        }
        self.map.get_or_init(|| {
            let mut map = base.clone();
            let mut cells = HashMap::<_, Vec<_>>::new();
            for &hole in &self.holes {
                let [x, z] = cell(hole.pos.map(|v| v - hole.radius - 2.));
                let [u, w] = cell(hole.pos.map(|v| v + hole.radius + 2.));
                for j in z..=w {
                    for i in x..=u {
                        cells.entry([i, j]).or_default().push(hole);
                    }
                }
            }
            map.damage = Some(Arc::new(cells));
            map
        })
    }

    pub(crate) fn observed(&self, team: usize) -> Self {
        let holes = self
            .holes
            .iter()
            .zip(&self.known)
            .filter_map(|(c, seen)| {
                (seen[team] > 0.).then_some(Crater {
                    pos: c.pos,
                    radius: seen[team],
                })
            })
            .collect();
        Self {
            holes,
            ..Default::default()
        }
    }

    pub(crate) fn unseen(&self, i: usize, team: usize) -> bool {
        self.known
            .get(i)
            .is_none_or(|seen| seen[team] < self.holes[i].radius)
    }

    pub(crate) fn reveal(&mut self, i: usize, team: usize) {
        self.known.resize(self.holes.len(), [0.; 2]);
        self.known[i][team] = self.holes[i].radius;
    }

    /// Preview the entire footprint so a widening bowl can be checked
    /// against occupants before changing the terrain or either team's view.
    pub(crate) fn excavation(&self, p: Point, radius: f32) -> (Option<usize>, Crater) {
        // Keep the original centre fixed so repeated impacts never restore
        // a fallen tree. Add excavated area, with diminishing radial growth.
        let nearest = self
            .holes
            .iter()
            .enumerate()
            .filter(|(_, c)| length(p, c.pos) <= c.radius.min(radius) * 0.8)
            .min_by(|(_, a), (_, b)| length(p, a.pos).total_cmp(&length(p, b.pos)))
            .map(|(i, _)| i);
        let hole = if let Some(i) = nearest {
            let mut c = self.holes[i];
            c.radius = c.radius.hypot(radius).min(Crater::MAX_RADIUS);
            c
        } else {
            Crater { pos: p, radius }
        };
        (nearest, hole)
    }

    pub(crate) fn dig(&mut self, p: Point, radius: f32, seen: [bool; 2]) {
        let (nearest, hole) = self.excavation(p, radius);
        let i = if let Some(i) = nearest {
            self.holes[i] = hole;
            i
        } else {
            self.holes.push(hole);
            self.holes.len() - 1
        };
        for (team, visible) in seen.into_iter().enumerate() {
            if visible {
                self.reveal(i, team);
            }
        }
        self.map.take();
    }
}

fn cell(p: Point) -> [i32; 2] {
    p.map(|v| (v / 64.).floor() as i32)
}

pub(super) type Cells = HashMap<[i32; 2], Vec<Crater>>;

impl Map {
    pub(crate) fn local_craters(&self, p: Point) -> &[Crater] {
        self.damage
            .as_ref()
            .and_then(|cells| cells.get(&cell(p)))
            .map_or(&[], Vec::as_slice)
    }

    pub fn cleared(&self, p: Point) -> bool {
        self.local_craters(p).iter().any(|c| c.contains(p))
    }

    pub fn infantry_cover(&self, p: Point) -> bool {
        self.crater_depth(p) >= 0.45
    }

    pub fn crater_depth(&self, p: Point) -> f32 {
        self.local_craters(p)
            .iter()
            .map(|c| c.depth(p))
            .fold(0., f32::max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terrain_destruction_keeps_the_last_observed_radius_until_scouted() {
        let mut terrain = Terrain::default();
        let p = [-8600., -200.];
        terrain.dig(p, 8., [true, false]);
        assert!(terrain.observed(1).craters().is_empty());
        terrain.dig(p, 8., [false, true]);
        assert!(terrain.unseen(0, 0));
        assert_eq!(terrain.observed(0).craters()[0].radius, 8.);
        assert!(terrain.observed(1).craters()[0].radius > 11.);
        terrain.reveal(0, 0);
        assert_eq!(terrain.observed(0), terrain.observed(1));
    }
}

//! Map diagnostics. Use the same attachments and edges as movement orders.
use super::*;
use std::collections::VecDeque;

#[derive(Default)]
pub struct GroundSurvey {
    /// Walkable samples, including bridge decks.
    pub land: usize,
    pub water: usize,
    /// Land occupied by buildings, trunks and other fixed structures.
    pub solid: usize,
    /// Subset of land outside the first gate's navigation component.
    pub detached_land: usize,
    pub first_detached: Option<Point>,
}

impl Map {
    /// Flood the navigation graph once, then check each terrain cell's centre.
    /// Survey the ground graph used when no road route is available.
    pub fn ground_survey(&self) -> GroundSurvey {
        let mut reached = vec![false; self.graph.tiles.len()];
        let mut queue = VecDeque::new();
        if let Some(&gate) = self.entries[0].first()
            && self.walkable(gate)
            && let Some(start) = self.attaches(gate)
        {
            reached[start] = true;
            queue.push_back(start);
        }
        while let Some(at) = queue.pop_front() {
            for (d, offset) in DIR.into_iter().enumerate() {
                if self.graph.tiles[at].links & (1 << d) == 0 {
                    continue;
                }
                let next = at.wrapping_add_signed(offset);
                if !reached[next] {
                    reached[next] = true;
                    queue.push_back(next);
                }
            }
        }

        let mut survey = GroundSurvey::default();
        let step = self.size / (SIDE - 1) as f32;
        for z in 0..SIDE - 1 {
            for x in 0..SIDE - 1 {
                let p = [x, z].map(|i| (i as f32 + 0.5 - MID) * step);
                if !self.ground(p) {
                    survey.water += 1;
                    continue;
                }
                if !self.walkable(p) {
                    survey.solid += 1;
                    continue;
                }
                survey.land += 1;
                if !self.attaches(p).is_some_and(|node| {
                    reached[node] && !self.refine(p, vec![self.point(node)]).is_empty()
                }) {
                    survey.detached_land += 1;
                    survey.first_detached.get_or_insert(p);
                }
            }
        }
        survey
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unbridged_channel_detaches_the_opposite_bank() {
        let map = Map::read(
            &atlas::Plate {
                water: &[(1., &[(0, -60), (0, 60)])],
                route: &[],
                // Even a misplaced secondary link must never build a bridge.
                lanes: &[&[(-4, -4), (4, -3)]],
                ..atlas::PLATES[0]
            },
            None,
        );
        assert!(!map.paved([0., -3500.]));
        let survey = map.ground_survey();
        assert_eq!(survey.water, 4 * 200);
        assert_eq!(survey.land, 196 * 200);
        assert_eq!(survey.detached_land, 98 * 200);
        let p = survey.first_detached.unwrap();
        assert!(map.walkable(p));
        assert!(map.route(map.entries[0][0], p, false).is_empty());
    }
}

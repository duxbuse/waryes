//! Fixed-tick conquest rules. A captured site remains owned when vacated.
use super::*;

impl Control {
    fn capture(&mut self, present: [bool; 2]) {
        self.contested = present == [true; 2];
        if self.contested {
            return;
        }
        let team = present.iter().position(|&p| p);
        if team.is_none() || team == self.owner {
            self.capturing = None;
            self.progress = if self.owner.is_some() { 1. } else { 0. };
            return;
        }
        if self.capturing != team {
            self.progress = 0.;
            self.capturing = team;
        }
        // Reconstruct integer progress to keep the third-second boundary exact.
        let ticks = 3 * HZ;
        let done = (self.progress * ticks as f32).round() as u32 + 1;
        self.progress = done as f32 / ticks as f32;
        if done >= ticks {
            self.owner = team;
            self.capturing = None;
            self.progress = 1.;
        }
    }
}

fn presence(
    units: &[Unit],
    pos: Point,
    size: Point,
    eligible: impl Fn(&Unit) -> bool,
) -> [bool; 2] {
    let mut teams = [false; 2];
    for u in units {
        if u.present() && inside(u.pos, pos, size) && eligible(u) {
            teams[u.team] = true;
        }
    }
    teams
}

impl State {
    pub(super) fn score(&mut self) {
        if self.tick.is_multiple_of(INCOME_TICKS) && self.tick < self.regulation() {
            for balance in &mut self.credits {
                *balance += INCOME;
            }
            for cpu in &mut self.cpu {
                cpu.credits += INCOME;
            }
        }
        let map = self.map();
        for (zone, c) in map.zones.iter().zip(&mut self.zones) {
            c.capture(presence(&self.units, zone.pos, zone.size, |u| {
                u.data().commander && !u.routing && !u.airborne()
            }));
        }
        let warning = self.regulation() * 3 / 10;
        self.update_relay(warning);
        let boundary = self.tick.is_multiple_of(SCORE_TICKS);
        if boundary {
            for (zone, c) in map.zones.iter().zip(&self.zones) {
                if let Some(team) = c.owner
                    && !c.contested
                    && c.capturing.is_none()
                {
                    self.scores[team] += zone.points;
                }
            }
        }
        let [a, b] = self.scores;
        let gap = a.abs_diff(b);
        let trailing = (a != b).then_some(usize::from(b < a));
        let left = (self.regulation() + 30 * HZ) / SCORE_TICKS - self.tick / SCORE_TICKS;
        if !self.overtime && self.tick >= self.regulation() {
            // Overtime requires a live dispute and a plausible comeback.
            let mut dispute = false;
            let mut points = 0;
            for (zone, c) in map.zones.iter().zip(&self.zones) {
                let available = c.contested
                    || c.capturing.is_some() && (trailing.is_none() || c.capturing == trailing);
                dispute |= available;
                if available || c.owner == trailing {
                    points += zone.points;
                }
            }
            self.overtime = dispute && points * left >= gap;
        }
        let mut end = self.tick >= self.duration();
        if boundary && gap != 0 {
            let possible = left * map.zones.iter().map(|z| z.points).sum::<u32>();
            let bonus = if self.tick < warning
                || self.relay.as_ref().is_some_and(|r| r.recovered.is_none())
            {
                30
            } else {
                0
            };
            end |= a.max(b) >= self.goal() || gap > possible + bonus;
        }
        if end {
            self.phase = Phase::Finished;
            self.clear_votes();
            self.winner = trailing.map(|team| 1 - team);
        }
    }

    fn update_relay(&mut self, warning: u32) {
        if self.tick == warning && self.scores[0].abs_diff(self.scores[1]) >= 10 {
            let side = usize::from(self.scores[0] > self.scores[1]);
            self.relay = self.relay_position(side).map(|pos| Relay {
                pos,
                opens: warning + 30 * HZ,
                until: warning + 30 * HZ + RELAY_OPEN_TICKS,
                ..Default::default()
            });
        }
        let Some(site) = self.relay.as_mut() else {
            return;
        };
        if self.tick >= site.opens && site.recovered.is_none() {
            let sides = presence(&self.units, site.pos, [44.; 2], |u| !u.train());
            site.contested = sides == [true; 2];
            if !site.contested {
                let team = sides.iter().position(|&p| p);
                if team != site.side {
                    site.held = 0;
                    site.side = team;
                }
                if let Some(side) = team
                    && self.tick > site.opens
                {
                    site.held += 1;
                    if site.held >= 15 * HZ {
                        let recovered = self.scores[1 - side]
                            .saturating_sub(self.scores[side])
                            .min(30);
                        self.scores[side] += recovered;
                        site.recovered = Some(recovered);
                        site.until = self.tick + 5 * HZ;
                    }
                }
            }
        }
        if self.tick >= site.until {
            self.relay = None;
        }
    }

    fn relay_position(&self, team: usize) -> Option<Point> {
        let map = self.map();
        let runner = self
            .units
            .iter()
            .filter(|u| {
                u.team == team
                    && u.present()
                    && !u.routing
                    && u.building.is_none()
                    && !u.train()
                    && u.data().road > 0.
            })
            .min_by(|a, b| a.pos[0].abs().total_cmp(&b.pos[0].abs()));
        let max_pace = catalog::metres_per_second(60.);
        let primary = runner.map(|u| (u.pos, u.data().road_mps().min(max_pace)));
        for (start, speed) in primary
            .into_iter()
            .chain([(map.entries[team][0], max_pace)])
        {
            let range = 70. * speed;
            for factor in [0.75, 0.55, 0.35] {
                let reach = range * factor;
                let x = (100. * sign(team)).clamp(start[0] - reach, start[0] + reach);
                for side in [0.35, -0.35, 0.15, -0.15, 0.] {
                    let p = [x, start[1] + range * side];
                    if x.abs() + 22. >= map.size * 0.35
                        || !map.walkable(p)
                        || map
                            .zones
                            .iter()
                            .any(|z| inside(p, z.pos, z.size.map(|d| d + 60.)))
                    {
                        continue;
                    }
                    let path = map.route(start, p, false);
                    if path.is_empty() {
                        continue;
                    }
                    let length = path
                        .iter()
                        .zip(std::iter::once(&start).chain(&path))
                        .map(|(&a, &b)| distance(a, b))
                        .sum::<f32>();
                    if length <= range
                        && map
                            .entries
                            .iter()
                            .all(|entry| !map.route(entry[0], p, false).is_empty())
                    {
                        return Some(p);
                    }
                }
            }
        }
        None
    }
}

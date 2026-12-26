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
        // Reconstruct integer progress to keep the capture boundary exact.
        let ticks = CAPTURE_TICKS;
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

impl Relay {
    pub fn can_pull(&self, team: usize) -> bool {
        self.beneficiary.is_none_or(|side| team == side)
    }

    pub fn pulling_team(&self) -> Option<usize> {
        self.side
            .filter(|&side| self.resolved && self.can_pull(side))
    }

    pub fn result_ticks(&self) -> u32 {
        RELAY_RESULT_TICKS
            + if self.pulling_team().is_some() {
                RELAY_SLIDE_TICKS
            } else {
                0
            }
    }

    pub fn slide_ticks_left(&self, tick: u32) -> u32 {
        if self.pulling_team().is_none() {
            return 0;
        }
        self.until
            .saturating_sub(tick)
            .saturating_sub(RELAY_RESULT_TICKS)
            .min(RELAY_SLIDE_TICKS)
    }
}

impl State {
    /// Maps retain the walkable destination for path planning. Commander
    /// presence and all views use the same moving rectangle on every tick.
    pub fn zone_position(&self, [x, z]: Point) -> Point {
        [x + self.zone_slide_offset(), z]
    }

    pub(crate) fn zone_slide_offset(&self) -> f32 {
        let Some(site) = &self.relay else { return 0. };
        let Some(side) = site.pulling_team() else {
            return 0.;
        };
        let t = site.slide_ticks_left(self.tick) as f32 / RELAY_SLIDE_TICKS as f32;
        -sign(side) * RELAY_SHIFT_METRES as f32 * (t * t * (3. - 2. * t))
    }

    /// Points paid at each scoring boundary with the current flag ownership.
    pub fn score_rates(&self) -> [u32; 2] {
        let mut rates = [0; 2];
        for (zone, c) in self.map().zones.iter().zip(&self.zones) {
            if let Some(team) = c.owner
                && !c.contested
                && c.capturing.is_none()
            {
                rates[team] += zone.points;
            }
        }
        rates
    }

    fn payouts_through(&self, tick: u32) -> u32 {
        tick.min(self.regulation().saturating_sub(1)) / INCOME_TICKS
    }

    fn income_due(&self, tick: u32) -> bool {
        self.payouts_through(tick) > self.payouts_through(tick.saturating_sub(1))
    }

    /// Starting balance and all scheduled payouts, before purchases and refunds.
    pub fn credits_issued(&self) -> u32 {
        START_CREDITS + INCOME * self.payouts_through(self.tick)
    }

    /// The next payout after this tick, excluding the end of regulation.
    pub fn next_income_tick(&self) -> Option<u32> {
        let next = self
            .tick
            .checked_add(INCOME_TICKS - self.tick % INCOME_TICKS)?;
        self.income_due(next).then_some(next)
    }

    pub(super) fn score(&mut self) {
        if self.income_due(self.tick) {
            for balance in &mut self.credits {
                *balance += INCOME;
            }
            for cpu in &mut self.cpu {
                cpu.credits += INCOME;
            }
        }
        self.update_relay();
        let map = maps::match_map(self.map_id, self.zone_shift);
        let offset = self.zone_slide_offset();
        for (zone, c) in map.zones.iter().zip(&mut self.zones) {
            let center = [zone.pos[0] + offset, zone.pos[1]];
            c.capture(presence(&self.units, center, zone.size, |u| {
                u.data().commander && !u.routing && !u.airborne()
            }));
        }
        if self.tick.is_multiple_of(SCORE_TICKS) {
            let rates = self.score_rates();
            for (score, rate) in self.scores.iter_mut().zip(rates) {
                *score += rate;
            }
        }
        // Settle the entire payout before deciding the winner, including the last tick.
        let [a, b] = self.scores;
        if self.tick >= self.duration() || a.max(b) >= self.goal() {
            self.phase = Phase::Finished;
            self.clear_votes();
            self.winner = (a != b).then_some(usize::from(b > a));
        }
    }

    fn update_relay(&mut self) {
        let opens = self.tick + RELAY_WARNING_TICKS;
        if opens < self.regulation() && opens.is_multiple_of(RELAY_INTERVAL_TICKS) {
            let [west, east] = self.scores;
            let side = (west != east).then_some(usize::from(west > east));
            self.relay = self.relay_position(side).map(|pos| Relay {
                pos,
                beneficiary: side,
                opens,
                until: opens + RELAY_OPEN_TICKS,
                ..Default::default()
            });
        }
        let Some(site) = self.relay.as_mut() else {
            return;
        };
        if self.tick >= site.opens && !site.resolved {
            let sides = presence(&self.units, site.pos, [RELAY_SIZE; 2], |u| !u.train());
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
                    if site.held >= RELAY_HOLD_TICKS {
                        if site.can_pull(side) {
                            self.zone_shift += if side == 0 { -1 } else { 1 };
                            self.terrain.invalidate_map();
                        }
                        site.resolved = true;
                        site.until = self.tick + site.result_ticks();
                    }
                }
            }
        }
        if self.tick >= site.until {
            self.relay = None;
        }
    }

    fn relay_position(&self, team: Option<usize>) -> Option<Point> {
        let map = self.map();
        // Search the middle of the friendly inner quarter first. Prefer a site
        // near a mobile unit, without making the spawn depend on having one.
        let quarter = map.size * 0.25;
        let middle = team.map_or(0., |t| sign(t) * quarter * 0.5);
        let runner = self
            .units
            .iter()
            .filter(|u| {
                Some(u.team) == team
                    && u.present()
                    && !u.routing
                    && !u.can_fly()
                    && u.building.is_none()
                    && !u.train()
                    && u.data().road > 0.
            })
            .min_by_key(|u| (u.pos[0] - middle).abs().to_bits());
        let start = runner.map_or([middle, 0.], |u| u.pos);
        let mut candidates = Vec::new();
        for col in -9..=9 {
            if col == 0 || team.is_some_and(|t| (col > 0) != (t == 1)) {
                continue;
            }
            for row in -17..=17 {
                let p = [quarter * col as f32 / 10., quarter * row as f32 / 10.];
                if map.walkable(p)
                    && !map
                        .zones
                        .iter()
                        .any(|z| inside(p, z.pos, z.size.map(|d| d + RELAY_SIZE)))
                {
                    candidates.push(p);
                }
            }
        }
        candidates.sort_by_key(|&p| (distance(start, p) + 0.5 * (p[0] - middle).abs()).to_bits());
        candidates.into_iter().find(|&p| {
            map.entries
                .iter()
                .flatten()
                .all(|&gate| map.route(gate, p, false).last() == Some(&p))
        })
    }
}

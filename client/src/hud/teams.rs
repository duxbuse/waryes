use super::*;
use crate::SeatKind;

impl Layout {
    pub(super) fn lobby(&mut self, g: &Game) {
        let x = g.size.x - 781.;
        let y = g.size.y * 0.5 - 223.;
        self.block([x, y, 743., 446.], INK);
        self.label(
            [x + 23., y + 16., 694., 45.],
            format!("{}    /    Deployment roster", g.map().name),
            22.,
            IVORY,
        );
        let invites = g.invited_seats();
        for team in 0..2 {
            let left = x + 23. + team as f32 * 358.;
            self.label([left, y + 72., 339., 27.], SIDE[team], 15., TEAM[team]);
            for slot in 1..=5 {
                let top = y + 110. + (slot - 1) as f32 * 63.;
                if let Some(&(id, _, _)) = invites.iter().find(|(_, t, i)| *t == team && *i == slot)
                {
                    self.text(
                        [left, top, 139., 50.],
                        format!("Friend  {slot}"),
                        15.,
                        IVORY,
                        NAVY,
                    );
                    if g.view.present.contains(&id) {
                        self.text([left + 144., top, 194., 50.], "Connected", 14., GREEN, NAVY);
                    } else if g.view.invites.iter().any(|(n, _)| *n == id) {
                        self.small(
                            [left + 144., top, 194., 50.],
                            "Copy invite",
                            Action::Copy(id),
                            true,
                        );
                    }
                } else {
                    let title = if slot == 1 {
                        "Host · You"
                    } else if g.extra[team][slot - 2].kind == SeatKind::Cpu {
                        "CPU"
                    } else {
                        "Closed"
                    };
                    self.text([left, top, 338., 50.], title, 14., MUTED, NAVY);
                }
            }
        }
    }
    pub(super) fn team_setup(&mut self, g: &Game) {
        let x = g.size.x - 791.;
        let count = |team: usize| {
            1 + g.extra[team]
                .iter()
                .filter(|s| s.kind != SeatKind::Closed)
                .count()
        };
        self.small(
            [x, 22., 210., 39.],
            format!(
                "{} vs {}     /     {}",
                count(0),
                count(1),
                if g.teams { "Show map" } else { "Edit teams" }
            ),
            Action::Teams,
            g.teams,
        );
        if !g.teams {
            return;
        }
        let top = (g.size.y - 546.) * 0.5;
        self.block([x, top, 756., 475.], INK);
        self.label([x + 24., top + 15., 705., 31.], "Team roster", 22., IVORY);
        self.label(
            [x + 24., top + 46., 715., 31.],
            "Hosting opens the first Ember seat to a friend. Add more on either side.",
            14.,
            MUTED,
        );
        for (team, &color) in TEAM.iter().enumerate() {
            let left = x + 22. + team as f32 * 365.;
            self.label(
                [left, top + 91., 343., 30.],
                if team == 0 {
                    "AZURE    /    YOUR TEAM"
                } else {
                    "EMBER    /    OPPOSITION"
                },
                14.,
                color,
            );
            let (role, deck) = if team == 0 {
                ("You", g.chosen())
            } else {
                ("CPU", g.cpu_deck(g.opponent))
            };
            self.text(
                [left, top + 129., 343., 44.],
                if team == 1 && g.with_friends() {
                    "Invite friend    /    Seat 1".into()
                } else {
                    format!("{role}    /    {}", short(&deck.name, 30))
                },
                14.,
                IVORY,
                NAVY,
            );
            for (i, seat) in g.extra[team].iter().enumerate() {
                let y = top + 187. + i as f32 * 63.;
                match seat.kind {
                    SeatKind::Closed => {
                        self.small(
                            [left, y, 165., 51.],
                            "+  CPU",
                            Action::ToggleCpu(team, i),
                            false,
                        );
                        self.small(
                            [left + 171., y, 172., 51.],
                            "+  Friend",
                            Action::ToggleFriend(team, i),
                            false,
                        );
                        continue;
                    }
                    SeatKind::Friend => {
                        self.text(
                            [left, y, 311., 51.],
                            format!("Invite friend    /    Seat {}", i + 2),
                            14.,
                            color,
                            NAVY,
                        );
                        self.small(
                            [left + 315., y, 28., 51.],
                            "×",
                            Action::ToggleFriend(team, i),
                            false,
                        );
                        continue;
                    }
                    SeatKind::Cpu => {}
                }
                let name = &g.cpu_deck(seat.deck).name;
                self.small(
                    [left, y, 26., 51.],
                    "‹",
                    Action::CpuDeck(team, i, -1),
                    false,
                );
                self.text(
                    [left + 28., y, 176., 51.],
                    short(name, 36),
                    12.,
                    IVORY,
                    NAVY,
                );
                self.small(
                    [left + 206., y, 26., 51.],
                    "›",
                    Action::CpuDeck(team, i, 1),
                    false,
                );
                self.small(
                    [left + 237., y, 73., 51.],
                    ["Easy", "Medium", "Hard"][seat.difficulty],
                    Action::CpuLevel(team, i),
                    false,
                );
                self.small(
                    [left + 315., y, 28., 51.],
                    "×",
                    Action::ToggleCpu(team, i),
                    false,
                );
            }
        }
    }
}

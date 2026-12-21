use super::*;
use crate::SeatKind;

const COLUMN: f32 = 344.;
const ROW: f32 = 40.;

impl Layout {
    pub(super) fn lobby(&mut self, g: &Game) {
        let x = (g.size.x + 440.) * 0.5 - 378.;
        let y = g.size.y * 0.5 - 171.;
        self.block([x, y, 756., 342.], INK);
        self.label(
            [x + 24., y + 12., 704., 38.],
            format!("{}    /    Deployment roster", g.map().name),
            21.,
            IVORY,
        );
        let invites = g.invited_seats();
        for team in 0..2 {
            let left = x + 24. + team as f32 * 364.;
            self.label([left, y + 55., COLUMN, 22.], SIDE[team], 13., TEAM[team]);
            self.block([left, y + 81., COLUMN, 1.], RULE);
            for slot in 1..=5 {
                let top = y + 89. + (slot - 1) as f32 * 47.;
                if slot > 1 {
                    self.block([left, top - 4., COLUMN, 1.], RULE);
                }
                if let Some(&(id, _, _)) = invites.iter().find(|(_, t, i)| *t == team && *i == slot)
                {
                    self.label(
                        [left, top, 144., ROW],
                        format!("Friend  {slot}"),
                        14.,
                        IVORY,
                    );
                    if g.view.present.contains(&id) {
                        self.text(
                            [left + 148., top, 196., ROW],
                            "Connected",
                            14.,
                            GREEN,
                            CLEAR,
                        );
                    } else if g.view.invites.iter().any(|(n, _)| *n == id) {
                        self.text(
                            [left + 148., top, 196., ROW],
                            "Copy invite",
                            14.,
                            GOLD,
                            RAISED,
                        )
                        .action = Some(Action::Copy(id));
                    }
                } else {
                    let title = if slot == 1 {
                        "Host · You"
                    } else if g.extra[team][slot - 2].kind == SeatKind::Cpu {
                        "CPU"
                    } else {
                        "Closed"
                    };
                    self.label([left, top, COLUMN, ROW], title, 14., MUTED);
                }
            }
        }
    }
    pub(super) fn team_setup(&mut self, g: &Game, preview: Rect) {
        let x = preview.min.x;
        let count = |team: usize| {
            1 + g.extra[team]
                .iter()
                .filter(|s| s.kind != SeatKind::Closed)
                .count()
        };
        self.small(
            [x, preview.min.y - 43., 188., 34.],
            format!(
                "{} vs {}     /     {}",
                count(0),
                count(1),
                if g.teams { "Show map" } else { "Edit teams" }
            ),
            Action::Teams,
            false,
        );
        if !g.teams {
            return;
        }
        let top = preview.center().y - 184.;
        self.block([x, top, preview.width(), 368.], INK);
        self.label([x + 24., top + 15., 708., 28.], "Team roster", 21., IVORY);
        self.label(
            [x + 24., top + 45., 708., 24.],
            "Hosting opens the first Ember seat to a friend. Add more on either side.",
            14.,
            MUTED,
        );
        for (team, &color) in TEAM.iter().enumerate() {
            let left = x + 24. + team as f32 * 364.;
            self.label(
                [left, top + 80., COLUMN, 21.],
                if team == 0 {
                    "AZURE    /    YOUR TEAM"
                } else {
                    "EMBER    /    OPPOSITION"
                },
                13.,
                color,
            );
            self.block([left, top + 105., COLUMN, 1.], RULE);
            let (role, deck) = if team == 0 {
                ("You", g.chosen())
            } else {
                ("CPU", g.cpu_deck(g.opponent))
            };
            self.text(
                [left, top + 113., COLUMN, ROW],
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
                let y = top + 161. + i as f32 * 48.;
                match seat.kind {
                    SeatKind::Closed => {
                        self.small(
                            [left, y, 170., ROW],
                            "+  CPU",
                            Action::ToggleCpu(team, i),
                            false,
                        );
                        self.small(
                            [left + 174., y, 170., ROW],
                            "+  Friend",
                            Action::ToggleFriend(team, i),
                            false,
                        );
                        continue;
                    }
                    SeatKind::Friend => {
                        self.text(
                            [left, y, 310., ROW],
                            format!("Invite friend    /    Seat {}", i + 2),
                            14.,
                            color,
                            NAVY,
                        );
                        self.small(
                            [left + 314., y, 30., ROW],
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
                    [left, y, 30., ROW],
                    "‹",
                    Action::CpuDeck(team, i, -1),
                    false,
                );
                self.text(
                    [left + 32., y, 172., ROW],
                    short(name, 32),
                    13.,
                    IVORY,
                    NAVY,
                );
                self.small(
                    [left + 206., y, 30., ROW],
                    "›",
                    Action::CpuDeck(team, i, 1),
                    false,
                );
                self.small(
                    [left + 240., y, 70., ROW],
                    ["Easy", "Medium", "Hard"][seat.difficulty],
                    Action::CpuLevel(team, i),
                    false,
                );
                self.small(
                    [left + 314., y, 30., ROW],
                    "×",
                    Action::ToggleCpu(team, i),
                    false,
                );
            }
        }
    }
}

use super::*;
use crate::SeatKind;

const COLUMN: f32 = 344.;
const ROW: f32 = 35.;

impl Layout {
    fn own_lobby_row(&mut self, g: &Game, left: f32, y: f32) {
        let (faction, tint) = faction_style(g.chosen().division);
        self.text(
            [left, y, 204., 17.],
            format!("You  /  {faction}"),
            12.,
            tint,
            NAVY,
        );
        self.text(
            [left, y + 17., 204., 18.],
            short(&g.chosen().name, 27),
            13.,
            IVORY,
            NAVY,
        );
        let rect = [left + 206., y, 138., ROW];
        if g.can_switch_team() {
            self.small(rect, "Switch team", Action::SwitchTeam, false);
        } else {
            self.disabled(
                rect,
                if g.view.lobby.is_some() && g.view.present.is_empty() {
                    "Reconnecting"
                } else {
                    "Other team full"
                },
            );
        }
    }

    fn lobby_seats(&mut self, g: &Game, lobby: &isle_net::Lobby, team: usize, left: f32, top: f32) {
        let mut row = 0;
        for (id, seat) in lobby
            .seats
            .iter()
            .enumerate()
            .filter(|(_, seat)| seat.team == team)
        {
            let y = top + 25. + 39. * row as f32;
            row += 1;
            if id == lobby.me {
                self.own_lobby_row(g, left, y);
            } else if seat.cpu {
                if g.view.host_lobby {
                    // Additional seats keep their original wire index when people switch teams.
                    let original = id.checked_sub(2).and_then(|index| {
                        g.extra
                            .iter()
                            .flatten()
                            .filter(|s| s.kind != SeatKind::Closed)
                            .nth(index)
                    });
                    let (deck, difficulty) =
                        original.map_or((g.opponent, g.difficulty), |s| (s.deck, s.difficulty));
                    let deck = g.cpu_deck(deck);
                    let (faction, tint) = faction_style(deck.division);
                    self.text(
                        [left, y, COLUMN, 17.],
                        format!(
                            "CPU   /   {faction}   /   {}",
                            ["Easy", "Medium", "Hard"][difficulty]
                        ),
                        12.,
                        tint,
                        NAVY,
                    );
                    self.text(
                        [left, y + 17., COLUMN, 18.],
                        short(&deck.name, 34),
                        13.,
                        IVORY,
                        NAVY,
                    );
                } else {
                    self.text([left, y, COLUMN, ROW], "CPU", 14., MUTED, NAVY);
                }
            } else {
                let role = if id == 0 { "Host" } else { "Friend" };
                self.text(
                    [left, y, 196., ROW],
                    format!("{role}   ·   P{}", id + 1),
                    14.,
                    IVORY,
                    NAVY,
                );
                let rect = [left + 198., y, 146., ROW];
                if seat.present && !g.view.present.is_empty() {
                    self.text(rect, "Connected", 14., GREEN, NAVY);
                } else if g.view.invites.iter().any(|(n, _)| *n == id) {
                    self.small(rect, "Copy invite", Action::Copy(id), false);
                } else {
                    self.text(rect, "Waiting", 14., MUTED, NAVY);
                }
            }
        }
        if row < 5 && g.view.host_lobby {
            self.small(
                [left, top + 25. + 39. * row as f32, COLUMN, ROW],
                format!(
                    "+ CPU   /   {}   /   {}",
                    short(&g.cpu_deck(g.opponent).name, 24),
                    ["Easy", "Medium", "Hard"][g.difficulty]
                ),
                Action::AddBot(team),
                false,
            );
        }
    }
    pub(super) fn team_setup(&mut self, g: &Game, x: f32, y: f32) {
        self.block([x, y - 8., COLUMN + 32., 536.], INK);
        if g.deck_menu == Some(1) {
            return;
        }
        let left = x + 16.;
        self.label([left, y, 210., 32.], "Team roster", 21., IVORY);
        self.text(
            [left + COLUMN - 90., y, 90., 32.],
            format!("{} vs {}", g.team_size(0), g.team_size(1)),
            16.,
            GOLD,
            CLEAR,
        );
        let hint = if !g.teams_filled() {
            if g.room == Room::Guest {
                "Switch teams or wait for the host to add a CPU."
            } else {
                "Each team needs a player or CPU before deployment."
            }
        } else if g.view.can_deploy {
            "Both teams can deploy when you are ready."
        } else if g.view.host_lobby {
            "Copy an invite for each friend. Add CPUs on either team while you wait."
        } else if g.room == Room::Guest {
            "You can switch teams until the host opens deployment."
        } else if g.with_friends() {
            "Create invites for the friends you added."
        } else {
            "Add a friend to your team for co-op, or invite one to the other team."
        };
        self.label([left, y + 32., COLUMN, 38.], hint, 13., MUTED);
        for (side, &color) in TEAM.iter().enumerate() {
            let team = side;
            let top = y + 74. + side as f32 * 224.;
            self.label(
                [left, top, COLUMN, 21.],
                format!(
                    "{}    /    {}",
                    SIDE[side],
                    if side == g.lobby_team() {
                        "YOUR TEAM"
                    } else {
                        "OPPOSITION"
                    }
                ),
                13.,
                color,
            );
            self.block([left, top + 21., COLUMN, 1.], RULE);
            if let Some(lobby) = &g.view.lobby {
                self.lobby_seats(g, lobby, side, left, top);
                continue;
            }
            let mut row = 0;
            let row_y = |i: usize| top + 25. + i as f32 * 39.;
            if side == g.lobby_team() {
                self.own_lobby_row(g, left, row_y(row));
                row += 1;
            }
            if side == 1 {
                let y = row_y(row);
                row += 1;
                if g.primary_friend {
                    self.text([left, y, 204., ROW], "Invite friend", 14., IVORY, NAVY);
                    self.small(
                        [left + 206., y, 138., ROW],
                        "Use CPU",
                        Action::PrimaryFriend,
                        false,
                    );
                } else {
                    let deck = g.cpu_deck(g.opponent);
                    let (faction, tint) = faction_style(deck.division);
                    self.small([left, y, 184., ROW], "", Action::DeckMenu(1), false);
                    self.text(
                        [left, y, 168., 17.],
                        format!("CPU  /  {faction}"),
                        12.,
                        tint,
                        CLEAR,
                    );
                    self.text(
                        [left, y + 17., 168., 18.],
                        short(&deck.name, 23),
                        13.,
                        IVORY,
                        CLEAR,
                    );
                    self.text([left + 164., y, 20., ROW], "▾", 14., IVORY, CLEAR);
                    self.small(
                        [left + 188., y, 70., ROW],
                        ["Easy", "Medium", "Hard"][g.difficulty],
                        Action::Difficulty,
                        false,
                    );
                    self.small(
                        [left + 262., y, 82., ROW],
                        "+ Friend",
                        Action::PrimaryFriend,
                        false,
                    );
                }
            }
            // Keep occupied slots visible when the host returns to a team
            // with an opening before its last occupied row.
            let mut openings = 5usize.saturating_sub(g.team_size(side));
            for (i, seat) in g.extra[team].iter().enumerate() {
                if seat.kind == SeatKind::Closed {
                    if openings == 0 {
                        continue;
                    }
                    openings -= 1;
                }
                let y = row_y(row);
                row += 1;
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
                        self.text([left, y, 310., ROW], "Invite friend", 14., color, NAVY);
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
                let deck = g.cpu_deck(seat.deck);
                let (faction, tint) = faction_style(deck.division);
                self.small(
                    [left, y, 30., ROW],
                    "‹",
                    Action::CpuDeck(team, i, -1),
                    false,
                );
                self.text([left + 32., y, 172., 17.], faction, 12., tint, NAVY);
                self.text(
                    [left + 32., y + 17., 172., 18.],
                    short(&deck.name, 24),
                    12.,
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

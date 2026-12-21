//! Shared identity and team colours from first launch to the round summary.
use super::*;

impl Layout {
    fn banner(&mut self, x: f32, y: f32, label: impl Into<String>) {
        for (i, width) in [24., 17., 10.].into_iter().enumerate() {
            self.block([x, y + 6. + i as f32 * 5., width, 3.], GOLD);
        }
        self.label([x + 35., y, 218., 24.], label, 13., GOLD);
    }

    pub(super) fn menu(&mut self, g: &Game) {
        // The live district remains visible under the navigation.
        let x = (g.size.x * 0.05).min(94.);
        self.block([0., 0., x + 620., g.size.y], MENU_SHADE);
        match g.room {
            Room::Home => self.home(g, x, (g.size.y - 488.) * 0.5),
            Room::Setup => self.battle_setup(g, x, (g.size.y - 520.) * 0.5),
            _ => self.connection(g, x, (g.size.y - 372.) * 0.5),
        }
    }

    fn home(&mut self, g: &Game, x: f32, y: f32) {
        let width = 310.;
        self.banner(x, y, "ASHFALL    /    CONQUEST");
        self.text(
            [x + 248., y, 62., 24.],
            concat!("v", env!("CARGO_PKG_VERSION")),
            12.,
            MUTED,
            CLEAR,
        );
        self.label([x - 3., y + 32., width, 60.], "STELLAR", 56., IVORY);
        self.label([x - 3., y + 80., width, 60.], "SIEGE", 56., GOLD);

        self.button(
            [x, y + 163., width, 42.],
            "Skirmish     [Enter]",
            Action::Setup,
            true,
        );
        let summary = self.text(
            [x, y + 206., width, 30.],
            format!("{}   ·   {}", g.map().name, short(&g.chosen().name, 27)),
            13.,
            MUTED,
            CLEAR,
        );
        summary.action = Some(Action::Setup);

        self.home_link(x, y + 244., "Armoury", Action::Editor, "›");
        self.label([x, y + 297., 106., 20.], "MULTIPLAYER", 12., GOLD);
        self.block([x + 105., y + 306., width - 105., 1.], RULE);
        self.home_link(x, y + 323., "Host game", Action::Launch(Room::Online), "›");
        self.home_link(x, y + 361., "Host on LAN", Action::Launch(Room::Lan), "›");
        self.home_link(x, y + 399., "Paste invite & join", Action::Join, "Ctrl+V");

        self.block([x, y + 445., width, 1.], RULE);
        for (offset, w, title, action) in [
            (0., 92., "Settings", Action::Settings),
            (96., 134., "F2   Guide", Action::Guide(Some(0))),
            (234., 76., "Quit", Action::Exit),
        ] {
            self.text([x + offset, y + 454., w, 34.], title, 14., MUTED, CLEAR)
                .action = Some(action);
        }
    }

    fn home_link(&mut self, x: f32, y: f32, title: &str, action: Action, hint: &str) {
        let link = self.text([x, y, 310., 36.], title, 17., IVORY, CLEAR);
        link.left = true;
        link.action = Some(action);
        let shortcut = action == Action::Join;
        let w = if shortcut { 62. } else { 24. };
        self.text(
            [x + 310. - w, y, w, 36.],
            hint,
            if shortcut { 13. } else { 21. },
            MUTED,
            CLEAR,
        );
    }

    fn battle_setup(&mut self, g: &Game, x: f32, y: f32) {
        let hosting = g.with_friends();
        let width = 328.;
        self.banner(x, y, "STELLAR SIEGE    /    CONQUEST");
        self.label([x - 1., y + 29., width, 42.], "Battle setup", 30., IVORY);
        self.label([x, y + 83., 120., 20.], "BATTLEFIELD", 12., MUTED);
        self.block([x + 103., y + 93., width - 103., 1.], RULE);
        for i in 0..maps::COUNT {
            let map = maps::get(i);
            let top = y + 108. + i as f32 * 33.;
            let selected = g.board == i;
            let row = self.text(
                [x, top, width, 32.],
                format!("   {}", map.name),
                15.,
                if selected { GOLD } else { IVORY },
                if selected { SELECTED } else { CLEAR },
            );
            row.left = true;
            row.action = Some(Action::Board(i));
            self.text(
                [x + width - 74., top, 74., 32.],
                format!("{} flags", map.zones.len()),
                13.,
                MUTED,
                CLEAR,
            );
            if selected {
                self.block([x, top + 3., 3., 26.], GOLD);
            }
        }
        for (i, title, deck) in [
            (0, "AZURE    /    YOUR DECK", g.chosen()),
            (1, "EMBER    /    CPU DECK", g.cpu_deck(g.opponent)),
        ] {
            let top = y + 285. + i as f32 * 62.;
            if i == 1 && hosting {
                self.label([x, top, width, 20.], "EMBER    /    FRIEND", 12., TEAM[i]);
                self.label(
                    [x, top + 20., width, 32.],
                    "Your guest chooses their deck",
                    14.,
                    MUTED,
                );
                continue;
            }
            self.label([x, top, width, 20.], title, 12., TEAM[i]);
            let action = |d| {
                if i == 0 {
                    Action::Deck(d)
                } else {
                    Action::Opponent(d)
                }
            };
            self.small([x, top + 22., 32., 32.], "‹", action(-1), false);
            self.text(
                [x + 34., top + 22., width - 68., 32.],
                short(&deck.name, 30),
                14.,
                IVORY,
                NAVY,
            );
            self.small(
                [x + width - 32., top + 22., 32., 32.],
                "›",
                action(1),
                false,
            );
        }
        if !hosting {
            let difficulty = ["Easy", "Medium", "Hard"][g.difficulty];
            self.small(
                [x, y + 416., 160., 34.],
                format!("CPU    /    {difficulty}"),
                Action::Difficulty,
                false,
            );
        }
        let inset = if hosting { 0. } else { 168. };
        self.small(
            [x + inset, y + 416., width - inset, 34.],
            "Armoury",
            Action::Editor,
            false,
        );
        self.block([x, y + 464., width, 1.], RULE);
        self.small([x, y + 478., 85., 42.], "Back", Action::Back, false);
        let (title, room) = if hosting {
            ("Host online    [Enter]", Room::Online)
        } else {
            ("Deploy vs CPU    [Enter]", Room::Practice)
        };
        self.button(
            [x + 93., y + 478., width - 93., 42.],
            title,
            Action::Launch(room),
            true,
        );

        // Keep the top controls and briefing close to the square map when
        // the window is tall enough that its width limits the projection.
        let field = g.field_rect();
        let preview =
            Rect::from_center_size(field.center(), vec2(756., field.size().min_element()));
        self.team_setup(g, preview);
        let right = preview.max.x;
        let toolbar = preview.min.y - 43.;
        if !hosting {
            self.small(
                [right - 255., toolbar, 123., 34.],
                "Host online",
                Action::Launch(Room::Online),
                false,
            );
        }
        self.small(
            [right - 124., toolbar, 124., 34.],
            "Host on LAN",
            Action::Launch(Room::Lan),
            false,
        );
        self.briefing(g, preview);
    }

    fn briefing(&mut self, g: &Game, preview: Rect) {
        let map = g.map();
        if !g.teams {
            for z in &map.zones {
                let [x, y] = g.project(z.pos).to_array();
                let width = 39. + 6. * z.name.len() as f32;
                self.text(
                    [x - width / 2., y - 12., width, 24.],
                    format!("{}  +{}", z.name, z.points),
                    12.,
                    IVORY,
                    INK,
                );
            }
            for (team, entries) in map.entries.iter().enumerate() {
                for (i, gate) in entries.iter().enumerate() {
                    let [x, y] = g.project(*gate).to_array();
                    self.text(
                        [x - 10., y - 11., 20., 22.],
                        (i + 1).to_string(),
                        13.,
                        INK,
                        TEAM[team],
                    );
                }
            }
        }
        let x = preview.min.x;
        let y = preview.max.y + 16.;
        self.block([x, y, preview.width(), 1.], RULE);
        self.block([x, y, 40., 2.], GOLD);
        self.label(
            [x, y + 6., 720., 26.],
            format!(
                "{}    /    {} km    /    {} flags    /    {} min",
                map.name,
                map.size as u32 / 1000,
                map.zones.len(),
                isle_rules::REGULATION_MINUTES
            ),
            17.,
            GOLD,
        );
        self.label([x, y + 34., 756., 22.], map.description, 14., IVORY);
        let interval = isle_rules::SCORE_TICKS / HZ;
        self.label(
            [x, y + 56., 756., 22.],
            format!(
                "Commanders capture flags. Each flag scores its marked points every {interval}s."
            ),
            14.,
            MUTED,
        );
    }

    fn connection(&mut self, g: &Game, x: f32, y: f32) {
        let (status, color) = link(g);
        let width = 328.;
        self.banner(x, y, "STELLAR SIEGE    /    CONQUEST");
        self.label(
            [x - 1., y + 30., width, 44.],
            match g.room {
                Room::Guest => "Join game",
                Room::Lan => "LAN lobby",
                _ => "Host game",
            },
            30.,
            IVORY,
        );
        self.label([x, y + 79., width, 48.], status, 15., color);
        self.block([x, y + 134., width, 1.], RULE);
        self.label([x, y + 146., width, 21.], "YOUR DECK", 12., MUTED);
        self.label(
            [x, y + 167., width, 27.],
            short(&g.chosen().name, 31),
            16.,
            IVORY,
        );
        if matches!(g.room, Room::Online | Room::Lan) && !g.view.invites.is_empty() {
            if g.with_friends() {
                self.lobby(g);
                self.label([x, y + 205., width, 92.],
                    "Send each guest a private invite. Invites expire in five minutes. Deployment opens when everyone joins.",
                    15., MUTED);
            } else {
                self.label(
                    [x, y + 205., width, 54.],
                    "Share this one-use invite privately. It expires in five minutes.",
                    15.,
                    MUTED,
                );
                self.button(
                    [x, y + 271., width, 42.],
                    "Copy invite",
                    Action::Copy(1),
                    true,
                );
            }
        }
        self.small(
            [x, y + 332., width, 38.],
            "Back to menu",
            Action::Leave,
            false,
        );
    }

    pub(super) fn result(&mut self, g: &Game) {
        let s = g.state();
        let x = (g.size.x - 534.) * 0.5;
        let y = (g.size.y - 386.) * 0.5;
        self.block([x, y, 534., 386.], INK);
        let left = x + 24.;
        self.banner(
            left,
            y + 16.,
            format!("{}    /    R{:02}", g.map().name, s.round),
        );
        self.text(
            [left + 351., y + 16., 135., 24.],
            format!("{}   elapsed", board::clock(s.tick)),
            14.,
            MUTED,
            CLEAR,
        );

        let title = if s.phase == Phase::Finished {
            match s.winner {
                Some(w) if w == g.team() => "Victory",
                Some(_) => "Defeat",
                None => "Draw",
            }
        } else if g.view.error.is_some() {
            "Connection ended"
        } else {
            "Match paused"
        };
        self.text([left, y + 42., 486., 49.], title, 34., IVORY, CLEAR);
        for (team, color) in TEAM.into_iter().enumerate() {
            let x = left + team as f32 * 252.;
            let side = if team == g.team() {
                format!("{}    /    YOU", SIDE[team])
            } else {
                SIDE[team].to_owned()
            };
            self.text([x, y + 99., 234., 21.], side, 14., color, CLEAR);
            self.text(
                [x, y + 120., 234., 42.],
                s.scores[team].to_string(),
                34.,
                IVORY,
                CLEAR,
            );
            self.block([x, y + 165., 234., 3.], RULE);
            let progress = s.scores[team].min(s.goal()) as f32 / s.goal() as f32;
            if progress > 0. {
                self.block([x, y + 165., (234. * progress).max(1.), 3.], color);
            }
            let flags = s.zones.iter().filter(|z| z.owner == Some(team)).count();
            self.text(
                [x, y + 174., 234., 23.],
                format!("Flags  {flags}    /    Units lost  {}", s.kills[1 - team]),
                14.,
                MUTED,
                CLEAR,
            );
        }

        self.block([left, y + 209., 486., 1.], RULE);
        let when =
            |time: Option<u32>| time.map_or_else(|| "—".to_string(), |t| board::clock(t * HZ));
        for (i, (name, value)) in [
            ("First order", when(g.history.first_order)),
            ("First contest", when(g.history.first_contest)),
            ("Lead changes", g.history.lead_changes.to_string()),
        ]
        .into_iter()
        .enumerate()
        {
            let x = left + i as f32 * 162.;
            self.text([x, y + 220., 162., 19.], name, 13., MUTED, CLEAR);
            self.text([x, y + 239., 162., 24.], value, 17., IVORY, CLEAR);
        }

        let vote = [left, y + 278., 486., 42.];
        if !g.view.connected {
            self.text(vote, &g.view.status, 14., MUTED, NAVY);
        } else if s.ready[g.seat()] {
            self.text(
                vote,
                format!(
                    "Rematch votes    {}    /    Waiting for others",
                    ready_count(g)
                ),
                14.,
                GREEN,
                NAVY,
            );
        } else {
            self.button(
                vote,
                &format!("Rematch as {}     [Enter]", SIDE[1 - g.team()]),
                Action::Vote,
                true,
            );
        }
        let replay = [left, y + 328., 239., 36.];
        if g.history.frames.is_empty() {
            self.disabled(replay, "Replay unavailable");
        } else {
            self.small(replay, "Tactical replay", Action::Replay, false);
        }
        self.small(
            [left + 247., y + 328., 239., 36.],
            "Main menu",
            Action::Leave,
            false,
        );
    }
}

// Extra invitees have their own votes. Automated seats do not vote.
pub(super) fn ready_count(g: &Game) -> String {
    let s = g.state();
    let guests = s.cpu.iter().filter(|c| c.human);
    let ready = guests.clone().filter(|c| c.ready).count() + s.ready.iter().filter(|r| **r).count();
    format!("{ready} / {}", guests.count() + 2)
}

#[cfg(test)]
mod tests;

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
            Room::Home => self.home(g, x, (g.size.y - 353.) * 0.5),
            _ if g.in_lobby() => self.battle_setup(g, x, (g.size.y - 520.) * 0.5),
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
            &g.key_hint("Play     [{Accept}]"),
            Action::Setup,
            true,
        );
        self.button([x, y + 211., width, 36.], "Armoury", Action::Editor, false);
        self.update_row([x, y + 253., width, 36.], g.updater.status());
        self.block([x, y + 307., width, 1.], RULE);
        for (offset, w, title, action) in [
            (0., 92., "Settings", Action::Settings),
            (96., 134., "{Guide}   Guide", Action::Guide(Some(0))),
            (234., 76., "Quit", Action::Exit),
        ] {
            self.text(
                [x + offset, y + 319., w, 34.],
                g.key_hint(title),
                14.,
                MUTED,
                CLEAR,
            )
            .action = Some(action);
        }
    }

    fn update_row(&mut self, rect: [f32; 4], status: &crate::update::Status) {
        use crate::update::Status;
        let [x, y, width, height] = rect;
        let main = [x, y, width - 106., height];
        let side = [x + width - 100., y, 100., height];
        match status {
            Status::Idle => self.button(rect, "Update", Action::Update, false),
            Status::Checking | Status::Downloading(_) => {
                if let Status::Downloading(percent) = status {
                    self.text(main, format!("Downloading   {percent}%"), 14., IVORY, NAVY);
                    let bottom = y + height - 3.;
                    self.block([x, bottom, main[2], 3.], RULE);
                    if *percent > 0 {
                        self.block([x, bottom, main[2] * f32::from(*percent) / 100., 3.], GREEN);
                    }
                } else {
                    self.text(main, "Checking for updates…", 14., MUTED, NAVY);
                }
                self.small(side, "Cancel", Action::CancelUpdate, false);
            }
            Status::Available(version) | Status::Ready(version) => {
                let (caption, dismiss) = if matches!(status, Status::Ready(_)) {
                    (format!("Restart & update   ·   v{version}"), "Discard")
                } else {
                    (format!("Install v{version}"), "Later")
                };
                self.text(main, caption, 14., GREEN, RAISED).action = Some(Action::Update);
                self.small(side, dismiss, Action::CancelUpdate, false);
            }
            Status::Current => {
                self.text(main, "Up to date", 14., GREEN, NAVY);
                self.small(side, "Check again", Action::Update, false);
            }
            Status::Failed(reason) => {
                self.text(main, *reason, 14., GOLD, NAVY);
                self.small(side, "Retry", Action::Update, false);
            }
        }
    }

    fn battle_setup(&mut self, g: &Game, x: f32, y: f32) {
        let setup = g.room == Room::Setup;
        let host = g.view.host_lobby;
        let side = g.lobby_team();
        let width = 328.;
        self.banner(x, y, "STELLAR SIEGE    /    CONQUEST");
        self.label([x - 1., y + 29., width, 42.], "Game lobby", 30., IVORY);
        self.label([x, y + 83., 120., 20.], "BATTLEFIELD", 12., MUTED);
        self.block([x + 103., y + 93., width - 103., 1.], RULE);
        let (map_step, height) = if setup { (39., 36.) } else { (33., 32.) };
        for i in 0..maps::COUNT {
            let map = maps::get(i);
            let top = y + 108. + i as f32 * map_step;
            let selected = g.map_id() == i;
            let row = self.text(
                [x, top, width, height],
                format!("   {}", map.name),
                15.,
                if selected { GOLD } else { IVORY },
                if selected { SELECTED } else { CLEAR },
            );
            row.left = true;
            row.action = (setup || host).then_some(Action::Board(i));
            self.text(
                [x + width - 74., top, 74., height],
                format!("{} flags", map.zones.len()),
                13.,
                MUTED,
                CLEAR,
            );
            if selected {
                self.block([x, top + 3., 3., height - 6.], GOLD);
            }
        }
        let deck = g.chosen();
        let top = y + if setup { 328. } else { 285. };
        self.label(
            [x, top, width - 92., 20.],
            format!("{}    /    YOUR DECK", SIDE[side]),
            12.,
            TEAM[side],
        );
        let (faction, tint) = faction_style(deck.division);
        self.text([x + width - 92., top, 92., 20.], faction, 13., tint, NAVY);
        self.small([x, top + 22., 32., 32.], "‹", Action::Deck(-1), false);
        self.text(
            [x + 34., top + 22., width - 68., 32.],
            format!("{}  ▾", short(&deck.name, 28)),
            14.,
            IVORY,
            NAVY,
        )
        .action = Some(Action::DeckMenu(0));
        self.small(
            [x + width - 32., top + 22., 32., 32.],
            "›",
            Action::Deck(1),
            false,
        );
        if setup {
            self.small([x, y + 398., width, 38.], "Armoury", Action::Editor, false);
        } else {
            self.label([x, y + 347., width, 20.], "ROOM STATUS", 12., MUTED);
            self.label([x, y + 367., width, 32.], &g.view.status, 15., GREEN);
            let hint = if host {
                if g.view.local_only {
                    "Local network only. Share invites privately."
                } else {
                    "Share each invite privately. Invites last five minutes."
                }
            } else {
                "Choose your deck while the host sets up the game."
            };
            self.label([x, y + 410., width, 44.], hint, 14., MUTED);
        }
        self.block([x, y + 464., width, 1.], RULE);
        self.small(
            [x, y + 478., 85., 42.],
            if setup { "Back" } else { "Leave" },
            if setup { Action::Back } else { Action::Leave },
            false,
        );
        let rect = [x + 93., y + 478., width - 93., 42.];
        if setup {
            let title = if g.with_friends() {
                "Create invites   [{Accept}]"
            } else {
                "Deploy   [{Accept}]"
            };
            if g.with_friends() || g.teams_filled() {
                self.button(
                    rect,
                    &g.key_hint(title),
                    Action::Launch(g.setup_room()),
                    true,
                );
            } else {
                self.disabled(rect, "Fill both teams");
            }
        } else if g.view.can_deploy {
            self.button(
                rect,
                &g.key_hint("Open deployment  [{Accept}]"),
                Action::OpenDeployment,
                true,
            );
        } else {
            self.disabled(
                rect,
                if !g.teams_filled() {
                    "Fill both teams"
                } else if host {
                    "Waiting for guests"
                } else {
                    "Waiting for host"
                },
            );
        }

        // Keep the top controls and briefing close to the square map when
        // the window is tall enough that its width limits the projection.
        let field = g.field_rect();
        let preview = Rect::from_center_size(
            field.center(),
            vec2(field.width().min(756.), field.size().min_element()),
        );
        let roster_x = x + 356.;
        self.team_setup(g, roster_x, y);
        let right = preview.max.x;
        let toolbar = preview.min.y - 43.;
        if setup {
            self.small(
                [right - 225., toolbar, 225., 34.],
                g.key_hint("Paste invite & join   [{Join}]"),
                Action::Join,
                false,
            );
        }
        self.briefing(g, preview);
        if let Some(side) = g.deck_menu {
            self.suspend_controls();
            let decks = g.armoury.decks();
            let (x, y, title, selected) = if side == 0 {
                self.block([x, y + 16., width, 422.], INK);
                (x, y, "Choose your deck", g.armoury.selected)
            } else {
                (roster_x + 24., y + 24., "Choose CPU deck", g.opponent)
            };
            self.label([x + 8., y + 18., 220., 32.], title, 16., GOLD);
            self.small(
                [x + 244., y + 18., 80., 32.],
                "Close",
                Action::DeckPage(0),
                false,
            );
            for (i, d) in decks.iter().enumerate().skip(10 * g.deck_page).take(10) {
                self.small(
                    [x, y + 55. + (i % 10) as f32 * 34., width, 32.],
                    format!(
                        "{}   /   {}",
                        faction_style(d.division).0,
                        short(&d.name, 30)
                    ),
                    Action::DeckPick(side, i),
                    i == selected,
                );
            }
            if decks.len() > 10 {
                self.small(
                    [x, y + 398., 150., 32.],
                    "Previous",
                    Action::DeckPage(-1),
                    false,
                );
                self.small(
                    [x + 162., y + 398., 150., 32.],
                    "Next",
                    Action::DeckPage(1),
                    false,
                );
            }
        }
    }

    fn briefing(&mut self, g: &Game, preview: Rect) {
        let map = g.map();
        let mut occupied = Vec::new();
        for (team, entries) in map.entries.iter().enumerate() {
            for (i, gate) in entries.iter().enumerate() {
                let p = g.project(*gate);
                let rect = Rect::from_center_size(p, vec2(20., 22.));
                occupied.push(rect);
                self.text(
                    [rect.min.x, rect.min.y, 20., 22.],
                    (i + 1).to_string(),
                    13.,
                    INK,
                    TEAM[team],
                );
            }
        }
        // Keep the flag inside its label, even on a small setup preview.
        // The two central objectives on Iron Basin need opposite offsets.
        for z in &map.zones {
            let p = g.project(z.pos);
            let size = vec2(36. + 6. * z.name.len() as f32, 22.);
            let rect = [0., 0.2, -0.2, 0.35, -0.35, 0.47, -0.47]
                .into_iter()
                .flat_map(|dx| [0., 0.4, -0.4].map(move |dy| vec2(dx, dy)))
                .map(|offset| Rect::from_center_size(p + offset * size, size))
                .find(|r| {
                    r.min.x >= preview.min.x - 10.
                        && r.max.x <= preview.max.x + 10.
                        && occupied
                            .iter()
                            .all(|o| o.inflate(1.).intersect(*r).area() == 0.)
                })
                .unwrap_or_else(|| Rect::from_center_size(p, size));
            occupied.push(rect);
            self.text(
                [rect.min.x, rect.min.y, size.x, size.y],
                format!("{}  +{}", z.name, z.points),
                12.,
                IVORY,
                INK,
            );
        }
        let x = preview.min.x;
        let y = preview.max.y + 11.;
        self.block([x, y, preview.width(), 1.], RULE);
        self.block([x, y, 40., 2.], GOLD);
        self.label(
            [x, y + 6., preview.width(), 26.],
            format!(
                "{}    /    {} km    /    {} flags    /    {} min",
                map.name,
                map.size as u32 / 1000,
                map.zones.len(),
                isle_rules::REGULATION_MINUTES
            ),
            16.,
            GOLD,
        );
        self.label(
            [x, y + 34., preview.width(), 36.],
            map.description,
            13.,
            IVORY,
        );
        let interval = isle_rules::SCORE_TICKS / HZ;
        self.label(
            [x, y + 72., preview.width(), 27.],
            format!("Commanders capture flags. Each scores every {interval}s."),
            14.,
            MUTED,
        );
    }

    fn connection(&mut self, g: &Game, x: f32, y: f32) {
        let (status, color) = link(g);
        let width = 328.;
        self.banner(x, y, "STELLAR SIEGE    /    CONQUEST");
        self.label([x - 1., y + 30., width, 44.], "Game lobby", 30., IVORY);
        self.label([x, y + 79., width, 48.], status, 15., color);
        self.block([x, y + 134., width, 1.], RULE);
        self.label([x, y + 146., width - 92., 21.], "YOUR DECK", 12., MUTED);
        let (faction, tint) = faction_style(g.chosen().division);
        self.text(
            [x + width - 92., y + 146., 92., 21.],
            faction,
            13.,
            tint,
            NAVY,
        );
        self.label(
            [x, y + 167., width, 27.],
            short(&g.chosen().name, 31),
            16.,
            IVORY,
        );
        // Match setup and the map reappear as soon as Iroh confirms the room.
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
                &format!(
                    "Rematch as {}     [{}]",
                    SIDE[1 - g.team()],
                    g.key_label(Hotkey::Accept)
                ),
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

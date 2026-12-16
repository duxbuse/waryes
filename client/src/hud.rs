pub mod armoury;
mod board;
mod guide;
mod minimap;
mod preferences;
mod teams;

use super::{Action, Command, Game, Mode, Room};
use bevy::prelude::*;
pub(super) use board::{mini, panel_at, roster_area};
use isle_net::Path;
use isle_rules::{HZ, Phase, catalog::catalog, maps};

const INK: u32 = 0x101820;
const NAVY: u32 = 0x1e2a35;
const RAISED: u32 = 0x304250;
const IVORY: u32 = 0xf7f4e7;
const MUTED: u32 = 0xaac0c6;
const GOLD: u32 = 0xf9c472;
const GREEN: u32 = 0x88e3ad;
const TEAM: [u32; 2] = [0x5cd2ff, 0xff856a];
const CLEAR: u32 = 0x1000000;
const SIDE: [&str; 2] = ["AZURE", "EMBER"];

fn color(hex: u32) -> Color {
    if hex == CLEAR {
        Color::NONE
    } else {
        Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
    }
}

#[derive(Resource)]
pub(crate) struct Typeface(Handle<Font>);

pub fn setup(mut commands: Commands, mut fonts: ResMut<Assets<Font>>) {
    let font = Font::from_bytes(include_bytes!("../fonts/DejaVuSansCondensed-Bold.ttf").to_vec());
    commands.insert_resource(Typeface(fonts.add(font)));
}

#[derive(PartialEq)]
pub(crate) struct Item {
    pub rect: Rect,
    pub action: Option<Action>,
    content: String,
    size: f32,
    ink: u32,
    fill: u32,
    left: bool,
    minimap: Option<usize>,
    fog: Option<Handle<Image>>,
}

#[derive(Default)]
struct Layout(Vec<Item>);

impl Layout {
    fn text(
        &mut self,
        [x, y, w, h]: [f32; 4],
        text: impl Into<String>,
        size: f32,
        ink: u32,
        fill: u32,
    ) -> &mut Item {
        self.0.push(Item {
            rect: Rect::new(x, y, x + w, y + h),
            action: None,
            content: text.into(),
            size,
            ink,
            fill,
            left: false,
            minimap: None,
            fog: None,
        });
        self.0.last_mut().unwrap()
    }
    fn label(&mut self, rect: [f32; 4], text: impl Into<String>, size: f32, ink: u32) {
        self.text(rect, text, size, ink, CLEAR).left = true;
    }
    fn block(&mut self, rect: [f32; 4], fill: u32) {
        self.text(rect, "", 1., IVORY, fill);
    }
    fn button(&mut self, rect: [f32; 4], title: &str, action: Action, primary: bool) {
        let (fg, bg) = if primary {
            (INK, GOLD)
        } else {
            (IVORY, RAISED)
        };
        self.text(rect, title, 16., fg, bg).action = Some(action);
    }
}
fn link(g: &Game) -> (String, u32) {
    if g.room == Room::Practice {
        return ("CPU  /  OFFLINE".into(), GREEN);
    }
    let tint = match g.view.path {
        Path::Waiting => MUTED,
        Path::Relay => GOLD,
        Path::Direct => GREEN,
    };
    let mut line = g.view.status.clone();
    if let Some(ms) = g.view.rtt_ms {
        if ms == 0 {
            line.push_str("   /   <1 ms");
        } else {
            line.push_str(&format!("   /   {ms} ms"));
        }
    }
    (line, tint)
}

#[derive(Default)]
pub(crate) struct Panels(Vec<(Entity, Entity, Item)>);

// Stable slots keep the HUD in the UI tree while markers and the clock move.
pub fn paint(
    g: Res<Game>,
    font: Res<Typeface>,
    mut slots: Local<Panels>,
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut maps: Local<[Option<Handle<Image>>; maps::COUNT]>,
) {
    let items = layout(&g);
    while slots.0.len() > items.len() {
        commands.entity(slots.0.pop().unwrap().0).despawn();
    }
    for (i, mut item) in items.into_iter().enumerate() {
        if item.action.is_some() && g.cursor.is_some_and(|p| item.rect.contains(p)) {
            if item.content.is_empty() {
                item.fill = RAISED;
            } else {
                item.fill = if item.fill == GOLD { IVORY } else { GOLD };
                item.ink = INK;
            }
        }
        let previous = slots.0.get(i);
        if previous.is_some_and(|(_, _, last)| *last == item) {
            continue;
        }
        let (panel, text) = if let Some((panel, text, _)) = previous {
            (*panel, *text)
        } else {
            let panel = commands.spawn(ZIndex(i as i32)).id();
            let text = commands.spawn(ChildOf(panel)).id();
            (panel, text)
        };
        let r = item.rect;
        commands.entity(panel).insert((
            Node {
                position_type: PositionType::Absolute,
                left: px(r.min.x),
                top: px(r.min.y),
                width: px(r.width()),
                height: px(r.height()),
                align_items: AlignItems::Center,
                justify_content: if item.left {
                    JustifyContent::Start
                } else {
                    JustifyContent::Center
                },
                border_radius: BorderRadius::all(px(5.)),
                ..default()
            },
            BackgroundColor(color(item.fill)),
        ));
        if let Some(id) = item.minimap {
            let handle = maps[id].get_or_insert_with(|| images.add(minimap::image(id)));
            commands
                .entity(panel)
                .insert(ImageNode::new(handle.clone()));
        } else if let Some(handle) = &item.fog {
            commands
                .entity(panel)
                .insert(ImageNode::new(handle.clone()));
        } else if previous.is_some_and(|(_, _, last)| last.minimap.is_some() || last.fog.is_some())
        {
            commands.entity(panel).remove::<ImageNode>();
        }
        if previous.is_none_or(|(_, _, last)| {
            last.content != item.content || last.size != item.size || last.ink != item.ink
        }) {
            commands.entity(text).insert((
                Text::new(&item.content),
                TextFont {
                    font: font.0.clone().into(),
                    font_size: FontSize::Px(item.size),
                    ..default()
                },
                TextColor(color(item.ink)),
            ));
        }
        if let Some(slot) = slots.0.get_mut(i) {
            slot.2 = item;
        } else {
            slots.0.push((panel, text, item));
        }
    }
}

fn short(name: &str, limit: usize) -> String {
    if name.chars().count() <= limit {
        name.to_owned()
    } else {
        name.chars().take(limit - 1).chain(['…']).collect()
    }
}
impl Layout {
    fn small(&mut self, rect: [f32; 4], title: impl Into<String>, action: Action, primary: bool) {
        let (ink, fill) = if primary {
            (INK, GOLD)
        } else {
            (IVORY, RAISED)
        };
        self.text(rect, title, 14., ink, fill).action = Some(action);
    }
    fn menu(&mut self, g: &Game) {
        let x = 38.;
        let y = (g.size.y - 612.) * 0.5;
        self.block([x, y, 403., 612.], INK);
        self.block([x + 28., y + 28., 43., 4.], GOLD);
        self.label(
            [x + 83., y + 14., 271., 32.],
            concat!("CONQUEST    /    v", env!("CARGO_PKG_VERSION")),
            15.,
            GOLD,
        );
        if g.room == Room::Home {
            self.small(
                [x + 276., y + 13., 101., 33.],
                "F2   Guide",
                Action::Guide(Some(0)),
                false,
            );
            self.label([x + 24., y + 65., 350., 68.], "STELLAR", 66., IVORY);
            self.label([x + 24., y + 122., 350., 68.], "SIEGE", 66., IVORY);
            self.label(
                [x + 29., y + 207., 350., 29.],
                "ASHFALL   /   FIVE BATTLEFIELDS",
                16.,
                MUTED,
            );
            self.button(
                [x + 28., y + 262., 347., 53.],
                "Skirmish",
                Action::Setup,
                true,
            );
            self.button(
                [x + 28., y + 325., 347., 49.],
                "Armoury",
                Action::Editor,
                false,
            );
            self.button(
                [x + 28., y + 384., 347., 49.],
                "Host game",
                Action::Launch(Room::Online),
                false,
            );
            self.button(
                [x + 28., y + 443., 347., 49.],
                "Paste invite & join",
                Action::Join,
                false,
            );
            self.small(
                [x + 28., y + 502., 116., 41.],
                "Host on LAN",
                Action::Launch(Room::Lan),
                false,
            );
            self.small(
                [x + 152., y + 502., 119., 41.],
                "Settings",
                Action::Settings,
                false,
            );
            self.small([x + 279., y + 502., 96., 41.], "Quit", Action::Exit, false);
            self.text(
                [x + 28., y + 555., 347., 34.],
                format!("{}    /    {}", g.map().name, short(&g.chosen().name, 20)),
                13.,
                MUTED,
                NAVY,
            )
            .action = Some(Action::Setup);
        } else if g.room == Room::Setup {
            self.label([x + 26., y + 53., 350., 56.], "Battle setup", 36., IVORY);
            self.label([x + 28., y + 112., 300., 25.], "BATTLEFIELD", 13., MUTED);
            for i in 0..maps::COUNT {
                let map = maps::get(i);
                self.small(
                    [x + 28., y + 141. + i as f32 * 38., 347., 33.],
                    format!("{}     /     {} km", map.name, map.size as u32 / 1000),
                    Action::Board(i),
                    g.board == i,
                );
            }
            for (i, title, deck) in [
                (0, "YOUR DECK", g.chosen()),
                (1, "CPU DECK", g.cpu_deck(g.opponent)),
            ] {
                let top = y + 334. + i as f32 * 68.;
                self.label([x + 28., top, 160., 23.], title, 13., MUTED);
                let action = |d| {
                    if i == 0 {
                        Action::Deck(d)
                    } else {
                        Action::Opponent(d)
                    }
                };
                self.small([x + 28., top + 24., 34., 35.], "‹", action(-1), false);
                self.text(
                    [x + 66., top + 24., 271., 35.],
                    short(&deck.name, 31),
                    14.,
                    IVORY,
                    NAVY,
                );
                self.small([x + 341., top + 24., 34., 35.], "›", action(1), false);
            }
            self.small(
                [x + 28., y + 477., 160., 37.],
                ["Easy", "Medium", "Hard"][g.difficulty],
                Action::Difficulty,
                false,
            );
            self.small(
                [x + 196., y + 477., 179., 37.],
                "Armoury",
                Action::Editor,
                false,
            );
            self.small([x + 28., y + 531., 97., 52.], "Back", Action::Back, false);
            self.button(
                [x + 134., y + 531., 241., 52.],
                if g.with_friends() {
                    "Host online"
                } else {
                    "Deploy vs CPU"
                },
                Action::Launch(if g.with_friends() {
                    Room::Online
                } else {
                    Room::Practice
                }),
                true,
            );
            self.team_setup(g);
            let width = (g.size.x - 510.).min(790.);
            let x = g.size.x - width - 35.;
            self.block([x, g.size.y - 117., width, 93.], INK);
            self.label(
                [x + 18., g.size.y - 111., width - 36., 33.],
                format!(
                    "{}    /    {} flags    /    {} min",
                    g.map().name,
                    g.map().zones.len(),
                    isle_rules::REGULATION_MINUTES
                ),
                20.,
                GOLD,
            );
            self.label(
                [x + 18., g.size.y - 79., width - 36., 47.],
                g.map().description,
                15.,
                IVORY,
            );
            self.small(
                [g.size.x - 338., 22., 150., 39.],
                "Host online",
                Action::Launch(Room::Online),
                false,
            );
            self.small(
                [g.size.x - 180., 22., 145., 39.],
                "Host on LAN",
                Action::Launch(Room::Lan),
                false,
            );
        } else {
            let (status, color) = link(g);
            self.label(
                [x + 28., y + 63., 350., 58.],
                match g.room {
                    Room::Guest => "Join game",
                    Room::Lan => "LAN lobby",
                    _ => "Host game",
                },
                36.,
                IVORY,
            );
            self.label([x + 28., y + 139., 346., 67.], status, 17., color);
            self.label(
                [x + 28., y + 211., 346., 57.],
                short(&g.chosen().name, 36),
                16.,
                IVORY,
            );
            if matches!(g.room, Room::Online | Room::Lan) && !g.view.invites.is_empty() {
                if g.with_friends() {
                    self.lobby(g);
                    self.label([x+28.,y+289.,350.,116.],"Copy one invite per guest. Send each privately. They expire in five minutes. Deployment opens when everyone joins.",16.,MUTED);
                } else {
                    self.label(
                        [x + 28., y + 279., 350., 80.],
                        "Share this one-use invite privately. It expires in five minutes.",
                        17.,
                        MUTED,
                    );
                    self.button(
                        [x + 28., y + 389., 347., 53.],
                        "Copy invite",
                        Action::Copy(1),
                        true,
                    );
                }
            }
            self.button(
                [x + 28., y + 529., 347., 49.],
                "Back to menu",
                Action::Leave,
                false,
            );
        }
    }
    fn pause(&mut self, g: &Game) {
        let x = g.size.x * 0.5 - 308.;
        let y = g.size.y * 0.5 - 244.;
        self.block([x, y, 616., 488.], INK);
        self.label([x + 26., y + 15., 370., 49.], "Match menu", 28., GOLD);
        self.small(
            [x + 395., y + 23., 195., 37.],
            "F2   Field guide",
            Action::Guide(Some(0)),
            false,
        );
        self.label(
            [x + 26., y + 62., 570., 28.],
            if g.room == Room::Practice {
                "Solo play paused"
            } else {
                "Online battle continues"
            },
            16.,
            MUTED,
        );
        for (i, line) in [
            "P deploys your starter. Right-click a flag to plan an advance.",
            "Hold a zone for 3s. Captured flags pay every 4s until contested.",
            "Drag a selection. Ctrl+number saves it. Shift queues orders.",
            "A attack move   •   F fast move   •   R reverse   •   S stop",
            "E unload   •   D dig in   •   H hold fire until attacked",
            "Right-click a friendly transport to board. X sells empty carriers.",
            "G occupy a building   •   U exit   •   W plan a wave",
            "Tab cycles types. Shift+Tab inspects. Home fits the map.",
            "Space pauses solo play. F2 opens the field guide.",
        ]
        .iter()
        .enumerate()
        {
            self.label(
                [x + 26., y + 103. + i as f32 * 31., 566., 27.],
                *line,
                15.,
                IVORY,
            );
        }
        self.small(
            [x + 26., y + 418., 131., 44.],
            "Settings",
            Action::Settings,
            false,
        );
        let playing = g.view.state.phase == Phase::Playing && g.history.cursor.is_none();
        self.small(
            [x + 165., y + 418., 157., 44.],
            if playing { "Forfeit" } else { "Leave game" },
            if playing {
                Action::Forfeit
            } else {
                Action::Leave
            },
            false,
        );
        self.button(
            [x + 330., y + 418., 260., 44.],
            "Resume",
            Action::Resume,
            true,
        );
    }
    fn result(&mut self, g: &Game) {
        let s = g.state();
        let x = (g.size.x - 478.) * 0.5;
        let y = (g.size.y - 342.) * 0.5;
        self.block([x, y, 478., 342.], INK);
        self.block([x + 24., y + 20., 430., 3.], GOLD);
        if !g.view.connected {
            self.text(
                [x, y + 43., 478., 55.],
                if g.view.error.is_some() {
                    "Connection ended"
                } else {
                    "Match paused"
                },
                27.,
                IVORY,
                CLEAR,
            );
            self.text(
                [x + 24., y + 112., 430., 69.],
                &g.view.status,
                16.,
                MUTED,
                CLEAR,
            );
        } else {
            self.text(
                [x, y + 33., 478., 60.],
                match s.winner {
                    Some(w) if w == g.team() => "Victory",
                    Some(_) => "Defeat",
                    None => "Draw",
                },
                36.,
                IVORY,
                CLEAR,
            );
            self.text(
                [x, y + 96., 478., 44.],
                format!("AZURE   {}     /     {}   EMBER", s.scores[0], s.scores[1]),
                22.,
                GOLD,
                CLEAR,
            );
            self.text(
                [x, y + 141., 478., 34.],
                format!(
                    "Units lost    {}   /   {}      •      {}s elapsed",
                    s.kills[1],
                    s.kills[0],
                    s.tick / HZ
                ),
                15.,
                MUTED,
                CLEAR,
            );
            let when = |v: Option<u32>| v.map_or("—".to_string(), |s| format!("{s}s"));
            self.text(
                [x + 12., y + 170., 454., 30.],
                format!(
                    "First order  {}    •    First contest  {}    •    Lead changes  {}",
                    when(g.history.first_order),
                    when(g.history.first_contest),
                    g.history.lead_changes
                ),
                12.,
                MUTED,
                CLEAR,
            );
            if s.ready[g.seat()] {
                self.text(
                    [x + 24., y + 205., 430., 49.],
                    "Waiting for the other commander",
                    15.,
                    GREEN,
                    NAVY,
                );
            } else {
                self.button(
                    [x + 24., y + 205., 430., 49.],
                    "Play again   /   Swap sides",
                    Action::Vote,
                    true,
                );
            }
        }
        self.small(
            [x + 24., y + 268., 221., 46.],
            "Tactical replay",
            Action::Replay,
            false,
        );
        self.small(
            [x + 253., y + 268., 201., 46.],
            "Main menu",
            Action::Leave,
            false,
        );
    }
}

pub(crate) fn layout(g: &Game) -> Vec<Item> {
    let mut l = Layout::default();
    if g.room == Room::Editor {
        armoury::draw(&mut l, g);
    } else if !g.field_open() {
        l.menu(g);
    } else {
        l.board(g);
    }
    let result = g.field_open()
        && (g.state().phase == Phase::Finished || !g.view.connected)
        && g.history.cursor.is_none();
    if g.options || g.confirm || result {
        for i in &mut l.0 {
            i.action = None;
        }
        if g.options {
            l.preferences(g);
        } else if g.confirm {
            l.pause(g);
        } else {
            l.result(g);
        }
    } else if g.notice_time > 0. {
        l.text(
            [
                g.size.x * 0.5 - 221.,
                (if g.field_open() {
                    g.field_rect().max.y
                } else {
                    g.size.y - 101.
                }) - 49.,
                442.,
                39.,
            ],
            &g.notice,
            15.,
            GOLD,
            INK,
        );
    }
    if g.guide.is_some() {
        l.guide(g);
    }
    l.diagnostics(g);
    l.0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unit_badges_never_cover_the_flag_buttons() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.perform(Action::Starter);
        g.perform(Action::ResetView);
        let pos = g.map().zones[0].pos;
        g.view.state.units[0].pos = pos;
        let items = layout(&g);
        for item in items
            .iter()
            .filter(|i| matches!(i.action, Some(Action::Select(_))))
        {
            assert!(
                !items
                    .iter()
                    .filter(|j| matches!(j.action, Some(Action::Target(_))))
                    .any(|j| j.rect.intersect(item.rect).area() > 0.)
            );
        }
    }
    #[test]
    fn the_starter_button_is_single_use_until_reset() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        let available = |g: &Game| layout(g).iter().any(|i| i.action == Some(Action::Starter));
        assert!(available(&g));
        g.perform(Action::Starter);
        assert!(!available(&g));
        g.perform(Action::Reset);
        assert!(available(&g));
    }
}

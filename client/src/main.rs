//! Native Stellar Siege. Gameplay data and simulation live in isle-rules.
//! Only a seat's filtered state ever reaches the board, HUD and replay.
mod camera;
mod controls;
mod field;
mod fog;
mod hud;
mod orders;
mod replay;
use replay::History;
#[cfg(feature = "playtest")]
mod playtest;
mod settings;
mod sight;
mod terrain;
#[cfg(test)]
mod tests;

use bevy::{prelude::*, window::WindowResizeConstraints};
use hud::armoury::{Armoury, Edit};
use isle_net::{Session, View};
use isle_rules::{
    Action as Command, HZ, Order, Phase, Point, Reinforcement, State, Travel, Unit,
    catalog::{Deck, catalog},
    maps,
};
use settings::Settings;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Default, PartialEq)]
enum Room {
    #[default]
    Home,
    Setup,
    Editor,
    Practice,
    Online,
    Lan,
    Guest,
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Mode {
    #[default]
    Move,
    Fast,
    Reverse,
    Attack,
    Garrison,
}

#[derive(Clone, Copy, PartialEq)]
enum Action {
    Back,
    Setup,
    Editor,
    Armoury(Edit),
    Settings,
    Guide(Option<usize>),
    Adjust(usize, i32),
    Exit,
    Menu,
    Resume,
    Leave,
    Forfeit,
    Board(usize),
    Deck(i32),
    Opponent(i32),
    Difficulty,
    Teams,
    ToggleCpu(usize, usize),
    ToggleFriend(usize, usize),
    CpuDeck(usize, usize, i32),
    CpuLevel(usize, usize),
    Launch(Room),
    Join,
    Copy(usize),
    Vote,
    Select(u32),
    All,
    Clear,
    ResetView,
    Inspect,
    Page(i32),
    Category(usize),
    Card(usize),
    Starter,
    Group(usize),
    Reset,
    Plan,
    ConfirmWave,
    ClearWave,
    Undo,
    DropOrder(usize),
    WavePage(i32),
    Gate(Option<usize>),
    Mode(Mode),
    Command(Command),
    Zoom(f32),
    Speed,
    Pause,
    Replay,
    Seek(i32),
    Scrub,
    EndReplay,
    Focus(Point),
    Target(Point),
}

#[derive(Default)]
struct Wave {
    items: Vec<Reinforcement>,
    page: usize,
    editing: bool,
    confirmed: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum SeatKind {
    Closed,
    Cpu,
    Friend,
}

#[derive(Clone, Copy)]
struct Seat {
    kind: SeatKind,
    deck: usize,
    difficulty: usize,
}

#[derive(Resource)]
struct Game {
    room: Room,
    board: usize,
    opponent: usize,
    difficulty: usize,
    teams: bool,
    extra: [[Seat; 4]; 2],
    armoury: Armoury,
    settings: Settings,
    options: bool,
    diagnostics: Option<String>,
    session: Option<Session>,
    sim: Option<State>,
    view: View,
    selected: Vec<u32>,
    groups: [Vec<u32>; 10],
    buying: Option<usize>,
    pending_group: Vec<usize>,
    wave: Wave,
    gate: Option<usize>,
    guide: Option<usize>,
    mode: Mode,
    category: usize,
    page: usize,
    focus: Vec2,
    zoom: f32,
    opening_view: bool,
    cursor: Option<Vec2>,
    sight: Option<sight::Preview>,
    fog_texture: Option<Handle<Image>>,
    drag: Option<Vec2>,
    gestures: controls::Gestures,
    size: Vec2,
    confirm: bool,
    paused: bool,
    speed: u32,
    notice: String,
    notice_time: f32,
    history: History,
    /// New purchases can appear several frames after a remote order.
    selecting: Option<u32>,
    guest_initialized: bool,
    displayed: HashMap<u32, Vec2>,
}

impl Default for Game {
    fn default() -> Self {
        Self {
            room: Room::Home,
            board: 0,
            opponent: 4,
            difficulty: 1,
            teams: false,
            extra: std::array::from_fn(|side| {
                std::array::from_fn(|i| Seat {
                    kind: SeatKind::Closed,
                    deck: side * 4 + (i + 1) % 4,
                    difficulty: 1,
                })
            }),
            armoury: Armoury::default(),
            settings: Settings::load(),
            options: false,
            diagnostics: None,
            session: None,
            sim: None,
            view: View::default(),
            selected: vec![],
            groups: Default::default(),
            buying: None,
            pending_group: vec![],
            wave: Wave::default(),
            gate: None,
            guide: None,
            mode: Mode::Move,
            category: 0,
            page: 0,
            focus: Vec2::ZERO,
            zoom: 1.,
            opening_view: false,
            cursor: None,
            sight: None,
            fog_texture: None,
            drag: None,
            gestures: Default::default(),
            size: vec2(1280., 720.),
            confirm: false,
            paused: false,
            speed: 1,
            notice: String::new(),
            notice_time: 0.,
            history: History::default(),
            selecting: None,
            guest_initialized: false,
            displayed: HashMap::new(),
        }
    }
}

impl Game {
    fn seat(&self) -> usize {
        usize::from(self.room == Room::Guest)
    }
    fn team(&self) -> usize {
        self.view.state.team(self.seat())
    }
    fn state(&self) -> &State {
        self.history.active.as_ref().unwrap_or(&self.view.state)
    }
    fn deck(&self) -> &Deck {
        &self.state().decks[self.team()]
    }
    fn cpu_deck(&self, id: usize) -> &Deck {
        let decks = self.armoury.decks();
        &decks[id % decks.len()]
    }
    fn chosen(&self) -> &Deck {
        &self.armoury.decks()[self.armoury.selected]
    }
    fn map_id(&self) -> usize {
        if self.in_match() {
            self.view.state.map_id
        } else {
            self.board
        }
    }
    fn map(&self) -> &'static maps::Map {
        maps::get(self.map_id())
    }
    fn destroyed(&self, id: usize) -> bool {
        self.in_match() && self.state().buildings.get(id).is_some_and(|&hp| hp <= 0.)
    }
    fn in_match(&self) -> bool {
        matches!(
            self.room,
            Room::Practice | Room::Online | Room::Lan | Room::Guest
        )
    }
    fn field_open(&self) -> bool {
        self.in_match() && (self.view.connected || self.state().phase != Phase::Lobby)
    }
    fn can_order(&self) -> bool {
        self.in_match()
            && self.view.connected
            && !self.confirm
            && self.guide.is_none()
            && !self.options
            && self.history.cursor.is_none()
            && match self.state().phase {
                Phase::Playing => true,
                Phase::Lobby => {
                    !self.state().ready[self.seat()]
                        && (self.session.is_none() || self.chosen() == self.deck())
                }
                Phase::Finished => false,
            }
    }
    fn message(&mut self, msg: &str) {
        self.notice = msg.into();
        self.notice_time = 3.;
    }
    fn reset_round(&mut self) {
        self.selected.clear();
        self.groups = Default::default();
        self.gestures = Default::default();
        self.clear_task();
        self.wave = Wave::default();
        self.gate = None;
        self.guide = None;
        self.selecting = None;
        self.history = History::default();
        self.fog_texture = None;
        self.displayed.clear();
        self.confirm = false;
        self.paused = false;
        self.speed = 1;
        self.options = false;
        self.page = 0;
        self.category = 0;
        self.focus = Vec2::ZERO;
        self.zoom = 1.;
        self.opening_view = true;
        self.notice_time = 0.;
    }
    /// (authority seat index, team, slot printed in the lobby). CPU and
    /// human seats use the same sequential owner IDs after the two leaders.
    fn invited_seats(&self) -> Vec<(usize, usize, usize)> {
        let mut out = vec![(1, 1, 1)];
        let mut id = 2;
        for (team, row) in self.extra.iter().enumerate() {
            for (index, slot) in row.iter().enumerate() {
                if slot.kind == SeatKind::Closed {
                    continue;
                }
                if slot.kind == SeatKind::Friend {
                    out.push((id, team, index + 2));
                }
                id += 1;
            }
        }
        out
    }
    fn with_friends(&self) -> bool {
        self.extra
            .iter()
            .flatten()
            .any(|s| s.kind == SeatKind::Friend)
    }
    fn launch(&mut self, room: Room) {
        if room == Room::Practice && self.with_friends() {
            self.room = Room::Setup;
            self.teams = true;
            self.message("Choose Host online or LAN for human seats.");
            return;
        }
        self.reset_round();
        self.guest_initialized = false;
        self.session = None;
        self.sim = None;
        self.room = room;
        self.view = View::default();
        if !self.in_match() {
            return;
        }
        let mut s = State::default();
        s.apply(
            0,
            Order::Setup {
                map: self.board,
                difficulty: self.difficulty,
            },
        );
        s.apply(0, Order::Deck(self.chosen().clone()));
        if room != Room::Guest {
            for (team, seats) in self.extra.iter().enumerate() {
                for slot in seats {
                    let added = match slot.kind {
                        SeatKind::Closed => continue,
                        SeatKind::Friend => s.add_guest(team, catalog().starters[team * 4].clone()),
                        SeatKind::Cpu => {
                            s.add_cpu(team, self.cpu_deck(slot.deck).clone(), slot.difficulty)
                        }
                    };
                    if !added {
                        self.room = Room::Setup;
                        self.teams = true;
                        self.message("CPU deployment failed. Choose another deck.");
                        return;
                    }
                }
            }
        }
        if room == Room::Practice {
            s.apply(1, Order::Deck(self.cpu_deck(self.opponent).clone()));
            s.bot(1);
            self.sim = Some(s);
            self.view.connected = true;
            self.sync();
        } else if room != Room::Guest {
            self.session = Some(Session::host_match(room == Room::Lan, s));
        }
    }
    fn sync(&mut self) {
        if let Some(ref s) = self.sim {
            self.view.state = s.for_seat(0);
        }
        if let Some(ref session) = self.session {
            let old = self.view.state.round;
            self.view = session.view();
            if self.view.state.round != old {
                self.reset_round();
            }
            if self.room == Room::Guest && self.view.connected && !self.guest_initialized {
                self.guest_initialized = true;
                self.order(Order::Deck(self.chosen().clone()));
            }
        }
        if self.opening_view && self.field_open() {
            self.opening_view = false;
            self.deployment_view();
        }
        let known = self
            .view
            .state
            .units
            .iter()
            .filter(|u| u.owner == self.team() && u.alive() && u.mounted.is_none())
            .map(|u| u.id)
            .collect::<HashSet<_>>();
        self.selected.retain(|id| known.contains(id));
        if let Some(first) = self.selecting {
            let mut ids: Vec<_> = known.into_iter().filter(|&i| i >= first).collect();
            if !ids.is_empty() {
                ids.sort_unstable();
                self.selected = ids;
                self.selecting = None;
            }
        }
    }
    fn order(&mut self, order: Order) -> bool {
        if let Some(ref session) = self.session {
            session.order(order);
            return true;
        }
        if let Some(ref mut sim) = self.sim {
            let rematch = order == Order::Rematch;
            if !sim.apply(0, order) {
                return false;
            }
            if rematch {
                sim.apply(1, Order::Rematch);
                sim.bot(1);
                self.reset_round();
            }
            self.sync();
            return true;
        }
        false
    }
    // World positions are in metres, the terrain art uses a 100-unit board.
}

fn practice(mut game: ResMut<Game>) {
    if game.confirm || game.options || game.guide.is_some() || game.paused {
        return;
    }
    let speed = game.speed;
    if let Some(ref mut s) = game.sim
        && s.phase == Phase::Playing
    {
        for _ in 0..speed {
            s.bot(1);
            s.step();
        }
    }
}

fn refresh(
    mut game: ResMut<Game>,
    time: Res<Time>,
    mut window: Single<&mut Window>,
    mut ui: ResMut<UiScale>,
) {
    let size = Vec2::new(window.width(), window.height()).max(Vec2::ONE);
    let factor = (size.x / 1280.).min(size.y / 720.);
    if ui.0 != factor {
        ui.0 = factor;
    }
    let mode = if game.settings.vsync {
        bevy::window::PresentMode::AutoVsync
    } else {
        bevy::window::PresentMode::AutoNoVsync
    };
    if window.present_mode != mode {
        window.present_mode = mode;
    }
    game.size = size / factor;
    game.cursor = window.cursor_position().map(|p| p / factor);
    game.notice_time -= time.delta_secs();
    game.sync();
    game.flush_wave();
    game.history(time.delta_secs());
    let g = &mut *game;
    let k = if g.history.cursor.is_some() {
        1.
    } else {
        1. - (-24. * time.delta_secs()).exp()
    };
    let mut old = std::mem::take(&mut g.displayed);
    let active = g
        .state()
        .units
        .iter()
        .filter(|u| u.hp > 0. && u.mounted.is_none())
        .map(|u| (u.id, Vec2::from(u.pos)))
        .collect::<Vec<_>>();
    for (id, p) in active {
        let pos = old.remove(&id).unwrap_or(p);
        // Avoid cutting through a corner between two network snapshots.
        let shown = if pos != p && !g.map().segment_open(pos.into(), p.into()) {
            p
        } else {
            pos.lerp(p, k)
        };
        g.displayed.insert(id, shown);
    }
}

fn main() {
    let mut g = Game::default();
    if std::env::args().any(|a| a == "--solo") {
        g.launch(Room::Practice);
    }
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: concat!("Stellar Siege   |   Conquest   ", env!("CARGO_PKG_VERSION")).into(),
            resolution: if cfg!(feature = "playtest") && std::env::var_os("ISLE_TALL").is_some() {
                (1265, 1545).into()
            } else {
                (1440, 810).into()
            },
            resizable: !(cfg!(feature = "playtest") && std::env::var_os("ISLE_SCENE").is_some()),
            resize_constraints: WindowResizeConstraints {
                min_width: 800.,
                min_height: 480.,
                ..default()
            },
            ..default()
        }),
        ..default()
    }))
    .insert_resource(g)
    .insert_resource(Time::<Fixed>::from_hz(HZ as f64))
    .add_systems(Startup, (field::setup, hud::setup))
    .add_systems(FixedUpdate, practice)
    .add_systems(
        Update,
        (
            refresh,
            controls::input,
            fog::draw,
            sight::survey,
            terrain::draw,
            field::animate,
            settings::diagnose,
            hud::paint,
            settings::sound,
        )
            .chain(),
    );
    #[cfg(feature = "playtest")]
    playtest::install(&mut app);
    app.run();
}

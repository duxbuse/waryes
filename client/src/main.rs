#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

//! Native Stellar Siege. Gameplay data and simulation live in isle-rules.
//! Only a seat's filtered state ever reaches the board, HUD and replay.
mod audio;
mod camera;
mod controls;
mod elevation;
mod feedback;
mod field;
mod fog;
mod hotkeys;
mod hud;
use hotkeys::Hotkey;
mod order_feedback;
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
mod update;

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
    AttackGround,
    SmokeShell,
    SmokeGrenade,
    UnloadAt,
    Reposition,
}

/// Auto compares both routes. Rail without a station chooses the quickest stop.
#[derive(Clone, Copy, Default, PartialEq)]
enum Entry {
    #[default]
    Auto,
    Gate(usize),
    Rail(Option<usize>),
}
impl Entry {
    fn gate(self) -> Option<usize> {
        if let Self::Gate(i) = self {
            Some(i)
        } else {
            None
        }
    }

    fn station(self) -> Option<usize> {
        if let Self::Rail(stop) = self {
            stop
        } else {
            None
        }
    }
    fn rail(self) -> bool {
        matches!(self, Self::Rail(_))
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Action {
    Back,
    Update,
    CancelUpdate,
    Setup,
    Editor,
    Armoury(Edit),
    Settings,
    Keys(hotkeys::Edit),
    Guide(Option<usize>),
    Airwing,
    TrackPlane(u32),
    RefundPlane(u32),
    TogglePlane(u32),
    Adjust(usize, i32),
    Track(i32),
    Exit,
    Menu,
    Resume,
    Leave,
    Forfeit,
    Board(usize),
    Deck(i32),
    Difficulty,
    OpenDeployment,
    PrimaryFriend,
    SwitchTeam,
    DeckMenu(usize),
    DeckPick(usize, usize),
    DeckPage(i32),
    AddBot(usize),
    ToggleCpu(usize, usize),
    ToggleFriend(usize, usize),
    CpuDeck(usize, usize, i32),
    CpuLevel(usize, usize),
    Launch(Room),
    Join,
    Copy(usize),
    Vote,
    Select(u32),
    SelectType(usize),
    All,
    Clear,
    ResetView,
    Inspect,
    Page(i32),
    Roster,
    ToggleWeapons,
    Category(usize),
    Card(usize),
    Starter,
    Reset,
    Gate(Option<usize>),
    Rail,
    Station(usize),
    SendTrain,
    RefundTrain,
    Mode(Mode),
    Command(Command),
    Zoom(f32),
    Speed,
    Pause,
    Replay,
    Seek(i32),
    Scrub,
    NextFight,
    NextKill,
    NextFlag,
    EndReplay,
    Focus(Point),
    Target(Point),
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

#[derive(Clone, Copy)]
struct Arrival {
    unit: u32,
    order: Command,
    measured: u32,
    due: Option<u32>,
}

#[derive(Resource)]
struct Game {
    room: Room,
    editor_return: Room,
    updater: update::Updater,
    board: usize,
    opponent: usize,
    difficulty: usize,
    primary_friend: bool,
    setup_team: usize,
    deck_menu: Option<usize>,
    deck_page: usize,
    extra: [[Seat; isle_rules::TEAM_LIMIT]; 2],
    armoury: Armoury,
    settings: Settings,
    playlist: audio::Playlist,
    options: bool,
    key_editor: Option<hotkeys::Editor>,
    diagnostics: Option<String>,
    session: Option<Session>,
    sim: Option<State>,
    view: View,
    selected: Vec<u32>,
    /// Truck and gun pairs selected through a hitch and automatic drop.
    selected_tows: Vec<(u32, u32)>,
    /// A read-only contact in the filtered view, never an order recipient.
    inspected: Option<u32>,
    selected_building: Option<usize>,
    groups: [Vec<u32>; 10],
    buying: Option<usize>,
    airwing: bool,
    selected_planes: Vec<u32>,

    entry: Entry,
    guide: Option<usize>,
    mode: Mode,
    roster_open: bool,
    weapons_folded: bool,
    category: usize,
    page: usize,
    yaw: f32,
    focus: Vec2,
    zoom: f32,
    opening_view: bool,
    cursor: Option<Vec2>,
    sight: Option<sight::Preview>,
    contours: Option<elevation::Contours>,
    fog_texture: Option<Handle<Image>>,
    drag: Option<Vec2>,
    gestures: controls::Gestures,
    size: Vec2,
    confirm: bool,
    paused: bool,
    speed: u32,
    notice: String,
    notice_time: f32,
    pending_orders: Vec<orders::PendingOrder>,
    order_feedback: order_feedback::OrderFeedback,
    history: History,
    feedback: feedback::Feedback,
    /// New purchases can appear several frames after a remote order.
    selecting: Option<u32>,
    guest_initialized: bool,
    displayed: HashMap<u32, Vec2>,
    travel: HashMap<u32, Vec2>,
    arrival: Option<Arrival>,
}

impl Default for Game {
    fn default() -> Self {
        Self {
            room: Room::Home,
            editor_return: Room::Home,
            updater: update::Updater::default(),
            board: 0,
            opponent: catalog().starter_for_seat(1, 0),
            difficulty: isle_rules::DEFAULT_DIFFICULTY,
            primary_friend: false,
            setup_team: 0,
            deck_menu: None,
            deck_page: 0,
            extra: std::array::from_fn(|side| {
                std::array::from_fn(|i| Seat {
                    kind: SeatKind::Closed,
                    deck: catalog().starter_for_seat(side, i + 1),
                    difficulty: isle_rules::DEFAULT_DIFFICULTY,
                })
            }),
            armoury: Armoury::default(),
            settings: Settings::load(),
            playlist: audio::Playlist::default(),
            options: false,
            key_editor: None,
            diagnostics: None,
            session: None,
            sim: None,
            view: View::default(),
            selected: vec![],
            selected_tows: vec![],
            inspected: None,
            selected_building: None,
            groups: Default::default(),
            buying: None,
            airwing: false,
            selected_planes: Vec::new(),

            entry: Entry::Auto,
            guide: None,
            mode: Mode::Move,
            roster_open: false,
            weapons_folded: false,
            category: 0,
            page: 0,
            yaw: 0.,
            focus: Vec2::ZERO,
            zoom: 1.,
            opening_view: false,
            cursor: None,
            sight: None,
            contours: None,
            fog_texture: None,
            drag: None,
            gestures: Default::default(),
            size: vec2(1280., 720.),
            confirm: false,
            paused: false,
            speed: 1,
            notice: String::new(),
            notice_time: 0.,
            pending_orders: vec![],
            order_feedback: Default::default(),
            history: History::default(),
            feedback: feedback::Feedback::default(),
            selecting: None,
            guest_initialized: false,
            displayed: HashMap::new(),
            travel: HashMap::new(),
            arrival: None,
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
    // A long path crosses thousands of pavement samples. Recheck it once per
    // game second, or immediately when the selected unit or order changes.
    fn update_arrival(&mut self) {
        let s = self.state();
        self.arrival = match self.selected.as_slice() {
            [id] if s.phase == Phase::Playing && self.history.cursor.is_none() => self
                .unit(*id)
                .filter(|u| !u.path.is_empty() || u.close.flight_ticks > 0)
                .and_then(|u| {
                    let order = *u.orders.first()?;
                    if !matches!(
                        order,
                        Command::Move(_) | Command::Fast(_) | Command::Reverse(_)
                    ) {
                        return None;
                    }
                    if let Some(a) = self.arrival
                        && a.unit == *id
                        && a.order == order
                        && s.tick.saturating_sub(a.measured) < HZ
                    {
                        return Some(a);
                    }
                    Some(Arrival {
                        unit: *id,
                        order,
                        measured: s.tick,
                        due: s
                            .remaining_travel_ticks(u)
                            .map(|dt| s.tick.saturating_add(dt)),
                    })
                }),
            _ => None,
        };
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
        if let Some(roster) = &self.view.lobby {
            roster.map
        } else if self.in_match() {
            self.view.state.map_id
        } else {
            self.board
        }
    }
    fn map(&self) -> &maps::Map {
        if self.in_match() {
            self.state().map()
        } else {
            maps::get(self.map_id())
        }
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
    fn solo_paused(&self) -> bool {
        self.room == Room::Practice
            && (self.paused || self.confirm || self.guide.is_some() || self.options)
    }
    fn can_order(&self) -> bool {
        (!self.airwing || !self.selected_planes.is_empty()) && self.orders_available()
    }
    fn orders_available(&self) -> bool {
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
        self.selected_tows.clear();
        self.contours = None;
        self.groups = Default::default();
        self.gestures = Default::default();
        self.clear_task();

        self.entry = Entry::Auto;
        self.guide = None;
        self.airwing = false;
        self.selecting = None;
        self.history = History::default();
        self.feedback = feedback::Feedback::default();
        self.fog_texture = None;
        self.displayed.clear();
        self.travel.clear();
        self.arrival = None;
        self.confirm = false;
        self.paused = false;
        self.speed = 1;
        self.options = false;
        self.key_editor = None;
        self.page = 0;
        self.roster_open = false;
        self.weapons_folded = false;
        self.category = 0;
        self.yaw = 0.;
        self.focus = Vec2::ZERO;
        self.zoom = 1.;
        self.opening_view = true;
        self.notice_time = 0.;
        self.pending_orders.clear();
        self.order_feedback = Default::default();
    }
    fn in_lobby(&self) -> bool {
        self.room == Room::Setup || self.view.lobby.is_some()
    }
    fn lobby_team(&self) -> usize {
        self.view
            .lobby
            .as_ref()
            .map_or(self.setup_team, |l| l.seats[l.me].team)
    }
    fn team_size(&self, team: usize) -> usize {
        if let Some(lobby) = &self.view.lobby {
            return lobby.seats.iter().filter(|s| s.team == team).count();
        }
        usize::from(team == self.setup_team)
            + usize::from(team == 1)
            + self.extra[team]
                .iter()
                .filter(|s| s.kind != SeatKind::Closed)
                .count()
    }
    fn can_switch_team(&self) -> bool {
        if let Some(lobby) = &self.view.lobby {
            self.view.present.contains(&lobby.me) && lobby.switch_target().is_some()
        } else {
            self.room == Room::Setup && self.team_size(1 - self.setup_team) < isle_rules::TEAM_LIMIT
        }
    }
    fn teams_filled(&self) -> bool {
        self.team_size(0) > 0 && self.team_size(1) > 0
    }
    fn setup_room(&self) -> Room {
        if self.with_friends() {
            Room::Online
        } else {
            Room::Practice
        }
    }
    /// Stable network identities follow the line-up across side changes.
    #[cfg(any(test, feature = "playtest"))]
    fn invited_seats(&self) -> Vec<(usize, usize, usize)> {
        let mut out = if self.primary_friend {
            vec![(1, 1, 1)]
        } else {
            Vec::new()
        };
        let mut id = 2;
        for (team, row) in self.extra.iter().enumerate() {
            for (index, slot) in row.iter().enumerate() {
                if slot.kind == SeatKind::Closed {
                    continue;
                }
                if slot.kind == SeatKind::Friend {
                    out.push((
                        id,
                        team,
                        index + 1 + usize::from(self.setup_team == team) + usize::from(team == 1),
                    ));
                }
                id += 1;
            }
        }
        out
    }
    fn with_friends(&self) -> bool {
        self.primary_friend
            || self
                .extra
                .iter()
                .flatten()
                .any(|s| s.kind == SeatKind::Friend)
    }
    fn launch(&mut self, room: Room) {
        if room == Room::Practice && !self.teams_filled() {
            self.room = Room::Setup;
            self.message("Each team needs a player or CPU.");
            return;
        }
        if room == Room::Practice && self.with_friends() {
            self.room = Room::Setup;
            self.message("Create invites for the selected friends.");
            return;
        }
        if matches!(room, Room::Online | Room::Lan) && !self.with_friends() {
            self.primary_friend = true;
        }
        self.deck_menu = None;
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
            s.cpu_opponent = !self.primary_friend;
            if s.cpu_opponent {
                s.apply(1, Order::Deck(self.cpu_deck(self.opponent).clone()));
            }
            if self.setup_team == 1 {
                s.switch_lobby_team(0);
            }
            for (team, seats) in self.extra.iter().enumerate() {
                for slot in seats {
                    let added = match slot.kind {
                        SeatKind::Closed => continue,
                        SeatKind::Friend => s.add_guest(
                            team,
                            catalog().starters[catalog().starter_for_seat(team, 0)].clone(),
                        ),
                        SeatKind::Cpu => {
                            s.add_cpu(team, self.cpu_deck(slot.deck).clone(), slot.difficulty)
                        }
                    };
                    if !added {
                        self.room = Room::Setup;
                        self.message("CPU deployment failed. Choose another deck.");
                        return;
                    }
                }
            }
        }
        if room == Room::Practice {
            if s.prepare_deployment().is_none() {
                self.room = Room::Setup;
                self.message("Each team needs a player or CPU.");
                return;
            }
            s.enable_combat_feedback();
            s.bot(1);
            self.sim = Some(s);
            self.view.connected = true;
            self.sync();
        } else if room != Room::Guest {
            self.session = Some(if room == Room::Lan {
                Session::host_match(true, s)
            } else {
                Session::host_auto(s)
            });
        }
    }
    /// Local orders refresh immediately, including edits at tick zero. Between
    /// orders only a simulation tick can change the local player's view.
    fn sync_frame(&mut self) {
        if self.session.is_some()
            || self
                .sim
                .as_ref()
                .is_some_and(|s| s.tick != self.view.state.tick || s.pings != self.view.state.pings)
        {
            self.sync();
        }
    }
    fn sync(&mut self) {
        let unloading = orders::Dismount::queued(self);
        if let Some(ref s) = self.sim {
            self.view.state = s.for_seat(0);
        }
        if let Some(ref mut session) = self.session {
            let Some(view) = session.next_view() else {
                // A receipt can time out even when no packets arrive.
                if !self.pending_orders.is_empty() {
                    self.confirm_orders();
                    self.sync_selection();
                }
                return;
            };
            let old = self.view.state.round;
            if view.connected && !self.view.connected {
                self.deck_menu = None;
            }
            self.view = view;
            if self.view.state.round != old {
                self.reset_round();
            }
            self.confirm_orders();
            if self.room == Room::Guest && self.view.connected && !self.guest_initialized {
                self.guest_initialized = true;
                self.order(Order::Deck(self.chosen().clone()));
            }
        }
        if self.opening_view && self.field_open() {
            self.opening_view = false;
            self.deployment_view();
        }
        if let Some(unloading) = unloading {
            unloading.confirm(&mut self.selected, &self.view.state.units);
        }
        self.sync_selection();
    }

    fn inspected_unit(&self) -> Option<&Unit> {
        let id = self.inspected?;
        self.unit(id).filter(|u| {
            self.view.connected
                && self.history.cursor.is_none()
                && self.selected.is_empty()
                && u.owner != self.team()
                && u.present()
        })
    }

    fn highlighted(&self, id: u32) -> bool {
        self.inspected == Some(id) || self.selected.contains(&id)
    }

    fn sync_selection(&mut self) {
        if !self.selected_planes.is_empty() {
            let s = &self.view.state;
            let team = self.team();
            self.selected_planes.retain(|&id| {
                s.hangar
                    .iter()
                    .any(|a| a.id == id && a.owner == team && a.ready <= s.tick)
            });
        }
        // Forget the ID as soon as sight is lost. Reacquiring the same unit
        // later must not reopen its panel or move the inspection camera.
        if self.inspected_unit().is_none() {
            self.inspected = None;
        }
        if self.selected_building.is_some_and(|id| {
            !self.view.connected
                || self.history.cursor.is_some()
                || !self.selected.is_empty()
                || self.selecting.is_some()
                || self.state().building(id).is_none_or(|site| site.hp <= 0.)
        }) {
            self.selected_building = None;
        }
        if self.selected.is_empty() && self.selecting.is_none() {
            self.selected_tows.clear();
            return;
        }
        // Follow a selected gun while it belongs to a truck. A change in
        // selection releases the pair, including during a long journey.
        let units = &self.view.state.units;
        let find = |id| {
            units
                .binary_search_by_key(&id, |u| u.id)
                .ok()
                .map(|i| &units[i])
        };
        self.selected_tows.retain(|&(truck, gun)| {
            let Some(slot) = self.selected.iter_mut().find(|id| **id == truck) else {
                return false;
            };
            let Some(u) = find(gun) else { return false };
            if u.present() {
                *slot = gun;
            }
            u.mounted == Some(truck)
        });
        for index in 0..self.selected.len() {
            let gun = self.selected[index];
            if let Some(truck) = find(gun).filter(|u| u.hitched()).and_then(|u| u.mounted)
                && !self.selected.contains(&truck)
            {
                self.selected[index] = truck;
                self.selected_tows.push((truck, gun));
            }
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
        // Rapid purchases can share the same next_id. A refusal must not
        // cancel a later purchase, including when multiple replies coalesce.
        if !self.pending_orders.iter().any(|p| p.deployment)
            && let Some(first) = self.selecting.take()
        {
            let mut ids: Vec<_> = known.into_iter().filter(|&i| i >= first).collect();
            if !ids.is_empty() {
                ids.sort_unstable();
                self.selected = ids;
            }
        }
    }
    // World positions are in metres, the terrain art uses a 100-unit board.
}

fn practice(mut game: ResMut<Game>) {
    if game.confirm || game.options || game.guide.is_some() || game.paused {
        return;
    }
    let speed = game.speed;
    if let Some(ref mut s) = game.sim {
        if s.phase == Phase::Playing {
            for _ in 0..speed {
                s.bot(1);
                s.step();
            }
        } else if !s.pings.is_empty() {
            s.step();
        }
    }
}

fn live_position(map: &maps::Map, u: &Unit, pos: Vec2, k: f32) -> Vec2 {
    let p = Vec2::from(u.pos);
    if k == 0. {
        pos
    } else if k == 1.
        || pos.distance_squared(p) < 0.02 * 0.02
        || field::position_jump(u, p - pos)
        // Water, trees and building corners only block ground movement.
        || (!u.airborne() && !map.segment_open(pos.into(), p.into()))
    {
        p
    } else {
        pos.lerp(p, k)
    }
}

#[test]
fn aircraft_smooth_live_motion_across_water_while_ground_units_snap() {
    let map = maps::get(0);
    let start = Vec2::new(-0.10, -0.15) * map.size;
    let end = start + Vec2::X * 24.;
    assert!(!map.segment_open(start.into(), end.into()));
    for kind in [
        catalog()
            .units
            .iter()
            .position(|d| d.category == "AIR")
            .unwrap(),
        catalog().units.iter().position(|d| d.helicopter).unwrap(),
        catalog()
            .units
            .iter()
            .position(|d| d.category == "TNK")
            .unwrap(),
    ] {
        let u = Unit {
            kind,
            pos: end.into(),
            ..Default::default()
        };
        let expected = if u.airborne() {
            start.lerp(end, 0.5)
        } else {
            end
        };
        assert_eq!(live_position(map, &u, start, 0.5), expected);
        assert_eq!(live_position(map, &u, start, 0.), start);
        assert_eq!(live_position(map, &u, start, 1.), end);
        assert_eq!(live_position(map, &u, start + 1000. * Vec2::X, 0.5), end);
    }
}

fn refresh(
    mut game: ResMut<Game>,
    time: Res<Time>,
    mut window: Single<&mut Window>,
    mut ui: ResMut<UiScale>,
    mut positions: Local<HashMap<u32, Vec2>>,
) {
    let size = Vec2::new(window.width(), window.height()).max(Vec2::ONE);
    let factor = game.settings.interface.scale(size);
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
    game.order_feedback.advance(time.delta_secs());
    game.updater.poll();
    game.sync_frame();

    game.history(time.delta_secs());
    let g = &mut *game;
    let k = if g.history.cursor.is_some() {
        1.
    } else if g.solo_paused() && g.state().phase == Phase::Playing {
        0.
    } else {
        1. - (-24. * time.delta_secs()).exp()
    };
    positions.clear();
    let mut travel = std::mem::take(&mut g.travel);
    if k != 0. {
        travel.clear();
    }
    for u in g.state().units.iter().filter(|u| u.present()) {
        let p = Vec2::from(u.pos);
        let pos = g.displayed.get(&u.id).copied().unwrap_or(p);
        let shown = live_position(g.map(), u, pos, k);
        // A turn, a passing manoeuvre or reverse travel can point away
        // from the hull. Only live, visible motion supplies a bearing.
        if k > 0.
            && g.history.cursor.is_none()
            && (shown - pos).length_squared() > 0.0001
            && !field::position_jump(u, p - pos)
        {
            travel.insert(u.id, shown - pos);
        }
        positions.insert(u.id, shown);
    }
    g.travel = travel;
    std::mem::swap(&mut *positions, &mut g.displayed);
}

fn present_combat(mut game: ResMut<Game>, time: Res<Time<Real>>) {
    let g = &mut *game;
    g.update_arrival();
    if g.history.cursor.is_some() {
        // Replay advances effects on its own clock, including pause and seek.
        return;
    }
    if g.view.state.phase == Phase::Finished || !g.in_match() {
        g.feedback = feedback::Feedback::default();
    } else if !g.view.connected {
        g.feedback.disconnect();
    } else {
        let dt = if g.solo_paused() {
            0.
        } else {
            time.delta_secs()
        };
        g.feedback.update(&g.view.state, g.team(), dt);
    }
}

fn initial_resolution() -> (u32, u32) {
    #[cfg(feature = "playtest")]
    if std::env::var_os("ISLE_SCENE").is_some() {
        if std::env::var_os("ISLE_TALL").is_some() {
            return (1265, 1545);
        }
        if let Ok(size) = std::env::var("ISLE_SIZE")
            && let Some((w, h)) = size.split_once('x')
            && let (Ok(w), Ok(h)) = (w.parse::<u32>(), h.parse::<u32>())
            && (800..=7680).contains(&w)
            && (480..=4320).contains(&h)
        {
            return (w, h);
        }
    }
    (1440, 810)
}

fn main() {
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: concat!("Stellar Siege   |   Conquest   ", env!("CARGO_PKG_VERSION")).into(),
            resolution: initial_resolution().into(),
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
    .add_plugins(terrain::install)
    .add_plugins(field::finish::install)
    .add_plugins(field::particles::install)
    .add_plugins(bevy_mod_outline::OutlinePlugin::JUMP_FLOOD)
    .insert_resource(Game::default())
    .insert_resource(Time::<Fixed>::from_hz(HZ as f64))
    .add_systems(Startup, (field::setup, hud::setup))
    .add_systems(FixedUpdate, practice)
    .add_systems(
        Update,
        (
            refresh,
            controls::input,
            present_combat,
            fog::draw,
            sight::survey,
            elevation::survey,
            terrain::draw,
            field::animate,
            settings::diagnose,
            hud::paint,
            field::outline::apply,
            audio::sound,
        )
            .chain(),
    );
    // Use the actual window and UI scale when framing a direct launch.
    if std::env::args().any(|a| a == "--solo") {
        app.add_systems(
            Update,
            (|mut game: ResMut<Game>| game.launch(Room::Practice))
                .after(refresh)
                .before(controls::input)
                .run_if(run_once),
        );
    }
    #[cfg(feature = "playtest")]
    playtest::install(&mut app);
    app.run();
}

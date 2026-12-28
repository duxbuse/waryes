//! One catalogue drives keyboard input, settings and the HUD. Scopes allow
//! the same key in disjoint contexts, e.g. Space in combat and replay.
use super::*;
use bevy_input::keyboard::KeyCode;
use isle_rules::PingKind;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const HOME: u8 = 1;
pub(crate) const EDITOR: u8 = 2;
pub(crate) const DECK_NAME: u8 = 64;
const DEPLOY: u8 = 4;
const BATTLE: u8 = 8;
const REPLAY: u8 = 16;
const RESULTS: u8 = 32;
const LIVE: u8 = DEPLOY | BATTLE;
const FIELD: u8 = LIVE | REPLAY | RESULTS;
const ALL: u8 = HOME | EDITOR | FIELD;

const CTRL: u8 = 1;
const SHIFT: u8 = 2;
const ALT: u8 = 4;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub(crate) struct Chord {
    key: KeyCode,
    modifiers: u8,
}

fn modifier(key: KeyCode) -> u8 {
    use KeyCode::*;
    match key {
        ShiftLeft | ShiftRight => SHIFT,
        ControlLeft | ControlRight => CTRL,
        AltLeft | AltRight => ALT,
        _ => 0,
    }
}

fn modifiers(keys: &ButtonInput<KeyCode>) -> u8 {
    keys.get_pressed()
        .fold(0, |mask, &key| mask | modifier(key))
}

impl Chord {
    fn new(key: KeyCode, modifiers: u8) -> Self {
        use KeyCode::*;
        let key = match key {
            ShiftRight => ShiftLeft,
            ControlRight => ControlLeft,
            AltRight => AltLeft,
            k => k,
        };
        Self {
            key,
            modifiers: modifiers & !modifier(key),
        }
    }

    pub fn label(self) -> String {
        use KeyCode::*;
        let mut text = String::new();
        for (mask, prefix) in [(CTRL, "Ctrl+"), (SHIFT, "Shift+"), (ALT, "Alt+")] {
            if self.modifiers & mask != 0 {
                text.push_str(prefix);
            }
        }
        let name = format!("{:?}", self.key);
        text.push_str(match self.key {
            ControlLeft => "Ctrl",
            ShiftLeft => "Shift",
            AltLeft => "Alt",
            Escape => "Esc",
            ArrowLeft => "Left",
            ArrowRight => "Right",
            ArrowUp => "Up",
            ArrowDown => "Down",
            Backquote => "`",
            Backslash => "\\",
            BracketLeft => "[",
            BracketRight => "]",
            Minus => "-",
            Equal => "=",
            Comma => ",",
            Period => ".",
            Slash => "/",
            Semicolon => ";",
            Quote => "'",
            _ => name
                .strip_prefix("Key")
                .or_else(|| name.strip_prefix("Digit"))
                .unwrap_or(&name),
        });
        text
    }
}

#[derive(Debug, PartialEq, Eq, Clone, Copy, Default)]
pub(crate) enum Section {
    #[default]
    Orders,
    Camera,
    General,
    Groups,
    Cards,
    Deck,
}
pub(crate) const SECTIONS: &[(Section, &str)] = &[
    (Section::Orders, "Orders"),
    (Section::Camera, "View & replay"),
    (Section::General, "General"),
    (Section::Groups, "Groups"),
    (Section::Cards, "Cards"),
    (Section::Deck, "Deck"),
];

macro_rules! catalogue {
    ($($section:ident { $($id:ident: $title:literal, $scope:expr, $key:ident $(+ $mods:ident)?;)* })*) => {
        #[derive(Clone,Copy,Debug,PartialEq,Eq)]
        pub(crate) enum Hotkey { $($($id,)*)* }
        impl Hotkey {
            pub const ALL:&[Self]=&[$($(Self::$id,)*)*];
            pub fn title(self)->&'static str {match self {$($(Self::$id=>$title,)*)*}}
            fn name(self)->&'static str {match self {$($(Self::$id=>stringify!($id),)*)*}}
            pub fn section(self)->Section {match self {$($(Self::$id=>Section::$section,)*)*}}
            fn scope(self)->u8 {match self {$($(Self::$id=>$scope,)*)*}}
            pub fn default_key(self)->Chord {match self {$($(Self::$id=>Chord::new(KeyCode::$key,0 $(| $mods)?),)*)*}}
        }
    }
}

catalogue! {
    Orders {
        Move: "Move / board / occupy", LIVE, KeyM;
        Fast: "Fast move", LIVE, KeyF;
        Reverse: "Reverse", LIVE, KeyR;
        Ground: "Fire at ground", LIVE, KeyT;
        Stop: "Stop / hold position", LIVE, Space;
        Fire: "Toggle hold fire", LIVE, KeyZ;
        Smoke: "Smoke / flares", BATTLE, KeyB;
        Dig: "Dig in", LIVE, KeyY;
        Unload: "Unload / exit", LIVE, KeyQ;
        UnloadAt: "Unload at location", LIVE, KeyE;
        Evac: "Evacuate plane", BATTLE, KeyV;
        Sell: "Sell transport", BATTLE, KeyX;
        Airwing: "Airwing", LIVE, KeyO;
        Queue: "Queue / add to selection", LIVE, ShiftLeft;
        SelectAll: "Select all", LIVE, KeyA + CTRL;
        Cycle: "Cycle selected types", FIELD, Tab;
        Inspect: "Inspect unit", FIELD, Tab + SHIFT;
    }
    Camera {
        Up: "Pan up", FIELD, KeyW;
        Left: "Pan left", FIELD, KeyA;
        Down: "Pan down", FIELD, KeyS;
        Right: "Pan right", FIELD, KeyD;
        ResetView: "Reset view", FIELD, Home;
        Drag: "Pan with middle drag", FIELD, ShiftLeft;
        Sight: "Line of sight", FIELD, KeyC;
        Elevation: "Terrain contours", FIELD, AltLeft;
        UpAlt: "Pan up · alternate", FIELD, ArrowUp;
        LeftAlt: "Pan left · alternate", LIVE|RESULTS, ArrowLeft;
        DownAlt: "Pan down · alternate", FIELD, ArrowDown;
        RightAlt: "Pan right · alternate", LIVE|RESULTS, ArrowRight;
        ReplayPause: "Replay · pause", REPLAY, Space;
        Rewind: "Replay · jump back", REPLAY, ArrowLeft;
        Forward: "Replay · jump forward", REPLAY, ArrowRight;
    }
    General {
        Back: "Back / cancel", ALL, Escape;
        Accept: "Confirm / ready / rematch", ALL, Enter;
        Menu: "Match menu", FIELD, Backquote;
        Guide: "Field guide", HOME|FIELD, Slash;
        Help: "Controls guide", FIELD, Slash + SHIFT;
        Diagnostics: "Performance overlay", ALL, F12 + CTRL;
        Join: "Paste invite and join", HOME, KeyV + CTRL;
        Rename: "Armoury · rename deck", EDITOR, F2;
        ApplyName: "Deck name · apply", DECK_NAME, Enter;
        CancelName: "Deck name · cancel", DECK_NAME, Escape;
        ClearName: "Deck name · clear", DECK_NAME, KeyA + CTRL;
        Erase: "Deck name · erase letter", DECK_NAME, Backspace;
        Pause: "Pause solo battle", BATTLE, KeyP;
        Starter: "Deploy starter", DEPLOY, KeyP;
        Reposition: "Reposition", DEPLOY, KeyJ;
        Refund: "Refund deployment", DEPLOY, KeyL;
        RefundAlt: "Refund · alternate", DEPLOY, Delete;
        PingEnemy: "Team ping · Enemy spotted", LIVE, F1;
        PingArtillery: "Team ping · Artillery here", LIVE, F2;
        PingAttack: "Team ping · Attack", LIVE, F3;
        PingWatchOut: "Team ping · Watch out", LIVE, F4;
    }
    Groups {
        Recall0: "Recall group 0", LIVE, Digit0;
        Recall1: "Recall group 1", LIVE, Digit1;
        Recall2: "Recall group 2", LIVE, Digit2;
        Recall3: "Recall group 3", LIVE, Digit3;
        Recall4: "Recall group 4", LIVE, Digit4;
        Recall5: "Recall group 5", LIVE, Digit5;
        Recall6: "Recall group 6", LIVE, Digit6;
        Recall7: "Recall group 7", LIVE, Digit7;
        Recall8: "Recall group 8", LIVE, Digit8;
        Recall9: "Recall group 9", LIVE, Digit9;
        Save0: "Save group 0", LIVE, Digit0 + CTRL;
        Save1: "Save group 1", LIVE, Digit1 + CTRL;
        Save2: "Save group 2", LIVE, Digit2 + CTRL;
        Save3: "Save group 3", LIVE, Digit3 + CTRL;
        Save4: "Save group 4", LIVE, Digit4 + CTRL;
        Save5: "Save group 5", LIVE, Digit5 + CTRL;
        Save6: "Save group 6", LIVE, Digit6 + CTRL;
        Save7: "Save group 7", LIVE, Digit7 + CTRL;
        Save8: "Save group 8", LIVE, Digit8 + CTRL;
        Save9: "Save group 9", LIVE, Digit9 + CTRL;
    }
    Cards {
        Card1: "Select card 1", LIVE, F1 + SHIFT;
        Card2: "Select card 2", LIVE, F2 + SHIFT;
        Card3: "Select card 3", LIVE, F3 + SHIFT;
        Card4: "Select card 4", LIVE, F4 + SHIFT;
        Card5: "Select card 5", LIVE, F5 + SHIFT;
        Card6: "Select card 6", LIVE, F6 + SHIFT;
        Card7: "Select card 7", LIVE, F7 + SHIFT;
        Card8: "Select card 8", LIVE, F8 + SHIFT;
        Card9: "Select card 9", LIVE, F9 + SHIFT;
        Card10: "Select card 10", LIVE, F10 + SHIFT;
        Card11: "Select card 11", LIVE, F11 + SHIFT;
        Card12: "Select card 12", LIVE, F12 + SHIFT;
    }
    Deck {
        Category1: "Select category 1", LIVE, F1 + CTRL;
        Category2: "Select category 2", LIVE, F2 + CTRL;
        Category3: "Select category 3", LIVE, F3 + CTRL;
        Category4: "Select category 4", LIVE, F4 + CTRL;
        Category5: "Select category 5", LIVE, F5 + CTRL;
        Category6: "Select category 6", LIVE, F6 + CTRL;
        Category7: "Select category 7", LIVE, F7 + CTRL;
        Category8: "Select category 8", LIVE, F8 + CTRL;
        Quick4: "Select card 4 · alternate", LIVE, Digit4 + ALT;
        Quick5: "Select card 5 · alternate", LIVE, F5;
        Quick6: "Select card 6 · alternate", LIVE, F6;
        Quick7: "Select card 7 · alternate", LIVE, F7;
        Quick8: "Select card 8 · alternate", LIVE, F8;
        Quick9: "Select card 9 · alternate", LIVE, F9;
        Quick10: "Select card 10 · alternate", LIVE, F10;
        Quick11: "Select card 11 · alternate", LIVE, F11;
        Quick12: "Select card 12 · alternate", LIVE, F12;
    }
}

impl Hotkey {
    pub const PINGS: [(Self, PingKind); 4] = [
        (Self::PingEnemy, PingKind::EnemySpotted),
        (Self::PingArtillery, PingKind::ArtilleryHere),
        (Self::PingAttack, PingKind::Attack),
        (Self::PingWatchOut, PingKind::WatchOut),
    ];

    fn overlaps(self, other: Self) -> bool {
        use Hotkey::*;
        self != other
            && self.scope() & other.scope() != 0
            && !matches!((self, other), (Queue, Drag) | (Drag, Queue))
    }
    // Numeric shortcuts are contiguous within each block of the catalogue.
    pub fn slots(first: Self, count: usize) -> &'static [Self] {
        &Self::ALL[first as usize..first as usize + count]
    }
}

// Store only edits, by stable action name, so new commands inherit defaults.
type Overrides = BTreeMap<String, Option<Chord>>;
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(from = "Overrides", into = "Overrides")]
pub(crate) struct Bindings([Option<Chord>; Hotkey::ALL.len()]);

impl Default for Bindings {
    fn default() -> Self {
        Self(std::array::from_fn(|i| Some(Hotkey::ALL[i].default_key())))
    }
}
impl From<Overrides> for Bindings {
    fn from(map: Overrides) -> Self {
        let mut keys = Self::default();
        for &action in Hotkey::ALL {
            if let Some(&binding) = map.get(action.name()) {
                // A saved override takes precedence over newly added defaults.
                keys.assign(action, binding);
            }
        }
        keys
    }
}
impl From<Bindings> for Overrides {
    fn from(keys: Bindings) -> Self {
        Hotkey::ALL
            .iter()
            .copied()
            .filter(|&h| keys.changed(h))
            .map(|h| (h.name().to_owned(), keys.get(h)))
            .collect()
    }
}

#[test]
fn a_saved_f1_binding_takes_priority_over_the_new_team_ping() {
    let overrides = Overrides::from([
        ("Menu".into(), None),
        ("Fast".into(), Some(Chord::new(KeyCode::F1, 0))),
    ]);
    let keys = Bindings::from(overrides);
    assert_eq!(keys.label(Hotkey::Fast), "F1");
    assert!(keys.get(Hotkey::PingEnemy).is_none());
    assert!(keys.get(Hotkey::Menu).is_none());
    for (action, _) in Hotkey::PINGS.into_iter().skip(1) {
        assert!(!keys.changed(action));
    }
}

impl Bindings {
    pub fn get(&self, h: Hotkey) -> Option<Chord> {
        self.0[h as usize]
    }
    pub fn changed(&self, h: Hotkey) -> bool {
        self.get(h) != Some(h.default_key())
    }
    pub fn label(&self, h: Hotkey) -> String {
        self.get(h).map_or_else(|| "Unbound".into(), Chord::label)
    }
    pub fn conflicts(&self, h: Hotkey, c: Chord) -> impl Iterator<Item = Hotkey> {
        Hotkey::ALL
            .iter()
            .copied()
            .filter(move |&other| h.overlaps(other) && self.get(other) == Some(c))
    }
    fn assign(&mut self, h: Hotkey, c: Option<Chord>) {
        if let Some(chord) = c {
            for &other in Hotkey::ALL {
                if h.overlaps(other) && self.get(other) == Some(chord) {
                    self.0[other as usize] = None;
                }
            }
        }
        self.0[h as usize] = c;
    }

    fn matches(&self, h: Hotkey, keys: &ButtonInput<KeyCode>, scope: u8, edge: bool) -> bool {
        let Some(chord) = self.get(h) else {
            return false;
        };
        if scope & h.scope() == 0 {
            return false;
        }
        let down = |k| {
            if edge {
                keys.just_pressed(k)
            } else {
                keys.pressed(k)
            }
        };
        if !down(chord.key)
            && !match chord.key {
                KeyCode::ShiftLeft => down(KeyCode::ShiftRight),
                KeyCode::ControlLeft => down(KeyCode::ControlRight),
                KeyCode::AltLeft => down(KeyCode::AltRight),
                _ => false,
            }
        {
            return false;
        }
        let actual = modifiers(keys) & !modifier(chord.key);
        if actual == chord.modifiers {
            return true;
        }
        // Keep holds like Shift+move and Alt+sight usable, but prioritize
        // a dedicated chord such as Shift+Tab over the plain key.
        chord.modifiers == 0
            && actual & CTRL == 0
            && !Hotkey::PINGS.iter().any(|&(ping, _)| h == ping)
            && !Hotkey::ALL.iter().any(|&other| {
                other.scope() & scope != 0 && self.get(other) == Some(Chord::new(chord.key, actual))
            })
    }
    pub fn pressed(&self, h: Hotkey, keys: &ButtonInput<KeyCode>, scope: u8) -> bool {
        self.matches(h, keys, scope, true)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Edit {
    Page(Section),
    Listen(Hotkey),
    Clear,
    DefaultKey,
    UseEscape,
    Replace,
    Cancel,
    Reset,
    Back,
}

#[derive(Default)]
pub(crate) struct Editor {
    pub page: Section,
    pub listening: Option<Hotkey>,
    pub conflict: Option<Chord>,
    pending_modifier: Option<KeyCode>,
}

impl Game {
    pub(crate) fn key_label(&self, h: Hotkey) -> String {
        self.settings.keys.label(h)
    }
    pub(crate) fn named_key_label(&self, name: &str) -> String {
        if name == "Pan" {
            let labels =
                [Hotkey::Up, Hotkey::Left, Hotkey::Down, Hotkey::Right].map(|h| self.key_label(h));
            return labels.join(if labels.iter().all(|k| k.len() == 1) {
                ""
            } else {
                " "
            });
        }
        let h = Hotkey::ALL
            .iter()
            .find(|h| h.name() == name)
            .unwrap_or_else(|| panic!("unknown hotkey {name}"));
        self.key_label(*h)
    }
    pub(crate) fn key_scope(&self) -> u8 {
        if self.room == Room::Editor {
            EDITOR
        } else if self.history.cursor.is_some() {
            REPLAY
        } else if !self.field_open() {
            HOME
        } else {
            match self.state().phase {
                Phase::Lobby => DEPLOY,
                Phase::Playing => BATTLE,
                Phase::Finished => RESULTS,
            }
        }
    }
    pub(crate) fn held(&self, h: Hotkey, keys: &ButtonInput<KeyCode>) -> bool {
        self.settings.keys.matches(h, keys, self.key_scope(), false)
    }
    fn offer_key(&mut self, c: Chord) {
        let Some(editor) = self.key_editor.as_mut() else {
            return;
        };
        let Some(h) = editor.listening else { return };
        if self.settings.keys.conflicts(h, c).next().is_some() {
            editor.conflict = Some(c);
        } else {
            self.settings.keys.assign(h, Some(c));
            self.edit_keys(Edit::Cancel);
        }
    }
    pub(crate) fn edit_keys(&mut self, edit: Edit) {
        if let Edit::Page(page) = edit {
            self.key_editor = Some(Editor { page, ..default() });
            return;
        }
        let Some(editor) = self.key_editor.as_mut() else {
            return;
        };
        let page = editor.page;
        match edit {
            Edit::Back => self.key_editor = None,
            Edit::Listen(h) => {
                *editor = Editor {
                    page,
                    listening: Some(h),
                    ..default()
                }
            }
            Edit::UseEscape => self.offer_key(Chord::new(KeyCode::Escape, 0)),
            Edit::DefaultKey => {
                if let Some(h) = editor.listening {
                    self.offer_key(h.default_key())
                }
            }
            Edit::Replace | Edit::Clear | Edit::Cancel | Edit::Reset => {
                if edit == Edit::Reset {
                    self.settings.keys = default();
                } else if let Some(h) = editor.listening {
                    if edit == Edit::Clear {
                        self.settings.keys.assign(h, None);
                    }
                    if edit == Edit::Replace
                        && let Some(c) = editor.conflict
                    {
                        self.settings.keys.assign(h, Some(c));
                    }
                }
                *editor = Editor { page, ..default() };
            }
            Edit::Page(_) => unreachable!(),
        }
    }

    pub(crate) fn capture_key(&mut self, keys: &ButtonInput<KeyCode>) {
        let Some(editor) = self.key_editor.as_mut() else {
            return;
        };
        if keys.just_pressed(KeyCode::Escape) {
            let edit = if editor.listening.is_some() {
                Edit::Cancel
            } else {
                Edit::Back
            };
            self.edit_keys(edit);
            return;
        }
        if editor.listening.is_none() || editor.conflict.is_some() {
            return;
        }
        // Wait for release before treating a modifier pressed alone as a key.
        for &key in keys.get_just_pressed() {
            if matches!(key, KeyCode::Unidentified(_)) {
                continue;
            }
            if modifier(key) == 0 {
                self.offer_key(Chord::new(key, modifiers(keys)));
                return;
            }
            editor.pending_modifier = Some(key);
        }
        if let Some(key) = editor.pending_modifier
            && keys.just_released(key)
        {
            self.offer_key(Chord::new(key, 0));
        }
    }
}

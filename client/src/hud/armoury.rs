//! Native card and division editor. The draft stays separate from the
//! active deck until it validates and saves successfully.
use super::*;
use bevy::clipboard::Clipboard;
use isle_rules::catalog::{Card, DECK_NAME_LIMIT, Deck, Division, Entry, RANKS, catalog};
use std::sync::LazyLock;
use storage::Library;
use trial::Trial;

pub(super) mod art;
mod inspect;
pub(crate) mod muster;
mod storage;
#[cfg(test)]
mod tests;
mod trial;
mod ui;
mod weapons;

fn symbol(l: &mut Layout, icon: icons::Icon, x: f32, centre_y: f32, side: f32, ink: u32) {
    l.text([x, centre_y - side / 2., side, side], "", 1., ink, CLEAR)
        .icon = Some(icon);
}

const CARDS: usize = 11;
const DECKS: usize = 8;
const ROSTER: usize = 6;
const CATEGORIES: [&str; 9] = ["LOG", "INF", "TNK", "REC", "AA", "ART", "HEL", "AIR", "CMD"];

#[derive(Clone, Copy, PartialEq)]
pub enum Edit {
    Select(usize),
    DeckPage(usize),
    Clone,
    New,
    Save,
    Delete,
    Share,
    Import,
    Rename,
    DeckTitle,
    Cancel,
    Accept,
    Build,
    Decks,
    Browse,
    Focus,
    Formation(usize),
    Vacancy(usize),
    Card(usize),
    Page(usize),
    Category(usize),
    Choice(usize),
    Candidate(usize),
    DropCard(usize),
    Roster(usize),
    Rank(u32),
    Transport,
    PickTransport(usize),
    Add,
    Replace,
    Remove,
    Cards,
    Weapons,
    Trial,
    Opponent,
    Inspect,
    Analysis(bool),
    Carrier,
    Pin,
    Enlarge,
}

// In Build the yard takes the full left pane. Every other tool keeps a
// smaller, interactive view above the purchase controls.
#[derive(Clone, Copy, PartialEq)]
enum Pane {
    Build,
    Browse,
    Cards,
    Weapons,
}

pub struct Armoury {
    pub(crate) muster: muster::Muster,
    pane: Pane,
    close_up: bool,
    pub selected: usize,
    library: Library,
    draft: Deck,
    original: usize,
    deck_page: usize,
    card: usize,
    page: usize,
    category: &'static str,
    roster_page: usize,
    choice: Card,
    enlarged: bool,
    last_click: Option<(Edit, f64)>,
    opponent: usize,
    trial: Trial,
    inspecting: bool,
    analysis: bool,
    carrier: bool,
    transports_open: bool,
    hover_carrier: Option<usize>,
    pinned: Option<usize>,
    typing: Option<String>,
    pinned_rank: u32,
    confirm: Option<Edit>,
    status: String,
}

impl Default for Armoury {
    fn default() -> Self {
        Self::with_library(Library::default())
    }
}

impl Armoury {
    fn with_library(library: Library) -> Self {
        let draft = library.decks[0].clone();
        let choice = draft.cards[0];
        let status = library.load_status();
        let mut editor = Self {
            muster: muster::Muster::new(&draft),
            pane: Pane::Build,
            close_up: false,
            selected: 0,
            library,
            draft,
            original: 0,
            deck_page: 0,
            card: 0,
            page: 0,
            category: CATEGORIES[0],
            roster_page: 0,
            choice,

            enlarged: false,
            last_click: None,
            pinned_rank: 0,
            opponent: catalog().starter_for_seat(1, 0),
            trial: Trial::default(),
            inspecting: false,
            analysis: false,
            carrier: false,
            transports_open: false,
            hover_carrier: None,
            pinned: None,
            typing: None,
            confirm: None,
            status,
        };
        editor.inspect(choice);
        editor
    }
    pub fn open(&mut self) {
        self.build();
        self.muster.settle();
        self.last_click = None;
        self.transports_open = false;
        self.hover_carrier = None;
        if self.selected != self.original {
            self.load(self.selected);
        }
    }
    pub fn decks(&self) -> &[Deck] {
        &self.library.decks
    }

    fn load(&mut self, id: usize) {
        self.selected = id;
        self.original = id;
        self.deck_page = id / DECKS;
        let deck = self.decks()[id].clone();
        self.opponent = deck.opponent();
        self.set_draft(deck);
    }

    fn build(&mut self) {
        self.pane = Pane::Build;
        self.inspecting = false;
        self.analysis = false;
        self.enlarged = false;
        self.close_up = false;
        self.muster.view = default();
        self.muster.vacancy = None;
        self.carrier = false;
    }

    #[cfg(any(test, feature = "playtest"))]
    pub(crate) fn stage(&mut self, deck: Deck) {
        self.set_draft(deck);
    }

    #[cfg(feature = "playtest")]
    pub(crate) fn stage_add(&mut self, card: Card) {
        self.inspect(card);
        self.change(Edit::Add).unwrap();
    }

    fn set_draft(&mut self, deck: Deck) {
        self.status.clear();
        if deck.division != self.draft.division || deck.cards != self.draft.cards {
            self.muster = muster::Muster::new(&deck);
        }
        self.muster.settle();
        self.build();
        self.trial = Trial::default();
        self.draft = deck;
        self.last_click = None;
        self.page = 0;
        self.card = 0;
        if let Some(first) = self.draft.cards.first() {
            self.inspect(*first);
        }
    }

    fn modified(&self) -> bool {
        self.draft != self.decks()[self.original]
    }

    pub fn record(&mut self, deck: &Deck, outcome: Option<bool>) {
        // Remote decks and CPU trials do not contribute to local played records.
        if !self.decks().iter().any(|d| d == deck) {
            return;
        }
        let results = self.library.results.entry(deck.id.clone()).or_default();
        let column = match outcome {
            Some(true) => &mut results.wins,
            Some(false) => &mut results.losses,
            None => &mut results.draws,
        };
        *column = column.saturating_add(1);
        if let Err(e) = self.library.flush() {
            self.status = e;
        }
    }

    pub(crate) fn click(&mut self, edit: Edit, now: f64) -> Edit {
        let previous = self.last_click.take();
        let double = match edit {
            Edit::DeckTitle => Edit::Rename,
            Edit::Choice(index) => Edit::DropCard(index),
            Edit::Formation(_) => Edit::Focus,
            _ => return edit,
        };
        if previous.is_some_and(|(action, t)| action == edit && now - t < 0.35) {
            double
        } else {
            self.last_click = Some((edit, now));
            edit
        }
    }

    pub fn edit(&mut self, action: Edit, clipboard: &mut Clipboard) {
        if self.typing.is_some() && !matches!(action, Edit::Cancel | Edit::Accept) {
            return;
        }
        if self.confirm != Some(action)
            && (action == Edit::Delete
                || self.modified() && matches!(action, Edit::New | Edit::Select(_) | Edit::Import))
        {
            self.confirm = Some(action);
            self.status = if action == Edit::Delete {
                "Click Delete again to remove this local deck.".into()
            } else {
                "Unsaved changes. Repeat to discard or save the deck first.".into()
            };
            return;
        }
        self.confirm = None;
        self.status.clear();
        let result = match action {
            Edit::Share => storage::share(&self.draft).and_then(|code| {
                clipboard
                    .set_text(code)
                    .map_err(|_| "Clipboard unavailable".to_string())
                    .map(|_| {
                        self.status =
                            "Deck code copied. Paste it into Import on another machine.".into()
                    })
            }),
            Edit::Import => match clipboard.fetch_text().poll_result() {
                Some(Ok(code)) => storage::import(&code).map(|deck| {
                    self.set_draft(deck);
                    self.status = "Imported an unsaved copy.".into();
                }),
                _ => Err("Copy an SS1 deck code first".into()),
            },
            _ => self.change(action),
        };
        if let Err(msg) = result {
            self.status = msg;
        }
    }

    fn division(&self) -> &'static Division {
        &catalog().divisions[self.draft.division]
    }

    fn entries(&self) -> Vec<&'static Entry> {
        let units = &catalog().units;
        self.division()
            .roster
            .iter()
            .filter(|e| {
                units[e.unit].slot_category() == self.category && units[e.unit].capacity == 0
            })
            .collect()
    }
    fn entry(&self) -> &'static Entry {
        self.division()
            .roster
            .iter()
            .find(|e| e.unit == self.choice.unit)
            .expect("selected unit in division")
    }
    fn inspect(&mut self, card: Card) {
        self.carrier = false;
        self.choice = card;
        self.category = catalog().units[card.unit].slot_category();
        self.roster_page = self
            .entries()
            .iter()
            .position(|e| e.unit == card.unit)
            .unwrap_or(0)
            / ROSTER;
    }
    fn choose(&mut self, entry: &Entry) {
        self.carrier = false;
        let rank = entry.availability.iter().position(|&q| q > 0).unwrap_or(0);
        self.choice = Card {
            unit: entry.unit,
            transport: entry.transports.first().copied(),
            veterancy: rank as u32,
            quantity: entry.availability[rank],
        };
    }

    fn browse_vacancy(&mut self, index: usize) {
        let bay = self.muster.bays()[index];
        if bay.mark == muster::Mark::Parked {
            return;
        }
        if self.pane != Pane::Build {
            self.pane = Pane::Browse;
        }
        self.muster.vacancy = Some(index);
        self.category = muster::SLOT_NAMES[bay.category];
        // A vacancy guarantees at least one card below its copy limit.
        // Let the player browse even when they have spent all their AP.
        let (position, entry) = self
            .entries()
            .into_iter()
            .enumerate()
            .find(|(_, e)| {
                self.draft.cards.iter().filter(|c| c.unit == e.unit).count() < e.max_cards
            })
            .expect("a vacant slot has a matching roster entry");
        self.roster_page = position / ROSTER;
        self.choose(entry);
    }

    fn select_card(&mut self, index: usize) {
        self.card = index;
        self.page = index / CARDS;
        self.inspect(self.draft.cards[index]);
    }

    fn center_selected(&mut self) {
        let area = self.muster_area();
        let bay = self.muster.formations()[self.card].clone();
        self.muster.view.center_on(area, &bay);
    }

    fn matching_card(&self, unit: usize) -> Option<usize> {
        let cards = &self.draft.cards;
        if cards.get(self.card).is_some_and(|card| card.unit == unit) {
            Some(self.card)
        } else {
            cards.iter().position(|card| card.unit == unit)
        }
    }

    pub(crate) fn faction(&self) -> usize {
        usize::from(self.division().faction != "sdf")
    }

    pub(crate) fn muster_area(&self) -> Rect {
        if self.pane == Pane::Build {
            Rect::new(17., 126., 739., 566.)
        } else {
            Rect::new(770., 106., 1186., 106. + 416. * 440. / 722.)
        }
    }

    pub(crate) fn muster_focus(&self) -> Option<usize> {
        self.close_up.then_some(self.card)
    }

    pub(crate) fn zoom_muster(&mut self, size: Vec2, cursor: Vec2, factor: f32) {
        let pointer = cursor - (size * 0.5 - vec2(600., 340.)).round();
        let area = self.muster_area();
        if self.typing.is_some() || self.transports_open || !area.contains(pointer) {
            return;
        }
        if self.close_up {
            self.muster.view = muster::View::from_close_up(&self.muster.formations()[self.card]);
            self.close_up = false;
        }
        self.muster.view.zoom_at(area, pointer, factor);
        self.last_click = None;
    }

    pub(crate) fn preview(&self) -> Option<(usize, usize)> {
        (self.inspecting && !self.analysis || self.transports_open)
            .then(|| (self.focus(), self.faction()))
    }
    pub(crate) fn preview_area(&self) -> Rect {
        if self.pane == Pane::Build {
            Rect::new(770., 106., 1186., 359.)
        } else if self.enlarged {
            Rect::new(14., 129., 736., 569.)
        } else {
            Rect::new(14., 122., 280., 312.)
        }
    }

    fn focus(&self) -> usize {
        if self.carrier {
            self.hover_carrier
                .or(self.choice.transport)
                .unwrap_or(self.choice.unit)
        } else {
            self.choice.unit
        }
    }

    fn save(&mut self) -> Result<(), String> {
        let mut deck = self.draft.clone();
        deck.validate()?;
        if let Some(original) = catalog().starters.iter().find(|d| d.id == deck.id) {
            deck.id = storage::unique_id();
            if original.name == deck.name {
                deck.name = copy_name(&deck.name);
            }
        }
        let existing = self.decks().iter().position(|d| d.id == deck.id);
        let id = existing.unwrap_or(self.decks().len());
        let backup = self.library.decks.clone();
        if existing.is_some() {
            self.library.decks[id] = deck;
        } else {
            self.library.decks.push(deck);
        }
        if let Err(e) = self.library.flush() {
            self.library.decks = backup;
            return Err(e);
        }
        self.load(id);
        self.status = "Saved. This deck is selected for your next match.".into();
        Ok(())
    }

    pub(crate) fn change(&mut self, action: Edit) -> Result<(), String> {
        use Edit::*;
        if !matches!(
            action,
            Enlarge
                | Carrier
                | Choice(_)
                | Candidate(_)
                | Category(_)
                | Roster(_)
                | Rank(_)
                | Transport
                | PickTransport(_)
        ) {
            self.enlarged = false;
        }
        self.hover_carrier = None;
        if !matches!(action, Transport) {
            self.transports_open = false;
        }
        if matches!(action, Card(_) | Weapons)
            || self.pane != Pane::Build
                && matches!(
                    action,
                    Choice(_) | Candidate(_) | PickTransport(_) | Rank(_) | Transport
                )
        {
            self.inspecting = true;
            self.analysis = false;
        }
        match action {
            Enlarge => self.enlarged = !self.enlarged,
            Build => self.build(),
            Focus if !self.draft.cards.is_empty() => {
                let was_close = self.close_up;
                self.build();
                self.close_up = !was_close;
            }
            Decks => {
                self.build();
                self.pane = Pane::Cards;
            }
            Inspect => {
                self.inspecting = !self.inspecting;
                self.analysis = false;
                if self.pane == Pane::Build {
                    self.pane = Pane::Browse;
                }
                self.close_up = false;
            }
            Analysis(show) => self.analysis = show,
            Carrier if self.choice.transport.is_some() => {
                self.carrier = !self.carrier;
                self.pane = Pane::Weapons;
            }
            Pin => {
                self.pinned = self.pinned.is_none().then(|| self.focus());
                self.pinned_rank = self.choice.veterancy;
            }
            DeckTitle => {}
            Browse => self.pane = Pane::Browse,
            Cards => {
                self.pane = Pane::Cards;
                self.page = self.card / CARDS;
                self.close_up = false;
            }
            Weapons => {
                self.pane = Pane::Weapons;
                self.close_up = false;
            }
            Select(id) => self.load(id),
            DeckPage(i) => self.deck_page = i,
            Clone => {
                self.draft.id = storage::unique_id();
                self.draft.name = copy_name(&self.draft.name);
                self.status = "Editing an unsaved copy.".into();
            }
            New => {
                self.set_draft(Deck {
                    name: "New deck".into(),
                    id: storage::unique_id(),
                    division: self.draft.division,
                    ..Default::default()
                });
                self.status = "New deck".into();
            }
            Save => self.save()?,
            Delete if self.selected >= catalog().starters.len() => {
                let old = self.library.decks.remove(self.selected);
                if let Err(e) = self.library.flush() {
                    self.library.decks.insert(self.selected, old);
                    return Err(e);
                }
                self.load(0);
                self.status = "Local deck deleted.".into();
            }
            Rename => self.typing = Some(self.draft.name.clone()),
            Accept => {
                if let Some(text) = self.typing.take() {
                    let name = text.trim();
                    if name.is_empty() {
                        return Err("Enter a name first".into());
                    }
                    self.draft.name = name.into();
                }
            }
            Cancel => self.typing = None,
            Page(i) => self.page = i,
            Category(index) => {
                self.muster.vacancy = None;
                self.category = CATEGORIES[index];
                self.roster_page = 0;
                if let Some(entry) = self.entries().first() {
                    self.choose(entry);
                }
            }
            Roster(i) => self.roster_page = i,
            DropCard(index) => {
                self.change(Candidate(index))?;
                return self.change(Add);
            }
            Choice(index) | Candidate(index) => {
                let entry = &self.division().roster[index];
                self.carrier = false;
                if matches!(action, Choice(_))
                    && let Some(id) = self.matching_card(entry.unit)
                {
                    // A second copy may already have a different rank or
                    // transport configured when the double-click starts.
                    if self.card != id || self.choice.unit != entry.unit {
                        self.select_card(id);
                    }
                    self.center_selected();
                } else if entry.unit != self.choice.unit {
                    self.choose(entry);
                }
            }
            Card(index) => {
                self.muster.vacancy = None;
                if self.pane == Pane::Build {
                    self.pane = Pane::Cards;
                }
                self.close_up = false;
                self.select_card(index);
                self.center_selected();
            }
            Formation(index) => {
                self.muster.vacancy = None;
                self.select_card(index);
            }
            Vacancy(index) => self.browse_vacancy(index),
            Rank(index) => {
                let count = self.entry().availability[index as usize];
                if count == 0 {
                    return Err("This rank is unavailable.".into());
                }
                self.choice.veterancy = index;
                self.choice.quantity = count;
            }
            Transport => {
                self.transports_open = !self.transports_open;
                if self.transports_open {
                    self.carrier = true;
                    if self.pane != Pane::Build {
                        self.pane = Pane::Weapons;
                    }
                } else if self.pane == Pane::Build {
                    self.carrier = false;
                }
            }
            PickTransport(id) => {
                if !self.entry().transports.contains(&id) {
                    return Err("Transport unavailable".into());
                }
                self.choice.transport = Some(id);
                self.carrier = self.pane != Pane::Build;
                if self.carrier {
                    self.pane = Pane::Weapons;
                }
            }
            Add | Replace => {
                let mut candidate = self.draft.clone();
                let id = if action == Add || candidate.cards.is_empty() {
                    candidate.cards.push(self.choice);
                    candidate.cards.len() - 1
                } else {
                    candidate.cards[self.card] = self.choice;
                    self.card
                };
                let points = candidate.points()?;
                if let Some(old) = self.draft.cards.get(id) {
                    let before = self.muster.formations()[id].center;
                    self.muster.replace(id, self.choice);
                    if old.unit != self.choice.unit || old.transport != self.choice.transport {
                        let same_squad = old.unit == self.choice.unit
                            && self.muster.formations()[id].center == before;
                        self.muster.arrive(id, same_squad);
                    }
                } else {
                    self.muster.add(self.choice);
                    self.muster.arrive(id, false);
                }
                self.close_up = false;
                self.muster.view = default();
                self.card = id;
                self.page = id / CARDS;
                self.draft = candidate;
                self.muster.update_vacancies(points);
                if self.pane == Pane::Weapons {
                    self.pane = Pane::Cards;
                }
            }
            Remove if !self.draft.cards.is_empty() => {
                self.draft.cards.remove(self.card);
                self.muster.depart(self.card);
                self.muster
                    .update_vacancies(self.draft.points().unwrap_or_default());
                self.close_up = false;
                self.muster.view = default();
                if self.pane == Pane::Weapons {
                    self.pane = Pane::Cards;
                }
                self.card = self.card.min(self.draft.cards.len().saturating_sub(1));
                self.page = self.card / CARDS;
                if let Some(card) = self.draft.cards.get(self.card) {
                    self.inspect(*card);
                }
            }
            Trial => self.trial.run(
                self.draft.clone(),
                catalog().starters[self.opponent].clone(),
            )?,
            Opponent => {
                self.trial = trial::Trial::default();
                self.opponent = (self.opponent + 1) % catalog().starters.len();
            }
            _ => (),
        }
        if matches!(action, Add | Replace | Remove | Accept | Clone) {
            self.trial = trial::Trial::default();
        }
        Ok(())
    }
}

fn copy_name(original: &str) -> String {
    let mut text = original.to_owned();
    let suffix = " copy";
    while text.encode_utf16().count() + suffix.encode_utf16().count() > DECK_NAME_LIMIT {
        text.pop();
    }
    text + suffix
}

/// The same candidate drives the stats, weapons and rotating model.
/// Merely browsing never changes the transport which Add will purchase.
pub(crate) fn preview_transport(g: &mut Game) {
    if g.armoury.transports_open {
        g.armoury.hover_carrier = match g.cursor.and_then(|p| hit(g, p)) {
            Some(Action::Armoury(Edit::PickTransport(id))) => Some(id),
            _ => None,
        };
    }
}

pub(crate) fn deck_drop(g: &Game, p: Vec2) -> bool {
    let offset = (g.size * 0.5 - vec2(600., 340.)).round();
    let a = &g.armoury;
    a.typing.is_none()
        && !a.transports_open
        && (a.muster_area().contains(p - offset)
            || (!a.enlarged
                && a.pane == Pane::Cards
                && Rect::new(306., 160., 748., 617.).contains(p - offset)))
}
pub(super) fn draw(l: &mut Layout, g: &Game) {
    ui::draw(l, g);
}

impl Armoury {
    pub fn input(&mut self, keys: &ButtonInput<KeyCode>, bindings: &hotkeys::Bindings) -> bool {
        use KeyCode::*;
        let scope = if self.typing.is_some() {
            hotkeys::DECK_NAME
        } else {
            hotkeys::EDITOR
        };
        let key = |h| bindings.pressed(h, keys, scope);
        if self.typing.is_none() {
            if key(Hotkey::Back) {
                if self.transports_open {
                    self.transports_open = false;
                    self.hover_carrier = None;
                    if self.pane == Pane::Build {
                        self.carrier = false;
                    }
                } else if self.enlarged {
                    self.enlarged = false;
                } else if self.muster.view.zoomed() {
                    self.muster.view = default();
                } else if self.pane != Pane::Build || self.close_up {
                    self.build();
                } else {
                    return false;
                }
                return true;
            }
            if key(Hotkey::Rename) {
                let _ = self.change(Edit::Rename);
                return true;
            }
            return false;
        }
        if key(Hotkey::CancelName) {
            self.typing = None;
            return true;
        }
        if key(Hotkey::ApplyName) {
            if let Err(e) = self.change(Edit::Accept) {
                self.status = e;
            }
            return true;
        }
        let text = self.typing.as_mut().unwrap();
        let shift = keys.pressed(ShiftLeft) || keys.pressed(ShiftRight);
        if key(Hotkey::Erase) {
            text.pop();
            return true;
        }
        if key(Hotkey::ClearName) {
            text.clear();
            return true;
        }
        if keys.any_pressed([ControlLeft, ControlRight, AltLeft, AltRight]) {
            return true;
        }
        let letters = [
            KeyA, KeyB, KeyC, KeyD, KeyE, KeyF, KeyG, KeyH, KeyI, KeyJ, KeyK, KeyL, KeyM, KeyN,
            KeyO, KeyP, KeyQ, KeyR, KeyS, KeyT, KeyU, KeyV, KeyW, KeyX, KeyY, KeyZ,
        ];
        let digits = [
            Digit0, Digit1, Digit2, Digit3, Digit4, Digit5, Digit6, Digit7, Digit8, Digit9,
        ];
        for key in keys.get_just_pressed() {
            let ch = if let Some(i) = letters.iter().position(|k| k == key) {
                ((if shift { b'A' } else { b'a' }) + i as u8) as char
            } else if let Some(i) = digits.iter().position(|k| k == key) {
                (b'0' + i as u8) as char
            } else {
                match key {
                    Space => ' ',
                    Minus => '-',
                    Period => '.',
                    Quote => '\'',
                    _ => continue,
                }
            };
            if text.encode_utf16().count() < DECK_NAME_LIMIT {
                text.push(ch);
            }
        }
        true
    }
}

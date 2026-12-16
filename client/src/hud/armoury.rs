//! Native card, group and division editor. The draft stays separate from the
//! active deck until it validates and saves successfully.
use super::*;
use bevy::clipboard::Clipboard;
use isle_rules::catalog::{Card, Deck, Division, Entry, MAX_GROUP_CARDS, MAX_GROUPS, catalog};
use storage::Library;
use trial::Trial;

mod inspect;
mod storage;
#[cfg(test)]
mod tests;
mod trial;
mod ui;

const CARDS: usize = 11;
const DECKS: usize = 8;
const ROSTER: usize = 6;
const CATEGORIES: [&str; 8] = ["LOG", "INF", "TNK", "REC", "AA", "ART", "HEL", "AIR"];
const RANKS: [&str; 3] = ["Trained", "Veteran", "Elite"];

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
    NameGroup,
    Cancel,
    Accept,
    Card(usize),
    Page(usize),
    Category(usize),
    Choice(usize),
    Roster(usize),
    Rank(u32),
    Transport,
    Add,
    Replace,
    Remove,
    Tab(bool),
    Group(usize),
    NewGroup,
    RemoveGroup,
    Trial,
    Opponent,
    Inspect,
    Analysis(bool),
    Carrier,
    Pin,
}

pub struct Armoury {
    pub selected: usize,
    library: Library,
    draft: Deck,
    original: usize,
    deck_page: usize,
    card: usize,
    page: usize,
    category: usize,
    roster_page: usize,
    choice: Card,
    groups: bool,
    group: usize,
    opponent: usize,
    trial: Trial,
    inspecting: bool,
    analysis: bool,
    carrier: bool,
    pinned: Option<usize>,
    typing: Option<(Edit, String)>,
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
        let status = library.error.clone().unwrap_or_default();
        let mut editor = Self {
            selected: 0,
            library,
            draft,
            original: 0,
            deck_page: 0,
            card: 0,
            page: 0,
            category: 0,
            roster_page: 0,
            choice,
            groups: false,
            group: 0,
            opponent: 4,
            trial: Trial::default(),
            inspecting: false,
            analysis: false,
            carrier: false,
            pinned: None,
            typing: None,
            confirm: None,
            status,
        };
        editor.inspect(choice);
        editor
    }
    pub fn open(&mut self) {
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

    fn set_draft(&mut self, deck: Deck) {
        self.trial = Trial::default();
        self.draft = deck;
        self.groups = false;
        self.group = 0;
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
                    self.status = "Imported a copy. Review and save to use it.".into();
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
                units[e.unit].category == CATEGORIES[self.category] && units[e.unit].capacity == 0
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
        self.category = CATEGORIES
            .iter()
            .position(|&name| name == catalog().units[card.unit].category)
            .unwrap_or(0);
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

    fn focus(&self) -> usize {
        if self.carrier {
            self.choice.transport.unwrap_or(self.choice.unit)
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

    fn change(&mut self, action: Edit) -> Result<(), String> {
        use Edit::*;
        match action {
            Inspect => self.inspecting = !self.inspecting,
            Analysis(show) => self.analysis = show,
            Carrier => self.carrier = !self.carrier,
            Pin => self.pinned = self.pinned.is_none().then(|| self.focus()),
            Select(id) => self.load(id),
            DeckPage(i) => self.deck_page = i,
            Clone => {
                self.draft.id = storage::unique_id();
                self.draft.name = copy_name(&self.draft.name);
                self.status = "Editing a copy. Save to add it to the library.".into();
            }
            New => {
                self.set_draft(Deck {
                    name: "New deck".into(),
                    id: storage::unique_id(),
                    division: self.draft.division,
                    ..Default::default()
                });
                self.status = "Add cards from the division roster.".into();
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
            Rename => self.typing = Some((Rename, self.draft.name.clone())),
            NameGroup if !self.draft.groups.is_empty() => {
                self.typing = Some((NameGroup, self.draft.groups[self.group].name.clone()))
            }
            Accept => {
                if let Some((kind, text)) = self.typing.take() {
                    let name = text.trim();
                    if name.is_empty() {
                        return Err("Enter a name first".into());
                    }
                    if kind == Rename {
                        self.draft.name = name.into();
                    } else {
                        self.draft.groups[self.group].name = name.into();
                    }
                }
            }
            Cancel => self.typing = None,
            Page(i) => self.page = i,
            Category(index) => {
                self.category = index;
                self.roster_page = 0;
                if let Some(entry) = self.entries().first() {
                    self.choose(entry);
                }
            }
            Roster(i) => self.roster_page = i,
            Choice(index) => self.choose(&self.division().roster[index]),
            Card(index) if self.groups => {
                let group = self
                    .draft
                    .groups
                    .get_mut(self.group)
                    .ok_or("Create a group first")?;
                if let Some(pos) = group.cards.iter().position(|&j| j == index) {
                    if group.cards.len() == 1 {
                        return Err("Keep one card or remove the group".into());
                    }
                    group.cards.remove(pos);
                } else if group.cards.len() < MAX_GROUP_CARDS {
                    group.cards.push(index);
                } else {
                    return Err("A group holds up to eight cards".into());
                }
            }
            Card(index) => {
                self.card = index;
                self.inspect(self.draft.cards[index]);
            }
            Rank(index) => {
                let count = self.entry().availability[index as usize];
                if count == 0 {
                    return Err("This rank is unavailable.".into());
                }
                self.choice.veterancy = index;
                self.choice.quantity = count;
            }
            Transport => {
                let options = &self.entry().transports;
                if let Some(current) = self.choice.transport {
                    let i = options.iter().position(|&id| id == current).unwrap_or(0);
                    self.choice.transport = Some(options[(i + 1) % options.len()]);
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
                candidate.validate()?;
                self.card = id;
                self.page = id / CARDS;
                self.draft = candidate;
            }
            Remove if !self.draft.cards.is_empty() => {
                self.draft.cards.remove(self.card);
                for group in &mut self.draft.groups {
                    group.cards.retain(|&index| index != self.card);
                    for index in &mut group.cards {
                        if *index > self.card {
                            *index -= 1;
                        }
                    }
                }
                self.draft.groups.retain(|g| !g.cards.is_empty());
                self.group = self.group.min(self.draft.groups.len().saturating_sub(1));
                self.card = self.card.min(self.draft.cards.len().saturating_sub(1));
                self.page = self.card / CARDS;
                if let Some(card) = self.draft.cards.get(self.card) {
                    self.inspect(*card);
                }
            }
            Tab(groups) => self.groups = groups,
            Group(i) => self.group = i,
            NewGroup => {
                if self.draft.groups.len() == MAX_GROUPS {
                    return Err("A deck holds up to four groups".into());
                }
                if self.draft.cards.is_empty() {
                    return Err("Add a card before creating a group".into());
                }
                self.group = self.draft.groups.len();
                self.draft.groups.push(isle_rules::catalog::Group {
                    name: format!("Group {}", self.group + 1),
                    cards: vec![self.card],
                });
            }
            RemoveGroup if !self.draft.groups.is_empty() => {
                self.draft.groups.remove(self.group);
                self.group = self.group.saturating_sub(1);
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
        if matches!(
            action,
            Add | Replace | Remove | RemoveGroup | NewGroup | Accept | Clone
        ) || self.groups && matches!(action, Card(_))
        {
            self.trial = trial::Trial::default();
        }
        Ok(())
    }
}

fn copy_name(original: &str) -> String {
    let mut text = original.to_owned();
    while text.encode_utf16().count() > 35 {
        text.pop();
    }
    text + " copy"
}

pub(super) fn draw(l: &mut Layout, g: &Game) {
    ui::draw(l, g);
}

impl Armoury {
    pub fn input(&mut self, keys: &ButtonInput<KeyCode>) -> bool {
        use KeyCode::*;
        if self.typing.is_none() {
            if keys.just_pressed(F2) {
                let _ = self.change(Edit::Rename);
                return true;
            }
            return false;
        }
        if keys.just_pressed(Escape) {
            self.typing = None;
            return true;
        }
        if keys.just_pressed(Enter) {
            if let Err(e) = self.change(Edit::Accept) {
                self.status = e;
            }
            return true;
        }
        let (kind, text) = self.typing.as_mut().unwrap();
        let shift = keys.pressed(ShiftLeft) || keys.pressed(ShiftRight);
        if keys.just_pressed(Backspace) {
            text.pop();
        }
        if (keys.pressed(ControlLeft) || keys.pressed(ControlRight)) && keys.just_pressed(KeyA) {
            text.clear();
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
            if text.encode_utf16().count() < if *kind == Edit::NameGroup { 32 } else { 40 } {
                text.push(ch);
            }
        }
        true
    }
}

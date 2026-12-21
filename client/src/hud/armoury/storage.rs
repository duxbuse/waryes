//! Shared SS1 clipboard codes and local, versioned deck records.
use base64::{Engine, engine::general_purpose::STANDARD};
use isle_rules::catalog::{CARD_OUTSIDE_DIVISION, Deck, catalog};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

pub(super) fn unique_id() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!("local-{}-{now}", std::process::id())
}

pub(super) fn share(deck: &Deck) -> Result<String, String> {
    deck.validate()?;
    let mut saved = deck.to_saved();
    saved["id"] = Value::String("shared".into());
    Ok(format!("SS1.{}", STANDARD.encode(saved.to_string())))
}

pub(super) fn import(code: &str) -> Result<Deck, String> {
    let body = code
        .trim()
        .strip_prefix("SS1.")
        .filter(|s| s.len() <= 32768)
        .ok_or("Copy an SS1 deck code first")?;
    let bytes = STANDARD.decode(body).map_err(|_| "Invalid deck code")?;
    let data = serde_json::from_slice(&bytes).map_err(|_| "Invalid deck data")?;
    let mut deck = Deck::from_saved(data)?;
    deck.id = unique_id();
    Ok(deck)
}

#[derive(Serialize, Deserialize, Default, Clone)]
pub(super) struct Record {
    pub wins: u32,
    pub losses: u32,
    pub draws: u32,
}

#[derive(Serialize, Deserialize)]
struct Save {
    version: u32,
    decks: Vec<Value>,
    results: BTreeMap<String, Record>,
}

pub(super) struct Library {
    path: Option<PathBuf>,
    pub decks: Vec<Deck>,
    // Keep the original JSON so a later roster can restore these decks.
    unavailable: Vec<Value>,
    pub results: BTreeMap<String, Record>,
    pub error: Option<String>,
}

impl Default for Library {
    fn default() -> Self {
        let dir = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share")));
        Self::load(dir.map(|d| d.join("stellar-siege/armoury.json")))
    }
}

impl Library {
    pub fn load(path: Option<PathBuf>) -> Self {
        let mut library = Self {
            path,
            decks: catalog().starters.clone(),
            unavailable: Vec::new(),
            results: BTreeMap::new(),
            error: None,
        };
        let Some(file) = &library.path else {
            return library;
        };
        match fs::read(file) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Ok(bytes) if library.restore(&bytes).is_ok() => (),
            _ => {
                library.error = Some(
                    "Could not load armoury.json. Saving disabled to protect your file.".into(),
                )
            }
        }
        library
    }

    fn restore(&mut self, bytes: &[u8]) -> Result<(), String> {
        let saved: Save = serde_json::from_slice(bytes).map_err(|_| "Damaged file")?;
        if saved.version != 1 {
            return Err("Unknown version".into());
        }
        let mut ids: std::collections::HashSet<_> =
            self.decks.iter().map(|d| d.id.clone()).collect();
        for value in saved.decks {
            let id = value["id"].as_str().ok_or("Missing deck ID")?;
            if !ids.insert(id.to_owned()) {
                return Err("Duplicate deck ID".into());
            }
            match Deck::from_saved(value.clone()) {
                Ok(deck) => self.decks.push(deck),
                Err(reason) if reason == CARD_OUTSIDE_DIVISION => self.unavailable.push(value),
                Err(reason) => return Err(reason),
            }
        }
        self.results = saved.results;
        Ok(())
    }
    pub fn load_status(&self) -> String {
        if let Some(error) = &self.error {
            error.clone()
        } else if self.unavailable.is_empty() {
            String::new()
        } else {
            format!(
                "{} saved deck(s) kept offline because their divisions no longer offer those cards.",
                self.unavailable.len()
            )
        }
    }

    pub fn flush(&self) -> Result<(), String> {
        if let Some(error) = &self.error {
            return Err(error.clone());
        }
        let path = self.path.as_ref().ok_or("No local data folder")?;
        let folder = path.parent().ok_or("Invalid save location")?;
        let records = Save {
            version: 1,
            decks: self
                .decks
                .iter()
                .skip(catalog().starters.len())
                .map(Deck::to_saved)
                .chain(self.unavailable.iter().cloned())
                .collect(),
            results: self.results.clone(),
        };
        let bytes = serde_json::to_vec_pretty(&records).map_err(|e| e.to_string())?;
        let pending = folder.join(unique_id());
        fs::create_dir_all(folder)
            .and_then(|_| fs::write(&pending, bytes))
            .and_then(|_| fs::rename(&pending, path))
            .map_err(|e| format!("Save failed. {e}"))
    }
}

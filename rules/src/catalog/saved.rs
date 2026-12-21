//! Disk records use stable string IDs across builds.
use super::*;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Saved {
    id: String,
    name: String,
    division_id: String,
    units: Vec<SavedCard>,
    #[serde(default)]
    fixed_command_stock: bool,
    #[serde(default)]
    groups: Vec<Group>,
    #[serde(default)]
    description: String,
    #[serde(default)]
    emblem: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SavedCard {
    unit_id: String,
    transport_id: Option<String>,
    quantity: u32,
    veterancy: u32,
}

impl Deck {
    pub fn to_saved(&self) -> Value {
        let c = catalog();
        let cards=self.cards.iter().map(|card|{
            let mut v=json!({"unitId":c.units[card.unit].id,"quantity":card.quantity,"veterancy":card.veterancy});
            if let Some(id)=card.transport {v["transportId"]=json!(c.units[id].id);}
            v
        }).collect::<Vec<_>>();
        json!({"id":self.id,"name":self.name,"description":self.description,"emblem":self.emblem,
            "divisionId":c.divisions[self.division].id,"activationPoints":self.points().unwrap_or(0),
            "fixedCommandStock":true,"groups":self.groups,"units":cards})
    }

    pub fn from_saved(input: Value) -> Result<Self, String> {
        let saved: Saved = serde_json::from_value(input).map_err(|_| "Invalid deck data")?;
        let c = catalog();
        let division = c
            .divisions
            .iter()
            .position(|d| d.id == saved.division_id)
            .ok_or("Unknown division")?;
        let lookup = |id: &str| {
            c.units
                .iter()
                .position(|unit| unit.id == id)
                .ok_or("Unknown unit")
        };
        let mut cards = Vec::new();
        let mut remap = Vec::new();
        let mut balance = BTreeMap::<usize, i64>::new();
        if saved.units.len() > MAX_POINTS as usize {
            return Err("Too many cards".into());
        }
        for row in saved.units {
            let unit = lookup(&row.unit_id)?;
            let transport = row.transport_id.as_deref().map(lookup).transpose()?;
            if row.quantity == 0 {
                return Err("Invalid quantity".into());
            }
            // Legacy lists included one extra transport row per matching squad.
            if c.units[unit].capacity > 0 {
                if transport.is_some() {
                    return Err("Invalid standalone transport".into());
                }
                *balance.entry(unit).or_default() += i64::from(row.quantity);
                remap.push(None);
            } else {
                remap.push(Some(cards.len()));
                cards.push(Card {
                    unit,
                    transport,
                    quantity: row.quantity,
                    veterancy: row.veterancy,
                });
            }
        }
        if !balance.is_empty() {
            for card in &cards {
                if let Some(mount) = card.transport {
                    *balance.entry(mount).or_default() -= i64::from(card.quantity);
                }
            }
            if balance.values().any(|&n| n != 0) {
                return Err("Review transport pairings".into());
            }
        }
        // Older deck codes stored the previous rank-specific commander counts.
        // Refresh stock after matching any legacy transport rows.
        if !saved.fixed_command_stock {
            let roster = &c.divisions[division].roster;
            for card in &mut cards {
                if c.units[card.unit].commander
                    && let Some(row) = roster.iter().find(|r| r.unit == card.unit)
                    && let Some(&stock) = row.availability.get(card.veterancy as usize)
                {
                    card.quantity = stock;
                }
            }
        }
        let mut groups = saved.groups;
        for group in &mut groups {
            for id in &mut group.cards {
                *id = remap
                    .get(*id)
                    .copied()
                    .flatten()
                    .ok_or("Group references a missing squad")?;
            }
        }
        let deck = Self {
            id: saved.id,
            name: saved.name.trim().into(),
            description: saved.description,
            emblem: saved.emblem,
            division,
            cards,
            groups,
        };
        deck.validate()?;
        Ok(deck)
    }
}

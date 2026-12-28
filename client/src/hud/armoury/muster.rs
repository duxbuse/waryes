//! Session-local parking positions for the cards in an Armoury draft.
use bevy::prelude::{Rect, Vec2, vec2};
use isle_rules::catalog::{Card, MAX_POINTS, catalog};

pub(crate) const ELEVATION: f32 = 0.77;
pub(crate) const WIDTH: f32 = 46.;
pub(crate) const PICK_HEIGHT: f32 = 0.875;

// Each pair of rows shares a clear route through the side gates.
pub(crate) const LANES: [f32; 3] = [-9.75, 3.25, 16.25];
pub(crate) const ROWS: [(f32, f32); 5] = [
    (LANES[0] - 4., 5.),
    (LANES[0] + 4., 5.),
    (LANES[1] - 4., 5.),
    (LANES[1] + 4., 5.),
    (LANES[2] - 4., 5.),
];
const COLUMNS: usize = 8;
const HARDSTAND: f32 = 40.;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Arrival {
    pub seconds: f32,
    pub carrier_only: bool,
}

pub(crate) const DURATION: f32 = 3.6;
pub(crate) const PARK: f32 = 2.6;
pub(crate) const TRANSFER: f32 = 2.4;

/// Visual only. A departing formation no longer consumes AP or participates
/// in picking, validation or saving. Keep the pose it had at removal.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Departure {
    pub bay: Formation,
    pub elapsed: f32,
}

impl Departure {
    pub(crate) fn remaining(&self) -> f32 {
        let start = match self.bay.arrival {
            // A replacement ride must finish collecting its waiting squad.
            Some(a) if a.carrier_only && self.bay.passengers() => {
                self.bay.duration() + (PARK - a.seconds).max(0.)
            }
            Some(a) => a.seconds,
            None => self.bay.duration(),
        };
        start - self.elapsed
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Formation {
    pub card: Card,
    pub arrival: Option<Arrival>,
    pub center: Vec2,
    pub size: Vec2,
}

impl Formation {
    pub(crate) fn passengers(&self) -> bool {
        self.card.transport.is_some() && !catalog().units[self.card.unit].towed()
    }

    pub(crate) fn duration(&self) -> f32 {
        if self.passengers() {
            PARK + TRANSFER
        } else if catalog().units[self.card.unit].can_fly() {
            PARK
        } else {
            DURATION
        }
    }

    pub(crate) fn helicopter(&self) -> bool {
        catalog().units[self.card.transport.unwrap_or(self.card.unit)].helicopter
    }

    pub(crate) fn lane(&self) -> f32 {
        LANES
            .into_iter()
            .find(|&z| (self.center.y - z).abs() <= 4.)
            .unwrap()
    }

    /// The same orthographic projection as the scene, centred a little above
    /// ground so the selectable area covers the bodies rather than their feet.
    pub(crate) fn rect(&self, area: Rect) -> Rect {
        let (sin, cos) = ELEVATION.sin_cos();
        let scale = area.width() / WIDTH;
        let projected = vec2(self.center.x, self.center.y * sin - PICK_HEIGHT * cos);
        Rect::from_center_size(
            area.center() + projected * scale,
            self.size * vec2(1., sin) * (scale * 0.96),
        )
    }
}

/// Preferred row and column, independent of activation slots. A command
/// squad with an airlift belongs on the apron alongside the other aircraft.
fn home(card: Card) -> (usize, usize) {
    let units = &catalog().units;
    let unit = &units[card.unit];
    let mover = &units[card.transport.unwrap_or(card.unit)];
    match unit.category.as_str() {
        "AIR" => (0, 1),
        _ if mover.helicopter => (0, 4),
        "LOG" => (0, 7),
        _ if unit.can_be_transported && !unit.towed() => (4, 3),
        "AA" => (1, 1),
        "ART" => (1, 5),
        "REC" => (2, 1),
        "TNK" => (2, 4),
        _ => (4, 3),
    }
}

#[derive(Default)]
pub(crate) struct Muster {
    // One entry per draft index, even for two identical cards.
    formations: Vec<Formation>,
    departures: Vec<Departure>,
    compact: bool,
}

impl Muster {
    pub(crate) fn new(cards: &[Card]) -> Self {
        let mut muster = Self::default();
        for &card in cards {
            muster.add(card);
        }
        muster
    }

    pub(crate) fn formations(&self) -> &[Formation] {
        &self.formations
    }

    pub(crate) fn departures(&self) -> &[Departure] {
        &self.departures
    }

    pub(crate) fn settle(&mut self) {
        self.departures.clear();
        for bay in &mut self.formations {
            bay.arrival = None;
        }
    }

    pub(crate) fn advance(&mut self, dt: f32) {
        self.departures.retain_mut(|out| {
            out.elapsed += dt;
            out.remaining() > 0.
        });
        for bay in &mut self.formations {
            if let Some(active) = &mut bay.arrival {
                active.seconds += dt;
                if active.seconds >= bay.duration() {
                    bay.arrival = None;
                }
            }
        }
    }

    pub(crate) fn arrive(&mut self, index: usize, carrier_only: bool) {
        // A replacement takes over this bay immediately, even if its
        // previous occupant was still on the road.
        self.formations[index].arrival = None;
        let bay = self.formations[index];
        if catalog().units[bay.card.unit].id == "support_fob" {
            return;
        }
        // Stagger vehicles entering the same gate. Keep the line short
        // even during repeated double-clicks, with no delayed edits.
        let mut delay = 0_f32;
        for other in &self.formations {
            if let Some(active) = other.arrival
                && !bay.helicopter()
                && !other.helicopter()
                && other.lane() == bay.lane()
                && other.center.x.signum() == bay.center.x.signum()
            {
                delay = delay.max(0.62 - active.seconds);
            }
        }
        self.formations[index].arrival = Some(Arrival {
            seconds: -delay.min(1.24).max(self.clearance(bay.center)),
            carrier_only,
        });
    }

    // Prefer a vacant bay. Even if the player cycles through the entire
    // yard in seconds, the next arrival can wait for the last one to leave.
    fn clearance(&self, center: Vec2) -> f32 {
        self.departures
            .iter()
            .find(|d| d.bay.center == center)
            .map_or(0., Departure::remaining)
    }

    pub(crate) fn add(&mut self, card: Card) {
        // Current divisions fit the standard layout. Leave a denser fallback
        // up to the rules limit, retaining that spacing on subsequent removals.
        if !self.compact && self.formations.len() == ROWS.len() * COLUMNS {
            self.compact = true;
            self.departures.clear();
            for group in std::mem::take(&mut self.formations) {
                self.add(group.card);
            }
        }
        self.formations.push(self.place(card));
    }

    pub(crate) fn replace(&mut self, index: usize, card: Card) {
        if home(self.formations[index].card) == home(card) {
            self.formations[index].card = card;
        } else {
            self.remove(index);
            self.formations.insert(index, self.place(card));
        }
    }

    fn remove(&mut self, index: usize) -> Formation {
        self.formations.remove(index)
    }

    pub(crate) fn depart(&mut self, index: usize) {
        let bay = self.remove(index);
        if catalog().units[bay.card.unit].id != "support_fob"
            && bay
                .arrival
                .is_none_or(|a| a.seconds > 0. || (a.carrier_only && bay.passengers()))
        {
            self.departures.push(Departure { bay, elapsed: 0. });
        }
    }

    fn place(&self, card: Card) -> Formation {
        let columns = if self.compact {
            (MAX_POINTS as usize).div_ceil(ROWS.len())
        } else {
            COLUMNS
        };
        let width = HARDSTAND / columns as f32;
        let (row, column) = home(card);
        // Find the closest free spot in the preferred row, then overflow
        // into adjacent rows. Never move another card to make space.
        (0..ROWS.len() * columns)
            .map(|slot| {
                let (r, c) = (slot / columns, slot % columns);
                let (z, depth) = ROWS[r];
                let x = (c as f32 + 0.5) * width - HARDSTAND * 0.5;
                let bay = Formation {
                    card,
                    arrival: None,
                    center: vec2(x, z),
                    size: vec2(width, depth),
                };
                ((r.abs_diff(row), c.abs_diff(column)), bay)
            })
            .filter(|(_, bay)| {
                self.formations
                    .iter()
                    .all(|other| other.center != bay.center)
            })
            .min_by_key(|(distance, bay)| (self.clearance(bay.center) > 0., *distance))
            .expect("an Armoury draft has at most MAX_POINTS cards")
            .1
    }
}

#[cfg(any(test, feature = "playtest"))]
pub(crate) mod capacity;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replacing_an_incoming_vehicle_does_not_queue_behind_itself() {
        let data = catalog();
        let logistics = |id| Card {
            unit: data.units.iter().position(|u| u.id == id).unwrap(),
            transport: None,
            quantity: 1,
            veterancy: 0,
        };
        let mut yard = Muster::new(&[logistics("support_truck")]);
        yard.arrive(0, false);
        yard.advance(0.1);
        yard.replace(0, logistics("support_truck_heavy"));
        yard.arrive(0, false);
        assert_eq!(yard.formations()[0].arrival.unwrap().seconds, 0.);
        yard.replace(0, logistics("support_fob"));
        yard.arrive(0, false);
        assert!(yard.formations()[0].arrival.is_none());
    }

    #[test]
    fn an_interrupted_arrival_leaves_from_the_reached_pose_and_never_owns_a_card() {
        let card = catalog().starters[0].cards[0];
        let mut yard = Muster::new(&[card, card]);
        yard.arrive(0, false);
        yard.advance(PARK + 0.6);
        let first = yard.formations()[0];
        let second = yard.formations()[1];
        yard.depart(0);
        assert_eq!(yard.formations(), &[second]);
        let out = yard.departures()[0];
        assert_eq!(out.bay, first);
        assert_eq!(out.remaining(), first.arrival.unwrap().seconds);
        yard.add(card);
        assert_ne!(yard.formations()[1].center, first.center);
        yard.depart(0);
        assert_eq!(yard.departures().len(), 2);
        yard.advance(PARK + 0.7);
        assert_eq!(yard.departures().len(), 1);
        yard.settle();
        assert!(yard.departures().is_empty());
        assert_eq!(yard.formations().len(), 1);
    }

    #[test]
    fn a_waiting_squad_is_picked_up_even_if_its_new_ride_is_en_route() {
        let card = catalog().starters[0].cards[0];
        let mut yard = Muster::new(&[card]);
        assert!(yard.formations()[0].passengers());
        yard.arrive(0, true);
        yard.advance(1.);
        yard.depart(0);
        yard.advance(PARK - 1.);
        assert!((yard.departures()[0].remaining() - (PARK + TRANSFER)).abs() < 0.001);
        yard.advance(PARK + TRANSFER + 0.01);
        assert!(yard.departures().is_empty());
    }

    #[test]
    fn cancelling_a_queued_arrival_does_not_spawn_a_departure() {
        let card = catalog().starters[0].cards[0];
        let mut yard = Muster::new(&[card]);
        yard.arrive(0, false);
        yard.depart(0);
        assert!(yard.departures().is_empty());
    }

    #[test]
    fn removing_one_of_two_identical_cards_frees_only_its_bay() {
        let card = catalog().starters[0].cards[0];
        let mut muster = Muster::new(&[card, card]);
        let first = muster.formations()[0].center;
        let second = muster.formations()[1].center;
        assert_ne!(first, second);
        muster.remove(0);
        assert_eq!(muster.formations()[0].center, second);
        muster.add(card);
        assert_eq!(muster.formations()[1].center, first);
    }

    #[test]
    fn replacing_a_carrier_only_moves_its_squad_if_it_switches_to_airlift() {
        let data = catalog();
        let id = |name: &str| data.units.iter().position(|u| u.id == name).unwrap();
        let mut card = Card {
            unit: id("sdf_command_squad"),
            transport: Some(id("sdf_transport_truck")),
            quantity: 3,
            veterancy: 0,
        };
        let mut muster = Muster::new(&[card, card]);
        let bay = muster.formations()[0].center;
        let neighbour = muster.formations()[1];
        card.transport = Some(id("sdf_scout_carrier"));
        card.veterancy = 1;
        muster.replace(0, card);
        assert_eq!(muster.formations()[0].center, bay);
        assert_eq!(muster.formations()[0].card, card);
        card.transport = Some(id("sdf_grav_lander"));
        muster.replace(0, card);
        assert_eq!(muster.formations()[0].center.y, ROWS[0].0);
        assert_eq!(muster.formations()[1], neighbour);
    }

    fn check_layout(cards: &[Card]) {
        let muster = Muster::new(cards);
        let groups = muster.formations();
        assert_eq!(cards.len(), groups.len());
        assert_eq!(groups, Muster::new(cards).formations());
        let area = Rect::new(14., 129., 736., 569.);
        for (i, group) in groups.iter().enumerate() {
            assert_eq!(group.card, cards[i]);
            let bounds = group.rect(area);
            assert!(area.contains(bounds.min) && area.contains(bounds.max));
            assert!(
                groups[..i]
                    .iter()
                    .all(|other| bounds.intersect(other.rect(area)).area() == 0.)
            );
        }
    }

    #[test]
    fn empty_starter_and_maximum_decks_have_distinct_targets() {
        check_layout(&[]);
        for deck in &catalog().starters {
            check_layout(&deck.cards);
        }
        let mut limited_stock = catalog().starters[0].cards[0];
        limited_stock.quantity = 1;
        check_layout(&[limited_stock; MAX_POINTS as usize]);
    }

    #[test]
    fn maximum_decks_and_helicopter_forces_fit_every_division() {
        let data = catalog();
        let limits = [
            ("sdf_101st_airborne", 38, 22),
            ("sdf_212th_heavy_armor", 33, 6),
            ("sdf_45th_siege", 33, 3),
            ("sdf_7th_mechanized", 35, 5),
            ("vanguard_10th_scout", 35, 7),
            ("vanguard_1st_veteran", 30, 5),
            ("vanguard_2nd_battle", 33, 6),
            ("vanguard_8th_assault", 35, 11),
        ];
        assert_eq!(limits.len(), data.divisions.len());
        for (id, max_cards, max_helicopters) in limits {
            let division = data.divisions.iter().position(|d| d.id == id).unwrap();
            let full = capacity::maximum(division, false);
            let airborne = capacity::maximum(division, true);
            check_layout(&full.cards);
            check_layout(&airborne.cards);
            assert_eq!(full.cards.len(), max_cards, "{id}");
            let helicopters = airborne
                .cards
                .iter()
                .filter(|c| data.units[c.transport.unwrap_or(c.unit)].helicopter)
                .count();
            assert_eq!(helicopters, max_helicopters, "{id}");
        }
    }

    #[test]
    fn an_airborne_deck_can_overflow_the_apron() {
        let data = catalog();
        let mut deck = data
            .starters
            .iter()
            .find(|deck| deck.id == "starter_sdf_101st_airborne")
            .unwrap()
            .clone();
        let division = &data.divisions[deck.division];
        deck.cards.clear();
        for entry in &division.roster {
            let unit = &data.units[entry.unit];
            let transport = entry
                .transports
                .iter()
                .copied()
                .find(|&id| data.units[id].helicopter);
            if unit.capacity > 0 || (!unit.can_fly() && transport.is_none()) {
                continue;
            }
            for _ in 0..entry.max_cards {
                deck.cards.push(Card {
                    unit: entry.unit,
                    transport,
                    quantity: entry.availability[0],
                    veterancy: 0,
                });
                if deck.validate().is_err() {
                    deck.cards.pop();
                    break;
                }
            }
        }
        assert!(deck.cards.len() >= 30);
        check_layout(&deck.cards);
    }
}

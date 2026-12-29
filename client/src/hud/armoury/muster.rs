//! Session-local parking positions for the cards in an Armoury draft.
use crate::field::{YardDrive, YardLayout};
use bevy::prelude::{Rect, Vec2, Vec3, vec2, vec3};
use isle_rules::catalog::{Card, Deck, MAX_POINTS, catalog};
use std::sync::Arc;

pub(crate) const ELEVATION: f32 = 0.77;
pub(crate) const WIDTH: f32 = 46.;
pub(crate) const PICK_HEIGHT: f32 = 0.875;
pub(crate) const CLOSE_WIDTH: f32 = 10.6;
pub(crate) const MIN_WIDTH: f32 = WIDTH / 7.;

/// The visible part of the yard, in projected units. Both pane sizes
/// share an aspect ratio, so resizing never changes the point in view.
#[derive(Clone, Copy)]
pub(crate) struct View {
    pub(crate) width: f32,
    center: Vec2,
}

impl Default for View {
    fn default() -> Self {
        Self {
            width: WIDTH,
            center: Vec2::ZERO,
        }
    }
}

impl View {
    pub(super) fn zoomed(self) -> bool {
        self.width < WIDTH
    }

    pub(super) fn from_close_up(bay: &Formation) -> Self {
        Self {
            width: CLOSE_WIDTH,
            center: bay.projected_center(),
        }
    }

    pub(super) fn zoom_at(&mut self, area: Rect, pointer: Vec2, factor: f32) {
        let width = (self.width / factor).max(MIN_WIDTH);
        // Opposite turns of the wheel can leave a subpixel rounding error.
        if width >= WIDTH - 0.0001 {
            *self = Self::default();
            return;
        }
        // Keep the point under the pointer fixed until we reach an edge.
        let offset = (pointer - area.center()) / area.width();
        self.center += offset * (self.width - width);
        self.width = width;
        self.clamp_center(area);
    }

    pub(super) fn center_on(&mut self, area: Rect, bay: &Formation) {
        self.center = bay.projected_center();
        self.clamp_center(area);
    }

    fn clamp_center(&mut self, area: Rect) {
        let limit = area.size() * (0.5 * (WIDTH - self.width) / area.width());
        self.center = self.center.clamp(-limit, limit);
    }

    pub(super) fn projected_yard(self, area: Rect) -> Rect {
        Rect::from_center_size(
            area.center() - self.center * (area.width() / self.width),
            area.size() * (WIDTH / self.width),
        )
    }

    /// Recenter in depth as well as across the screen. At high zoom the
    /// front rows would otherwise pass behind the camera.
    pub(crate) fn target(self) -> Vec3 {
        let (sin, cos) = ELEVATION.sin_cos();
        vec3(
            self.center.x,
            PICK_HEIGHT,
            (self.center.y + PICK_HEIGHT * cos) / sin,
        )
    }
}

// Each pair of rows shares a clear route through the side gates.
pub(crate) const LANES: [f32; 3] = [-9.75, 3.25, 16.25];
pub(crate) const ROWS: [(f32, f32); 5] = [
    (LANES[0] - 4., 5.),
    (LANES[0] + 4., 5.),
    (LANES[1] - 4., 5.),
    (LANES[1] + 4., 5.),
    (LANES[2] - 4., 5.),
];
const HARDSTAND: f32 = 40.;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Arrival {
    pub seconds: f32,
    pub carrier_only: bool,
    pub drive: Arc<YardDrive>,
}

pub(crate) const TRANSFER: f32 = 2.4;

/// Visual only. A departing formation no longer consumes AP or participates
/// in picking, validation or saving. Keep the pose it had at removal.
#[derive(Debug)]
pub(crate) struct Departure {
    pub bay: Formation,
    pub elapsed: f32,
    pub drive: YardDrive,
}

impl Departure {
    /// An arriving replacement must reach the waiting squad before
    /// boarding. A partially unloaded squad only retraces its own steps.
    pub(crate) fn boarding_time(&self) -> f32 {
        if !self.bay.passengers() {
            return 0.;
        }
        let park = self.bay.parking_time();
        match &self.bay.arrival {
            Some(a) if a.carrier_only => TRANSFER + (park - a.seconds).max(0.),
            Some(a) => (a.seconds - park).clamp(0., TRANSFER),
            None => TRANSFER,
        }
    }

    pub(crate) fn remaining(&self) -> f32 {
        self.boarding_time() + self.drive.duration() - self.elapsed
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Formation {
    pub card: Card,
    pub arrival: Option<Arrival>,
    pub center: Vec2,
    pub size: Vec2,
}

impl Formation {
    #[cfg(test)]
    pub(crate) fn check_same_arrival(&self, prior: &Self) {
        // Traffic may change the remaining path, never the card or its
        // current pose, momentum or progress through the arrival.
        assert_eq!(self.card, prior.card);
        assert_eq!(self.center, prior.center);
        assert_eq!(self.size, prior.size);
        let a = self.arrival.as_ref().unwrap();
        let b = prior.arrival.as_ref().unwrap();
        assert_eq!(a.seconds, b.seconds);
        assert_eq!(a.carrier_only, b.carrier_only);
        a.drive.check_continuity(&b.drive, a.seconds);
    }

    pub(crate) fn passengers(&self) -> bool {
        self.card.transport.is_some() && !catalog().units[self.card.unit].towed()
    }

    pub(crate) fn parking_time(&self) -> f32 {
        self.arrival.as_ref().map_or(0., |a| a.drive.duration())
    }

    pub(crate) fn duration(&self) -> f32 {
        let unload = self.passengers() && self.arrival.as_ref().is_some_and(|a| !a.carrier_only);
        self.parking_time() + if unload { TRANSFER } else { 0. }
    }

    pub(crate) fn interrupted_drive(&self) -> Option<(&YardDrive, f32)> {
        let a = self.arrival.as_ref()?;
        (!a.carrier_only && a.seconds < a.drive.duration()).then_some((&a.drive, a.seconds))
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

    fn projected_center(&self) -> Vec2 {
        let (sin, cos) = ELEVATION.sin_cos();
        vec2(self.center.x, self.center.y * sin - PICK_HEIGHT * cos)
    }

    /// The same orthographic projection as the scene, centred a little above
    /// ground so the selectable area covers the bodies rather than their feet.
    pub(crate) fn rect(&self, area: Rect) -> Rect {
        let scale = area.width() / WIDTH;
        Rect::from_center_size(
            area.center() + self.projected_center() * scale,
            self.size * vec2(1., ELEVATION.sin()) * (scale * 0.96),
        )
    }
}

// Follow a continuous path through the five rows. Keep aircraft by the
// apron and infantry by the southern gate, even on an empty draft.
pub(super) const SLOT_NAMES: [&str; 9] =
    ["AIR", "HEL", "LOG", "AA", "ART", "REC", "TNK", "CMD", "INF"];
pub(crate) const SLOT_COLORS: [u32; SLOT_NAMES.len()] = [
    0x65baff, // AIR
    0xc194ff, // HEL
    0xffe962, // LOG
    0xff7076, // AA
    0xff91cf, // ART
    0x43e4d9, // REC
    0xffa242, // TNK
    0xdde8f1, // CMD
    0x8cdc67, // INF
];

pub(super) fn category(name: &str) -> usize {
    SLOT_NAMES
        .iter()
        .position(|&slot| slot == name)
        .expect("known slot category")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mark {
    Parked,
    Open,
    Blocked,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Bay {
    pub(crate) center: Vec2,
    pub(crate) size: Vec2,
    pub(crate) category: usize,
    pub(crate) mark: Mark,
}

fn parking(capacity: [usize; SLOT_NAMES.len()]) -> Vec<Bay> {
    // A division can have more slots than it can buy with 50 AP.
    // Size the rows once, so adding a card never moves the other bays.
    let total = capacity.iter().sum::<usize>();
    let mut slots = capacity
        .into_iter()
        .enumerate()
        .flat_map(|(category, count)| std::iter::repeat_n(category, count));
    let mut bays = Vec::with_capacity(total);
    for (row, (z, depth)) in ROWS.into_iter().enumerate() {
        let columns = total / ROWS.len() + usize::from(row < total % ROWS.len());
        let width = HARDSTAND / columns.max(1) as f32;
        for column in 0..columns {
            let x = (column as f32 + 0.5) * width - HARDSTAND * 0.5;
            bays.push(Bay {
                center: vec2(if row % 2 == 0 { x } else { -x }, z),
                size: vec2(width, depth),
                category: slots.next().unwrap(),
                mark: Mark::Open,
            });
        }
    }
    // Fill from the front gate outwards. A + should mark the same
    // ground bay an arriving unit will take when space is limited.
    bays.sort_by(|a, b| {
        b.center
            .y
            .total_cmp(&a.center.y)
            .then(a.center.x.abs().total_cmp(&b.center.x.abs()))
    });
    bays
}

fn slot(card: Card) -> usize {
    category(catalog().units[card.unit].slot_category())
}

fn airlift(card: Card) -> bool {
    card.transport
        .is_some_and(|id| catalog().units[id].helicopter)
}

pub(crate) struct Muster {
    pub(crate) view: View,
    // The next matching addition can use a specific empty bay without
    // changing which existing card is selected for Replace or Remove.
    pub(super) vacancy: Option<usize>,
    // One entry per draft index, even for two identical cards.
    formations: Vec<Formation>,
    layout: YardLayout,
    departures: Vec<Departure>,
    bays: Vec<Bay>,
    costs: [&'static [u32]; SLOT_NAMES.len()],
}

impl Muster {
    pub(crate) fn new(deck: &Deck) -> Self {
        let data = catalog();
        let division = &data.divisions[deck.division];
        // Don't advertise slots that can never be filled. For instance,
        // the Siege Regiment has AIR costs but no standalone aircraft.
        let mut copies = [0; SLOT_NAMES.len()];
        for entry in &division.roster {
            let unit = &data.units[entry.unit];
            if unit.capacity == 0 {
                copies[category(unit.slot_category())] += entry.max_cards;
            }
        }
        let costs = std::array::from_fn(|i| {
            let prices = division
                .slots
                .get(SLOT_NAMES[i])
                .map(Vec::as_slice)
                .unwrap_or_default();
            &prices[..prices.len().min(copies[i])]
        });
        let mut muster = Self {
            view: View::default(),
            vacancy: None,
            formations: Vec::with_capacity(deck.cards.len()),
            layout: YardLayout::new(usize::from(division.faction != "sdf")),
            departures: Vec::new(),
            bays: parking(costs.map(<[u32]>::len)),
            costs,
        };
        for &card in &deck.cards {
            muster.add(card);
        }
        muster.update_vacancies(deck.points().unwrap_or_default());
        muster
    }

    pub(crate) fn bays(&self) -> &[Bay] {
        &self.bays
    }

    pub(super) fn costs(&self, name: &str) -> &[u32] {
        self.costs[category(name)]
    }

    // Each category offers a separate way to spend the remaining AP.
    // Within a category the later slots must also pay for the earlier ones.
    pub(super) fn update_vacancies(&mut self, spent: u32) {
        self.vacancy = None;
        let mut used = [0; SLOT_NAMES.len()];
        for group in &self.formations {
            used[slot(group.card)] += 1;
        }
        let mut budget = [MAX_POINTS - spent; SLOT_NAMES.len()];
        for bay in &mut self.bays {
            if bay.mark != Mark::Parked {
                let i = bay.category;
                let cost = self.costs[i][used[i]];
                used[i] += 1;
                bay.mark = if budget[i] >= cost {
                    Mark::Open
                } else {
                    Mark::Blocked
                };
                budget[i] = budget[i].saturating_sub(cost);
            }
        }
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
        let bay = &self.formations[index];
        if carrier_only && bay.card.transport.is_none() {
            return;
        }
        let Some(drive) = self.layout.drive(bay, false) else {
            return;
        };
        // Stagger vehicles entering the same gate. Keep the line short
        // even during repeated double-clicks, with no delayed edits.
        let mut delay = 0_f32;
        for other in &self.formations {
            if let Some(active) = &other.arrival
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
            drive: Arc::new(drive),
        });
        self.layout
            .traffic(&mut self.formations, &mut self.departures, Some(index));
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
        let formation = self.place(card);
        self.formations.push(formation);
    }

    pub(crate) fn replace(&mut self, index: usize, card: Card) {
        let old = self.formations[index].card;
        if slot(old) == slot(card) && airlift(old) == airlift(card) {
            self.formations[index].card = card;
        } else {
            self.remove(index);
            let formation = self.place(card);
            self.formations.insert(index, formation);
        }
    }

    fn remove(&mut self, index: usize) -> Formation {
        let group = self.formations.remove(index);
        self.bays
            .iter_mut()
            .find(|b| b.center == group.center)
            .unwrap()
            .mark = Mark::Open;
        group
    }

    pub(crate) fn depart(&mut self, index: usize) {
        let bay = self.remove(index);
        if bay
            .arrival
            .as_ref()
            .is_none_or(|a| a.seconds > 0. || (a.carrier_only && bay.passengers()))
            && let Some(drive) = self.layout.drive(&bay, true)
        {
            self.departures.push(Departure {
                bay,
                elapsed: 0.,
                drive,
            });
            self.layout
                .traffic(&mut self.formations, &mut self.departures, None);
        }
    }

    fn place(&mut self, card: Card) -> Formation {
        let category = slot(card);
        // Use the front of each section for ground vehicles and the rear
        // for airlifts. Leave a departing group's route clear when possible.
        let lift = airlift(card);
        let index = self
            .bays
            .iter()
            .enumerate()
            .filter(|(_, b)| b.category == category && b.mark != Mark::Parked)
            .min_by_key(|&(i, b)| {
                (
                    self.vacancy != Some(i),
                    self.clearance(b.center) > 0.,
                    b.mark == Mark::Blocked,
                    if lift { self.bays.len() - i } else { i },
                )
            })
            .expect("an accepted card has a slot in its category")
            .0;
        let bay = &mut self.bays[index];
        bay.mark = Mark::Parked;
        Formation {
            card,
            arrival: None,
            center: bay.center,
            size: bay.size,
        }
    }
}

#[cfg(any(test, feature = "playtest"))]
pub(crate) mod capacity;

#[cfg(test)]
mod tests {
    use super::*;

    fn mechanized(cards: &[Card]) -> Muster {
        let mut deck = catalog().starters[0].clone();
        deck.cards = cards.to_vec();
        Muster::new(&deck)
    }

    #[test]
    fn a_fast_arrival_passes_its_leader_without_overlapping() {
        let card = |name| Card {
            unit: catalog().units.iter().position(|u| u.id == name).unwrap(),
            transport: None,
            quantity: 1,
            veterancy: 0,
        };
        let mut yard = mechanized(&[card("support_truck_heavy"), card("vanguard_scout_skimmer")]);
        for (i, x) in [-6., -2.].into_iter().enumerate() {
            yard.formations[i].center = vec2(x, ROWS[1].0);
            yard.arrive(i, false);
        }
        let mut passed = false;
        let mut gap = f32::INFINITY;
        let required: f32 = yard
            .formations
            .iter()
            .map(|b| b.arrival.as_ref().unwrap().drive.radius())
            .sum();
        let lane = LANES[0] * 8.;
        for _ in 0..60 * isle_rules::HZ {
            let [a, b] = [0, 1].map(|i| {
                yard.formations[i]
                    .arrival
                    .as_ref()
                    .filter(|a| a.seconds >= 0.)
                    .map(|a| a.drive.position(a.seconds))
            });
            if let (Some(a), Some(b)) = (a, b) {
                gap = gap.min(a.distance(b));
                passed |= b.x > a.x && a.x < -90. && (a.y - lane).abs() < 10.;
            }
            yard.advance(1. / isle_rules::HZ as f32);
        }
        assert!(
            gap + 0.001 >= required,
            "closest centres {gap} m, need {required} m"
        );
        assert!(passed, "the skimmer should pass on the access road");
        assert!(yard.formations.iter().all(|b| b.arrival.is_none()));
    }

    #[test]
    fn a_behemoth_has_time_to_turn_at_its_configured_rate_in_both_directions() {
        let unit = catalog()
            .units
            .iter()
            .position(|u| u.id == "sdf_behemoth")
            .unwrap();
        let mut yard = mechanized(&[Card {
            unit,
            quantity: 1,
            veterancy: 0,
            transport: None,
        }]);
        yard.arrive(0, false);
        // Its parked heading is 1.25 radians from the nearest gate axis.
        let minimum = 1.25 / catalog().units[unit].turn_rate(0);
        yard.advance(minimum - 0.01);
        assert!(
            yard.formations()[0].arrival.is_some(),
            "tank parked faster than it can turn"
        );
        yard.settle();
        yard.depart(0);
        yard.advance(minimum - 0.01);
        assert_eq!(yard.departures().len(), 1);
    }

    #[test]
    fn replacing_an_incoming_vehicle_does_not_queue_behind_itself() {
        let data = catalog();
        let logistics = |id| Card {
            unit: data.units.iter().position(|u| u.id == id).unwrap(),
            transport: None,
            quantity: 1,
            veterancy: 0,
        };
        let mut yard = mechanized(&[logistics("support_truck")]);
        yard.arrive(0, false);
        yard.advance(0.1);
        yard.replace(0, logistics("support_truck_heavy"));
        yard.arrive(0, false);
        assert_eq!(yard.formations()[0].arrival.as_ref().unwrap().seconds, 0.);
        yard.replace(0, logistics("support_fob"));
        yard.arrive(0, false);
        assert!(yard.formations()[0].arrival.is_none());
    }

    #[test]
    fn an_interrupted_arrival_leaves_from_the_reached_pose_and_never_owns_a_card() {
        let card = catalog().starters[0].cards[0];
        let mut yard = mechanized(&[card, card]);
        yard.arrive(0, false);
        let park = yard.formations()[0].parking_time();
        yard.advance(park + 0.6);
        let first = yard.formations()[0].clone();
        let second = yard.formations()[1].clone();
        yard.depart(0);
        assert_eq!(yard.formations(), &[second]);
        let out = &yard.departures()[0];
        assert_eq!(out.bay, first);
        assert!((out.boarding_time() - 0.6).abs() < 0.001);
        let remaining = out.remaining();
        yard.add(card);
        assert_ne!(yard.formations()[1].center, first.center);
        yard.depart(0);
        assert_eq!(yard.departures().len(), 2);
        yard.advance(remaining + 0.1);
        assert!(yard.departures().iter().all(|out| out.bay != first));
        yard.settle();
        assert!(yard.departures().is_empty());
        assert_eq!(yard.formations().len(), 1);
    }

    #[test]
    fn a_waiting_squad_is_picked_up_even_if_its_new_ride_is_en_route() {
        let card = catalog().starters[0].cards[0];
        let mut yard = mechanized(&[card]);
        assert!(yard.formations()[0].passengers());
        yard.arrive(0, true);
        yard.advance(1.);
        yard.depart(0);
        let out = &yard.departures()[0];
        let park = out.bay.parking_time();
        let exit = out.drive.duration();
        yard.advance(park - 1.);
        assert!((yard.departures()[0].remaining() - (exit + TRANSFER)).abs() < 0.001);
        yard.advance(exit + TRANSFER + 0.01);
        assert!(yard.departures().is_empty());
    }

    #[test]
    fn cancelling_a_queued_arrival_does_not_spawn_a_departure() {
        let card = catalog().starters[0].cards[0];
        let mut yard = mechanized(&[card]);
        yard.arrive(0, false);
        yard.depart(0);
        assert!(yard.departures().is_empty());
    }

    #[test]
    fn removing_one_of_two_identical_cards_frees_only_its_bay() {
        let card = catalog().starters[0].cards[0];
        let mut muster = mechanized(&[card, card]);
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
        let mut muster = mechanized(&[card, card]);
        let bay = muster.formations()[0].center;
        let neighbour = muster.formations()[1].clone();
        card.transport = Some(id("sdf_scout_carrier"));
        card.veterancy = 1;
        muster.replace(0, card);
        assert_eq!(muster.formations()[0].center, bay);
        assert_eq!(muster.formations()[0].card, card);
        card.transport = Some(id("sdf_grav_lander"));
        muster.replace(0, card);
        let pad = &muster.formations()[0];
        assert_ne!(pad.center, bay);
        assert!(pad.helicopter());
        assert!(
            muster
                .bays()
                .iter()
                .any(|b| b.center == pad.center && SLOT_NAMES[b.category] == "CMD")
        );
        assert_eq!(muster.formations()[1], neighbour);
    }

    fn check_layout(deck: &Deck) {
        let cards = &deck.cards;
        let muster = Muster::new(deck);
        let groups = muster.formations();
        assert_eq!(cards.len(), groups.len());
        assert_eq!(groups, Muster::new(deck).formations());
        let area = Rect::new(14., 129., 736., 569.);
        assert_eq!(
            muster
                .bays()
                .iter()
                .filter(|b| b.mark == Mark::Parked)
                .count(),
            cards.len()
        );
        for (i, group) in groups.iter().enumerate() {
            assert_eq!(group.card, cards[i]);
            let bay = muster
                .bays()
                .iter()
                .find(|b| b.center == group.center)
                .unwrap();
            assert_eq!(bay.mark, Mark::Parked);
            assert_eq!(
                SLOT_NAMES[bay.category],
                catalog().units[cards[i].unit].slot_category()
            );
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
    fn vacant_bays_match_the_cards_the_rules_accept_in_each_category() {
        let data = catalog();
        for starter in &data.starters {
            let division = &data.divisions[starter.division];
            for len in [
                0,
                starter.cards.len() / 2,
                starter.cards.len() - 1,
                starter.cards.len(),
            ] {
                let mut deck = starter.clone();
                deck.cards.truncate(len);
                let yard = Muster::new(&deck);
                for name in SLOT_NAMES {
                    // Try spending the same shared AP on each category in turn.
                    let mut trial = deck.clone();
                    for entry in &division.roster {
                        let unit = &data.units[entry.unit];
                        if unit.capacity > 0 || unit.slot_category() != name {
                            continue;
                        }
                        let rank = entry.availability.iter().position(|&n| n > 0).unwrap();
                        for _ in 0..entry.max_cards {
                            trial.cards.push(Card {
                                unit: entry.unit,
                                quantity: entry.availability[rank],
                                veterancy: rank as u32,
                                transport: entry.transports.first().copied(),
                            });
                            if trial.validate().is_err() {
                                trial.cards.pop();
                                break;
                            }
                        }
                    }
                    let open = yard
                        .bays()
                        .iter()
                        .filter(|b| SLOT_NAMES[b.category] == name && b.mark == Mark::Open)
                        .count();
                    assert_eq!(open, trial.cards.len() - len, "{} {len} {name}", deck.name);
                }
            }
        }
    }

    #[test]
    fn empty_starter_and_maximum_decks_have_distinct_targets() {
        check_layout(&Deck::default());
        for deck in &catalog().starters {
            check_layout(deck);
        }
        let mut counts = [0; SLOT_NAMES.len()];
        counts[category("INF")] = MAX_POINTS as usize;
        let bays = parking(counts);
        assert_eq!(bays.len(), MAX_POINTS as usize);
        for (i, bay) in bays.iter().enumerate() {
            assert!(bays[..i].iter().all(|other| other.center != bay.center));
        }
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
            check_layout(&full);
            check_layout(&airborne);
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
        check_layout(&deck);
    }
}

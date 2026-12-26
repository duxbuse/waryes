//! Infer a strategic preference from the selected cards, independently of
//! faction, division and saved deck identity. Local needs can override it.
use super::*;
use catalog::Card;

// Scout carriers set the lower bound for fast ground transport. Aircraft
// use their separate flight speed scale when prioritising purchases.
fn fast_transport(mover: &UnitType) -> bool {
    let minimum = if mover.can_fly() { 90. } else { 117. };
    mover.road >= minimum
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PlayStyle {
    CombinedArms,
    Mechanized,
    Motorised,
    InfantrySupport,
    TankPush,
    UrbanInfantry,
    AirPower,
    Recon,
}

impl PlayStyle {
    pub fn from_deck(deck: &Deck) -> Self {
        Self::for_objective(deck, None)
    }

    pub fn for_objective(deck: &Deck, flag: Option<&Objective>) -> Self {
        let units = &catalog().units;
        let (mut infantry, mut mounted, mut fast, mut elite) = (0., 0., 0., 0.);
        let (mut artillery, mut tanks, mut air, mut scouts) = (0., 0., 0., 0.);
        for c in &deck.cards {
            let unit = &units[c.unit];
            if unit.commander {
                continue;
            }
            // Extra copies improve staying power with diminishing returns.
            let weight = (c.quantity as f32).sqrt();
            match unit.category.as_str() {
                "INF" => {
                    infantry += weight;
                    if c.veterancy >= catalog::MAX_VETERANCY {
                        elite += weight;
                    }
                    if unit.assault_bike() {
                        fast += weight;
                    } else if let Some(t) = c.transport {
                        let carrier = &units[t];
                        if carrier.can_fly() {
                            air += weight;
                        } else if fast_transport(carrier) {
                            fast += weight;
                        } else if !carrier.weapons.is_empty() {
                            mounted += weight;
                        }
                    }
                }
                "ART" => artillery += weight,
                "TNK" => tanks += weight,
                "HEL" | "AIR" => air += weight,
                "REC" => scouts += weight,
                _ => {}
            }
        }
        // Specialist cards typically have fewer slots and fewer deployments.
        let mut scores = [
            (Self::Mechanized, mounted),
            (Self::Motorised, fast),
            (
                Self::InfantrySupport,
                2. * artillery + 0.5 * infantry.min(artillery),
            ),
            (Self::TankPush, 1.3 * tanks),
            (Self::UrbanInfantry, 2.2 * elite),
            (Self::AirPower, 1.25 * air),
            (Self::Recon, 2. * scouts),
            (Self::CombinedArms, 0.8 * infantry),
        ];
        // A secondary speciality can win locally only when the deck has
        // enough matching cards. Keep the opening and movement style stable.
        if let Some(f) = flag {
            for (style, score) in &mut scores {
                *score *= match style {
                    Self::UrbanInfantry if f.urban => 1.5,
                    Self::InfantrySupport if f.enemy_aa || f.losses >= 2 => 1.4,
                    Self::TankPush if !f.urban && f.woods.is_none() => 1.25,
                    Self::AirPower if f.flight_blocked && f.helicopter_blocked => 0.45,
                    Self::Recon if f.risk >= 1. && f.contacts == 0 => 1.5,
                    _ => 1.,
                };
            }
        }
        scores
            .into_iter()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap()
            .0
    }

    pub fn roles(self) -> [&'static str; 2] {
        match self {
            Self::Mechanized | Self::Motorised => ["INF", "TNK"],
            Self::InfantrySupport => ["ART", "INF"],
            Self::TankPush => ["TNK", "REC"],
            Self::AirPower => ["HEL", "AIR"],
            Self::Recon => ["REC", "HEL"],
            Self::UrbanInfantry | Self::CombinedArms => ["INF", "REC"],
        }
    }

    pub fn use_roads(self, mover: &UnitType) -> bool {
        !mover.can_fly()
            && (mover.weapons.is_empty() || matches!(self, Self::Motorised | Self::Recon))
    }

    pub fn prefers(self, card: Card) -> bool {
        let units = &catalog().units;
        let unit = &units[card.unit];
        let mover = &units[card.transport.unwrap_or(card.unit)];
        match self {
            Self::Mechanized => card.transport.is_some() && !mover.weapons.is_empty(),
            Self::Motorised => fast_transport(mover),
            Self::InfantrySupport => card.cost() <= 80,
            Self::TankPush => unit.armor[0] >= 150.,
            Self::UrbanInfantry => card.veterancy >= catalog::MAX_VETERANCY,
            Self::AirPower => mover.can_fly(),
            Self::Recon => mover.forward > 0. || unit.forward > 0.,
            Self::CombinedArms => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_decks_in_one_division_can_use_different_styles() {
        let mut deck = catalog().starters[0].clone();
        deck.id = "custom".into();
        for (role, expected) in [
            ("TNK", PlayStyle::TankPush),
            ("REC", PlayStyle::Recon),
            ("AIR", PlayStyle::AirPower),
            ("AA", PlayStyle::CombinedArms),
        ] {
            deck.cards = catalog().starters[0]
                .cards
                .iter()
                .copied()
                .filter(|c| {
                    let unit = &catalog().units[c.unit];
                    unit.commander || unit.category == role
                })
                .collect();
            deck.validate().unwrap();
            assert_eq!(PlayStyle::from_deck(&deck), expected);
        }
    }

    #[test]
    fn mixed_decks_express_their_strongest_speciality() {
        use PlayStyle::*;
        let styles = catalog()
            .starters
            .iter()
            .map(PlayStyle::from_deck)
            .collect::<Vec<_>>();
        assert_eq!(
            styles,
            [
                Mechanized,
                TankPush,
                InfantrySupport,
                AirPower,
                UrbanInfantry,
                Motorised,
                AirPower,
                Recon
            ]
        );
    }
}

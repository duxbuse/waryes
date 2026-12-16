//! In-game quick reference. Page buttons also work with the mouse alone.
use super::*;

struct Page {
    tab: &'static str,
    title: &'static str,
    rows: [(&'static str, &'static str); 6],
    example: &'static str,
}

const PAGES: &[Page] = &[
    Page {
        tab: "First match",
        title: "Set up your opening",
        rows: [
            (
                "Skirmish",
                "Choose a deck and a map. Black Isle spans 100 km. The brass line marks the map edge.",
            ),
            (
                "P   /   Starter",
                "Fill an empty deployment with a balanced opening. Use Reset to start over.",
            ),
            (
                "Cards",
                "Pick a card, then click clear ground behind your line. Some scouts can start farther ahead.",
            ),
            (
                "Groups",
                "Click a saved group to deploy its cards together. You can edit groups in the Armoury.",
            ),
            (
                "Plan a route",
                "Select a unit and right-click a flag before you start. It moves once the match begins.",
            ),
            (
                "Enter   /   Ready",
                "Lock in your opening. All commanders must be ready before the clock starts.",
            ),
        ],
        example: "Press P, drag a box around a few units, right-click a nearby flag and press Enter.",
    },
    Page {
        tab: "Objectives",
        title: "Earn points from territory",
        rows: [
            (
                "Capture   /   3 sec",
                "Keep a unit inside a flag area for three seconds without opposition to take ownership.",
            ),
            (
                "Score   /   4 sec",
                "Each flag pays its marked value every four seconds. You keep it when you leave.",
            ),
            (
                "Contested   /   !",
                "When both sides are present, capture pauses. A contested or changing flag pays neither side.",
            ),
            (
                "Recovery relay",
                "A side behind by 10 points at 30% of the match may see a relay. It opens 30 seconds later.",
            ),
            (
                "Hold   /   15 sec",
                "Either side can claim the relay. The trailing side can recover up to 30 points, up to a tie.",
            ),
            (
                "Victory",
                "Lead at 51 minutes or win early on points. A close contest can add 30 seconds.",
            ),
        ],
        example: "A +2 flag held through five scoring ticks earns 10 points. A contested tick earns zero.",
    },
    Page {
        tab: "Controls",
        title: "Select units and move the camera",
        rows: [
            (
                "Left click   /   Drag",
                "Click or box-select. Shift toggles a unit. Double-click selects your units of that type.",
            ),
            (
                "Ctrl + A",
                "Select all your units. Tab cycles types in a group. Shift + Tab inspects a unit.",
            ),
            (
                "Ctrl + 0–9",
                "Save a group. Tap the number to recall it or double-tap to centre the camera.",
            ),
            (
                "Right click   /   Shift",
                "Move or target an enemy. Right-drag to draw a formation. Shift queues an order.",
            ),
            (
                "Wheel   /   Home",
                "Scroll over terrain to zoom or over cards to turn pages. Home restores the map overview.",
            ),
            (
                "WASD   /   Arrows",
                "WASD pans with no units selected. Arrows, screen edges and middle drag also pan.",
            ),
        ],
        example: "Hold C to check sight. Clear ground is in view, dim ground explored, dark ground unseen.",
    },
    Page {
        tab: "Orders",
        title: "Orders for selected units",
        rows: [
            (
                "M   /   F   /   R",
                "M restores normal movement. Hold F or R and right-click for fast travel or reverse.",
            ),
            (
                "A   /   Attack move",
                "Hold A and right-click ground to advance and engage, or a building to target it.",
            ),
            (
                "S   /   Z   /   H",
                "S stops. Z toggles return fire for each unit. H sets one policy for the group.",
            ),
            (
                "E   /   Unload",
                "Leave a building or unload passengers. Right-click a friendly carrier to board.",
            ),
            (
                "G   /   U   /   D",
                "Right-click a building to occupy it or use G. U exits. D tells infantry to dig in.",
            ),
            (
                "Contacts",
                "Cover and stealth shorten spotting range. Units that lose all morale retreat on their own.",
            ),
        ],
        example: "Left-click an occupied building to select the units inside. Press E to send them out.",
    },
    Page {
        tab: "Economy",
        title: "Budget for reinforcements",
        rows: [
            (
                "1,500 credits",
                "Unspent opening credits carry over. You get 200 each minute before the regulation clock ends.",
            ),
            (
                "Ctrl + F1–F8",
                "Choose an available category. Shift + F1–F12 picks an available card on that page.",
            ),
            (
                "Reinforcements",
                "Choose cards, gate and arrival order. Left-click a destination or right-click to cancel.",
            ),
            (
                "W   /   Plan wave",
                "With units selected press W, or click Plan wave. Pick cards or groups and destinations.",
            ),
            (
                "Confirm wave",
                "Your orders dispatch together when funds allow. Edit the wave to change or cancel the plan.",
            ),
            (
                "L   /   Delete   /   X",
                "L or Delete refunds a deployment. In play, X sends empty unarmed carriers back to sell.",
            ),
        ],
        example: "With 80 credits, a wave costing 250 needs one more payout and leaves 30 credits.",
    },
    Page {
        tab: "Play & replay",
        title: "Play alongside a friend or review a match",
        rows: [
            (
                "Host",
                "Use the same build. Add friends in Edit teams. Host and send each SS3 invite privately.",
            ),
            (
                "Ctrl + V   /   Join",
                "Copy the invite and paste it at the main menu. The path may switch from relay to direct.",
            ),
            (
                "F1   /   F2",
                "F1 opens the match menu. F2 opens this guide. Online matches continue while you read.",
            ),
            (
                "Space",
                "Pause and resume solo play or a replay. Live online matches cannot be paused.",
            ),
            (
                "Left   /   Right",
                "During replay, jump back or forward 10 seconds. Click the timeline to seek. Esc shows results.",
            ),
            (
                "Enter   /   Rematch",
                "Both players can vote for another round on the results screen. You will swap starting sides.",
            ),
        ],
        example: "Review a capture in slow steps. Pause the replay with Space and use the arrow keys to seek.",
    },
    Page {
        tab: "Map key",
        title: "Read the landscape",
        rows: [
            (
                "Settlements",
                "Green squares mark villages, tan squares mark regional towns and gold squares mark cities.",
            ),
            (
                "Freight rail",
                "Copper lines link stations and run off the map. Hover over a track to inspect its route.",
            ),
            (
                "Crossings",
                "Rail bridges carry tracks only. Ground units use the highway causeways to cross water.",
            ),
            (
                "Water supply",
                "Blue lakes store water. Follow teal pipes from pump halls to towns. Hover to see who they serve.",
            ),
            (
                "Protected land",
                "Green areas mark national parks, forest reserves and nature reserves. Trees provide cover.",
            ),
            (
                "Farms",
                "Inspect a village to see its homes and fields. Some co-ops have their own freight platforms.",
            ),
        ],
        example: "Clear the selection and hover over the map or minimap. Click the minimap to move the camera.",
    },
];

impl Layout {
    pub(super) fn guide(&mut self, g: &Game) {
        let Some(index) = g.guide else { return };
        let n = PAGES.len();
        let index = index.min(n - 1);
        let page = &PAGES[index];
        for item in &mut self.0 {
            item.action = None;
        }
        let [x, y] = ((g.size - vec2(1104., 610.)) * 0.5).to_array();
        self.block([x, y, 1104., 610.], INK);
        self.block([x + 24., y + 21., 5., 32.], GOLD);
        self.label([x + 44., y + 12., 640., 47.], "FIELD GUIDE", 26., IVORY);
        self.text(
            [x + 811., y + 15., 266., 38.],
            format!("{}   /   {}      •      {}", index + 1, n, page.tab),
            15.,
            MUTED,
            CLEAR,
        );
        let pitch = 1062. / n as f32;
        for (i, tab) in PAGES.iter().enumerate() {
            self.button(
                [x + 24. + pitch * i as f32, y + 72., pitch - 6., 40.],
                tab.tab,
                Action::Guide(Some(i)),
                index == i,
            );
        }
        self.label([x + 25., y + 125., 1040., 43.], page.title, 22., GOLD);
        for (i, (key, description)) in page.rows.iter().enumerate() {
            let top = y + 181. + i as f32 * 47.;
            if i % 2 == 0 {
                self.block([x + 24., top, 1056., 46.], NAVY);
            }
            self.label([x + 39., top, 197., 46.], *key, 16., IVORY);
            self.label([x + 242., top, 824., 46.], *description, 15., MUTED);
        }
        self.block([x + 24., y + 478., 1056., 47.], NAVY);
        self.label([x + 39., y + 478., 120., 47.], "Example", 15., GOLD);
        self.label([x + 159., y + 478., 908., 47.], page.example, 15., IVORY);
        let select = |page| Action::Guide(Some(page));
        self.button(
            [x + 24., y + 543., 152., 43.],
            "‹   Previous",
            select((index + n - 1) % n),
            false,
        );
        self.button(
            [x + 185., y + 543., 152., 43.],
            "Next   ›",
            select((index + 1) % n),
            false,
        );
        if matches!(g.room, Room::Online | Room::Lan | Room::Guest)
            && g.state().phase == Phase::Playing
        {
            self.label(
                [x + 382., y + 543., 414., 43.],
                "The online match continues while you read.",
                15.,
                GOLD,
            );
        }
        self.button(
            [x + 901., y + 543., 179., 43.],
            "Close",
            Action::Guide(None),
            true,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_guide_pages_fit_and_close_without_issuing_a_game_order() {
        let mut game = Game {
            size: vec2(1280., 720.),
            ..Default::default()
        };
        assert!(PAGES.iter().any(|page| page.tab == "Map key"));
        for i in 0..PAGES.len() {
            game.guide = Some(i);
            let mut l = Layout::default();
            l.button([2., 2., 50., 50.], "Behind", Action::Vote, false);
            l.guide(&game);
            let mut buttons = Vec::<Rect>::new();
            let mut close = false;
            for item in &l.0 {
                assert!(
                    item.rect.min.cmpge(Vec2::ZERO).all() && item.rect.max.cmple(game.size).all()
                );
                if let Some(action) = item.action {
                    assert!(buttons.iter().all(|r| r.intersect(item.rect).area() == 0.));
                    buttons.push(item.rect);
                    match action {
                        Action::Guide(Some(page)) => assert!(page < PAGES.len()),
                        Action::Guide(None) => close = true,
                        _ => panic!("unexpected control behind field guide"),
                    }
                }
            }
            assert!(close);
            assert_eq!(buttons.len(), PAGES.len() + 3);
        }
    }
}

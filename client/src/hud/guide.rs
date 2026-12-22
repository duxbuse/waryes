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
                "Play",
                "Choose a deck, team and map in the lobby. Each map spans {km} km. Brass marks the map edge.",
            ),
            (
                "P   /   Starter",
                "Fill an empty deployment with a balanced opening. Use Reset to start over.",
            ),
            (
                "Cards",
                "Each command card supplies three INF squads, two LOG vehicles or one TNK commander.",
            ),
            (
                "J   /   L",
                "Reposition a deployment with J. Refund it and its cargo with L or Delete.",
            ),
            (
                "Plan a route",
                "Send CMD to a flag. CMD+ carries a command squad. Unload it with E on arrival.",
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
                "Only commanders (CMD) capture. Keep one in the area for three seconds without routing.",
            ),
            (
                "Score   /   4 sec",
                "Each flag pays its marked value every four seconds. You keep it when you leave.",
            ),
            (
                "Contested   /   !",
                "Only enemy commanders contest. A contested or changing flag pays neither side.",
            ),
            (
                "Recovery relay",
                "If one side trails by 10 at 30% time, a relay can open after 30s. It lasts five minutes.",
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
        example: "LOG command helicopters land on clear ground in a flag in 2s. Move to lift off. Use E to unload CMD+.",
    },
    Page {
        tab: "Controls",
        title: "Select units and move the camera",
        rows: [
            (
                "Left click   /   Drag",
                "Click any visible unit to inspect. Drag to select yours. Shift toggles. Double-click selects a type.",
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
                "Press to preview a move or lock a target. Release to order. Drag for formation. Shift queues.",
            ),
            (
                "Wheel   /   Home",
                "Scroll over terrain to zoom or over cards to turn pages. Home restores the map overview.",
            ),
            (
                "WASD   /   Arrows",
                "WASD always pans. Middle-drag rotates the camera. Shift + middle-drag pans. Home resets.",
            ),
        ],
        example: "Hold C on a roof for garrison sight. Select a unit for stealth rings. Blue is visible. Red is blocked.",
    },
    Page {
        tab: "Orders",
        title: "Orders for selected units",
        rows: [
            (
                "M   /   F   /   R",
                "Tap F for fast move or R for reverse, then click. Hold to repeat. M restores normal movement.",
            ),
            (
                "T   /   Attack move",
                "Tap or hold T, then click ground to advance and engage, or a building to target it.",
            ),
            (
                "Q   /   Z   /   H",
                "Q stops orders. Planes circle at half speed. Z toggles return fire. H sets a group policy.",
            ),
            (
                "E   /   Unload",
                "Leave a building or unload passengers. Right-click a friendly carrier to board.",
            ),
            (
                "G   /   U   /   Y",
                "Right-click or G to occupy. U exits. After E unloads infantry, Y digs in over 30s.",
            ),
            (
                "Contacts",
                "Misses can lower morale. Glancing hits cost some HP. At zero morale, units retreat.",
            ),
        ],
        example: "Left-click an occupied building to select the units inside. Press E to send them out.",
    },
    Page {
        tab: "Air defence",
        title: "Choose an AA card",
        rows: [
            (
                "Gun AA",
                "Cheap, short-range guns favour helicopters and can damage infantry and light vehicles.",
            ),
            (
                "Towed or tracked",
                "Unload a towed crew with E. Tracked AA travels independently.",
            ),
            (
                "Guided",
                "Guided AA aims for 3.8s at planes or 4.2s at helis. Hold C for 2,000 m air and 1,650 m ground optics.",
            ),
            (
                "Heat seekers",
                "Self-guided AA favours planes. Select radar AA and hold C to see its gold plane ring.",
            ),
            (
                "MANPADS",
                "Trained, Veteran and Elite teams hit for 4, 5 and 6 HP at 30%, 55% and 80%. Fire in the open reveals them for 3s.",
            ),
            (
                "Resupply",
                "Stop 4s at a gate, near a stationary LOG truck or heli (200 m), or near a supply base (500 m).",
            ),
        ],
        example: "Hold C on MANPADS for the 2,100 m heli ring. At 1,800 km/h, planes leave the 750 m radius before a 3.1s lock.",
    },
    Page {
        tab: "Sorties",
        title: "Bring planes home",
        rows: [
            (
                "Fuel",
                "Select a plane to see seconds of fuel left. It turns back at 15% or sooner on a long flight home.",
            ),
            (
                "Auto Evac",
                "Planes also evacuate when all ammo runs out or health drops below 25%.",
            ),
            (
                "V   /   Evac",
                "Send selected planes home now. They cannot take more orders and can still be shot down.",
            ),
            (
                "Service",
                "Refuelling, repairs and rearming run together. Airwing shows the longest job.",
            ),
            (
                "B   /   Airwing",
                "Opening planes wait here. Call in free and pick a destination. Ground vision reaches 1,000 m.",
            ),
            (
                "Losses",
                "Each plane takes one of nine slots until destroyed. Buy new planes under AIR.",
            ),
        ],
        example: "Planes, helis and skimmers see into woods and buildings up to 100 m away. Infantry can see up freely.",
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
                "Reinforcements default to Fast Move. To change it, pick an arrival order before the destination.",
            ),
            (
                "I   /   Fire ground",
                "Select a target point. Artillery fires indirectly. Q stops fire. Stay clear of friendly troops.",
            ),
            (
                "O   /   Unload at",
                "Pick a destination for a fast move and drop. Shift queues it behind a boarding order.",
            ),
            (
                "L   /   Delete   /   X",
                "L or Delete refunds a deployment. In play, X sends empty unarmed carriers back to sell.",
            ),
        ],
        example: "J repositions deployed units. Drag with the right button while digging to face the wall.",
    },
    Page {
        tab: "Play & replay",
        title: "Play alongside a friend or review a match",
        rows: [
            (
                "Host",
                "Choose Play, add friends, then create invites. Share each privately. The host opens deployment.",
            ),
            (
                "Ctrl + V   /   Join",
                "Paste an invite in the lobby or use Ctrl+V at the main menu. The game picks the connection.",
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
        example: "Next fight, Next kill and Next flag centre the action. Pause first to step through simultaneous events.",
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
                "Quiet infantry gain one stealth tier in woodland. Firing suspends the bonus for three seconds.",
            ),
            (
                "Farms",
                "Inspect a village to see its homes and fields. Some co-ops have their own freight platforms.",
            ),
        ],
        example: "Hold C at the treeline. From woodland you see past two trees. From open ground you see past one.",
    },
    Page {
        tab: "Weapons",
        title: "Read the rings above your units",
        rows: [
            (
                "One ring per gun",
                "The outer ring has the highest penetration. Select the unit to see a larger dial.",
            ),
            (
                "Blue   /   Aim",
                "The ring fills clockwise as the gun takes aim. Switching targets starts a new aim.",
            ),
            (
                "Gold   /   Burst",
                "Each gold segment is a shot left in the burst. The selection panel shows the count.",
            ),
            (
                "Green   /   Reload",
                "After the last shot, the ring fills clockwise until the weapon can fire again.",
            ),
            (
                "Dashed   /   Held",
                "The gun cannot pierce the facing armour at this distance. It looks for another target.",
            ),
            (
                "Return fire",
                "Press Z to restrict fire to the attacker. Press Z again to let guns pick other targets.",
            ),
        ],
        example: "A Bastion can aim its cannon at a tank while its hull gun fires a burst at exposed infantry.",
    },
];

impl Layout {
    pub(super) fn guide(&mut self, g: &Game) {
        let Some(index) = g.guide else { return };
        let n = PAGES.len();
        let index = index.min(n - 1);
        let page = &PAGES[index];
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
            let left = x + 24. + pitch * i as f32;
            let active = index == i;
            self.text(
                [left, y + 72., pitch - 6., 36.],
                tab.tab,
                14.,
                if active { GOLD } else { IVORY },
                if active { SELECTED } else { NAVY },
            )
            .action = Some(Action::Guide(Some(i)));
            if active {
                self.block([left, y + 106., pitch - 6., 2.], GOLD);
            }
        }
        self.label([x + 25., y + 125., 1040., 43.], page.title, 22., GOLD);
        for (i, row) in page.rows.into_iter().enumerate() {
            let top = y + 181. + i as f32 * 47.;
            if i % 2 == 0 {
                self.block([x + 24., top, 1056., 46.], NAVY);
            }
            self.label([x + 39., top, 197., 46.], row.0, 16., IVORY);
            let description = if row.1.contains("{km}") {
                row.1
                    .replace("{km}", &(maps::PLAYABLE_SIZE / 1000).to_string())
            } else {
                row.1.to_owned()
            };
            self.label([x + 242., top, 824., 46.], description, 15., MUTED);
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
    fn guide_reserves_unmodified_wasd_for_the_camera() {
        for page in PAGES {
            for (label, _) in page.rows {
                for shortcut in label.split('/').map(str::trim) {
                    assert!(!matches!(shortcut, "W" | "A" | "S" | "D"), "{label}");
                }
            }
        }
    }

    #[test]
    fn first_match_guide_reports_the_playable_width() {
        let game = Game {
            guide: Some(0),
            ..Default::default()
        };
        let guide = layout(&game);
        for board in 0..maps::COUNT {
            let width = format!("{} km", maps::get(board).size / 1000.);
            assert!(guide.iter().any(|item| item.content.contains(&width)));
        }
    }

    #[test]
    fn guide_explains_live_weapon_rings() {
        let page = PAGES.iter().position(|page| page.tab == "Weapons").unwrap();
        let game = Game {
            guide: Some(page),
            ..Default::default()
        };
        let items = layout(&game);
        for word in ["Blue", "Gold", "Green", "Dashed", "penetration"] {
            assert!(
                items.iter().any(|item| item.content.contains(word)),
                "{word}"
            );
        }
    }

    #[test]
    fn all_guide_pages_fit_and_close_without_issuing_a_game_order() {
        let mut game = Game {
            size: vec2(1280., 720.),
            ..Default::default()
        };
        assert!(PAGES.iter().any(|page| page.tab == "Map key"));
        for i in 0..PAGES.len() {
            game.guide = Some(i);
            let items = layout(&game);
            let mut buttons = Vec::<Rect>::new();
            let mut close = false;
            for item in &items {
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

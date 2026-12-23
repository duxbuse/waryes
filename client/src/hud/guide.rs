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
                "{Starter}   /   Starter",
                "Fill an empty deployment with a balanced opening. Use Reset to start over.",
            ),
            (
                "Cards",
                "Each command card supplies three INF squads, two LOG vehicles or one TNK commander.",
            ),
            (
                "{Reposition}   /   {Refund}",
                "Reposition a deployment with {Reposition}. Refund it and its cargo with {Refund} or {RefundAlt}.",
            ),
            (
                "Plan a route",
                "Send CMD to a flag. CMD+ carries a command squad. Unload it with {Unload} on arrival.",
            ),
            (
                "{Accept}   /   Ready",
                "Everyone must ready up. Start empty to save all credits for reinforcements.",
            ),
        ],
        example: "Press {Starter}, drag a box around a few units, right-click a nearby flag and press {Accept}.",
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
        example: "LOG command helicopters land on clear ground in a flag in 2s. Move to lift off. Use {Unload} to unload CMD+.",
    },
    Page {
        tab: "Controls",
        title: "Select units and move the camera",
        rows: [
            (
                "Left click   /   Drag",
                "Click any visible unit to inspect. Drag to select yours. {Queue} toggles. Double-click selects a type.",
            ),
            (
                "{SelectAll}",
                "Select all your units. {Cycle} cycles types in a group. {Inspect} inspects a unit.",
            ),
            (
                "{Save1}   /   {Recall1}",
                "Save or recall group 1. Double-tap recall to centre it. See Hotkeys for all groups.",
            ),
            (
                "Right click   /   {Queue}",
                "Press to preview. Release to order. {Queue} + right-drag queues a formation, even after boarding.",
            ),
            (
                "Wheel   /   {Elevation}",
                "Scroll terrain to zoom or cards to turn pages. Hold {Elevation} for elevation, slope and contours.",
            ),
            (
                "{Pan}   /   Pan",
                "{Pan} always pans. Middle-drag rotates the camera. {Drag} + middle-drag pans. {ResetView} resets.",
            ),
        ],
        example: "Hold {Sight} on a roof for garrison sight. Select a unit for stealth rings. Blue is visible. Red is blocked.",
    },
    Page {
        tab: "Orders",
        title: "Orders for selected units",
        rows: [
            (
                "{Move}   /   {Fast}   /   {Reverse}",
                "{Move} moves, {Fast} fast moves and {Reverse} reverses. Choose a destination with either mouse button.",
            ),
            (
                "Move and engage",
                "Right-click to advance and stop to engage. Use {Ground} to target a building with direct fire.",
            ),
            (
                "{Stop}   /   {Fire}",
                "{Stop} stops orders. {Fire} holds fire. Units keep aiming and can shoot back if attacked.",
            ),
            (
                "{Unload}   /   Unload",
                "Click an occupied building to select troops and unload to exit. Right-click a carrier to board.",
            ),
            (
                "Move   /   {Dig}",
                "Move infantry to a building to occupy it. {Dig} digs in over 30s. {Unload} leaves cover.",
            ),
            (
                "Morale",
                "Even misses lower morale. At 20 or less, units cannot fire. At 0, they retreat.",
            ),
        ],
        example: "One unit? Right-drag from its destination to set facing. Drag from the unit to turn in place.",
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
                "Unload a towed crew with {Unload}. Tracked AA travels independently.",
            ),
            (
                "Guided",
                "Guided AA aims for 3.8s at planes or 4.2s at helis. Hold {Sight} for 2,000 m air and 1,650 m ground optics.",
            ),
            (
                "Heat seekers",
                "Self-guided AA favours planes. Select radar AA and hold {Sight} to see its gold plane ring.",
            ),
            (
                "MANPADS",
                "Stop to aim. By rank, teams hit at 30%, 55% or 80% accuracy and deal 4, 5 or 6 HP per hit.",
            ),
            (
                "Resupply",
                "{Queue}-click to queue service. Stop 4s by a truck or heli (30 m), FOB (100 m) or gate.",
            ),
        ],
        example: "Hold {Sight} on MANPADS for the 2,100 m heli ring. Fast planes may leave range before a lock.",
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
                "{Evac}   /   Evac",
                "Send selected planes home now. They cannot take more orders and can still be shot down.",
            ),
            (
                "Service",
                "Refuelling, repairs and rearming run together. Airwing shows the longest job.",
            ),
            (
                "{Airwing}   /   Airwing",
                "Call in opening planes free. Planes fire ahead and bank around for another pass.",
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
                "{Category1}   /   {Card1}",
                "Pick the first category or card. Edit all slots under Hotkeys in Settings.",
            ),
            (
                "Reinforcements",
                "Reinforcements default to Fast Move. To change it, pick an arrival order before the destination.",
            ),
            (
                "{Ground}   /   Fire ground",
                "The circle shows spread. Friendly recon shrinks it to minimum and turns it green. {Stop} stops fire.",
            ),
            (
                "{UnloadAt}   /   Unload at",
                "Pick a fast drop point. {Queue} + {Unload} unloads after the route. {Queue} + {Ground} queues fire for the crew.",
            ),
            (
                "{Refund}   /   {RefundAlt}   /   {Sell}",
                "{Refund} or {RefundAlt} refunds a deployment. In play, {Sell} sends empty unarmed carriers back to sell.",
            ),
        ],
        example: "{Reposition} repositions deployed units. Drag with the right button while digging to face the wall.",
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
                "{Join}   /   Join",
                "Paste an invite in the lobby or use {Join} at the main menu. The game picks the connection.",
            ),
            (
                "{Menu}   /   {Guide}",
                "{Menu} opens the match menu. {Guide} opens this guide. Online matches continue while you read.",
            ),
            (
                "{Pause}   /   {ReplayPause}",
                "{Pause} pauses a solo battle. {ReplayPause} pauses a replay. Live online matches continue.",
            ),
            (
                "{Rewind}   /   {Forward}",
                "During replay, jump back or forward 10 seconds. Click the timeline to seek. {Back} shows results.",
            ),
            (
                "{Accept}   /   Rematch",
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
                "Click a station. Pick a unit and destination for each of up to five slots. Click Send train.",
            ),
            (
                "Crossings",
                "Rail bridges carry tracks only. Ground units use the highway causeways to cross water.",
            ),
            (
                "Water supply",
                "Blue lakes mark reservoirs. Hover over a reservoir to see which settlements it supplies.",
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
        example: "Hold {Sight} at the treeline. From woodland you see past two trees. From open ground you see past one.",
    },
    Page {
        tab: "Weapons",
        title: "Read the rings above your units",
        rows: [
            (
                "Active guns only",
                "The outer ring has the highest penetration. The card lists all guns in that order.",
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
                "Dashed   /   Turn",
                "The gun has finished aiming and is still turning. Idle and blocked guns have no ring.",
            ),
            (
                "Hold fire",
                "Press {Fire} to aim but only return fire. Press {Fire} again to let guns fire freely.",
            ),
        ],
        example: "A Bastion can aim its cannon at a tank while its hull gun fires a burst at exposed infantry.",
    },
    Page {
        tab: "Smoke",
        title: "Screen a crossing or break contact",
        rows: [
            (
                "{Smoke}   /   Smoke shell",
                "Pick ground. Each mortar or howitzer in range fires one smoke round from its normal stock.",
            ),
            (
                "Shell spread",
                "The circle shows where shells can land. Friendly recon tightens the spread.",
            ),
            (
                "{Smoke}   /   Grenade",
                "Select troops on foot. Throw one grenade per squad within the dashed 35 m circle.",
            ),
            (
                "{Smoke}   /   Hull smoke",
                "Vehicles launch a fan of canisters straight ahead. They can keep moving as they fire.",
            ),
            (
                "45 seconds",
                "Smoke blocks sight both ways from landing. Units within 8 m can still see each other.",
            ),
            (
                "Rearm",
                "Stop inside a friendly supply truck’s orange ring (30 m) for 4 seconds to restore a charge.",
            ),
        ],
        example: "Press {Smoke} again while aiming to switch to the next ready smoke option shown on the bar.",
    },
    Page {
        tab: "Artillery",
        title: "Fire a barrage and relocate",
        rows: [
            (
                "{Ground}   /   Fire ground",
                "Aim beyond the red dashes (10% of range). Guns and mortars fire three rounds, launchers four.",
            ),
            (
                "Counter-battery",
                "Toggle above the command bar. Idle guns engage spotted artillery or trace incoming shells back.",
            ),
            (
                "Incoming shells",
                "One sighting pinpoints the launch. Return fire spreads wider without ground observers.",
            ),
            (
                "{Unload}   /   Unhitch",
                "Unload the gun to set up. Veteran crews aim, pack and set up 10% sooner. Elite crews save 20%.",
            ),
            (
                "{Fast}   /   Tow and deploy",
                "Normal moves walk the gun. Fast moves call its idle truck, hitch the gun and unload on arrival.",
            ),
            (
                "Change truck",
                "Queue a right-click on another empty ground transport you own, then queue a fast move.",
            ),
        ],
        example: "Beyond 3° a gun must pack and turn. After firing, use {Fast} and {Queue} + right-drag to move and face the target.",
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
                13.,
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
            self.label([x + 39., top, 197., 46.], g.key_hint(row.0), 16., IVORY);
            let description = if row.1.contains("{km}") {
                row.1
                    .replace("{km}", &(maps::PLAYABLE_SIZE / 1000).to_string())
            } else {
                row.1.to_owned()
            };
            self.label(
                [x + 242., top, 824., 46.],
                g.key_hint(&description),
                15.,
                MUTED,
            );
        }
        self.block([x + 24., y + 478., 1056., 47.], NAVY);
        self.label([x + 39., y + 478., 120., 47.], "Example", 15., GOLD);
        self.label(
            [x + 159., y + 478., 908., 47.],
            g.key_hint(page.example),
            15.,
            IVORY,
        );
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
    fn all_guide_pages_fit_and_close_without_issuing_a_game_order() {
        let mut game = Game {
            size: vec2(1280., 720.),
            ..Default::default()
        };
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

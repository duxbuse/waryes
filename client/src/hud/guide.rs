//! In-game quick reference. Page buttons also work with the mouse alone.
use super::*;
mod values;

struct Page {
    tab: &'static str,
    title: &'static str,
    rows: [(&'static str, &'static str); 6],
    example: &'static str,
}

const PAGES: &[Page] = &[
    Page {
        tab: "Deployment",
        title: "Deployment controls",
        rows: [
            ("Map", "This map spans {km} km. Brass marks the map edge."),
            (
                "{Starter}   /   Starter",
                "Fill an empty deployment with a balanced opening. Use Reset to start over.",
            ),
            (
                "Cards",
                "Commanders per card   ·   INF {inf_stock}   /   LOG {log_stock}   /   TNK {tnk_stock}",
            ),
            (
                "{Reposition}   /   {Refund}",
                "Drag a unit to move it. Use Redeploy ({Reposition}) or Undeploy ({Refund} or {RefundAlt}) for a group.",
            ),
            (
                "Command units",
                "CMD marks a commander. CMD+ marks a transport carrying a command squad.",
            ),
            (
                "{Accept}   /   Ready",
                "Everyone must ready up. Start empty to save all credits for reinforcements.",
            ),
        ],
        example: "Right-click a unit to refund it with its cargo. Right-click empty ground to plan a route for battle.",
    },
    Page {
        tab: "Objectives",
        title: "Earn points from territory",
        rows: [
            (
                "Capture   /   {capture} s",
                "Only commanders (CMD) capture. Keep a commander in the area without routing.",
            ),
            (
                "Score   /   {score} s",
                "Each flag pays its marked value every {score} s. You keep it when you leave.",
            ),
            (
                "Contested   /   !",
                "Only enemy commanders contest. A contested or changing flag pays neither side.",
            ),
            (
                "Relay   /   {relay_size} m",
                "Opens every {relay_interval} for {relay_duration}. Alerts come {warning} and {reminder} early. Any unit except a train can hold it.",
            ),
            (
                "Hold   /   {hold} s",
                "The trailing team pulls zones {shift} m home in {slide} s. The leader can deny it. On a tie, either side can pull.",
            ),
            (
                "Victory",
                "Reach {goal} points first or lead after {duration}. Tied scores at the end mean a draw.",
            ),
        ],
        example: "LOG command helicopters land on clear ground in a flag in {landing} s. Move to lift off. Use {Unload} to unload CMD+.",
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
                "Select all units. {Cycle} cycles types in a group. Hold Inspect or {Inspect} to follow a unit.",
            ),
            (
                "{Save1}   /   {Recall1}",
                "{save_group} or recall it. Double-tap recall to centre it. See Hotkeys for all groups.",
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
                "Pan at window edges or with {Pan}. Middle-drag rotates. {Drag} + middle-drag pans. {ResetView} resets.",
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
                "Right-click to advance and engage. Use {Ground} to target a building. Only heavy hits can break a tier.",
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
                "Move infantry into buildings. Walls absorb {wall}% of direct damage. {Dig} digs in over {dig} s. {Unload} exits.",
            ),
            (
                "Morale",
                "Infantry in cover lose {cover_morale}% less morale, even on misses. Units stop firing at {suppressed} or less and retreat at {route}.",
            ),
        ],
        example: "Right-drag from a ground unit, helicopter or its destination to set facing. Tanks pivot. Wheeled vehicles turn as they drive.",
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
                "Base aim   AIR {plane_aim} s / HEL {heli_aim} s. Hold {Sight} for air ({air_optics} m) and ground ({ground_optics} m) optics.",
            ),
            (
                "Heat seekers",
                "Self-guided AA favours planes. Select radar AA and hold {Sight} to see its gold plane ring.",
            ),
            (
                "MANPADS",
                "Stop to aim. By rank, accuracy is {accuracy} and damage is {damage} HP per hit.",
            ),
            (
                "Resupply",
                "{Queue}-click to queue service. Stop {service} s by a truck or heli ({mobile} m), FOB ({fob} m) or gate.",
            ),
        ],
        example: "Hold {Sight} on MANPADS for the {heli_range} m heli ring. Fast planes may leave range before a lock.",
    },
    Page {
        tab: "Sorties",
        title: "Bring planes home",
        rows: [
            (
                "Fuel",
                "Select a plane to see seconds of fuel left. It turns back at {fuel}% fuel or sooner on a long flight home.",
            ),
            (
                "{Smoke}   /   Flares",
                "Auto evade is on by default. Switch it off to fire one burst manually without dodging.",
            ),
            (
                "{Evac}   /   Evac",
                "Evac locks orders. Planes can still be hit. They auto-evac below {health}% HP or when out of ammo.",
            ),
            (
                "Service",
                "Refuelling, repairs and rearming run together. Airwing shows the longest job.",
            ),
            (
                "{Airwing}   /   Airwing",
                "Buy under AIR. Select ready planes in the Airwing, then click a destination.",
            ),
            (
                "Losses",
                "Planes keep their slot until destroyed ({airwing} slots). They fire ahead and bank for another pass.",
            ),
        ],
        example: "Planes, helis and skimmers see into woods and buildings up to {overhead} m away. Infantry can see up freely.",
    },
    Page {
        tab: "Economy",
        title: "Budget for reinforcements",
        rows: [
            (
                "{credits} credits",
                "Unspent opening credits carry over. You get {income} every {interval} until regulation ends.",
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
                "Host   /   {Join} to join",
                "Play → Add friends → Create invites. Share privately. Guests paste an invite with {Join}.",
            ),
            (
                "Team pings",
                "Point at the field or minimap. {PingEnemy} Enemy spotted · {PingArtillery} Artillery here · {PingAttack} Attack · {PingWatchOut} Watch out",
            ),
            (
                "Match controls",
                "{Menu} opens the match menu. {Guide} opens this guide. {Diagnostics} shows frame timing.",
            ),
            (
                "{Pause}   /   {ReplayPause}",
                "{Pause} pauses a solo battle. {ReplayPause} pauses a replay. Live online matches continue.",
            ),
            (
                "{Rewind}   /   {Forward}",
                "During replay, jump back or forward {seek} s. Click the timeline to seek. {Back} shows results.",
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
                "Click a station. Pick a unit and destination for each of up to {train} slots. Click Send train.",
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
                "Quiet infantry gain +{stealth} stealth in woodland. Firing suspends the bonus for {exposure} s.",
            ),
            (
                "Farms",
                "Inspect a village to see its homes and fields. Some co-ops have their own freight platforms.",
            ),
        ],
        example: "Hold {Sight} at the treeline. Trees you can see past   ·   Woodland {woods}   /   Open ground {open}.",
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
                "Mortars and howitzers use normal ammo. Shell smoke lasts {shell_smoke} s.",
            ),
            (
                "Shell spread",
                "The circle shows where shells can land. Friendly recon tightens the spread.",
            ),
            (
                "{Smoke}   /   Grenade",
                "Select troops on foot. Each squad throws a grenade within the dashed {grenade} m circle.",
            ),
            (
                "{Smoke}   /   Hull smoke",
                "Vehicles fire forward while moving. Hull and grenade smoke last {canister} s.",
            ),
            (
                "Close contact",
                "Smoke blocks sight both ways from landing. Units within {contact} m can still see each other.",
            ),
            (
                "Rearm",
                "Stop inside a friendly supply truck’s orange ring ({mobile} m) for {service} s to restore a charge.",
            ),
        ],
        example: "Auto smoke is on by default. Switch it off to control both smoke and reverse manually against ATGMs.",
    },
    Page {
        tab: "Artillery",
        title: "Fire a barrage and relocate",
        rows: [
            (
                "{Ground}   /   Fire ground",
                "Red stripes or a minimum range warning mean too close (under {minimum}%). Cyan marks maximum range. Guns fire {guns} rounds, launchers {launchers}.",
            ),
            (
                "Counter-battery",
                "Toggle above the command bar. Idle guns engage spotted artillery or trace incoming shells back.",
            ),
            (
                "Incoming shells",
                "Spotting a shell pinpoints its launch. Return fire spreads wider without ground observers.",
            ),
            (
                "{Unload}   /   Unhitch",
                "Unload the gun to set up. Veteran crews aim, pack and set up {veteran}% sooner. Elite crews save {elite}%.",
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
        example: "Beyond {arc}° a gun must pack and turn. After firing, use {Fast} and {Queue} + right-drag to move and face the target.",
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
            self.label(
                [x + 39., top, 197., 46.],
                values::expand(g, row.0),
                16.,
                IVORY,
            );
            self.label(
                [x + 242., top, 824., 46.],
                values::expand(g, row.1),
                15.,
                MUTED,
            );
        }
        self.block([x + 24., y + 478., 1056., 47.], NAVY);
        self.label([x + 39., y + 478., 120., 47.], "Example", 15., GOLD);
        self.label(
            [x + 159., y + 478., 908., 47.],
            values::expand(g, page.example),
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
    fn guide_numbers_come_from_placeholders() {
        for page in PAGES {
            for text in page.rows.iter().flat_map(|&(a, b)| [a, b]).chain([
                page.example,
                page.title,
                page.tab,
            ]) {
                for literal in text.split(['{', '}']).step_by(2) {
                    assert!(
                        !literal.contains(|c: char| c.is_ascii_digit()),
                        "{}: {text}",
                        page.tab
                    );
                }
            }
        }
    }

    #[test]
    fn objective_rows_follow_the_match_clock_and_scoring_rules() {
        let game = Game {
            guide: PAGES.iter().position(|p| p.tab == "Objectives"),
            ..Default::default()
        };
        let items = layout(&game);
        for (label, ticks) in [
            ("Capture", isle_rules::CAPTURE_TICKS),
            ("Score", isle_rules::SCORE_TICKS),
            ("Hold", isle_rules::RELAY_HOLD_TICKS),
        ] {
            let seconds = compact_number(ticks as f32 / HZ as f32);
            assert!(
                items
                    .iter()
                    .any(|item| item.caption() == format!("{label}   /   {seconds} s"))
            );
        }
        assert!(
            items.iter().any(|item| {
                item.caption() == format!("Relay   /   {} m", isle_rules::RELAY_SIZE)
            })
        );
        let goal = game.state().goal().to_string();
        assert!(items.iter().any(|item| {
            item.caption()
                .replace(',', "")
                .contains(&format!("{goal} points"))
        }));
    }

    #[test]
    fn deployment_guide_reports_the_playable_width() {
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
                assert!(!item.content.contains(['{', '}', '—']), "{}", item.content);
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

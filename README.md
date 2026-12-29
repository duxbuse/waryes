# Stellar Siege · Conquest

Stellar Siege is a real-time strategy game written in Rust with Bevy and Iroh. Play offline against the CPU or host a private match for up to ten players. All five maps use the same rules for skirmishes, multiplayer and headless matches.

## Download and play

Get the [latest desktop release](https://github.com/duxbuse/waryes/releases/latest). Extract the Windows or Linux x64 package into a folder you can write to. On Windows, choose **Extract All** on the ZIP and open `stellar-siege.exe`. The game plays sound through the default Windows device. Decks and settings live in `%APPDATA%\stellar-siege`.

Choose **Update** on the main menu to check GitHub for a newer release. If one is available, select **Install** beside the version number, then **Restart & update** when the download is ready. The updater verifies the archive size and SHA-256 checksum against GitHub’s release details. You keep your decks and settings. Checks run only when requested, so you can play solo offline. Everyone in a multiplayer match needs the same build.

Starting with 0.8.1, the updater also works if you kept only `stellar-siege.exe` or `stellar-siege`. Keep its original name and use a writable folder. The next update restores missing guides and notices. If an older copy says **Extract the full release**, download the [latest release](https://github.com/duxbuse/waryes/releases/latest) once and run the new executable. Your settings and decks are stored separately.

Choose **Play** to open the game lobby. Pick a map and deck, then choose **Deploy** for a CPU match. To play with a friend, select **+ Friend** in your roster for co-op or beside the opposing CPU for a duel. Choose **Create invites** and send each guest their own **Copy invite** code privately. It expires after five minutes. Guests can use **Paste invite & join** in the lobby or **Ctrl+V** from the main menu. When everyone has joined, the host chooses **Open deployment**.

## Play on Linux

If you have the Linux archive, extract it and run `./stellar-siege` in the extracted folder. See [START-HERE.txt](START-HERE.txt) for controls, joining a friend and managing decks.

To build from the repository root, install stable Rust (tested on 1.100.1), a C/C++ toolchain, pkg-config, the Wayland, X11 and xkbcommon development files and a Vulkan-capable graphics driver. The lockfile pins Bevy 0.20.1 and Iroh 1.7.0.

```sh
cargo run --locked --release
```

Choose **Play → Deploy** or run `cargo run --locked --release -- --solo` to go straight to deployment. Press **P** to buy a starter force or place units yourself. **Start empty** keeps all your credits and stock for reinforcements. Press **Home** to see all flags. Send a commander (**CMD**) or its transport (**CMD+**) to a flag and press **Enter**. Select the transport and press **Q** on arrival to unload the commander. Press **/** for the field guide and **Ctrl+F12** for the renderer and frame timing.

`target/release/stellar-siege` runs independently of the source directory. Maps, game data, meshes, the ten-track soundtrack and the [DejaVu font](client/fonts/LICENSE-DejaVu.txt) are embedded. For audio, put `pacat` on PATH, or use `STELLAR_SILENT=1`. CPU-only matches run offline. The first screen defaults to Black Isle. A 10 km copy of its layout is reserved for tests. All five playable maps measure 20 km on each side.

Only commanders can capture or contest a flag. A commander must be dismounted and in good order for three seconds. An opposing commander pauses capture. You keep the flag after leaving until an opposing commander takes it. Regular units can still recover the temporary relay. Starters deploy one commander automatically and include four to six command cards in total. During deployment, find command squads in **INF**, command tanks in **TNK** and command vehicles in **LOG**. In the Armoury they share six **CMD** slots at one activation point each. Each command card provides three infantry deployments, two logistics vehicles or one tank at any available rank. Every deployment costs its listed price. Older saved decks and shared codes update to the new counts on load.

The **101st Airborne** and **8th Assault** can fly an INF command squad in a Grav-Lander or Kestrel respectively. Use **Q** to unload before capture. These divisions, **10th Scout** and **2nd Battle Motorised** also have dedicated **LOG** command helicopters. The Petrel and Shrike each cost 145 credits, have 4 HP and provide two deployments per card. Stop on clear ground inside a flag to land automatically in two seconds. Only a landed helicopter can capture or contest. A movement order takes it airborne again, with two seconds to lift off before it travels.

CPU decks with flying commanders aim to field one flyer and one ground commander. Ground-only decks aim for three commanders. They split between available flags and count incoming reinforcements. With a secure scoring majority and a comfortable lead, the CPU sends a commander and spare ground troops to take the remaining flags one at a time. Threatened holdings take priority, and the CPU protects a winning lead in the last five minutes.

Air power decks with a flying commander send up to two mounted infantry squads to a valuable midfield flag. The first digs in or takes cover near the landing zone. The second covers the enemy approach. Available gunships screen the approaches, and scouts search the edges of contested flags. After securing its first flag, the flying commander waits nearby until armed infantry have taken cover, they can match visible ground contacts and the approach is clear of known threats. The opening ends on capture, loss of the command team or loss of all assigned squads. The time limit is 12 minutes or the estimated flight to staging and landing plus two minutes, whichever is longer.

The CPU reads each deck’s cards, quantities, ranks and transports. Custom decks and starters use the same planner. It considers combined arms, mechanized or motorised infantry, artillery with infantry, tank pushes, elite urban infantry, air power and reconnaissance. Built-in starters have preset opening priorities. A second strength can guide local groups and purchases when the terrain or enemy activity favours it.

At deployment, the CPU forms columns on roads near each group's assigned centre or flank. Vehicles that benefit from road speed line up with faster vehicles first, leaving at least 50 m between starting positions. Scouts can use their forward allowance and artillery stays farther back. Command vehicles can start on a home flag. Other vehicles form up outside capture zones so they can move immediately. If no suitable road position is available, the CPU keeps the unit's original legal position.

After the opening, the CPU projects scores from the flags currently paying points. It can expand, consolidate a lead, defend, attack, counterattack or take more risks late in a losing game. It revisits its main objective every 45 seconds and reacts sooner when the situation changes. Up to two small mobile groups per CPU can wait up to 30 seconds for nearby teammates, advance together, redirect to a threatened flag and regroup after losses.

The CPU compares road and rail arrival times before choosing a reinforcement or replacing a commander. It accounts for gate queues, unloading and the drive to the destination. It avoids platforms exposed to direct fire from enemies spotted in the past 30 seconds. It dispatches the train after buying the wave. When no purchase can reach the preferred flag in time it can reinforce another one. Armour and siege columns send scouts and mobile air defence ahead. Airlift escorts can scout the approach and then return to protect the landing. Tank pushes favour a three-tank platoon that leaves funds for support. Reconnaissance openings keep scouts on both flanks and buy a fighter early when the deck and budget allow.

When commanders compete for several flags, the CPU weighs support already there more heavily than reinforcements on the way. Neutral contests can receive help while mobile groups continue their other assignments. A flag being captured from the team takes priority. After two minutes of continuous contest with at least three local ground units matching or outnumbering visible contacts, the CPU looks elsewhere for its next objective. Its commander stays in place. If support falls short, the flag gets reconsidered immediately at the next decision.

Infantry and scouts favour buildings and woodland positions with a clear view of the flag. Long-range tanks seek open positions overlooking a flag. An idle tank can turn and drive to a nearby firing position to fire at a target spotted by an ally. Ground units can interrupt a move for a clear shot at a commander or train. AA favours armour without an escort. Combat helicopters favour threatened friendly flags. An earlier sighting can affect travel and purchases for up to 90 seconds with decreasing confidence. Explicit attacks still require current visibility. In artillery-heavy decks, scouts search contested flags for contacts. A squad that dismounts early on contact can reboard its surviving transport when the area clears.

The CPU aims for roughly 250 m between guns covering the same objective. It checks other crews’ destinations before moving after a volley. The CPU deploys a FOB when its deck has one. When a gun drops to half ammunition, the CPU can buy a supply truck or helicopter and send it from gun to gun. Empty vehicles return to the nearest stocked friendly FOB. If none remain, the CPU can buy another vehicle or send empty guns back to the gate.

Long-range batteries look for positions behind the flag where their unguided spread fits inside the blast radius. Artillery favours visible commanders, enemy batteries, ground AA, garrisons and groups within a single blast radius. The CPU chooses a fresh aim point when the gun can start aiming and cancels unsafe missions. After the last launch it checks twice a second for a clear route to a new firing position, usually 185 m to the side or 70 m for a foot crew. Towed batteries keep their trucks nearby for this move. On arrival, the gun turns towards its previous aim point before setting up, including after unhitching. The same routine covers smoke and counter-battery fire. Recon guidance makes a target more attractive. At each review the CPU checks for friendlies within the combined spread and blast radius. If all available shots risk friendly fire it can switch to return fire. Units can still move into the blast after the decision.

Suppressed units, badly damaged units and commanders can use a grenade or hull smoke against a visible threat with a clear shot. Between planning decisions they check every three seconds on Easy, two on Medium and one on Hard. If a stationary commander or pinned unit lacks personal smoke, a battery can screen it when the estimated spread fits inside the cloud. When troops advance against a visible dug-in or garrisoned defender with a clear shot, batteries can screen the defender’s side of the lane. They reserve their last fifth of ammunition for combat.

In quiet periods the CPU can save up to two income cycles for a specialist. When defending a projected lead it can keep 100 credits in reserve and hold a mobile unit back. Damaged units can return to a friendly gate if there's time for the round trip. Suppressed units can pause until their morale recovers.

Each division has eight **AA** options. Unload towed crews and MANPADS with **Q**. Tracked guns move independently. Gun AA favours helicopters and can engage infantry and light vehicles. Medium-range guided AA needs time to aim. Heat seekers favour planes. Select radar AA and hold **C** for a gold plane-detection ring alongside the usual ground sight preview. Missile stocks are finite.

**MANPADS** reach helicopters at 2,100 m and planes at 750 m. Hold **C** with a team selected to see its helicopter ring. Reserve teams stay Trained, regular teams can take any rank and Special Forces start at Elite. Trained, Veteran and Elite teams have 30%, 55% and 80% accuracy. They must stop to aim and fire. They deal 4, 5 and 6 HP per hit respectively. Cover improves concealment. Firing in the open reveals the team to helicopters within normal sight range for three seconds. Woodland and intact roofs still limit overhead spotting.

On a straight pass directly overhead, ready MANPADS can fire at planes up to 1,650 km/h. A plane cruising at 1,800 km/h crosses the entire firing zone in three seconds, just short of the 3.1 seconds needed to aim. It can still be engaged while circling. Other ready AA can fire on every plane flying directly overhead. Guided AA needs 3.8 seconds to aim at planes. Against helicopters, MANPADS take one second and guided AA takes 4.2 seconds. A pass near the edge of the firing zone may be too short for a shot.

Light Grav-Landers have 4 HP, medium Falcons have 6 HP and heavy Ravens have 8 HP.

**101st Airborne** and **8th Assault** have exclusive access to guided AA helicopters in **HEL** and Ace fighters in **AIR**. Their starters carry three standard fighters, two Aces and two AA helicopters. **7th Mechanized**, **2nd Battle Motorised** and **10th Scout** each have two standard AA fighters. Fighters spot both planes and helicopters out to 7,500 m, or 9,000 m for Aces. Hold **C** to preview the gold ring. Dedicated AA aircraft engage airborne units only. Helicopters and ground AA resupply by stopping at a friendly gate for four seconds.

Only **212th Heavy Armor** can field the Behemoth. The Fortress is currently unavailable. The Armoury preserves saved decks with retired cards in the local file and excludes them from play until the roster supports them again.

Planes fire only within 45° either side of the nose. On an attack run they fly past the target and bank around for another pass. Fast Move keeps them on course. Planes keep flying while aiming or between orders. **Space** cancels their orders and they circle at half cruise speed. Helicopters can hover. Confirmed hits reduce health, including small losses from glancing hits. Even misses can reduce morale. At **20 morale or less**, a unit is suppressed and cannot fire. At **0 morale**, it retreats. A retreating unit rallies at 30 morale.

**Infantry in cover** take positions automatically. Move a dismounted squad beside a tree or wall, into a crater or onto a wreck. Select the squad to see how many soldiers reached cover. A move beside a wall keeps the squad outside. Right-click the building itself to garrison it.

Player and AI soldiers spread behind trunks, line up along walls, take the inner slope of a crater or move around the hull. Each soldier rises to fire and ducks during their own weapon's reload. A visible threat on a new flank can send them around the obstacle again. They keep the squad's orders.

The squad still shares HP. Protection against a shot depends on how many soldiers have cover from that direction. An exposed flank can bypass a solid obstacle. Artillery checks the direction from the explosion. In open terrain, a soldier low behind cover contributes a **40%** reduction to hit chance, or **20%** while peeking, averaged across the squad. Full cover reduces morale loss by **60%**, including near misses. Partial cover gives a smaller reduction. Buildings, trenches and bunkers keep their garrison rules.

**Vehicle wrecks** stay where they were destroyed until cleared or the round ends. Foot squads ordered within four metres of the hull can shelter behind it. Infantry can cross the site, while vehicles on either side steer around it. AI infantry can make a short dash to nearby cover when exposed or guarding an objective. They reconsider when the cover is destroyed.

**Clearing a road or bridge** takes 64 HP of damage per wreck, the same as one tier of Coldwatch Keep. Select artillery or a heavy weapon that can break a building tier, press **T** for **Fire ground** and click the hull. Artillery splash also damages nearby wrecks. Small arms and smoke rounds leave them intact. The terrain inspector shows the remaining HP. At zero the hull, smoke, cover and obstruction disappear together. Clearing a wreck earns no extra kill.

When direct fire hits a squad inside a building, the wall absorbs **80%** of the damage and the squad takes **20%**. A 10 HP hit costs the building 8 HP and the squad 2 HP. Shooting the building itself damages the structure directly. Artillery damages each building once per blast and each squad inside takes 20% of its blast damage. Close assault bypasses cover.

Buildings with a footprint of at least **250 m²** have **four tiers** of integrity. Smaller buildings have **two**. Small arms can wear down the current tier to its last HP. When the inspector shows **Heavy hit required**, use artillery, bombs, rockets, missiles or a heavy gun to break through. A powerful hit can break several tiers. Hover over a weapon’s **Damage** stat to check whether it can break a tier.

Visible damage starts halfway through the first tier. Direct fire tears away the wall and roof facing the shooter. A nearby blast damages the side facing the explosion. Fire from several directions leaves separate breaches on the same building. All four walls share one HP bar, and the building provides cover until it collapses.

For example, Coldwatch Keep starts at 256 HP. Rifles stop at 193 HP. If a cannon then knocks it down to 120 HP, rifles can wear it down to 65 HP. Even at 1 HP, the building protects its occupants until a heavy hit brings it down. Trenches and bunkers keep their own damage rules.

### Close assault

**2nd Battle** fields Spur Assault Bikes. Give them 30 m of straight approach at 60 km/h or more for a 5 HP charge. Right-click infantry to stop and fight. Press **F** and click beyond the squad to slash through and keep moving. With only Spurs selected, **F** on exposed infantry also plots an exit. Bikes count as infantry for cover and close combat, but cannot board transports or enter buildings.

**8th Assault** fields Jetpack Squads and Jetpack Assault Squads. Dismount first. A jump covers up to 120 m in one second and recharges five seconds from takeoff. **Fast Move** jumps whenever ready, walking between jumps and saving the pack for a final walk under 12 m. Right-click infantry to jump onto them for landing damage and repeat the slam during an outdoor fight. Use **F** to jump away when ready. Right-click a building or its occupants to enter through the roof and fight inside. Field defences have no roof.

Melee troops lock nearby enemies within 8 m. A full-strength saw hits for 4 HP after half a second, then every 1.5 seconds. Fleeing infantry risk a 10 HP pursuit strike. Suppress the attackers before pulling back. Keep a supporting squad behind the front line.

**Sticky bombs** require an attack order on a vehicle. Get within 6 m, then stay still and within 8 m for 1.25 seconds. Steering the hull before attachment changes the plate hit. The two-second fuse keeps running if the attacker dies. Front hits cost 4 HP, side hits cost 12 HP and rear hits destroy the vehicle. A Spur or Jetpack Squad carries one bomb and Jetpack Assault carries two. Use cover and queue Fast Move with **Shift** to leave after attachment.

Trucks and tanks can run over enemies. Alert infantry try to sidestep a clear approach. Pinned troops risk 7 HP of damage. Vehicle collisions cost both sides 2 HP. Skimmers clear ground traffic.

The CPU favours bikes around woods and packs in built-up areas. It looks for visible infantry and exposed rear armour, steers bikes around a flank or jumps behind the hull, and lets a squad finish attaching its bomb.

### Combat feedback

The Armoury lists **Turn °/s** for the hull and **Turret °/s** for the gun relative to the hull. Move, Fast Move and Reverse share the same maximum hull turn rate. A trained Behemoth turns at 15°/s, so its hull takes 12 seconds to turn around. A trained Bastion MBT takes 6 seconds.

Hover over a vehicle’s speed in the Armoury to see its **acceleration and braking** in m/s². Each crew rank adds **5% of base acceleration and braking** for ground vehicles and helicopters. A Trained Behemoth accelerates at 3 m/s² and brakes at 5 m/s². A Veteran crew raises those rates to 3.15 and 5.25 m/s², and an Elite crew to 3.3 and 5.5 m/s². A Trained Command Rover accelerates at 9 m/s² and brakes at 13 m/s². Vehicles start braking before their destination and carry speed through straight waypoints. **Stop** cancels orders immediately, so allow space for the vehicle to coast to a halt. Traffic and obstacles can force a quicker stop.

**Tracked vehicles** can pivot on the spot. Fast Move and Reverse compare the time to pivot with the time to start driving through a clear curve. The tracks always drive along the hull, with the rear leading on Reverse. When you specify a final facing, the driver also considers turning while braking and the time needed to finish the turn at the destination. A narrow crossing or a parked ally can require a full pivot.

**Skimmers, the Outrider and helicopters** can accelerate sideways while turning. Sideways speed is limited to one-third of forward speed on the current surface. When you request the current facing at the destination, they hold that heading on short strafes if turning would save no time. On longer moves they can turn while accelerating and turn back while braking. Reverse holds the current heading unless you specify a final facing. It allows half speed along the hull and the same one-third limit sideways. Helicopters still use full speed for automatic missile dodges.

**Wheeled vehicles** only turn while rolling. A wheeled APC needs a turning radius of at least 7 m and a heavy supply truck needs 12 m. They slow down before tight bends, brake to a stop before changing gear and loop around when the destination is behind them. Where a loop would run off a bridge, the driver backs up and steers forward on the opposite lock. If the vehicle still needs room, it backs up only until it can finish turning as it drives out. If the rear is blocked, the driver can start the three-point turn in forward gear. Reverse follows a curve with the rear leading. Right-drag to set a final facing. A parked truck may need to leave its position and come back to face the other way.

When the main gun aims more than 90° off the nose, a stationary tracked vehicle also turns its hull. A parked wheeled vehicle holds its heading while its turret tracks the target. This includes **Fire ground**. With hull and turret turning together, a trained Bastion can bring a forward-facing gun onto a target directly behind it in 3 seconds. Once the gun lines up, the hull finishes turning only as fast as the turret can keep the gun on target. Secondary guns cannot redirect the hull. Fast Move and Reverse keep control of steering. Move allows a pivot while stopped to fight.

Fixed guns need the unit to face its target. Squads and helicopters can turn as they move. Crews can aim while turning, but each round waits for the gun to line up, even during a burst. A blue dashed ring means the gun has finished aiming and is still turning.

**Move** stops to engage enemies and resumes the route when clear. **Fast Move** and **Reverse** allow units to fire while travelling. A dash (`-`) for moving accuracy means the weapon must stop to aim and fire. This includes sniper rifles, MANPADS, ground anti-tank launchers, mortars and other heavy support weapons. Other guns on the same unit can still fire on the move. Each weapon uses its moving accuracy when the shooter travels during the firing tick. A unit waiting in traffic uses stationary accuracy. Planes always use moving accuracy, even while circling. In the Armoury, **Accuracy** lists stationary first and moving second. For example, the Battle Cannon drops from 50% to 20% before range, cover and morale modifiers.

**Unguided direct fire** uses the weapon’s base accuracy at half range, twice that value at point blank and 40% of it at maximum range. A trained stationary Battle Cannon has a 90% chance at 175 m, 50% at 875 m and 20% at 1,750 m before other modifiers.

**Veterancy** adds 5 percentage points per rank to direct fire after range adjustment, up to 100%, before cover, morale and anti-air modifiers. At 1,750 m the Battle Cannon hits 25% of the time for a Veteran crew and 30% for an Elite crew. The bonus also applies while moving and to guided missiles. The Armoury and battlefield Weapons panel include the rank bonus. Hover over accuracy in battle to compare shots at 10%, 50% and 100% of each gun’s range.

**Guided missiles** keep their accuracy at every distance. A stationary Typhoon has a base 60% chance anywhere within reach. Cover, morale and the type of aircraft targeted can still affect hit chances. MANPADS use their fixed rank values. Artillery keeps its separate spread and blast rules.

Look above your units for **weapon rings**. Only active weapons appear, with the highest penetration on the outside. Blue fills clockwise while aiming and stays full when locked. Gold segments count down the shots left in a burst. Green fills clockwise during reload. Idle weapons and guns holding fire against armour have no ring. Open **Field guide → Weapons** for the key.

Each gun checks range and the armour facing it. A Bastion can keep its cannon on a tank while its hull gun engages exposed infantry. A gun that cannot penetrate holds fire until it has a viable target. Press **Z** to toggle **Hold fire** for the selection. Units continue aiming, including at ordered targets, and only shoot back at an attacker. Press **Z** again to resume free fire with any completed aim intact. For units other than artillery, queuing another order after **Fire ground** lets each eligible gun finish one volley before moving on.

Bullets, cannon rounds, missiles and bombs spend ammunition at launch. Damage, suppression and kills resolve on impact. A shot can land after its gunner is destroyed. Beams and close-contact strikes connect immediately.

Gunners lead moving targets. Unguided shots keep their initial aim point, so changing speed or direction after launch can dodge them. Guided missiles adjust their aim during flight, but a hard turn can take an aircraft beyond the missile’s steering limit. A target that clears the impact point avoids both damage and suppression. Shots that reach the target still use the usual accuracy and armour checks. **Fire ground** checks who is at the selected point when the round arrives.

At close zoom, watch a hull gun sweep dust across the front of a target. Glancing cannon rounds scatter sparks and can ricochet off armour. A missed laser passes clear of the armour. A glancing beam catches the plate and reflects away in a shower of sparks. A true glancing hit can cost HP. A miss can still suppress the unit. Engineers fire a widening jet of flame from the nozzle.

Missed missiles trail smoke past their target until they crash. An anti-air missile banks back toward the aircraft’s last reported position, loses the turn and dives. The sound and blast follow the crash. Zooming out reduces detail. Low quality hides soft smoke trails. **Settings → Gameplay → Reduce flashes** dims bright cores.

You can follow friendly artillery at every zoom, including the full map. Each round appears as a small directional icon until you zoom in far enough to see the artillery units in 3D. A friendly unit can report any airborne round inside its sight radius. Crews in **Counter-battery** mode can also detect rounds anywhere within their weapon range. Terrain, buildings and smoke do not block shell reports. Ground visibility stays unchanged. Finned mortar rounds and blue plasma climb high before diving onto the target. Howitzer shells follow a flatter arc, with rockets, missiles and ion rounds flying lower still. All six artillery types average **1,000 m/s** along the arc. Over 4 km, a howitzer shell lands in 4.20 seconds and a mortar round takes 5.45 seconds.

Each artillery weapon lists its blast radius and spread in the armoury. Spread is the radius around the aim point where a round can land. For ordinary fire it grows linearly from the minimum to the maximum as the gun reaches full range. For example, the 155 mm howitzer spreads shots over a **35 m radius** at half range. A friendly **REC** unit within ground sight range of the aim point reduces that to **8 m**. Allied recon works too. The gun checks coverage again for each shot.

Artillery can target points from **10% to 100% of weapon range**, including both limits. Select a gun to see its **cyan maximum range** and **dashed red minimum**. Red stripes mark ground too close for every selected gun. When the entire view is too close, a minimum range warning replaces the stripes. When aiming, only loaded guns contribute to the markings. A 5 km mortar needs 500 m of clearance and a 20 km howitzer needs 2 km. Queued shots use the planned position and check the range again after arrival. Counter-battery fire follows the same limits.

Select artillery and hover over an enemy, or press **T** to aim at the ground. The gold circle shows the spread radius in metres. It shrinks to the weapon’s minimum and turns green under **Recon guided** fire. With several guns selected, the circle covers the widest spread among loaded guns in range. At tactical zoom the ring stays at least four pixels in radius. Read the label for the distance in metres.

**Fire ground** gives each artillery crew one volley from its main weapon, even with no orders queued. Guns and mortars fire three rounds. Barrage and Vortex launchers fire four. Each weapon keeps its normal fire rate and ammunition rules. **Smoke shell** still uses one round. Queue another volley to keep shelling a point, or queue a move to leave after the final launch. Normal free fire can resume against visible enemies once the queue is empty.

Every starter includes a mortar with smoke rounds. Six also include a light howitzer. The 212th Heavy Armor and 2nd Battle starters pair their mortars with tracked howitzers. All eight divisions offer light howitzers in the Armoury.

Artillery starts deployed. Each crew faces its target before starting the aim timer. The gun can make corrections of up to **3° either side** of its deployed heading without moving the chassis. For a larger change the crew packs, turns in place and sets up before aiming. This also applies to queued volleys, smoke and counter-battery orders. A gun that just moved can turn before setting up without packing a second time.

After firing, the crew packs before moving. Hitching takes extra time once the truck reaches the gun. The Armoury shows the times at the selected rank. Veteran crews take **10% less time** to aim, set up, pack and hitch. Elite crews save **20%**. Faster aim applies to all weapons. Reload and shell flight times stay the same.

| Trained crew | Gun cost | Range | Aim | Set up | Pack | Hitch |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Mortar / Plasma Mortar | 30 / 40 | 5 km | 2 s | 1.5 s | 2 s | Passenger |
| Heavy Lascannon (direct fire) | 50 | 2 km | 5 s | 3 s | 4.5 s | 2.5 s |
| Harrier 100 mm / Kestrel 105 mm | 45 / 40 | 10 km | 5 s | 2.5 s | 4.5 s | 2.5 s |
| Bombast | 65 | 10 km | 5.25 s | 3 s | 5.25 s | 2.5 s |
| Heavy Ion | 100 | 15 km | 6 s | 4.5 s | 6 s | 2.5 s |
| Thunderhead 152 mm / Tremor 155 mm | 180 / 185 | 20 km | 7.5 / 9 s | 4 / 4.5 s | 2.25 s | — |
| Barrage / Vortex | 205 / 235 | 25 / 40 km | 7.5 / 10 s | 5 s | 3 s | — |

The Demolisher siege mortar on the Bastion Siege and Behemoth also reaches 5 km.

Transport costs are extra. With the starter trucks, either light howitzer costs **60 credits**. For 180 credits, spread three guns about 250 m apart and enable **Counter-battery** on all three. They can put nine shells on one spotted gun while a single return barrage threatens only one position. Forward observers help you fire sooner. A distant gun can move clear before a reply based on shell traces arrives.

Tracked howitzers have heavier armour and can leave sooner than towed guns. Nearby enemy guns have a shorter return flight and can still catch a crew packing up. Watch the unit panel for the volley and crew countdowns. Artillery ammunition is finite. Stop at a friendly gate or supply point to reload.

Select a shell-firing artillery unit and toggle **Counter-battery** above the command bar. Idle crews fire one barrage at the nearest spotted enemy artillery position in range. They keep that aim point if the gun moves or disappears. They can answer another observed launch or a new sighting. A single friendly sighting of an incoming round pinpoints the exact position it was fired from. The gun itself stays hidden. Crews face the launch point and use normal aim time with no plotting delay. Without eyes on the ground they spread the barrage over a wider area around the exact launch point. Friendly ground observation restores normal spread and recon guidance tightens it further. Moving after a volley can get the gun clear before the reply lands. Crews check for allies inside the spread plus blast radius before firing. **Hold fire** pauses barrages. Manual orders take priority, and toggling the mode off cancels an automatic barrage.

**Towed guns** travel behind a ground transport marked **TOW**. Select it and press **Q** to unhitch. Normal right-click or **M** walks the deployed gun, including queued moves. **Fast Move** (**F**) calls its previous idle, empty truck, hitches the gun and unloads at the destination. A fast move on a vehicle already towing a gun also deploys it on arrival.

To fire and relocate, press **T** and click the target. Press **F**, then hold **Shift** while clicking the next position. **Tow and deploy** confirms the reservation. The crew finishes its volley and packs up before hitching. Selection follows the gun and truck. If the truck is unavailable, the crew moves on foot. To choose another vehicle, **Shift + right-click** an available ground transport you own before queuing the fast move. Each vehicle can tow one gun. Bombast and Heavy Lascannon field guns have truck and armoured transport choices. The CPU keeps its tow vehicle after deployment.

At launch, each shell picks a landing point within that circle and keeps it even if the target moves or the gun is destroyed. Damage and morale loss resolve on landing, after units move. Both weaken with distance from the actual impact. The infantry mortar has a **20 m** blast radius and the 155 mm howitzer has a **48 m** blast radius. Indirect fire checks top armour. Friendly units and nearby structures can be hit. Airborne units and passengers inside transports are excluded.

**Smoke** blocks ground sight in both directions for **45 seconds from landing**. Units within 8 m can still see one another. Smoke causes no damage and cannot stop incoming rounds. The buttons above the toolbar show remaining rounds or ready charges for your selection.

With ground units selected, press **B** to use smoke. Press **B** again while aiming to advance to the next ready option. You can also click any ready option directly. If the selection includes aircraft with **Auto evade** off, **B** controls flares instead.

- **Smoke shell** lets you choose a target. Each eligible mortar or howitzer fires one round at the chosen point using its normal aim time, arc, range, spread and recon guidance. Explosive and smoke rounds draw from the same stock. Normal resupply restores it.
- **Smoke grenade** lets you choose where to throw. Each dismounted squad has one throw within the dashed 35 m circle.
- **Hull smoke** immediately fires a vehicle’s launchers forward in a fan without interrupting movement. Each vehicle carries one salvo. During deployment J still repositions units.

**Auto smoke** is on by default for vehicles with hull smoke launchers. Select vehicles during deployment or battle and click **Auto smoke** to toggle both automatic smoke and reverse. **Mixed** means the selected vehicles have different settings. Click once to enable them all, or twice to disable them all. Manual smoke and reverse remain available either way.

With Auto smoke on, crews fire smoke towards an incoming guided missile and reverse away from the launch direction. Trained, veteran and elite crews react in 0.20, 0.15 and 0.10 seconds respectively. Vehicles with an empty launcher still reverse. Once the threat passes, the crew resumes its orders.

**Anti-tank guided missiles (ATGMs)** adjust their aim while the launcher has line of sight to the target. A smoke screen across that line, other cover blocking the shot or the loss of the launcher permanently breaks guidance. The missile continues towards its last aim point with up to 25 m of sideways error. A lucky hit is still possible. Hull smoke takes half a second to form, so a close-range missile can arrive first.

For another grenade or hull salvo, stop within 30 m of a stationary friendly supply truck for four seconds. Gates, supply helicopters and FOBs cannot replace personal smoke charges.

Weapons with a **Crater** radius in the armoury can clear trees and excavate infantry cover. Move a foot squad into the hollow for cover automatically. The terrain inspector identifies the protected area. Repeated strikes near the centre enlarge the hole up to a 24 m radius. Cleared trunks stop blocking movement and sight. Each side remembers the damage it has seen.

A missed round that would dig through a unit lands on nearby clear ground when space permits. A direct hit can destroy a vehicle without digging beneath it. The same protection applies when a shell would widen an existing crater under a unit. If a target moves clear before the round arrives, the shell can still strike the ground it vacated.

To enable this effect for a ground weapon, set `terrainDestruction` in its JSON file to the first crater’s radius in metres. This setting is independent of structural damage. Other impacts can leave flat scorch marks. Smoke, water impacts and air bursts leave terrain intact.

Stereo fire follows the camera. The main gun has a low rolling blast while the hull gun has a shorter mechanical report. Both can sound together. Impacts have their own position. A hidden gun gives no muzzle sound or flash. The game still shows the impact on your own unit. Replays preserve the shots and impacts reported to your seat. Playback includes combat effects and sounds. Seeking is silent.

**Settings → Audio → Music** sets the volume of [No Sun Tomorrow](tools/score/README.md), ten orchestral tracks lasting 22 minutes and 40 seconds. It opens with the pipe organ of *Cold Abbey* and closes with a solo violin in *Names in Stone*. Use the arrows beside the track title to skip back or forward. The playlist loops through menus, matches and replays. Music dips under close gunfire and commander alerts. Faint shots near the edge of hearing leave it at full level. A zero Music setting pauses the score.

**Ambience** controls wind and keeps the previous background volume. **Sound effects** controls engines, tracks, rotor wash, jets, weapons and alerts. Engines, aircraft, weapon fire and impacts are local to the camera. They fade towards the edges of the view and fall silent 1 km from its centre. Zooming out fades these effects between 1 km and 3 km of visible battlefield width. The same limits apply in replays. Only units visible to your team contribute movement sounds. Order confirmations and commander warnings remain audible at any zoom.

**Unit voices** sets the volume of your crews' radio calls during live matches. Each crew has its own adult English-speaking voice. Even units with the same accent have different speakers. Shared support units and the armoured train have separate SDF and Vanguard voices. Replies rotate between tactical reports, dry jokes and occasional swearing. A group gives one reply to a confirmed order. Crews also report incoming fire, kills and promotions to Veteran or Elite. Only one crew speaks at a time, so rapid orders and repeated hits can pass without a reply. Calls are audible at any zoom. Set **Unit voices** to zero to mute them independently of sound effects. [Edit a unit’s accent or dialogue and rebuild the voice bank](tools/voices/README.md).

Moving vehicles kick up dust. Watch for a short trail behind a rocket, an arcing mortar strike or the reflection beneath a firing gun. After a heavy explosion, smoke drifts for several seconds. A destroyed ground vehicle throws fragments as its chassis settles. Flames die down over about 12 seconds and the smoke thins to a light wisp above the blackened hull. Wreck smoke leaves lines of sight open. Detail fades as you zoom out. **Low** graphics quality limits smoke and dust.

Zoom in during a live battle on **Medium**, **High** or **Ultra** to see helicopter rotors lift dust or snow, fragments scatter from shell impacts and embers rise from wrecks. Heavy guns kick dust to either side of the barrel. Missile launchers blow dust behind the rack, while mortars raise a smaller puff around the tube. Muzzle flashes, explosions, burning wrecks and the relay's braking jets light nearby surfaces. **Reduce flashes** turns off that lighting along with the extra sparks, embers and burning trails. **Low** and tactical replays also skip the extra lighting.

Jump troops kick up dust and flatten grass at takeoff, then bend their knees as the jets fire again on landing. You can still see both bursts when the squad first switches to a map icon. When an armoured train derails, sparks and loose stones scatter from the wheels as each coach skids in turn. Watch a bunker fall and its lights go out as the roof tips and the walls buckle. These animations have no effect on cover or spotting.

**Aircraft crashes** can hurt either side. A downed aircraft carries its momentum into a tumbling descent. At touchdown it explodes, damaging ground units and structures within 24 m. Damage starts at up to 12 HP at the centre and falls with distance. Top armour and cover reduce the damage to units. Wreckage that travels off the map causes no ground damage.

At close range, watch a tank train its turret while the hull turns. The barrel recoils when the main weapon fires. Infantry and walkers step as they move, aircraft bank into turns, and helicopter rotors and radar dishes rotate. At map scale the symbols stay in place of those details.

When your commander takes damage, click **Commander hit** to jump to the latest reported location without clearing your selection. Further hits keep the marker visible. The alarm rearms after ten game seconds without a hit. A confirmed loss takes priority. The minimap marks up to eight recent commander threats. Capturing or losing a flag gives a brief location shortcut when the commander banner is free.

Crowded flags give priority to selected units, commanders, their transports and routing units. Zoom in to see gusts move across the grass and treetops, vehicles idle and infantry shift their stance. Engine exhaust appears on Medium and High. A hit briefly rocks the hull and stationary infantry crouch under suppression.

Each squad moves in staggered files. Soldiers can take separate paths around obstacles, file through a doorway or into a transport and spread out again when they halt. The squad still has one position for orders, spotting and combat.

### Armoury and logistics

The **Armoury** opens on **Muster**. The forward operating base shows your draft, with one formation per card and each squad beside its chosen transport. The number after × is the stock on that card. Scroll over the yard to zoom in on the unit under the pointer, up to **7×**. This also works in the smaller yard beside the deck tools. Scroll back out or choose **Overview** in the wide view to see the whole deck again.

Parking stripes match the roster colours. Dashed bays and the **Empty slots** row show how many more cards the division can field in each category, taking its roster limits into account. All commanders appear together under **CMD**. A transport shares its unit’s bay.

Click a dashed bay in either view to open its roster tab. Pick a unit and choose **Add card**, or double-click a roster row to fill that exact bay. You can browse even when you’re out of AP. Clicking an empty bay leaves your deck unchanged.

A **+** marks a space you can afford with the remaining activation points (AP). All categories share the same budget. For example, with 1 AP left, a **+** in both LOG and CMD means you can choose either one. Adding a card updates the whole yard.

Click a formation to select its card and highlight its roster entry. Double-click for a lower **Close-up**. Clicking a unit in the **Division roster** brings its formation into view at the current zoom and shows its rank and transport. If you have several copies, the current copy stays selected when it matches. Otherwise the first matching card is selected. A unit you haven’t added appears as a candidate and leaves the numbered selection in place.

When you add a card, tanks turn off the access road and helicopters land on individual pads. Infantry on foot march in. The yard uses the same movement rules as the battlefield, including road and flight speeds, turning, acceleration, braking and crew rank. A heavy tank takes longer to park than a skimmer. Transported squads wait for their ride to park or touch down, then file out and form up.

**Remove** frees the card and its activation points immediately. Troops on foot march out, passengers board their transport and vehicles leave the base. Enable **Reduce flashes** to skip arrivals and departures.

The yard fits every legal deck. In the 101st Airborne you can field up to **22 helicopters in a 37-card deck**, or **20 in a 38-card deck**, including lifts. The stock on each card still determines how many purchases you can make in battle.

Pick a unit on the right, choose its rank and transport, then use **Add card**. You can also double-click a roster entry or drag it into the yard. **Shift-click** a roster unit to preview it while keeping the current formation selected for **Replace**. **Remove** clears the numbered formation’s spot. Browsing leaves the draft alone. Double-click the deck title to rename it. The editor ignores saved groups from older decks and SS1 codes. In battle, **Ctrl+digit** still saves the current selection.

**Decks** opens your library and **Cards** shows the selected formation in the deck list. The yard stays visible and clickable while you use these tools. **Expand base** restores the wide view.

Choose **Inspect** or select a row in **Cards** to see stats and a rotating model. **Enlarge** opens a larger view. Use **Esc** or **Back to stats** to return. **Deploys** shows how many troops or vehicles enter play per purchase. **Carries** shows how many squads fit inside. The unit, pinned comparison and transport panels pair each stat with its icon. Click **Weapons** or the weapon count to open illustrated profiles. Each profile shows the targets, range, aim time, stationary and moving accuracy, damage, penetration, morale loss, firing rate and ammunition. Automatic weapons also show burst size and reload time. Hover over a stat’s icon, label or value to see how it works, including optics, base stealth and **Morale recovery**. Open the transport list and hover over a carrier to inspect its model, stats and weapons before choosing it. **View squad** and **View carrier** switch between them. Changing rank highlights improved values in green. A carrier deploys at its squad’s rank. Acceleration, braking, ground speed, turning and recovery can improve. Weapon bonuses depend on the weapon.

Choose your deck in the lobby. Open **Armoury** below it to edit decks, then choose **Back** to return to the same lobby. Choose each CPU’s deck and difficulty in its team roster row. Mint **SDF** and gold **Vanguard** identify factions. Blue **Azure** and red **Ember** identify the two teams. Either team can field either faction.

On the battlefield, look for the SDF’s twin ivory bars, square armour and mint optics. Vanguard units use ivory chevrons, swept armour and gold optics. Shared supply trucks, helicopters and bases carry the markings of the division that deployed them.

Every starter has **eight medium resupply trucks** in **LOG**. All starters except **101st Airborne** and **8th Assault** also have **one forward operating base** (FOB). Place the FOB during deployment. All divisions can choose trucks, helicopters and FOBs in the Armoury.

Each truck or supply helicopter card carries **6,000 supply points** in total. You pay for each vehicle as you deploy it.

| Size | Vehicles per card | Supply per vehicle | Truck cost | Helicopter cost |
| --- | ---: | ---: | ---: | ---: |
| Small | 12 | 500 | 35 | 70 |
| Medium | 8 | 750 | 55 | 100 |
| Heavy | 4 | 1,500 | 100 | 185 |

**Right-click to resupply.** Select a unit and right-click a friendly supply truck or helicopter, or select the supply vehicle and right-click the unit. Only the selected side moves. A single unit stops just inside the orange ring, or stays put if already in range. In a group, the nearest units pull farther in to leave room for later arrivals. The others can drive around parked units to reach open spots inside the ring. Hold **Shift** and click the other unit with either mouse button to append a supply stop. A Shift-drag still adds units to your selection. Right-click a stocked FOB for a one-way refill. If it runs dry, the vehicle continues to the next stocked friendly FOB and stays at its last stop.

**Refill & return.** Select one or more supply trucks or helicopters and click **Refill & return** above the orders bar. Each heads to its nearest stocked friendly FOB and comes back to its own starting position. If the FOB runs dry, the vehicle tries the next stocked base or brings back whatever it collected. **Shift-click** the button to queue the trip. The return position is where the vehicle starts that order, so you can queue a delivery, a refill trip and then another delivery.

**Auto-refill** starts off. Enable it for selected supply trucks or helicopters to repeat the round trip whenever they are empty and have finished their orders. Each remembers its own post when it leaves. If no friendly FOB has stock, the vehicle waits at its post. Turning the toggle off lets a trip in progress finish.

To chain artillery orders, queue a volley, **Shift-click** a supply truck, then use **Shift+T** to queue the next volley or **Shift+right-click** to move away. The crew waits for available ammunition and repairs before continuing. An empty gun can queue a shot based on the supply stop. If the truck runs dry or is destroyed, the gun skips shots it cannot fire and continues with the next order.

A FOB starts with **16,000 points**. Stop a truck or helicopter inside a friendly FOB’s **100 m** ring for four seconds to transfer as much stock as it can carry. The base pays for every point transferred. Stocked supply trucks and helicopters show an orange **30 m** service ring when stationary.

Stop in range for four seconds to repair and rearm. Hover over **Ammo** in the Armoury for the cost per round. A standard mortar round costs 10 points, a 100–105 mm shell costs 25 and a 152–155 mm shell costs 50. A medium truck can deliver 15 heavy shells. Each 10% repair step costs 10 points, as does a personal smoke refill. Only trucks replenish personal smoke. Friendly gates still repair and rearm units directly. Only FOBs replenish vehicle supply stock. Planes use the Airwing.

### Airwing

Click a plane under **AIR** to buy it and open the Airwing. The plane waits there, even if the battle has already started. During deployment you can refund it. In battle, click one or more ready planes in the Airwing, then click the battlefield once to send them to the same destination. Click a selected plane again to deselect it. Press **O** or click **Airwing** to see the nine slots each player owns. A plane occupies one slot from purchase through delivery, flight, evacuation and servicing. A loss frees its slot but uses up the purchased plane. Helicopters can hover. Find command helicopters under **LOG** and other helicopters under **HEL**.

Helicopters cruise at **150–350 km/h** and planes at **600–1,800 km/h**. The Armoury shows the cruise speed for each aircraft. Crew rank leaves that speed unchanged. A 1,800 km/h interceptor covers 500 metres per game second. Planes bank into turns and change heading by up to 45° per game second, so reversing direction takes at least four game seconds. Faster planes need more room to turn. Planes circling between orders fly at half cruise speed.

**Auto evade** is on by default for planes and helicopters. Select aircraft on the battlefield or ready planes in the Airwing and click **Auto evade** to toggle automatic dodging and flares together. **Mixed** means the selected aircraft have different settings. Click once to enable them all, or twice to disable them all. Planes remember the setting through Airwing service.

With **Auto evade** off, press **B** or click **Flares** to fire immediately without changing course or orders. The number on the button counts selected airborne aircraft with manual control and a burst ready. Each spends its burst even if no missile is tracking it. In mixed groups, **B** stays assigned to flares even when empty. Use the smoke buttons to fire ground smoke separately.

With Auto evade on, planes and airborne helicopters try to dodge incoming guided missiles. Planes bank at full speed. Helicopters move sideways across the missile’s path at their rated speed. Trained pilots react after **0.30 s**, veterans after **0.20 s** and elite pilots after **0.10 s**. A missile can still catch them.

Once the threat passes, pilots resume their orders, including any changes you made during the dodge. Idle helicopters return to their original hover position. Landed command helicopters stay on the ground.

Each aircraft carries **one flare burst**. The pilot fires it automatically at the start of a dodge. Each guided missile already tracking that aircraft has a **40% chance** to follow the flares. A failed burst still uses the charge. Later missiles can still be dodged. Select the aircraft to check its remaining flares.

To reload helicopter flares, stop within **30 m** of a friendly supply truck for **4 seconds**. The truck spends **10 supply points**, just like a tank smoke refill. Planes reload during Airwing service, which takes at least four seconds after a burst.

Use **Locate** to select a plane. Press **V** to evacuate it. Planes also head home if their HP drops below 25%, every weapon runs dry or fuel reaches the return reserve. They remain vulnerable until they cross their home edge. The fuel display counts down in seconds. A plane burns five fuel units per second and reserves 15% or the flight home plus five seconds, whichever is greater.

Off the map, refuelling, repairs and rearming run together. The full jobs take 120, 180 and 90 seconds respectively, scaled by the fractions of fuel, HP and total ammunition missing at exit. Airwing shows the longest job and its countdown. Once ready, a plane can fly again at no extra cost. The plane returns with full HP, fuel and ammo, and keeps its rank, kills and points destroyed. Planes enter the regular gate queue in the order you selected them. The purchase cards show only unbought stock.

## The five maps

| Battlefield | Width | Flags | Time limit | Routes |
| --- | ---: | ---: | ---: | --- |
| Black Isle | 20 km | 7 | 40 min | Fight through the cloister and fish market, or send armour across North Weir. |
| Cinder Airport | 20 km | 9 | 40 min | Take the hangars along the open runway or flank through Cathedral and Market. |
| Iron Basin | 20 km | 8 | 40 min | Each pit is worth three points. Use the rim roads to counterattack the two-point factories. |
| Bleak Sound | 20 km | 9 | 40 min | Fight across the ferry terminals and cargo piers or take the upland pass. |
| The Crown | 20 km | 12 | 40 min | Take the outer forts, then climb to the redoubt at Beacon or the Citadel keep. |

Use the working landmarks to orient yourself. Look for the fishing boats at Black Isle’s western landing, baggage tugs on the Cinder Airport apron, conveyors above Iron Basin’s cuts, service vehicles behind Bleak Sound’s piers and the windmill at Mill on The Crown. These vehicles and machines are scenery. They follow the match clock during play and replay and add no selectable units or cover.

The first team to reach **2,000 points** wins. Every battle ends after at most **40 minutes** of game time, excluding deployment. At the time limit or if both teams reach the target on the same payout, the higher score wins. Equal scores mean a draw. There is no overtime.

**Relays open at 10:00, 20:00 and 30:00** if the battle is still running. Both teams see the same site two minutes before it opens and get a reminder with one minute to go. Click the gold banner to focus the camera. It gives a distance and compass bearing from the nearest flag. A gold ring spans the full 440 m width. The square marks the capture boundary, including the corners outside the ring. The **R** on the minimap marks the centre.

Click **Relay inbound** in the final seven seconds to watch the pod descend. Its shields fold out into solar panels and the antenna rises as the relay opens. The landing deals no damage. The ring fills with the holding team’s colour. Reduced flashes keeps the descent and dust but removes the bright impact and sparks.

At the first warning, the trailing team gets a site on its side of midfield, within 5 km of the centre line. That team can pull every command zone 500 m toward its home edge. The leader can claim the site to deny the pull. A tie places the site near midfield and lets either team earn the pull. The location and eligibility stay fixed through score changes. Hover over the label to see your team's reward.

The site stays open for five minutes. Hold it uncontested for 15 seconds with any unit except a train. The clock pauses while both teams are present. Each pull adds to previous moves, so a pull the other way cancels one earlier move. Ownership, flag values and railway locations stay unchanged. Income arrives every minute through minute 39.

After a successful pull, flags, boundaries, labels and minimap markers slide **500 m over 30 game seconds**. Capture and scoring follow the moving borders. Gold corners mark the destination. Watch the countdown and keep your commander inside the moving zone. Click a flag label to target its destination, or click **Zones moving** to focus on the destination of the nearest flag to the relay.

The authored layouts live in [atlas.rs](rules/src/maps/atlas.rs). Fixed road segments, occupation sites, approaches, elevations, forests, water and crossings feed both the renderer and the rules. The game lobby offers the same five maps for every mode. The brass perimeter follows the map edge. The minimap shades open water and leaves bridge decks open. In tall windows the deck and orders move below the battlefield. Simulation seeds affect CPU decisions and combat. They never select terrain, objectives or routes.

Woodland follows different contours on each approach. The same tree positions govern movement, visibility and rendering. The client colours open ground with pasture, stubble and ploughed strips, leaving roads, farmyards and steep slopes clear. Those field textures and low hedges add no movement penalty or concealment.

[Ridge lines](rules/src/maps/relief.rs) define each summit, saddle and spur. The pairings keep the main ranges on opposing approaches, while smaller gullies follow local contours. Each board bakes its heights once on a 201 × 201 grid. Slopes taper into rivers and reservoirs. The sight check, camera picking and scenery use the same triangular surface.

## Hotkeys

Open **Settings → Hotkeys** from the main menu or match menu. Choose a section, click a binding and press a key, optionally with **Ctrl**, **Shift** or **Alt**. To use a modifier on its own, press and release it. **Esc** cancels capture. Choose **Use Esc** to assign Escape itself.

If a shortcut is already in use, **Replace binding** clears the listed conflicts. Battle and replay can use the same shortcut. **Unbind** removes a shortcut, **Default** restores one and **Restore all hotkeys** resets just the keyboard controls. Choose **Save & return** to keep your changes. The field guide follows your bindings. The keys listed in this file are the defaults.

### Team pings

During deployment or battle, point at the battlefield or minimap and tap a key. You can ping while ready or while lining up an order. Your selection and orders stay in place.

| Key | Ping | Use it to |
| --- | --- | --- |
| **F1** | Enemy spotted | Mark a contact’s last known position |
| **F2** | Artillery here | Request fire support at a point |
| **F3** | Attack | Coordinate a push on an objective |
| **F4** | Watch out | Warn of an ambush or incoming fire |

Only you and your teammates receive the marker and sound. The field label identifies the sender by their lobby number. Click the matching minimap icon to look there. Each marker lasts six seconds. After one second you can replace your marker. Pings never reveal units, direct CPUs or fire weapons.

Change these keys under **Settings → Hotkeys → General**. The match menu uses **Esc** or the backtick key. **/** opens the field guide and **?** opens its Controls page. Card four uses **Shift+F4** or **Alt+4**. **Ctrl+F1–F8** and **Shift+F1–F12** still select categories and cards.

## Map scale and camera

Choose **Settings → Graphics → Interface size**. **Adaptive** is the default. **Compact** leaves more of the battlefield visible on larger screens. **Large** keeps the original scale. The options converge in small windows so controls fit.

In a wide window, open **Unit cards** at the top left during deployment or **Reinforce** during battle. The arrows beside the deck name change decks before your first purchase. Scroll over the button or the open cards to change pages. **Close cards** folds the list away without disturbing placement. **Esc** cancels a pending order first, then closes the list. In tall windows the cards stay docked below the map.

Select a unit or start placing an order to show the command bar.

Deployment frames at least 7.1 km across at the middle gate. Wider windows include more ground so the approaches stay clear of the command bar. **Home** fits the full map. Tap **Shift+Tab** or **Inspect** to frame 480 m around a selected unit, or the nearest friendly unit to the centre if none are selected. Hold either control to follow that unit until you release it or lose sight of it.

Move the pointer to a window edge to pan. Adjust **Settings → Camera → Edge pan** to change the speed or set it to zero to disable scrolling. Use the wheel or trackpad to zoom towards the pointer, down to 120 m across. Over the deck, scrolling changes pages. Click the minimap to refocus. The ruler and optional grid share a horizontal distance in metres or kilometres.

The gold number beside the ruler shows ground elevation at the pointer. Hold **C** to see labelled contours alongside line of sight. Hold **Alt** alone for contours and the local grade over 100 m. Closely spaced lines mark steeper slopes. Zoom in for smaller height intervals. With units selected, the Alt readout compares the ground under the pointer with the ground under the first selected unit. Contours temporarily replace the optional grid.

Press **?** for controls. **Tab** cycles the types in a mixed selection. Click a type card to select it directly. Gold marks the active type. Each card shows a count and health bar, with role and ammunition details when space allows. Double-click a unit to select the same type across your army. Double-tap a saved group number to centre the camera. Hold **C** for line of sight at the pointer, even with no units selected.

Release over the same menu button to confirm a click. Drag off it or press **Esc** to cancel. **Esc** also cancels a pending terrain order or restores the selection you had before a drag. A gold edge identifies the active roster card. Unavailable cards and commands are dimmed.

The lobby map shows flag names and values.

At full zoom, nearby friendly units with the same role can share a label. **TNK ×2** means two tanks. Clicking your shared label selects the lead vehicle. Drag a box around the group to select both, or zoom in to pick them separately. Short lines connect offset symbols to their ground positions. Selected units and spotted enemies keep their own symbols.

In a solo match, use **Pause** or click the speed multiplier to cycle through 1×, 2×, 4× and 8×. Arrival times appear while reinforcements are on the way. In the last three minutes or when either side reaches 90% of the goal, watch the score gap and each side’s current points per four seconds.

Results show each side’s score and losses, elapsed time and your next side on a rematch. In a tactical replay, drag the timeline, use **Left** and **Right** for ten-second jumps or click **Next fight**, **Next kill** or **Next flag** to focus the next recorded event of that kind. Pause to step through simultaneous events. The speed multiplier cycles playback speed. Click a flag or relay label to inspect it. The clock, infantry strides, rotors and radar follow recorded time through pauses and seeks. The replay keeps known **CMD+** and **SUP** badges at the recorded samples. If you drag past the end and back during playback, releasing before the end resumes playback. Movement between consecutive visible samples is approximate. **Esc** returns to results.

Up close, **gold** outlines mark your selection. Hover over another friendly unit to see it in **white**. A **red** outline and reticle mean the selection can receive an attack order against that enemy. This does not guarantee a clear shot or a hit. On open ground or over a transport, supply vehicle or building, check the symbol beside the pointer to see the proposed order. A barred circle means the order is unavailable.

Press the left mouse button to select a unit immediately. Drag to preview the group inside the box. Press the right button on the battlefield to preview an order and release to issue it. A click follows the unit you pressed on. Losing contact cancels the click. Tap **F** for fast move or **R** for reverse, then left-click or right-click a destination. Hold the key to issue several orders in that mode. Release it after the order to return to normal movement. **Esc** or **M** cancels a pending movement command. With **one ground unit or helicopter** selected, hold the right button at its destination, drag the arrow in the direction it should face and release. Start on the unit itself to change its facing at its current position. Allow room for a wheeled vehicle to turn around. Hold **Shift** to queue either order. For example, after ordering a barrage, tap **F** and **Shift + right-drag** from the next firing position towards the target. A towed gun turns after unhitching.

With **a group** selected, right-click to gather ground units around the point. Spacing follows the widest hull in the group. Right-drag to distribute units along a curved line. **Shift + right-drag** appends the formation to the current orders. **Shift + right-click** still queues a single destination. The host checks each formation and receives all positions in one message. Right-click cancels placement of a card. See [the control reference](START-HERE.txt) for the roster shortcuts.

The unit card shows health, morale, rank, ammunition, points destroyed, speed, armour, sight and weapon range. Destroying an enemy earns its individual purchase price on the tracker. Hover over the points to see kills and progress toward the next rank. A unit earns one rank for each multiple of its own price destroyed, up to its rank limit. Each kill contributes at most the unit’s own price toward promotion. Partial progress carries over, including between sorties. Squads and transports earn ranks separately. A gold mark on the morale bar shows where weapons stop firing. Hover over an icon or its number for the full name and details. Ground speeds are rated road and field speeds in km/h, in that order. Aircraft show cruise speed. Armour shows front, side and rear protection, with top armour on hover. Hover over the crosshair for ranges by target type.

**Weapons** lists every mount in descending penetration order. Read the highlighted rows from top to bottom to match the rings from outside to inside. Each row shows base damage, penetration, accuracy, range, ammunition, reload time, rate of fire, aim time and suppression. Hover over a ring to highlight its weapon on the card, or hover over an active weapon’s row to highlight its ring above the unit. Hover over an icon or value for an explanation of that stat. Rate of fire is rounds per minute during firing. Aim time includes veterancy bonuses, with separate helicopter and plane times where applicable. Suppression is the base morale loss per hit. A dash for accuracy means the weapon must stop to fire. During a reload the clock counts down the remaining seconds. Click the **Weapons** heading to fold or reopen the list. The same card works for allies and visible enemies. Enemy ammunition stays hidden.

Start a box selection with **Shift** to add units. You can release Shift before the mouse. Hover over a dimmed command to see why it is unavailable, or over an active one to see how many of a mixed selection can act. When you select planes and ground troops together, **Evac** and **Dig in** share the toolbar.

Groups use their starting positions to reduce crossings. A point order keeps the lead unit on the target. Drawn lines reserve reachable ground for land units before placing aircraft. Tracked and wheeled vehicles turn the rear of the hull towards the next waypoint when reversing. A queued move uses the previous waypoint when assigning flanks. Green chevrons connect the planned destinations of the first selected unit. The dotted active route follows the terrain. With infantry selected, **Shift + right-click** a friendly transport or available building to board or occupy it after the current route. After entering a building, leave it before issuing a new move.

Before readying up, **drag a unit** to a new starting position or select one or more units, choose **Redeploy** (**J**) and click inside their legal area. Drag from empty ground or hold **Shift** to draw a selection box. **Right-click one of your units** to undeploy just that purchase, including its cargo. **Undeploy** (**L** or **Delete**) refunds the whole selection. Both return credits and restore card stock. Right-click empty ground or choose **Plan move** to set a route for battle.

A dotted gold line marks extra reach when placing or repositioning recon. The solid line remains the ordinary front. A low war horn and a banner mark the start. The Sound effects slider controls the horn. Alerts show when units come under fire or are destroyed.

With infantry selected, **right-click a building** to occupy it or **right-click a transport** to board. The squad and its own transport move to meet. A vehicle can pause its route for pickup and resume it after boarding. A carrier with several pickups goes first to the ready squad with the shortest route. **Shift + right-click** keeps a moving transport on its planned route. An idle one waits until the squad reaches the boarding order. You can still board an ally’s vehicle without redirecting it. The squad checks capacity on arrival. Select squads and carriers together and right-click one carrier. Each available carrier gets one squad before any gets a second. The game pairs carriers and squads to minimize the total distance along planned routes, including road detours and river crossings. Queued pickups use the last planned waypoints. Choose **Unload at** (**E**) beside **Unload** on the bottom bar for a fast move and drop. Shift-click the destination to queue a drop after the boarding order.

**To load, form up and fire**, right-click your transport with the gun selected. For several guns, select them and their trucks together and right-click one of the trucks. **Shift + right-drag** the destination line. Each reserved truck takes one slot. A single drag with one gun sets a destination and heading. Normal travel keeps the gun attached. Press **Shift + Q** to queue unloading there, then **Shift + T** and click a target for the deployed crews. You can release Shift before choosing the target. Alternatively, press **T** and Shift-click the target. The same modifiers work on the command bar. A fast tow already includes unloading.

**TRP** distinguishes infantry carriers from **INF** squads. During battle, **Q** unloads a transport and selects the dismounted troops once the order succeeds. Press **Y** or click **Dig in** on a dismounted INF squad. A gold progress bar and countdown track the 30 game seconds needed to build cover. Repeating the order keeps progress. **Stop** cancels construction. **DUG** marks an occupied trench or bunker. Press **Q** to leave it. The position stays available for reuse until destroyed.

A direct attack on a visible unit in range may trigger one short sidestep to find a clear shot. The inspector shows **Repositioning** or **Shot blocked**. If the line stays blocked for three seconds, the next order takes over. Troops in buildings stay in cover. **SUP** marks suppression on friendly armed units. The inspector explains when suppression prevents firing. Select an AA unit to follow the lock percentage, time to fire and reload countdown. An interrupted acquisition briefly shows **Lock lost**.

Accepted orders give a short click. A rejection gives a double knock. When a destination is available, look for a gold pulse on acceptance, green rings for queued movement or a red cross on rejection. **Sound effects** sets the volume. Pending and unanswered network requests stay silent. If only part of the group can act, the receipt shows how many units accepted the order. In multiplayer this count comes from the host, even if you change selection before the reply. **Q** counts troops leaving buildings and vehicles unloading passengers together.

New reinforcements default to **Fast Move** from their entry point to the destination. To change this, choose **Move**, **Reverse** or **Attack** under **Arrival order** before clicking the destination.

**Rail reinforcements** run on every map. Secure the flags in order from your team's entry. Each flag opens one more station while all earlier flags remain secure and uncontested.

| Map | Azure flags in order | Ember flags in order |
| --- | --- | --- |
| Black Isle | Coldwatch → Plough | Granary → Eastgate |
| Cinder Airport | Glassworks → Bourse | East Bank → Bourse |
| Iron Basin | Pumps → Red Hill → Smelter | Ore Yard → Refinery |
| Bleak Sound | Sound → West Pier → Ferry → Pass | Cove → East Pier → Beacon → Pass |
| The Crown | Mill → West Fort → Beacon | Palisade → East Fort → Citadel |

Open **Reinforce** to see any missing flags. Click a **Ready** rail station on the map to open the cards. Pick a ground unit and click its destination. You can also pick the unit first, then click the station. The gold station is your chosen stop, even if another route is faster. The station marker shows the load, the remaining cooldown or the flag you need to secure.

Use **Auto** to compare road and rail times, assuming immediate dispatch. **Rail** chooses the quickest available station. Buttons **1–3** select a road gate.

The first rail purchase locks the station for this train. Add up to **five ground units**, each with its own destination and arrival order. A squad with its transport takes one slot. Hover over the load count to see who's aboard. Even a full train waits for you to click **Send train**. This also applies when **Auto** picks rail. You can switch to a road gate to order other units while loading.

If the route closes before dispatch, recapture the missing flag or click **Refund** to recover all credits and card stock for the load. Each player's five-minute cooldown starts on dispatch. Longer trips must finish unloading before the next booking. The train runs at 200 km/h and takes 12 seconds to unload. If the route is cut in transit, the train falls back to the last secure station or returns to the entry.

Only the locomotive can be targeted. If it is destroyed, every unit aboard disembarks at half health on nearby passable ground. Squads leave their carriers and wait for new orders. The cooldown continues.

The **Gate** countdown shows when the next delivery enters play. **Goal** estimates when it reaches its destination. Select a single moving unit for its current ETA. Combat, traffic and later orders can change that time. **Fuel limit** means a plane would have to turn home early.

A delayed deployment respects a newer selection, including an empty selection. After three seconds without confirmation, check arrivals before resending.

**WASD** pans the map even with units selected. The arrows also pan. Drag horizontally with the middle button to rotate. Hold Shift while middle-dragging to pan. Home restores the default angle. In replays, the horizontal arrows seek and **WASD** pans. **Ctrl+A** still selects all your units.

In solo battles, **P** pauses and resumes play. **Space** pauses during a replay. With units selected, use **M** or right-click to move and engage, **Space** to stop and **Y** to dig in. Right-drag while digging to face the wall. Choose **Fire ground** (**T**) on the bottom command bar to target any point, including one outside your view. Direct-fire units can target a building this way. Artillery fires one volley at the point. Keep allies clear and press **Space** to cancel early.

Edge scrolling speeds up as you approach a window edge. Middle drag takes over from edge scrolling. A click stops any remaining wheel zoom so you can aim an order. **Ctrl+F12** shows FPS and frame time, including the 95th percentile over the last sampling interval.

In multiplayer, **Pending** means the order is waiting for confirmation. **Accepted** means the host accepted the order. Movement or delivery can still take time. **Rejected by host** means the order failed. If you see **No confirmation**, check the unit or queue before resending. **Ctrl+F12** adds the time to confirmation.

The simulation uses metres. Rendering uses a 100-unit board with a map-specific conversion. Physical models, tree crowns, paving and structures retain their metre sizes on every battlefield. At long distances the renderer uses symbols for units, broad strokes for routes and a ground layer for woodland. Nearby tiles add trees, scrub and individual courtyards. Street-level selection follows the actual terrain triangles. The decorative details stay on the same authored sites across sessions.

The minimap uses small green squares for agricultural villages, tan squares for regional towns and large gold squares for cities. With the selection clear, hover over a settlement on the terrain or minimap to see its name and role. A close view also identifies the settlement under the centre of the camera. At long range, gold marks highways and lighter, thinner lines mark local connections. At street scale their pavements measure 22 m and 11 m across respectively. Fast Move compares the estimated travel time of a direct route with a route along highways, local roads and town through-streets. Only highways carry causeways over water.

Unit speeds are in kilometres per game hour. Ground units use their road speed on pavement and field speed elsewhere, even on an ordinary Move order. A Transport Truck travels at 120 km/h on roads and 50 km/h across open ground. At normal speed it covers a kilometre in 30 seconds on a clear road or 72 seconds in a field. Reverse halves movement speed. Aircraft also travel at their listed km/h.

CPU vehicles with a road speed advantage also compare these routes for Move journeys of at least 2 km. They still stop to engage. Friendly ground units leave space for each other and faster vehicles pull out to overtake where the terrain allows. Up close, a movement arrow follows the unit's travel across the screen, including when reversing. At rest it follows the hull. Zoom out and the NATO role symbol moves from the name tag to the unit’s map position. A gold border marks selected units.

Ordinary woodland has irregular margins shared by the canopy, tree placement and cover rules. Fallow plots and low undergrowth add detail to open country. These decorative patches provide no extra concealment.

The [atlas](rules/src/maps/atlas.rs) names 193 places across the five battlefields. Each has a civilian role in addition to the original garrison landmark. The [street plans](rules/src/maps/districts.rs) give different places their own layout.

- 46 villages have grain elevators, packing sheds or dairy yards, a small shop, homes and working fields. Across the five maps, 324 outlying farmsteads add farmhouses, 648 sheds and barns and 1,610 grain bins among the fields.
- 124 regional centres have shopping streets, workshops and civic or industrial districts. They include market towns, mill towns, cathedral towns, garrison towns, industrial towns and freight hubs.
- 23 cities have a business district, heavy industry and a rail terminal. [Outer neighbourhoods](rules/src/maps/districts/suburbs.rs) increase the area of developed city blocks by a factor of 5.86 to 7.93, keeping the scale of individual buildings. Financial centres emphasise the skyline, steel cities concentrate on the foundries and freight cities have cargo gantries.

**Field guide → Map key** explains the landscape. Hover over the map or minimap with no selection to inspect a place, line or reserve.

- [Freight corridors](rules/src/maps/railways.rs) connect 44 stations across the five maps. Double track continues through each terminal to another station or one of two routes beyond the map edge. Cinder Airport has two turnouts off its freight loop. Follow the copper lines to inspect cargo and destinations. Rail bridges carry trains only. The 27 marked reinforcement platforms accept orders. Other yards handle passing trains or scenery freight.
- [Agricultural holdings](rules/src/maps/districts/farms.rs) count the rural houses including the central homestead. The 603 farming households have 4,519 distinct parcels, with 5–29 each. Their boundaries respect the railway, settlements, roads, water and protected land. The inspector shows village totals.
- [Water supplies](rules/src/maps/water.rs) assign each settlement a municipal reservoir. The 46 basins include 18 larger ones serving cities. Hover over a settlement to see its water source or over a reservoir to see how many settlements it serves. Reservoirs block ground movement. The buried mains stay off the map and minimap. Water consumption and production are outside the simulation.
- [Protected areas](rules/src/maps/parks.rs) include one national park, one forest reserve and one nature reserve per battlefield. The woodland contributes cover. Trails stay open. The ranger buildings and tree trunks affect ground movement.

Main streets meet the [intercity roads](rules/src/maps/roads.rs) at fixed entrances. Each mapped roof has its own garrison and health, including ranger buildings, rail sheds, industrial buildings and pump houses. Destroying a building ejects its occupants. Adjacent houses stay available. Field defences have their own health. Cratering weapons can clear trees and lower the ground. Roads, rail lines, pipes and offshore intakes have no separate damage state. The accelerated match pace, movement ranges and objective boundaries are unchanged.

### Ground movement and line of sight

The host keeps [a spatial index](rules/src/maps/obstacles.rs) of solid building footprints and tree trunks independent of the camera. A [local search](rules/src/maps/navigation/local.rs) fits a route between obstructions after the long-range planner chooses crossings. Every step checks the whole segment. Tree trunks, houses, railway sheds and treatment works obstruct travel. A click on blocked land can resolve to a nearby opening. Infantry enter and leave at the selected building. Destroyed buildings lose their sight obstruction, while the foundations and rubble remain solid. Minor fixtures such as lamps and fences remain decorative.

**Fog of war** shows current team sight on the battlefield and minimap. All ground outside sight returns to one shade, including ground you have visited. Your deployment strip starts clear and resets when the clock starts. Ground observers use the simulation’s terrain and structure checks. Flying aircraft see over intervening terrain and rooftops. The client samples moving coverage ten times per game second and blends the edges between samples. Replay jumps reset the shading immediately.

**Looking down** from a skimmer, flying helicopter or plane, you can spot units in woodland or inside intact buildings only within **100 m** horizontally. Normal stealth and cover can shorten this distance. Firing from cover still costs the stealth bonus, but the 100 m limit holds. Skimmers also need a clear ground lane. Landed helicopters use ground sight. Open field fortifications have no roof.

**Blind spots from the air** follow the direction of observation. The far wall hides a strip of ground half the building’s height, capped at 20 m. Destroying the building removes the shadow. A tree casts a shorter shadow, one fifth of its height beyond the crown. A single crown leaves 65% of the normal spotting range, shown in teal on the **C** overlay. Two overlapping crowns block the view even close to the aircraft.

**Looking up**, infantry in woodland or a building can spot and engage aircraft and skimmers without an obstruction penalty. Normal optics, target stealth, weapon types and ranges still apply. A ground scout can spot covered targets for allied aircraft.

**Planes** can spot exposed ground units up to 1,000 m away. If ground AA in the open fires at a plane, that plane can report the firing unit for three seconds while it remains in play. Aiming alone gives away nothing. Planes can still attack ground targets spotted by teammates. Hold **C** with a plane selected to preview its air detection range.

Use **Settings → Gameplay → Fog of war** to hide the shading. The host still filters contacts using sight, stealth and cover. Turning off the shading or surveying ground with C cannot reveal hidden enemies.

**Treelines** give ground observers a directional advantage. From open ground the second intervening tree blocks sight. From woodland the third does. With exactly two trees screening the squads, the one in woodland can see out while the one in the open cannot see in. The check counts each tree once, even if the line only clips its foliage. On a 20 km map, a typical tree screens sight within 1.78 m of its centre. Movement still uses the narrower trunk. A gap in the canopy or a flanking observer can change the result. Hills and intact buildings still obstruct ground sight.

Stand just inside the trees and hold **C** over the squad to check for a blue lane out. The legend shows which tree blocks sight from the pointer. A green **Concealed** label shows the squad’s stealth bonus. Use **Z** for Hold Fire to limit exposure. After a shot, the countdown shows when the bonus returns. The trees continue to block the same sight lines while you fire.

**Optics** set the observer’s maximum sight range. **Base stealth** reduces how far away a quiet unit can be seen. With Normal optics and clear open ground, a unit can spot a tank with None or Poor stealth at 1,500 or 1,380 m, a Medium support team at 1,125 m, a Good infantry squad at 780 m and an Exceptional sniper team at 375 m. Both sniper teams have Exceptional optics (2,000 m).

Regular infantry and infantry commanders have **Good** base stealth. Heavy weapon crews, mortar teams and rocket teams have **Medium**. The Armoury shows base stealth for open ground. Quiet foot units gain one tier in woodland, occupied buildings and field defences, up to **Exceptional**. The terrain still contributes its own concealment. Firing suspends the tier bonus for three seconds after the last shot.

Portable AT launchers and infantry fusion guns reach 750 m. Ground machine guns reach 1,000–1,250 m. Tank main guns and dedicated heavy direct-fire guns reach 1,500–2,000 m. Vehicle and aircraft mounts can have different ranges for the same equipment.

Guided AA vehicles and AA helicopters have Good ground optics (1,650 m) and Exceptional air optics (2,000 m). Hold **C** to see both rings. Aircraft stealth reduces their optical spotting range. Fighters and radar keep their separate detection ranges.

**Hold C** over the field to survey visibility from the pointer. With no selection, the five rings show the 1,200–2,000 metre optics thresholds. Hold it over a roof with a ground observer to snap to the centre of the building. Look for **Garrison** in the **Ground line of sight** legend. Zoom out if the outer rings extend past the screen. With units selected, the first unit’s optics determine coloured ranges for each target stealth tier on open ground. Blue shows clear terrain and red shows obstruction. The overlay samples the host’s sight test along rays from the observer. Where terrain rises above an obstruction, a more distant slope can become visible again. For elevated observers the overlay masks sheltered ground beyond 100 m. Red ground can still have a visible aircraft above it. The preview never reveals a hidden enemy. Stealth and cover can still limit spotting.

## What runs where

- [**Rules**](rules/src/lib.rs) drive the 60 Hz clock, team visibility, movement, combat, unit ownership, transport, resupply, garrisons, defenses, captures, income, Lost Transmission and AI. Up to five commanders per team have independent cards, orders, stocks and budgets. A rematch swaps sides.
- **Game data** lives in [data/](data/). Each unit sets its trained turn rate in `speed.turnDegPerSec` and any turret traverse rate in `speed.turretDegPerSec`. Use the `tracked` tag for pivot steering or `wheeled` and `speed.minTurnRadiusM` for vehicles that steer along arcs. Starter decks in [starters.json](data/starters.json) refer to divisions and units by stable ID. After editing the JSON, run `python3 rules/src/catalog/export.py` from the root and commit [the generated catalogue](rules/src/catalog/catalog.json) with the source change. Keep the protocol version in sync when roster indices change. Building and playing use the embedded catalogue directly. The checked-in export contains 136 unit profiles, eight divisions and eight starters. The Armoury supports SS1 deck codes, transport and rank variants, local results, inspection, comparison and mirrored CPU trials.
- [**Client**](client/src/main.rs) renders a filtered player view. The same orders feed the local simulation or the host. Tactical replays sample visible models and public board state every second, on flag changes and on kills. The client also records filtered combat events and the final result. Leaving or starting a new round clears the replay.
- [**Network**](net/src/lib.rs) runs on a Tokio worker. Choose **Play** to configure the teams. **Switch team** appears on your own row. Hosts and guests can move themselves before deployment. Your deck follows you and everyone else stays in place. A full team cannot take another player. Fill both teams before deploying. The same roster and map remain in the lobby for both host and guests. The host can change maps and add CPUs until opening deployment. Each guest chooses a deck and deploys privately from the other team. The top-right corner shows the worst link’s latency and packet loss. Hover to see each guest’s statistics. Down measures traffic to the guest and Up measures traffic from the guest. Everyone locks in to start. A player's forfeit ends the match for the team.
- **Transport** uses one Iroh connection per guest. Reliable, length-prefixed QUIC streams carry orders and replaceable snapshots at up to 15 Hz. Frames are limited to 16 KiB for commands and 2 MiB for snapshots. The host authenticates seats and rejects stale rounds. Shell sightings give only the projectile type, position and direction. Impacts are reported separately at landing to players who can see them. Each commander receives the independent weapon clocks for their own units. For individual team changes in the shared lobby, the host validates each request against the connected player’s identity and available team space. Friendly snapshots include the carrier’s pickup order when infantry request boarding. Everyone in a room needs the same build. The map, invite and wire versions belong to this build. The game automatically uses a relay for discovery where possible. Iroh can upgrade the connection to a direct path. If a relay is unavailable during hosting, the lobby indicates local-only invites with private or loopback IPv4 addresses.
- **Recovery** binds a second in-memory token to the original guest identity. The room pauses on an interruption and waits up to 30 seconds. An intentional exit or expired seat closes the room. Unclaimed private invites expire after five minutes.

On Linux, decks and records live in `$XDG_DATA_HOME/stellar-siege/armoury.json` (default `~/.local/share`). Settings live in `$XDG_CONFIG_HOME/stellar-siege/settings.json` (default `~/.config`). Use SS1 codes to share decks.

### Unit models

The [model builders](client/src/field/models.rs) share geometry between the battlefield and Armoury. Keep moving parts separate for the field. The Armoury assembles them at rest. Local +X points forward and +Y points up.

The [shared material](client/src/field/finish.wesl) uses UV0 for weathering in part space, UV1 for the finish and local height, and vertex alpha for wear along edges. Register new glass, metal and livery colours in `finish_index` in [models.rs](client/src/field/models.rs). [Recess shading](client/src/field/occlusion.rs) is baked in the local coordinates of each rigid part at startup.

The [Muster scene](client/src/field/muster.rs) shares the preview meshes. The [draft layout](client/src/hud/armoury/muster.rs) supplies both parking positions and clickable bounds.

The [Armoury turntable](client/src/field/preview.rs) uses four rectangular lights and AgX. Each distinct display pose has a [shadow volume](client/src/field/preview/volume.rs) shared by both liveries. The floor and the model receive the same mesh tag with the studio scale and turn angle. Keep the atlas layout and tag decoding in `finish.wesl` in sync with the Rust builders. Check a full turn with `ISLE_SCENE=turntable` in a playtest build after changing a silhouette.

On the battlefield the model keeps the map sun and gets a broad fill light. At close zoom the [atmosphere pass](client/src/field/atmosphere.rs) draws contact shadows for the visible ground units on Medium and above. Wheel and track poses follow signed travel and steering. Keep the underlying tyres and track belts intact when adding tread detail. At longer distances the renderer hides those moving details before switching to tactical symbols.

The scout combines a [Blender shell](tools/scout.py) with lift fans and fittings built in Rust. The shell ships inside the client. Players and regular builds do not need Blender. After editing its profile, regenerate and include [scout.json](client/src/field/models/scout.json) with the change. The export was tested with Blender 5.3.1.

```sh
blender -b --factory-startup -noaudio --python-exit-code 1 -P tools/scout.py
cargo test --release --locked -p stellar-siege field::
```

## Verification

```sh
python3 rules/src/catalog/export.py --check
cargo fmt --all --check
cargo clippy --release --locked --workspace --all-features --all-targets -- -D warnings
cargo test --release --locked --workspace --all-targets --all-features
cargo test --release --locked --workspace --all-targets --all-features -- --include-ignored --skip internet_room
```

These checks use local UDP. The last command adds full matches. To test the public Iroh relay separately, run `cargo test --release --locked -p isle-net --test live internet_room -- --ignored`. For an isolated rules pass run `cargo test --release --locked -p isle-rules -- --include-ignored`.

To keep all ten seats active for 65 seconds on local UDP, run the following test. It checks two orders per seat each second, the private view of each side, fresh combat reports and a shared match result. The default run takes three seconds. The reported latency includes waiting for the last of ten clients in each batch.

```sh
ISLE_LAN_SECONDS=65 cargo test --locked --release -p isle-net --test live sustained_ten_seat -- --ignored --nocapture
```

### Simulation and balance

```sh
cargo build --locked --release -p isle-rules --example conquest
runner=target/release/examples/conquest
"$runner" --help
echo '{"action":"validate_maps"}' | "$runner"
echo '{"action":"run_match","map":0,"seed":45}' | "$runner"
echo '{"action":"tournament","map":0,"seeds":[45,1700,3200,5400,7400,9200],"workers":4}' | "$runner" > results.ndjson
echo '{"action":"tournament","map":0,"seeds":[113,829,2517,6743,10207,46631],"workers":4}' | "$runner" > fresh.ndjson
```

The map check requires a width of exactly 20 km, tries normal and fast routes from every gate to every flag and checks the 200 × 200 terrain cells for disconnected ground. It counts bridge decks as ground. It also checks the paved network for disconnected sections, blocked lanes and unexpected dead ends. Only entry gates, waterworks and planned street ends may terminate a road. The movement regressions drive individual units across the banks at simulation speed. Tournament results from the 10 km prototype do not describe the larger maps.

Maps are zero-indexed in the table order. Each six-seed tournament plays 336 ordered pairings. Exit code 1 indicates a failed 33% floor or a failed map check. Use the same request with a `resume` path to complete an interrupted tournament. The driver rejects results from older weapon or sight rules, older planners, different map scales or other movement speeds. A session accepts one JSON object per line. Pass `--record orders.ndjson` to record inputs to a new file, then replay with `"$runner" < orders.ndjson`. The headless command log and the in-game tactical replay serve different purposes.

The headless match report includes each side’s `decisions.plan`. It records the last strategy and projected scores in map team order, objective changes, groups formed and redirected, reserve releases, returns for service and purchases made after saving. `batteryMoves` counts accepted relocation orders after firing and `smokeMissions` counts artillery screens ordered. Decision counts measure planner evaluations. A group can become ready more than once after regrouping. Old tournament files have a different revision and cannot be resumed with this planner.

### Desktop checks

Use `ISLE_SCENE=craters` with the playtest build and an empty `ISLE_SHOTS` folder for four comparisons. They show the same field before the salvo, at impact, one game minute later and in close-up.

Use `ISLE_SCENE=ordnance` and an empty `ISLE_SHOTS` folder for twelve close-up stills. Add `ISLE_MOVIE=1` for a 12-second sequence of six staged exchanges, with 360 frames at 30 fps and a stereo 48 kHz signed 16-bit little-endian mix in `impacts.s16`. The camera moves closer than the normal zoom limit and hides the HUD.

Use `ISLE_SCENE=freight-lines` with `ISLE_BOARD=0` through `4` and an empty `ISLE_SHOTS` directory to preview both teams’ furthest stations.

Use `ISLE_SCENE=freight` with the playtest build and an empty `ISLE_SHOTS` directory for a Cinder Airport rail order and a staged tank ambush. Add `ISLE_MOVIE=1` for the approach and derailment at 30 fps, frames 020 through 214. The simulation pauses on the first tick after the crash to show the survivors.

Use `ISLE_SCENE=artillery-ranges` to check the 500 m minimum and 5 km maximum on a selected mortar before aiming. Use `ISLE_SCENE=weapon-rings` with the playtest build and an empty `ISLE_SHOTS` directory for a split engagement, held hull gun, aircraft pass, five-weapon tank, eleven-tank formation and a Tremor Cannon firing at the ground and engaging infantry. Add `ISLE_MOVIE=1` for 705 frames at 30 fps. Practice targets have extra health and morale and no ammunition. The simulation drives weapon timing and targeting.

Use `ISLE_SCENE=pings` to check all four team markers on the battlefield and minimap during deployment.

Use `ISLE_SCENE=relay`, `relay-away` or `relay-close` to inspect the two-minute warning, the offscreen one-minute reminder or the open relay at close zoom. Use `ISLE_SCENE=relay-drop` with `ISLE_SHOTS` to record 300 frames of the descent and deployment at 30 fps. Only this staged scene moves the camera automatically. Use `ISLE_SCENE=zone-slide` to record a successful capture and the full 30-second pull from a fixed viewpoint at 15 fps.

Use `ISLE_SCENE=impacts` with the playtest build and an empty `ISLE_SHOTS` directory to capture ten combat examples. They use staged reports at a fixed time and cover misses, glances, penetrations, destruction, a hidden attacker, an airborne target, zoom levels, a commander warning and reduced flashes. Playtest builds are silent. Use a regular release build for live audio.

Use `ISLE_SCENE=visibility` to record a moving helicopter’s sight boundary, the ground after it leaves and a diagonal vehicle bearing at two zoom levels. Use `passing` for a scout overtaking a slower tank on a highway. Use `grove-edge` and `grove-road` to inspect woodland margins on Cinder Airport and Black Isle.

With the same build and a fresh `ISLE_SHOTS` directory, use `ISLE_SCENE=animation` to capture 120 frames at 30 fps. The staged inspection camera is closer than the normal zoom limit. Frame 53 contains the shot. Use `ISLE_SCENE=framepacing` for a busy 5v5 fight with two camera transitions. It writes real frame intervals, stage timings and percentiles to `framepacing.json` after warmup. `ISLE_PACING_SECONDS` sets the test duration from 1 to 300 seconds and defaults to 12. Add `ISLE_PACING_SECONDS=60 ISLE_SUSTAINED=1` to replace lost units every five seconds in this scene. Add `ISLE_FAST_PAN=1` to pan across the fight at 8× simulation speed. The report samples the visible unit count and latest combat event each game second. Normal matches never use these reinforcements.

For FPS comparisons, run the same scene and window size on both builds with `ISLE_NO_VSYNC=1`. The frame pacing scene defaults to High with shadows and VSync on. Set `ISLE_QUALITY` to `low`, `medium`, `high` or `ultra` and use `ISLE_NO_SHADOWS=1` to disable shadows independently. The report records all three graphics settings. These options only affect `framepacing` and leave saved preferences unchanged.

Use `ISLE_SCENE=clarity` for a blocked attack, suppression, routing, an under-fire alert, a camera jump, a commander alert, queued boarding, a staged reinforcement wait and refusal, a partial move over water, replay status badges, an AA lock and arrival times. Use `ISLE_SCENE=replay-motion` for 120 frames at 30 fps showing a close-up walk, pause and repeated seek.

Use `ISLE_SCENE=spectacle` for seven staged combat stills at two zoom levels. Add `ISLE_MOVIE=1` to write 180 frames at 30 fps and a six-second stereo mix of effects and the fifth track in `spectacle.s16` at 48 kHz. Device output stays disabled.

Use `ISLE_SCENE=muster-arrivals` with an empty `ISLE_SHOTS` directory to capture a mechanized squad, tank and helicopter joining a draft. Once all three have parked and the squad has dismounted, the final two images show the most helicopters and the most cards the 101st Airborne can bring. Add `ISLE_MOVIE=1` to record every arrival frame at 24 fps.

Use `ISLE_SCENE=muster-departures` to watch a tank and two squads arrive and leave again by road and helicopter. Departures start half a second after everyone is in place. Capture ends half a second after the last vehicle leaves. Add `ISLE_MOVIE=1` to record every frame at 12 fps.

Use `ISLE_SCENE=muster` with the playtest build and an empty `ISLE_SHOTS` directory for both factions, an empty yard, the first addition, a close-up and the Armoury tools.

Use `ISLE_SCENE=inspection` or `weapons` to check transport and squad profiles. Use `aim`, `stealth` or `morale` to inspect hover details. Use `compare` for pinned stats, `behemoth` for five weapon mounts and `antiair` for split aim times. Use `turntable` for a full 22-second rotation at 24 fps (`turn-%03d.png`), and `swapped` to see the host switch teams with the other players in place. Use `ambush` and `approach` for opposite player views of two squads 72 m apart with two trees between them. Use `graze` and `flank` to move the field observer 2.5 m and 4 m sideways, respectively. Compare `canopy` and `treetops` for helicopter and infantry views of the forest, or `roofs` and `windows` for the same test at a garrison. Use `east` and `west` to reverse the view across the same roof, or `skimmer` to compare low hover with flight. Use `cover` for a concealed squad at a treeline, `garrison` for its view from a building, `roof` for the same building at street level and `sight` to compare optics without a selection. Each of these writes a `-base.png` capture before holding **C**. Use `opening` for the start banner and a four-second offline stereo mix in `opening.s16` (48 kHz signed 16-bit little-endian).

Use `ISLE_SCENE=aftermath` for a staged vehicle loss at the same inspection zoom. It writes 180 frames at 30 fps (`motion-%03d.png`, starting at zero) and a synchronised offline mix (`aftermath.s16`, 48 kHz stereo signed 16-bit little-endian). No audio device is opened. Use `interaction` for hover, press, cancellation and roster selection, `setup` for the objective preview, and `victory` for a staged winning result.

Use `ISLE_SCENE=manoeuvre` for a three-tank drill at normal gameplay zoom. The script draws a line, queues a turn for one tank and orders a group reverse. It records 624 frames at 30 fps (`line-%03d.png`) with the offline stereo mix in `line.s16`. Use `eligibility` to inspect disabled and mixed-selection commands, and `awareness` for crowded labels, flag ownership changes and simultaneous commander reports.

```sh
cargo build --locked --release --features playtest -p stellar-siege
export ISLE_SHOTS="$(mktemp -d)"
ISLE_SCENE=tour ./target/release/stellar-siege
ISLE_SCENE=host ./target/release/stellar-siege &
host_pid=$!
ISLE_SCENE=guest ./target/release/stellar-siege
wait "$host_pid"
```

The guest consumes a short-lived LAN ticket from the private directory. The host adds two CPU opponents. The guest switches to the host’s team and both deploy. Compare `guest-lobby.png`, `guest-switched.png` and `lobby-ready.png` for both perspectives. Compare `fog` and `unshaded` for the same CPU opening at 90 seconds with shading on and off. Use `formation` to check a curved right-drag preview before release. Use `isleridge`, `cinderhill`, `basinridge`, `icefalls` and `crownpeak` to compare high ground. Pair `intact` with `ruins`, `skyline` with `cityruins` or `farmstead` with `farmruins` to inspect a district at full and zero health. The damaged scenes set district health directly. Other capture scenes include `overview` (Bleak Sound), `sector`, `convoy`, `woods`, `district`, `street`, `town`, `links`, `grain`, `orchard`, `dairy`, `silos`, `hub`, `exchange`, `city`, `suburb`, `tower`, `mills`, `port`, `yard`, `rail`, `station`, `civic`, `market`, `works`, `crown`, `crossing`, `menu`, `teams`, `teamplay`, `lobby`, `editor`, `deployment-start`, `cards`, `deploy`, `battle`, `close`, `wave`, `diagnostics`, `settings`, `guide`, `result` and `replay`. Use `sight`, `optics`, `formation`, `streetroute` and `groveroute` for control and routing checks. Expanded settlement captures include `city`, `capital`, `fields`, `farmstead`, `grainmills` and `endline`. Landscape checks use `crosscountry`, `grainstop`, `throat`, `viaduct`, `westline`, `circuit`, `canal`, `ironrail`, `crownrail`, `foothills`, `regional`, `reservoir`, `spillway`, `ranger`, `park`, `reserve`, `nature`, `tundra` and `mapkey`. Set `ISLE_SIZE=1920x1080` alongside `ISLE_SCENE` to capture a specific window size. The default is 1440 × 810. Setting `ISLE_TALL=1` overrides that choice with 1265 × 1545. These scenes automate input and fast-forward CPU turns where needed. Rebuild without the playtest feature for distribution.

```sh
cargo build --locked --release
python3 package.py target/release/stellar-siege --target x86_64-unknown-linux-gnu
```

To cross-compile from Linux with MinGW-w64 on PATH, use the following commands. The metadata step caches the dependencies for the licence inventory.

```sh
rustup target add x86_64-pc-windows-gnu
cargo metadata --locked --format-version 1 --filter-platform x86_64-pc-windows-gnu > /dev/null
cargo build --release --locked --target x86_64-pc-windows-gnu -p stellar-siege
python3 package.py target/x86_64-pc-windows-gnu/release/stellar-siege.exe --target x86_64-pc-windows-gnu
```

The package script reads Cargo metadata offline, bundles the quick start and third-party notices, then prints the SHA-256 checksum.

### After publishing a stable release

Finish each stable release on the Linux release workstation by updating the game behind the desktop shortcut. GitHub publishes the download. The shortcut launches a separate installation that only checks for updates on request.

1. Verify the latest stable tag and the Linux archive’s SHA-256 against the published release. In `~/.local/share/applications/stellar-siege.desktop`, check that `TryExec` and both `Exec` entries use `~/.local/opt/stellar-siege/stellar-siege` with the home directory expanded. Only **Skirmish vs CPU** takes `--solo`. Keep `Path` set to the installation directory.
2. With the game closed, record checksums of the existing `armoury.json` and `settings.json` in the [player data directories](#what-runs-where). Use a separate test profile for launch checks.
3. Launch the installed copy and choose **Update → Install** for the published version, then **Restart & update**. If the updater is unavailable, close the game, keep the previous installation as a backup and install the full verified Linux package at the same path.
4. Compare the installed `stellar-siege`, `START-HERE.txt`, `LICENSE-DejaVu.txt` and `THIRD-PARTY.txt` byte for byte with the extracted release. Relaunch from the desktop shortcut, check the main menu version against the tag and try a changed feature. Confirm **Skirmish vs CPU** opens deployment. Recheck the player data checksums.
5. Record the previous and installed versions, shortcut checks and profile verification in the release review. If the desktop update is blocked, report it as pending alongside the published version.

### Local Windows test signing

With OpenSSL and `osslsigncode` on PATH, pass the directory containing the PEM certificate `signer.crt` and its private key `signer.key`. Keep this directory outside the checkout. The script signs a copy of the EXE, checks its signature against the certificate fingerprint and produces a separate `-self-signed.zip`. The archive includes the public certificate and its SHA-256 fingerprint.

```sh
identity="${XDG_DATA_HOME:-$HOME/.local/share}/stellar-siege/signing"
python3 package.py target/windows-cross/x86_64-pc-windows-gnu/release/stellar-siege.exe \
  --target x86_64-pc-windows-gnu --self-sign "$identity"
```

Use the path to the EXE from your build directory. The example uses `cargo build --target-dir target/windows-cross`. For a new test identity only, run the following once before packaging. The directory creation fails if an identity already exists. The key is unencrypted and relies on owner-only filesystem permissions.

```sh
(
  set -e
  umask 077
  identity="${XDG_DATA_HOME:-$HOME/.local/share}/stellar-siege/signing"
  mkdir -p "$(dirname "$identity")"
  mkdir "$identity"
  openssl req -new -x509 -newkey rsa:3072 -noenc -sha256 -days 365 \
    -subj '/CN=Stellar Siege Local Test' -addext 'basicConstraints=critical,CA:FALSE' \
    -addext 'keyUsage=critical,digitalSignature' -addext 'extendedKeyUsage=codeSigning' \
    -keyout "$identity/signer.key" -out "$identity/signer.crt"
)
```

Keep the private key on the signing machine. The packager also writes a detached SHA-256 signature (`.zip.sig`) and checksum (`.zip.sha256`) beside the ZIP. Send the checksum separately to testers. Windows may still warn about the publisher. Testers can compare the checksum with PowerShell's `Get-FileHash` before extraction and leave their trust settings unchanged. These local test builds have no trusted timestamp.

## Moving from the browser game

The Rust workspace is the maintained game. The [legacy TypeScript branch](https://github.com/duxbuse/waryes/tree/codex/legacy-typescript) preserves the browser client, shared simulation, server and setup instructions for reference.

Previously exported SS1 deck codes can be imported in the Armoury. Browser accounts, profiles, replays and rooms do not migrate. Everyone joining a match must run the same version. Hosts share private one-use invitations. There is no public room list in this release.

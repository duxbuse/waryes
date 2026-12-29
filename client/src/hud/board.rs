mod pings;
mod relay;
mod selection;
mod smoke;
pub(crate) use selection::area as selection_area;
pub(super) use smoke::area as smoke_area;
mod stats;
mod theatre;
mod weapons;

use super::*;
use crate::orders::{CATEGORIES, PAGE};
use crate::replay::SEEK_SECONDS;
use isle_rules::{Control, DIG_IN_TICKS, TRAIN_CAPACITY, Unit};
use logistics::{Indicator, StockBar};

// Cards and draft rows share compact names. Preserve the distinguishing
// variant at the end of a title, especially for transports and fighters.
fn card_title(kind: usize) -> &'static str {
    let u = &catalog().units[kind];
    match u.id.as_str() {
        "support_fob" => "Supply FOB",
        "support_heli_small" => "Supply Heli S",
        "support_heli" => "Supply Heli M",
        "support_heli_heavy" => "Supply Heli H",
        "support_truck_small" => "Supply Truck S",
        "support_truck" => "Supply Truck M",
        "support_truck_heavy" => "Supply Truck H",
        "sdf_bastion_commander" => "Bastion CMD",
        "sdf_bastion_mbt_hunter" => "Bastion Hunter",
        "sdf_bastion_mbt_rotary" => "Bastion Rotary",
        "sdf_centurion_apc" => "Centurion Mk.II",
        "sdf_cloudguard" => "Cloudguard AA",
        "sdf_command_lift" => "Petrel CMD Heli",
        "sdf_engineer_mech" => "Mech Engineer",
        "sdf_falcon_aa" => "Falcon AA Heli",
        "sdf_falcon_gunship_rotary" => "Falcon Rotary",
        "sdf_field_gun_heavy_lascannon" => "Heavy Lascannon",
        "sdf_light_howitzer" | "vanguard_light_howitzer" => u.name.trim_end_matches(" Howitzer"),
        "vanguard_thunderhead" => u.name.trim_end_matches(" mm"),
        "sdf_hwt_heavy_bolter_mech" => "Mech HWT Bolter",
        "sdf_manpads_sf" | "vanguard_manpads_sf" => "SF MANPADS",
        "sdf_nova_aa_ace" => "Nova AA Ace",
        "sdf_nova_fighter_bomber" => "Nova Bomber",
        "sdf_nova_fighter_interceptor" => "Nova Interceptor",
        "sdf_nova_fighter_strike" => "Nova Strike",
        "sdf_orbital_lance_strike" => "Orbital Lance",
        "sdf_skyfortress_bomber" => "Skyfortress Bomb",
        "sdf_skyfortress_destroyer" => "Skyfortress Dest.",
        "sdf_skysweeper" => "Skysweeper AA",
        "sdf_stormtrooper_airborne" => "Air Stormtrooper",
        "sdf_stormtrooper_mech" => "Mech Stormtrooper",
        "sdf_trooper_mech" => "Mech Trooper",
        "sdf_vortex_missile" => "Vortex Missile",
        "sdf_wheeled_apc_mk3" => "Wheeled APC III",
        "vanguard_command_lift" => "Shrike CMD Heli",
        "vanguard_command_squad" => "Vanguard CMD",
        "vanguard_heavy_support_auto" => "Hvy Support Auto",
        "vanguard_heavy_support_auto_mech" => "Mech Supp. Auto",
        "vanguard_heavy_support_laser" => "Hvy Support Laser",
        "vanguard_heavy_support_laser_mech" => "Mech Supp. Laser",
        "vanguard_hunter_command" => "Hunter CMD",
        "vanguard_infantry_fusion_mech" => "Mech Inf. Fusion",
        "vanguard_infantry_ion_mech" => "Mech Inf. Ion",
        "vanguard_infantry_mech" => "Mech Infantry",
        "vanguard_iron_walker_assault" => "Walker Assault",
        "vanguard_iron_walker_fusion" => "Walker Fusion",
        "vanguard_jetpack_assault" => "Jetpack Assault",
        "vanguard_spur" => "Spur Bike",
        "vanguard_plasma_mortar" => "Plasma Mortar",
        "vanguard_raven_aa" => "Raven AA Heli",
        "vanguard_skyguard" => "Skyguard AA",
        "vanguard_swift_skimmer_auto" => "Swift Auto",
        "vanguard_swift_skimmer_fusion" => "Swift Fusion",
        "vanguard_swift_skimmer_missile" => "Swift Heat AA",
        "vanguard_talon_aa_ace" => "Talon AA Ace",
        "vanguard_tempest" => "Tempest AA",
        "vanguard_titan_dropship" => "Titan Gunship",
        _ => &u.name,
    }
}

pub(crate) fn mini(g: &Game) -> Rect {
    Rect::new(
        g.size.x - 224.,
        g.size.y - 224.,
        g.size.x - 16.,
        g.size.y - 16.,
    )
}
pub(crate) fn has_roster(g: &Game) -> bool {
    g.docked() || g.roster_open && !g.airwing
}

fn show_stakes(g: &Game) -> bool {
    let s = g.state();
    s.phase == Phase::Playing
        && (s.tick + 3 * 60 * HZ >= s.regulation()
            || s.scores.iter().any(|&score| score * 10 >= s.goal() * 9))
}

fn stakes(g: &Game) -> Option<String> {
    if !show_stakes(g) {
        return None;
    }
    let s = g.state();
    let us = g.team();
    let gap = s.scores[us] as i32 - s.scores[1 - us] as i32;
    let lead = match gap.cmp(&0) {
        std::cmp::Ordering::Equal => "Tied".into(),
        std::cmp::Ordering::Greater => format!("Ahead {gap}"),
        std::cmp::Ordering::Less => format!("Behind {}", -gap),
    };
    let rate = s.score_rates();
    Some(format!(
        "{lead} · +{} vs +{} / {}s",
        rate[us],
        rate[1 - us],
        tick_seconds(isle_rules::SCORE_TICKS)
    ))
}

#[test]
fn late_stakes_use_our_seat_and_exclude_contested_and_changing_flags() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    let mut next = g.view.state.clone();
    next.tick = next.regulation() - 60 * HZ;
    next.zones[0].owner = Some(0);
    next.zones[1].owner = Some(1);
    next.zones[1].contested = true;
    next.zones[2].owner = Some(1);
    next.zones[2].capturing = Some(0);
    next.scores = [900, 915];
    g.view.state = next;
    assert_eq!(stakes(&g).as_deref(), Some("Behind 15 · +1 vs +0 / 4s"));
    g.room = Room::Guest;
    assert_eq!(stakes(&g).as_deref(), Some("Ahead 15 · +0 vs +1 / 4s"));
}

#[test]
fn income_banner_matches_the_next_payout_before_regulation() {
    let mut g = Game::default();
    g.view.state.phase = Phase::Playing;
    let interval = isle_rules::INCOME_TICKS;
    let last = (g.state().regulation() - 1) / interval * interval;
    if last == 0 {
        assert_eq!(income(&g), "Final wave");
        return;
    }
    g.view.state.tick = last - 1;
    assert_eq!(income(&g), format!("+{} in 1s", isle_rules::INCOME));
    g.view.state.tick = last;
    assert_eq!(income(&g), "Final wave");
}

fn income(g: &Game) -> String {
    let s = g.state();
    if s.phase == Phase::Lobby {
        "DEPLOY".into()
    } else if let Some(payout) = s.next_income_tick() {
        let next = (payout - s.tick).div_ceil(HZ);
        format!("+{} in {next}s", isle_rules::INCOME)
    } else {
        "Final wave".into()
    }
}

fn has_toolbar(g: &Game) -> bool {
    !g.selected.is_empty() || g.placing()
}

fn idle_orders(g: &Game) -> bool {
    !has_toolbar(g) && g.inspected.is_none() && hovered_card(g).is_none()
}

impl Game {
    // A disabled badge must absorb the click. Otherwise the same click
    // could spend credits placing a road order behind it.
    pub(crate) fn station_blocker(&self, index: usize) -> Option<String> {
        let s = self.state();
        let team = self.team();
        let Some(line) = isle_rules::freight_line(s.map_id, team) else {
            return Some("Rail unavailable".into());
        };
        let connected = s.connected_stops(team);
        if index >= connected {
            return Some(line.stops.get(connected).map_or_else(
                || "Rail unavailable".into(),
                |stop| format!("Secure {}", s.map().zones[stop.flag].name),
            ));
        }
        if let Some(train) = s.train_for(team) {
            if let Some(ready) = train.ready() {
                return Some(if s.tick < ready {
                    format!("Ready in {}", clock(ready - s.tick))
                } else {
                    "Train in transit".into()
                });
            }
            if !train.can_load() {
                return Some("Train full".into());
            }
            if let Some(i) = train.station
                && index != i
            {
                return Some(format!("Board at {}", line.stops[i].name));
            }
        }
        None
    }
}

fn station_clock(g: &Game) -> Option<String> {
    let s = g.state();
    let ready = s.train_for(g.team())?.ready()?;
    (s.tick < ready).then(|| clock(ready - s.tick))
}

fn rail_header(g: &Game) -> bool {
    g.rail_card()
        || g.entry.station().is_some() && has_roster(g)
        || g.state().train_for(g.team()).is_some_and(|t| {
            !t.cargo.is_empty()
                || t.derailed()
                    && g.feedback
                        .burns
                        .iter()
                        .any(|b| b.train_owner == Some(g.team()))
        })
}

// The deployment controls take 136 px. During battle, reserve only
// the rows actually in use above the selected unit's details.
fn unused_header(g: &Game) -> f32 {
    if g.state().phase == Phase::Lobby {
        return 0.;
    }
    let speed = if g.room == Room::Practice { 48. } else { 0. };
    let arrivals = if g.state().deliveries.is_empty() {
        0.
    } else {
        48.
    };
    136. - speed - arrivals - if rail_header(g) { 48. } else { 0. }
}

const HEADER_BOTTOM: f32 = 206.;

fn details_bottom(g: &Game) -> f32 {
    if !idle_orders(g) {
        427.
    } else if g.docked() {
        338. // Place information
    } else {
        HEADER_BOTTOM
    }
}

fn hint_top(g: &Game) -> f32 {
    details_bottom(g) + details_shift(g).y + 5.
}

fn network_hover(g: &Game) -> bool {
    !g.view.receipts.peers.is_empty()
        && g.cursor
            .is_some_and(|p| Rect::new(g.size.x - 228., 0., g.size.x - 12., 42.).contains(p))
}

fn toolbar_area(g: &Game) -> Rect {
    let (mid, width) = if g.docked() {
        (406., 788.)
    } else {
        (g.size.x * 0.5, (g.size.x - 480.).min(902.))
    };
    Rect::new(
        mid - width * 0.5,
        g.size.y - 72.,
        mid + width * 0.5,
        g.size.y - 8.,
    )
}

// All inspector items and their hover targets share this translation.
fn details_shift(g: &Game) -> Vec2 {
    let shift = if g.docked() {
        vec2(-240., g.size.y - 442.)
    } else {
        vec2(0., -18.)
    };
    shift - Vec2::Y * unused_header(g)
}

fn tactical_panels(g: &Game) -> [Rect; 5] {
    let mut panels = [Rect::EMPTY; 5];
    panels[4] = weapons::area(g);
    if g.docked() {
        return panels;
    }
    let [w, h] = g.size.to_array();
    let replay = g.history.cursor.is_some();

    if !replay {
        if has_roster(g) {
            panels[0] = roster_area(g).inflate(4.);
        }
        // Hover text disappears when the pointer leaves its button.
        let bottom = hint_top(g) + if show_stakes(g) { 28. } else { 0. };
        panels[1] = Rect::new(w - 232., 48., w - 4., bottom);
    }
    panels[2] = Rect::new(w - 232., h - 270., w - 4., h - 6.);
    if replay {
        panels[3] = Rect::new(w * 0.5 - 352., h - 108., w * 0.5 + 352., h - 10.);
    } else if has_toolbar(g) && !g.airwing {
        panels[3] = toolbar_area(g).inflate(4.);
    }
    panels
}

pub(crate) fn panel_at(g: &Game, p: Vec2) -> bool {
    !g.map_viewport().contains(p)
        || g.airwing && airwing::area().contains(p)
        || tactical_panels(g).iter().any(|r| r.contains(p))
        || smoke_area(g).contains(p)
        || !g.docked() && selection::area(g).contains(p)
}

/// While issuing orders, only the markers and commander alert accept
/// battlefield clicks. Skip building the panels and minimap a second time.
pub(crate) fn target_at(g: &Game, p: Vec2) -> Option<Target> {
    let battlefield = !panel_at(g, p) && g.can_order();
    let items = if battlefield {
        let mut field = Layout::default();
        field.markers(g);
        field.combat_alert(g);
        field.0
    } else {
        layout(g)
    };
    interaction::pick(&items, p, battlefield)
}

pub(crate) fn hit(g: &Game, p: Vec2) -> Option<Action> {
    target_at(g, p).map(|t| t.action)
}

// The button lives entirely in the top bar. Only an open drawer reserves terrain.
fn roster_button() -> Rect {
    Rect::new(10., 5., 122., 36.)
}
pub(crate) fn over_roster(g: &Game, p: Vec2) -> bool {
    (!g.docked() && roster_button().contains(p)) || roster_area(g).contains(p)
}

const CARD_TOP: f32 = 65.;
const CARD_HEIGHT: f32 = 36.;
pub(crate) fn roster_area(g: &Game) -> Rect {
    if g.docked() {
        Rect::new(12., g.size.y - 372., 800., g.size.y - 104.)
    } else if has_roster(g) {
        let count = g.card_indices().skip(g.page * PAGE).take(PAGE).count();
        let rows = count.div_ceil(2).max(1);
        let h = CARD_TOP + rows as f32 * CARD_HEIGHT + 8.;
        Rect::new(8., 48., 444., 48. + h)
    } else {
        roster_button()
    }
}

fn roster_slot(dock: bool, y: f32, row: usize) -> Rect {
    let (x, top, width, height) = if dock {
        (
            255. + (row / 4) as f32 * 271.,
            y + 52. + (row % 4) as f32 * 53.,
            264.,
            47.,
        )
    } else {
        (
            16. + (row % 2) as f32 * 214.,
            y + CARD_TOP + (row / 2) as f32 * CARD_HEIGHT,
            206.,
            CARD_HEIGHT,
        )
    };
    Rect::new(x, top, x + width, top + height)
}

fn hovered_card(g: &Game) -> Option<usize> {
    let cursor = g.cursor?;
    if g.airwing {
        return None;
    }
    if !has_roster(g) || !g.can_order() || g.drag.is_some() || g.order_in_progress() {
        return None;
    }
    let area = roster_area(g);
    if !area.contains(cursor) {
        return None;
    }
    // Match the last drawn button on a shared edge, including exhausted cards.
    g.card_indices()
        .skip(g.page * PAGE)
        .take(PAGE)
        .enumerate()
        .filter_map(|(row, index)| {
            roster_slot(g.docked(), area.min.y, row)
                .contains(cursor)
                .then_some(index)
        })
        .last()
}

struct PlaceInfo {
    title: &'static str,
    kind: &'static str,
    detail: String,
    note: String,
}

fn wreck_status(wreck: &isle_rules::Wreck) -> String {
    format!(
        "{:.0}/{:.0} HP · vehicles detour",
        wreck.hp.ceil(),
        isle_rules::Wreck::MAX_HP
    )
}

fn inspect_ground(g: &Game, p: Vec2, radar: bool) -> Option<PlaceInfo> {
    let map = g.map();
    let scale = map.size / 100.;
    let rail = map.railway();
    // Three minimap pixels are enough to find a small village or a dam.
    let radius = if radar {
        map.size * 3. / mini(g).width()
    } else {
        0.
    };
    if !radar
        && let Some(id) = g
            .building_target(p.into())
            .or_else(|| map.structure_at(p.into()))
        && let Some((_, _, town)) = map.roof(id)
        && let Some(site) = g.state().building(id)
        && (site.hp < site.max_hp || map.facility_name(id).is_some())
    {
        let intact = site.hp > 0.;
        return Some(PlaceInfo {
            title: map.facility_name(id).unwrap_or(map.buildings[town].name),
            kind: if intact { "Garrison" } else { "Ruins" },
            detail: format!(
                "{:.0}/{:.0} HP · {}/{} tiers",
                site.hp.ceil(),
                site.max_hp,
                site.tiers_left(),
                site.tier_count()
            ),
            note: if site.needs_breach() {
                "Heavy hit required".into()
            } else if intact {
                format!("Space for {} squads", site.capacity)
            } else {
                "Cannot occupy".into()
            },
        });
    }
    if !radar && let Some(wreck) = g.state().sheltering_wreck(p.into()) {
        return Some(PlaceInfo {
            title: "Vehicle wreck",
            kind: "Infantry cover",
            detail: wreck_status(wreck),
            note: "Clear with heavy fire".into(),
        });
    }
    if !radar && let Some((id, homes, fields)) = crate::terrain::farm_at(g.map_id(), p) {
        let site = &map.buildings[id];
        return Some(PlaceInfo {
            title: site.name,
            kind: match site.settlement {
                maps::Settlement::Dairy => "Dairy farm",
                maps::Settlement::Grain => "Grain farm",
                maps::Settlement::Orchard => "Orchard",
                _ => unreachable!(),
            },
            detail: format!(
                "{homes} home{}  ·  {fields} fields",
                if homes == 1 { "" } else { "s" }
            ),
            note: format!("Water  ·  {}", map.supply(id).name),
        });
    }
    let site = if radar {
        map.buildings
            .iter()
            .enumerate()
            .filter_map(|(i, b)| {
                let d = (Vec2::from(b.pos) - p).abs();
                (d.max_element() <= radius).then_some((i, d.length_squared()))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    } else {
        g.state()
            .building_at(p.into())
            .filter(|&i| i < map.buildings.len())
            .or_else(|| {
                map.structure_at(p.into())
                    .and_then(|id| map.roof(id).map(|(_, _, town)| town))
                    .or_else(|| {
                        map.buildings.iter().position(|b| {
                            (p - Vec2::from(b.pos))
                                .abs()
                                .cmple(Vec2::from(b.size) * 0.5)
                                .all()
                        })
                    })
            })
    };
    if let Some(i) = site {
        let b = &map.buildings[i];
        let supply = map.supply(i);
        if b.settlement.is_farm() {
            let (village, farms, fields) = crate::terrain::farm_counts(g.map_id(), i);
            return Some(PlaceInfo {
                title: b.name,
                kind: b.settlement.label(),
                detail: format!("{village} village homes · {farms} farmhouses"),
                note: format!("{fields} fields · Water · {}", supply.name),
            });
        }
        let detail = if let Some(line) = rail
            .routes
            .iter()
            .filter(|line| [line.from, line.to].contains(&i))
            .min_by(|a, z| {
                let distance = |line: &crate::terrain::Route| {
                    let end = if line.from == i {
                        line.path.first()
                    } else {
                        line.path.last()
                    };
                    end.unwrap().distance_squared(p)
                };
                distance(a).total_cmp(&distance(z))
            }) {
            let next = if i == line.from { line.to } else { line.from };
            format!("Rail  ·  {}", map.buildings[next].name)
        } else {
            let nearest = rail.stops.iter().min_by(|a, z| {
                a.at.distance_squared(b.pos.into())
                    .total_cmp(&z.at.distance_squared(b.pos.into()))
            })?;
            format!("Station  ·  {}", map.buildings[nearest.id].name)
        };
        return Some(PlaceInfo {
            title: b.name,
            kind: b.settlement.label(),
            detail,
            note: format!("Water  ·  {}", supply.name),
        });
    }
    let position = p.to_array();
    if let Some(park) = map.park_at(position) {
        return Some(PlaceInfo {
            title: park.name,
            kind: park.label(),
            detail: format!("{:.1} km² protected", park.area_km2(scale)),
            note: if park.is_national() {
                "Ranger station"
            } else if park.is_forest() {
                "Woodland trail"
            } else {
                "Nature trail"
            }
            .into(),
        });
    }
    if let Some(r) = map.reservoirs.iter().find(|r| {
        r.contains(position, scale) || p.distance(Vec2::from(r.dam(scale))) <= radius.max(140.)
    }) {
        let served: Vec<_> = map
            .buildings
            .iter()
            .enumerate()
            .filter(|(i, _)| std::ptr::eq(map.supply(*i), r))
            .map(|(_, site)| site)
            .collect();
        let main = served
            .iter()
            .max_by_key(|b| (b.settlement.is_city(), !b.settlement.is_farm()))?;
        return Some(PlaceInfo {
            title: r.name,
            kind: if r.metropolitan {
                "City reservoir"
            } else {
                "Town reservoir"
            },
            detail: format!("Supplies {}", main.name),
            note: if served.len() > 1 {
                format!("{} settlements served", served.len())
            } else {
                "Municipal supply".into()
            },
        });
    }
    let tolerance = if radar {
        radius * 0.62
    } else {
        (6. * g.metres_per_pixel()).clamp(22., 250.)
    };
    let close = |path: &[Vec2]| {
        path.array_windows::<2>().any(|&[a, b]| {
            let d = b - a;
            let nearest = a + d * ((p - a).dot(d) / d.length_squared()).clamp(0., 1.);
            nearest.distance_squared(p) <= tolerance * tolerance
        })
    };
    if let Some(route) = rail.routes.iter().find(|r| close(&r.path)).or_else(|| {
        let i = rail.stops.iter().find(|s| s.contains(p))?.id;
        rail.routes.iter().find(|r| r.from == i || r.to == i)
    }) {
        return Some(PlaceInfo {
            title: route.goods,
            kind: if !map.ground(position) {
                "Rail bridge only"
            } else {
                "Freight railway"
            },
            detail: map.buildings[route.from].name.into(),
            note: format!("↔  {}", map.buildings[route.to].name),
        });
    }
    if let Some(exit) = rail.extensions.iter().find(|e| close(&e.path)) {
        return Some(PlaceInfo {
            title: exit.line,
            kind: "Freight railway",
            detail: map.buildings[exit.from].name.into(),
            note: "↔  Beyond the map".into(),
        });
    }
    None
}

fn inspected_place(g: &Game) -> Option<PlaceInfo> {
    let field = g.field_rect();
    if let Some(pos) = g.cursor {
        let radar = mini(g);
        if radar.contains(pos) {
            return inspect_ground(
                g,
                (pos - radar.center()) * (g.map().size / radar.width()),
                true,
            );
        }
        if !panel_at(g, pos)
            && let Some(place) = inspect_ground(g, g.ground(pos).into(), false)
        {
            return Some(place);
        }
    }
    if field.width() * g.metres_per_pixel() <= g.map().size {
        return inspect_ground(g, g.ground(field.center()).into(), false);
    }
    None
}
fn tint(z: &Control) -> u32 {
    if z.contested {
        GOLD
    } else {
        z.owner.map_or(IVORY, |i| TEAM[i])
    }
}
pub(super) fn clock(t: u32) -> String {
    let n = t.div_ceil(HZ);
    format!("{:02}:{:02}", n / 60, n % 60)
}

fn suppressed(u: &Unit) -> bool {
    u.suppressed() && !catalog().units[u.kind].weapons.is_empty()
}

// The inspector reads the same filtered contacts and weapon thresholds as
// the simulation. An attack order can precede the first tick of acquisition.
fn fire_control(g: &Game, u: &Unit) -> Option<(icons::Icon, String)> {
    use icons::Icon;
    use isle_rules::{Emplacement, WeaponPhase};
    if g.state().phase != Phase::Playing || u.owner != g.team() || g.history.cursor.is_some() {
        return None;
    }
    let d = &catalog().units[u.kind];
    if matches!(u.orders.first(), Some(Command::Mount(_))) && u.elapsed > 0 && u.hitch_ticks() > 0 {
        let left = u.hitch_ticks().saturating_sub(u.elapsed);
        return Some((Icon::Turn, format!("Hitching · {} s", left.div_ceil(HZ))));
    }
    match u.battery.position {
        Emplacement::Packing(t) => {
            return Some((Icon::Turn, format!("Packing up · {} s", t.div_ceil(HZ))));
        }
        _ if u.is_battery() && u.weapon_phase(0) == WeaponPhase::Turning => {
            return Some((Icon::Turn, "Turning gun".into()));
        }
        _ if matches!(u.orders.first(), Some(Command::Face(_))) => {
            return Some((Icon::Turn, "Turning".into()));
        }
        Emplacement::SettingUp(t) if u.path.is_empty() => {
            return Some((Icon::Turn, format!("Setting up · {} s", t.div_ceil(HZ))));
        }
        _ => {}
    }
    if u.is_battery() && !u.return_fire && u.ammo.first().is_some_and(|&n| n > 0) {
        if matches!(u.orders.first(), Some(Command::AttackGround(_)))
            && u.path.is_empty()
            && u.battery.rounds > 0
        {
            let fired = u.battery.rounds;
            let total = if d.weapons[0].needs_supply(d) {
                u.volley_size().min(fired + u.ammo[0])
            } else {
                u.volley_size()
            };
            let label = if u.battery.automatic {
                "Counter-battery"
            } else {
                "Volley"
            };
            return Some((Icon::Weapon, format!("{label} · {fired}/{total} fired")));
        }
        if u.battery.counter_battery && u.orders.is_empty() {
            return Some((Icon::Weapon, "Watching for artillery".into()));
        }
    }
    let aa = d.air_defence.is_some();
    let ordered = match u.orders.first() {
        Some(Command::Attack(id)) => Some(*id),
        _ => None,
    };
    let contact = ordered.or(u.target).and_then(|id| g.unit(id));
    if u.plane() {
        let aim = match u.orders.first() {
            Some(Command::AttackGround(p) | Command::SmokeShell(p)) => Some(*p),
            Some(Command::AttackBuilding(b)) => g.state().building(*b).map(|site| site.pos),
            _ => contact.map(|target| target.pos),
        };
        if aim.is_some_and(|pos| !u.in_firing_arc(pos)) {
            return Some((Icon::Turn, "Lining up".into()));
        }
    }
    let tracking = u.weapons.iter().any(|lock| lock.aim > 0);
    if (!aa && contact.is_none() && !tracking) || !u.ammo.iter().any(|&n| n > 0) {
        return None;
    }
    for slot in 0..u.weapons.len() {
        if let WeaponPhase::Firing { left, total } = u.weapon_phase(slot) {
            return Some((Icon::Weapon, format!("Burst · {left}/{total} left")));
        }
    }
    if let Some(slot) = (0..u.weapons.len()).find(|&s| u.weapon_phase(s) == WeaponPhase::Turning) {
        let text = if d.weapons[slot].turret {
            "Turning turret"
        } else {
            "Facing target"
        };
        return Some((Icon::Turn, text.into()));
    }
    // A tank can engage aircraft with its secondary gun while the main gun
    // is empty or reloading. Show the next weapon that could actually fire.
    let ready = d
        .weapons
        .iter()
        .enumerate()
        .filter_map(|(slot, w)| {
            if u.ammo.get(slot).copied().unwrap_or(0) == 0 {
                return None;
            }
            let (required, elapsed) = if tracking {
                let lock = u.weapons.get(slot).filter(|lock| lock.aim > 0)?;
                (lock.required, lock.aim)
            } else if let Some(target) = contact {
                let required = w.lock_ticks(u, target)?;
                if !w.can_penetrate(u, target) {
                    return None;
                }
                (
                    required,
                    if u.target == Some(target.id) {
                        u.aim
                    } else {
                        0
                    },
                )
            } else {
                (0, 0)
            };
            let aim = required.saturating_sub(elapsed) as f32 / HZ as f32;
            let reload = u.timers.get(slot).copied().unwrap_or_default();
            Some((required, aim, reload, elapsed))
        })
        .min_by(|a, b| a.1.max(a.2).total_cmp(&b.1.max(b.2)));
    let Some((required, aim, reload, elapsed)) = ready else {
        if let Some(target) = contact
            && d.weapons
                .iter()
                .zip(&u.ammo)
                .any(|(w, &ammo)| ammo > 0 && w.lock_ticks(u, target).is_some())
        {
            return Some((Icon::Weapon, "Cannot penetrate".into()));
        }
        return ordered.map(|_| (Icon::Range, "Out of range".into()));
    };
    let tenths = |s: f32| (s * 10. - 0.0001).ceil().max(1.) / 10.;
    if reload > aim.max(0.000001) && reload < f32::MAX {
        return Some((Icon::Reload, format!("Reloading · {:.1}s", tenths(reload))));
    }
    if aim > 0. {
        let what = if aa { "Locking" } else { "Aiming" };
        return Some((
            Icon::AimTime,
            format!("{what} {}% · {:.1}s", elapsed * 100 / required, tenths(aim)),
        ));
    }
    if tracking || contact.is_some() {
        return Some((Icon::Weapon, if aa { "Locked" } else { "Engaging" }.into()));
    }
    if aa && !u.can_fly() && u.orders.is_empty() && !u.return_fire && u.building.is_none() {
        if g.feedback.lost_lock(u.id) {
            return Some((Icon::AimTime, "Lock lost".into()));
        }
        return Some((Icon::Weapon, "Ready".into()));
    }
    None
}

fn sight_area(g: &Game, preview: crate::sight::Preview) -> Rect {
    let mut origin = g.map_viewport().min + Vec2::splat(8.);
    let width = 208.;
    if g.diagnostics.is_some() {
        let timings = preferences::diagnostics_area(g);
        if origin.x + width > timings.min.x {
            origin.y = timings.max.y + 8.;
        }
    }
    if !g.docked() && has_roster(g) {
        origin.y = origin.y.max(roster_area(g).max.y + 8.);
    }
    let rows = preview.rings().count()
        + usize::from(preview.air_ring.is_some())
        + 2 * usize::from(preview.vantage.overhead_limit());
    let height = 124. + 21. * rows as f32;
    Rect::from_corners(origin, origin + vec2(width, height))
}

struct MarkerSpace {
    field: Rect,
    panels: [Rect; 5],
    occupied: Vec<Rect>,
    symbols: Vec<Rect>,
    overlays: usize,
}

impl MarkerSpace {
    fn new(g: &Game) -> Self {
        let occupied: Vec<_> = [
            Some(selection::area(g)).filter(|r| !r.is_empty()),
            Some(smoke_area(g)).filter(|r| !r.is_empty()),
            alert::area(g),
            notice_area(g),
            g.sight.map(|preview| sight_area(g, preview)),
            g.diagnostics
                .as_ref()
                .map(|_| preferences::diagnostics_area(g)),
        ]
        .into_iter()
        .flatten()
        .map(|r| r.inflate(2.))
        .collect();
        Self {
            field: g.map_viewport(),
            panels: tactical_panels(g),
            symbols: Vec::new(),
            overlays: occupied.len(),
            occupied,
        }
    }

    fn on_map(&self, p: Vec2, margin: f32) -> bool {
        self.field.inflate(-margin).contains(p)
            && !self.panels.iter().any(|r| r.inflate(margin).contains(p))
    }

    fn free(&self, r: Rect) -> bool {
        self.field.contains(r.min)
            && self.field.contains(r.max)
            && self.panels.iter().all(|&p| r.intersect(p).is_empty())
            && self
                .symbols
                .iter()
                .chain(&self.occupied)
                .all(|&b| r.intersect(b).is_empty())
    }

    fn zone(&mut self, flag: Vec2, width: f32, top: f32) -> Option<Rect> {
        // Keep a capture label above the flag when the end of the tag
        // brushes a passing unit. Only yield a row for a direct crossing.
        let size = vec2(width, 22.);
        // A column may block the top and just brush the edge of the
        // lower row. Slide along either edge before taking a distant row.
        for y in [top, flag.y + 18., top - 20., flag.y + 38.] {
            let preferred = Rect::from_center_size(vec2(flag.x, y + 11.), size);
            if self.free(preferred) {
                self.occupied.push(preferred);
                return Some(preferred);
            }
            let mut offsets = [0_f32; 2];
            for symbol in self.symbols.iter().chain(&self.occupied) {
                if preferred.intersect(*symbol).is_empty() {
                    continue;
                }
                offsets[0] = offsets[0].min(symbol.min.x - preferred.max.x);
                offsets[1] = offsets[1].max(symbol.max.x - preferred.min.x);
            }
            offsets.sort_by(|a, b| a.abs().total_cmp(&b.abs()));
            for dx in offsets {
                if dx.abs() > 0.46 * width || dx == 0. {
                    continue;
                }
                let nudge = dx + 0.125 * dx.signum();
                let shifted = Rect::from_center_size(preferred.center() + Vec2::X * nudge, size);
                if self.free(shifted) {
                    self.occupied.push(shifted);
                    return Some(shifted);
                }
            }
        }
        self.reserve(
            flag,
            size,
            [top, flag.y + 18., top - 24., flag.y + 42., flag.y + 66.],
            true,
        )
        .or_else(|| {
            // A station or column may block all the centred rows. Search
            // the edges of that stack before giving up the objective name.
            for dy in [0., -24., 24., -48., 48., -72., 72.] {
                for side in [-1., 1.] {
                    let dx = side * (width * 0.5 + 21.);
                    let r = Rect::from_center_size(flag + vec2(dx, dy), size);
                    if self.free(r) {
                        self.occupied.push(r);
                        return Some(r);
                    }
                }
            }
            // An entire column may have spread along both shoulders.
            // Clear the last rank while staying within one label width
            // of the ring. The leader joins its near edge to the dial.
            for dy in [-72., 72., -88., 88., -102., 102.] {
                for dx in [0., -24., 24., -48., 48.] {
                    let r = Rect::from_center_size(flag + vec2(dx, dy), size);
                    if self.free(r) {
                        self.occupied.push(r);
                        return Some(r);
                    }
                }
            }
            None
        })
    }

    fn reserve(
        &mut self,
        anchor: Vec2,
        size: Vec2,
        rows: impl IntoIterator<Item = f32>,
        priority: bool,
    ) -> Option<Rect> {
        let left = (anchor.x - size.x * 0.5).clamp(self.field.min.x, self.field.max.x - size.x);
        // A legend or stacked controls and receipts can cover every normal
        // row. Try the outer edges as well for nearby priority markers.
        let edges = self.occupied[..self.overlays]
            .iter()
            .filter(|panel| priority && panel.inflate(size.x * 0.5).contains(anchor))
            .flat_map(|panel| {
                let above = panel.min.y - size.y;
                let below = panel.max.y;
                [above, below, above - 28., below + 28., above - 56.]
            });
        let slot = rows.into_iter().chain(edges).find_map(|y| {
            // A marker beside a tall panel can slide sideways by at most
            // half its width. Never move it to the far end of that panel.
            let mut x = left;
            for panel in &self.panels {
                if panel.min.y >= y + size.y || panel.max.y <= y {
                    continue;
                }
                if anchor.x < panel.min.x {
                    x = x.min(panel.min.x - size.x - 1.);
                } else if anchor.x > panel.max.x {
                    x = x.max(panel.max.x + 1.);
                }
            }
            let r = Rect::new(x, y, x + size.x, y + size.y);
            self.free(r).then_some(r)
        })?;
        self.occupied.push(slot);
        Some(slot)
    }
}

const BADGE_INSET: f32 = 18.;

// A second, low-value team colour under the NATO linework keeps even
// the symbol-only contacts identifiable on a crowded theatre map.
fn symbol_backing(u: &Unit, team: usize, wide: bool) -> u32 {
    if !wide {
        INK
    } else if u.team == team && u.owner != team {
        0x083632
    } else {
        [0x092b44, 0x461d20][u.team]
    }
}

fn unit_tint(u: &Unit, team: usize) -> u32 {
    if u.owner != team && u.team == team {
        GREEN
    } else {
        TEAM[u.team]
    }
}

// Bucket projected positions so zoom, map rotation and flight altitude all
// affect spacing without scanning the entire formation for each counter.
#[derive(Default)]
struct CounterSpacing {
    cells: std::collections::HashMap<IVec2, Vec<Vec2>>,
}

impl CounterSpacing {
    fn cell(p: Vec2) -> IVec2 {
        (p / 24.).floor().as_ivec2()
    }

    fn add(&mut self, p: Vec2) {
        self.cells.entry(Self::cell(p)).or_default().push(p);
    }

    fn height(&self, p: Vec2) -> f32 {
        let at = Self::cell(p);
        let mut height = 16.;
        for dz in -1..=1 {
            for dx in -1..=1 {
                if let Some(group) = self.cells.get(&(at + ivec2(dx, dz))) {
                    for &q in group {
                        if p != q {
                            let gap = (p - q).abs();
                            height = f32::min(height, (gap.x / 1.4).max(gap.y) - 1.);
                        }
                    }
                }
            }
        }
        height.max(8.)
    }
}

#[test]
fn counters_shrink_only_where_projected_neighbours_are_close() {
    let mut spacing = CounterSpacing::default();
    for x in [22., 32., 80.] {
        spacing.add(vec2(x, 0.));
    }
    assert_eq!(spacing.height(vec2(22., 0.)), 8.);
    assert_eq!(spacing.height(vec2(80., 0.)), 16.);
}

impl Layout {
    fn tactical_symbol(&mut self, kind: usize, centre: Vec2, height: f32, tint: u32) -> &mut Item {
        let icon = icons::Icon::tactical(&catalog().units[kind]);
        let width = if icon == icons::Icon::NatoSupplyBase {
            height
        } else {
            height * 1.4
        };
        let item = self.text(
            [
                centre.x - width * 0.5,
                centre.y - height * 0.5,
                width,
                height,
            ],
            "",
            1.,
            tint,
            CLEAR,
        );
        item.icon = Some(icon);
        item
    }

    fn unit_title(
        &mut self,
        [x, y, width, height]: [f32; 4],
        kind: usize,
        name: impl Into<String>,
        size: f32,
        tint: u32,
    ) {
        self.tactical_symbol(kind, vec2(x + 11., y + height * 0.5), 16., tint);
        let name = name.into();
        let available = width - 24.;
        // Keep long variants on one line above the health and ammo row.
        let fit = available / (0.63 * name.chars().count() as f32);
        self.label(
            [x + 24., y, available, height],
            name,
            size.min(fit.max(10.)),
            tint,
        );
    }

    fn command_strip(&mut self, g: &Game) {
        let s = g.state();
        let w = g.size.x;
        let mid = w * 0.5;
        let t = g.team();
        self.block([0., 0., w, 42.], INK);
        self.block([0., 41., w, 1.], RULE);
        self.block([0., 0., 4., 42.], TEAM[t]);
        let live = !g.docked() && g.history.cursor.is_none();
        if live {
            let button = roster_button();
            let label = if g.roster_open {
                "Close cards   ×"
            } else if s.phase == Phase::Lobby {
                "Unit cards   ▾"
            } else {
                "Reinforce   ▾"
            };
            self.text(
                [button.min.x, button.min.y, button.width(), button.height()],
                label,
                13.,
                GOLD,
                if g.roster_open { SELECTED } else { RAISED },
            )
            .action = Some(Action::Roster);
            if g.roster_open {
                self.block([button.min.x, 39., button.width(), 2.], GOLD);
            }
            self.text(
                [124., 1., 86., 22.],
                format!("{} cr", s.credits[t]),
                15.,
                GOLD,
                CLEAR,
            );
            self.text([124., 21., 86., 17.], income(g), 11., MUTED, CLEAR);
            self.airwing_link(g, [212., 5., 92., 31.]);
        } else {
            self.label([16., 0., 117., 42.], g.map().name, 16., IVORY);
            self.label(
                [133., 0., 147., 42.],
                format!(
                    "{}  ·  {} KM  ·  R{:02}",
                    SIDE[t],
                    (g.map().size / 1000.) as u32,
                    s.round
                ),
                11.,
                TEAM[t],
            );
        }

        let distance = g.grid_metres();
        let width = distance / g.metres_per_pixel();
        let center = if live { 370. } else { 350. };
        let units = if distance >= 1000. {
            format!("{} km", distance / 1000.)
        } else {
            format!("{distance} m")
        };
        let elevation = g
            .cursor_terrain()
            .map(|p| g.map().height(p.into()).round() as u32);
        let height = elevation.map_or_else(|| "—".to_owned(), |h| format!("{h} m"));
        if mid - 210. - center >= 134. {
            self.text([center - 64., 3., 128., 20.], units, 11., IVORY, CLEAR);
            self.text([center + 63., 1., 70., 21.], height, 14., GOLD, CLEAR);
            self.text([center + 63., 21., 70., 17.], "Terrain", 11., MUTED, CLEAR);
        } else {
            self.text([center - 60., 3., 52., 20.], units, 11., IVORY, CLEAR);
            self.text([center - 8., 3., 68., 20.], height, 11., GOLD, CLEAR);
        }
        self.block([center - width * 0.5, 29., width, 1.], MUTED);
        for x in [center - width * 0.5, center, center + width * 0.5] {
            self.block([x - 0.5, 25., 1., 7.], MUTED);
        }

        for i in 0..2 {
            let x = mid + if i == 0 { -210. } else { 60. };
            let progress = (s.scores[i] as f32 / s.goal().max(1) as f32).clamp(0., 1.);
            self.block([x, 38., 150., 3.], RULE);
            if progress > 0. {
                self.block(
                    [
                        x + if i == 0 { 150. * (1. - progress) } else { 0. },
                        38.,
                        150. * progress,
                        3.,
                    ],
                    TEAM[i],
                );
            }
            self.text(
                [x + if i == 0 { 0. } else { 64. }, 0., 86., 37.],
                SIDE[i],
                12.,
                TEAM[i],
                CLEAR,
            );
            self.text(
                [x + if i == 0 { 86. } else { 0. }, 0., 64., 37.],
                s.scores[i].to_string(),
                19.,
                IVORY,
                CLEAR,
            );
        }
        self.text(
            [mid - 57., 0., 114., 25.],
            clock(s.duration().saturating_sub(s.tick)),
            19.,
            IVORY,
            CLEAR,
        );
        self.text(
            [mid - 57., 24., 114., 15.],
            format!("{} TO WIN", s.goal()),
            10.,
            GOLD,
            CLEAR,
        );

        // Keep the two buttons stationary even if a connection sample is
        // temporarily unavailable. The last 216 px align with the inspector.
        self.small([w - 416., 5., 82., 31.], "Inspect", Action::Inspect, false);
        self.small([w - 329., 5., 95., 31.], "Menu", Action::Menu, false);
        let x = w - 228.;
        let network = !g.view.receipts.peers.is_empty() && g.history.cursor.is_none();
        if live && !network_hover(g) {
            self.text(
                [x, 1., 216., 21.],
                format!(
                    "{}  ·  {} km  ·  R{:02}",
                    g.map().name,
                    (g.map().size / 1000.) as u32,
                    s.round
                ),
                12.,
                TEAM[t],
                CLEAR,
            );
        }
        if !network {
            let (status, tint) = link(g);
            let bounds = if live {
                [x, 21., 216., 17.]
            } else {
                [x, 2., 216., 37.]
            };
            self.text(bounds, status, if live { 11. } else { 12. }, tint, CLEAR);
        }
    }

    // The worst link fits on the existing status line. With one guest the
    // legend replaces the map label on hover and never covers the field.
    fn network_readout(&mut self, g: &Game) {
        let peers = &g.view.receipts.peers;
        if peers.is_empty() {
            return;
        }
        let x = g.size.x - 228.;
        let hover = network_hover(g);
        if hover || g.docked() {
            let title = format!("{} · Guest loss ↓ Down ↑ Up", g.view.status);
            self.text([x, 1., 216., 20.], title, 11., IVORY, CLEAR);
        }
        let loss = |n: u16| format!("{:.1}%", f32::from(n) * 0.1);
        for (i, &(seat, ms, down, up)) in peers.iter().enumerate() {
            if !hover && i > 0 {
                break;
            }
            let y = 21. + 20. * i as f32;
            if i > 0 {
                self.block([x, y, 216., 20.], if i % 2 == 0 { INK } else { RAISED });
            }
            let warning = down.max(up.unwrap_or_default()) > 20 || ms > 150;
            let tint = if warning {
                GOLD
            } else if hover {
                GREEN
            } else {
                MUTED
            };
            let ping = if ms == 0 {
                "<1 ms".to_owned()
            } else if ms > 9999 {
                "10+ s".to_owned()
            } else {
                format!("{ms} ms")
            };
            self.text([x, y, 33., 20.], format!("P{}", seat + 1), 12., tint, CLEAR);
            self.text([x + 33., y, 55., 20.], ping, 12., tint, CLEAR);
            self.text(
                [x + 88., y, 57., 20.],
                format!("↓{}", loss(down)),
                12.,
                tint,
                CLEAR,
            );
            self.text(
                [x + 145., y, 57., 20.],
                format!("↑{}", up.map_or_else(|| "—".into(), loss)),
                12.,
                tint,
                CLEAR,
            );
            if i == 0 {
                self.text(
                    [x + 202., y, 14., 20.],
                    if hover { "▴" } else { "▾" },
                    12.,
                    MUTED,
                    CLEAR,
                );
            }
        }
    }

    pub(super) fn board(&mut self, g: &Game) {
        let [w, h] = g.size.to_array();
        let s = g.state();
        let mut space = self.markers(g);
        self.field_pings(g, &mut space);
        if let Some(survey) = &g.contours {
            self.contour_labels(g, space, survey);
        }
        if let Some(preview) = g.sight {
            let legend = sight_area(g, preview);
            let [x, y] = legend.min.to_array();
            self.block([x, y, legend.width(), legend.height()], INK);
            self.block([x, y, 3., 48.], GOLD);
            self.label(
                [x + 12., y + 4., 162., 22.],
                "GROUND LINE OF SIGHT",
                13.,
                GOLD,
            );
            let origin = preview.vantage.label();
            let observer = match preview.optics {
                Some(i) => format!("{origin}   /   {} optics", catalog().optics_tiers[i].0),
                None => format!("{origin}   /   All optics"),
            };
            self.label([x + 12., y + 25., 190., 21.], observer, 13., IVORY);
            self.block([x + 10., y + 51., 188., 1.], RULE);
            self.label([x + 12., y + 55., 94., 20.], "●  Visible", 13., 0x7ec5ff);
            self.label([x + 108., y + 55., 94., 20.], "●  Blocked", 13., 0xff8179);
            let mut row = y + 76.;
            if preview.vantage == crate::sight::Vantage::Airborne {
                let percent = (maps::TREE_SIGHT_FACTOR * 100.).round();
                self.label(
                    [x + 12., row, 188., 20.],
                    match maps::AIR_TREE_LIMIT {
                        0 => "●  Trees block sight".into(),
                        1 => format!("●  One tree · {percent}% range"),
                        n => format!("●  Up to {n} trees · {percent}% range"),
                    },
                    13.,
                    crate::sight::PARTIAL_TINT,
                );
            } else {
                let limit = if g.map().cover(preview.origin) > maps::WOODLAND_THRESHOLD {
                    maps::WOODLAND_TREE_LIMIT
                } else {
                    maps::OPEN_TREE_LIMIT
                };
                let trees = match limit + 1 {
                    2 => "Second tree blocks sight".to_owned(),
                    3 => "Third tree blocks sight".to_owned(),
                    n => format!("Tree {n} blocks sight"),
                };
                self.label([x + 12., row, 188., 20.], trees, 13., IVORY);
            }
            row += 21.;
            if preview.vantage.overhead_limit() {
                let limit = format!("Woods & roofs · {} m", maps::OVERHEAD_COVER_RANGE);
                self.label([x + 12., row, 188., 20.], limit, 13., GOLD);
                self.label(
                    [x + 12., row + 21., 188., 20.],
                    "Looking up is unaffected",
                    13.,
                    IVORY,
                );
                row += 42.;
            }
            let heading = if preview.optics.is_some() {
                "TARGET STEALTH"
            } else {
                "OPTICS"
            };
            self.label([x + 12., row + 1., 125., 18.], heading, 11., MUTED);
            self.label([x + 140., row + 1., 64., 18.], "RANGE", 11., MUTED);
            row += 20.;
            for (name, radius, tint) in preview.rings() {
                self.block([x + 11., row + 8., 12., 3.], tint);
                self.label([x + 30., row, 86., 20.], name, 13., IVORY);
                self.label([x + 140., row, 65., 20.], format!("{radius} m"), 13., tint);
                row += 21.;
            }
            if let Some((label, radius)) = preview.air_ring {
                self.block([x + 11., row + 8., 12., 3.], 0xffcb60);
                self.label([x + 30., row, 86., 20.], label, 13., IVORY);
                self.label(
                    [x + 140., row, 65., 20.],
                    format!("{radius} m"),
                    13.,
                    0xffcb60,
                );
            }
        }
        self.command_strip(g);
        if g.docked() {
            let y = g.field_rect().max.y;
            self.block([0., y, w, h - y], 0x0a1118);
            self.block([12., y, w - 24., 1.], RAISED);
            if g.history.cursor.is_none() {
                self.terrain_readout(g);
            }
        }
        self.minimap(g);
        if g.history.cursor.is_some() {
            let bar = crate::replay::track(g.size);
            let fraction = g.history.fraction(s.tick);
            let fill = bar.width() * fraction;
            self.block([bar.min.x - 15., h - 106., bar.width() + 30., 90.], INK);
            self.block([bar.min.x, h - 92., bar.width(), 5.], RAISED);
            self.block([bar.min.x, h - 92., fill, 5.], GOLD);
            for (events, y, tint) in [
                (&g.history.flags, h - 100., GREEN),
                (&g.history.fights, h - 94., GOLD),
                (&g.history.kills, h - 88., 0xff8179),
            ] {
                let mut previous = f32::NEG_INFINITY;
                for event in events {
                    let x = bar.min.x + bar.width() * g.history.fraction(event.tick);
                    if x - previous > 4. && x <= bar.max.x {
                        self.block([x - 1., y, 2., 6.], tint);
                        previous = x;
                    }
                }
            }
            self.block([bar.min.x + fill - 4., h - 96., 8., 13.], IVORY);
            self.text(
                [bar.min.x, bar.min.y, bar.width(), bar.height()],
                "",
                1.,
                CLEAR,
                CLEAR,
            )
            .action = Some(Action::Scrub);
            let display = |ticks: u32| clock(ticks / HZ * HZ);
            let heading = if let Some(p) = g.cursor.filter(|p| bar.contains(*p)) {
                format!("SEEK   {}", display(g.history.scrub_offset(bar, p.x)))
            } else {
                "TACTICAL REPLAY".into()
            };
            self.label([bar.min.x, h - 76., 126., 21.], heading, 12., GOLD);
            self.label(
                [bar.min.x, h - 55., 126., 30.],
                format!(
                    "{}  /  {}",
                    display(g.history.elapsed_ticks()),
                    display(g.history.duration_ticks())
                ),
                15.,
                IVORY,
            );
            self.small(
                [bar.min.x + 130., h - 70., 42., 43.],
                format!("{}×", g.speed),
                Action::Speed,
                false,
            );
            let play = if !g.paused {
                "Pause"
            } else if g.history.at_end() {
                "Restart"
            } else {
                "Play"
            };
            let mut x = bar.min.x + 177.;
            for (text, act, width) in [
                (
                    format!("−{SEEK_SECONDS}s").as_str(),
                    Action::Seek(-SEEK_SECONDS),
                    48.,
                ),
                (play, Action::Pause, 64.),
                (
                    format!("+{SEEK_SECONDS}s").as_str(),
                    Action::Seek(SEEK_SECONDS),
                    48.,
                ),
                ("Next fight", Action::NextFight, 82.),
                ("Next kill", Action::NextKill, 72.),
                ("Next flag", Action::NextFlag, 76.),
                ("Result", Action::EndReplay, 66.),
            ] {
                let rect = [x, h - 70., width, 43.];
                let tint = match act {
                    Action::NextFight => Some(GOLD),
                    Action::NextKill => Some(0xff8179),
                    Action::NextFlag => Some(GREEN),
                    _ => None,
                };
                if let Some(ink) = tint {
                    if g.history.next_event(act).is_none() {
                        self.disabled(rect, text);
                    } else {
                        self.text(rect, text, 13., ink, RAISED).action = Some(act);
                    }
                } else {
                    self.small(rect, text, act, act == Action::Pause);
                }
                x += width + 5.;
            }
            return;
        }
        self.roster(g);
        let start = self.0.len();
        self.details(g);
        let shift = details_shift(g);
        for item in &mut self.0[start..] {
            item.rect.min += shift;
            item.rect.max += shift;
        }
        self.selection_cards(g);
        if !g.airwing {
            self.toolbar(g);
        }
        self.combat_alert(g);
        self.network_readout(g);
        if !g.can_order() {
            for i in &mut self.0 {
                if !matches!(
                    i.action,
                    Some(Action::Menu | Action::ResetView | Action::Inspect | Action::Zoom(_))
                ) {
                    i.action = None;
                }
            }
        }
    }
    fn station_marker(
        &mut self,
        g: &Game,
        i: usize,
        stop: &isle_rules::RailStop,
        slot: Rect,
        timer: Option<&str>,
    ) {
        let s = g.state();
        let blocked = g.station_blocker(i);
        let selected = g.entry.station() == Some(i) && blocked.is_none();
        let accent = if blocked.is_some() {
            MUTED
        } else if selected {
            GOLD
        } else {
            GREEN
        };
        let [x, y] = slot.min.to_array();
        let button = self.text(
            [x, y, slot.width(), slot.height()],
            "",
            1.,
            IVORY,
            if selected { SELECTED } else { INK },
        );
        button.action = Some(Action::Station(i));
        button.disabled = blocked.is_some();
        button.edge = if selected { GOLD } else { RULE };
        if slot.height() < 40. {
            // A small locomotive and the live turnaround clock. Opening the
            // reinforcement drawer restores names and the full blocker text.
            self.block([x + 5., y + 4., 13., 12.], accent);
            self.block([x + 7., y + 6., 9., 4.], NAVY);
            for dx in [7., 13.] {
                self.block([x + dx, y + 12., 3., 2.], NAVY);
                self.block([x + dx, y + 16., 3., 2.], accent);
            }
            self.block([x + 4., y + 18., 15., 1.], accent);
            if let Some(timer) = timer {
                self.label([x + 22., y + 1., 39., 20.], timer, 11., IVORY);
            }
            return;
        }
        // Locomotive face with a windscreen, lights and rails.
        self.block([x + 9., y + 10., 16., 16.], accent);
        self.block([x + 11., y + 12., 12., 6.], NAVY);
        for offset in [0., 9.] {
            self.block([x + 11. + offset, y + 21., 3., 3.], NAVY);
            self.block([x + 11. + offset, y + 26., 3., 4.], accent);
        }
        self.block([x + 8., y + 29., 18., 1.], accent);
        let detail =
            if timer.is_none() && i < s.connected_stops(g.team()) && station_clock(g).is_some() {
                "Train on cooldown".into()
            } else if let Some(reason) = blocked {
                reason
            } else if let Some(t) = s.train_for(g.team()) {
                format!("{} / {TRAIN_CAPACITY} aboard", t.cargo.len())
            } else if selected && g.rail_card() {
                "Rail selected".into()
            } else if selected {
                "Selected".into()
            } else {
                "Ready".into()
            };
        self.label([x + 33., y + 2., 106., 19.], stop.name, 12., IVORY);
        self.label([x + 33., y + 20., 106., 17.], detail, 11., accent);
    }

    fn markers(&mut self, g: &Game) -> MarkerSpace {
        let s = g.state();
        let marker = if g.history.cursor.is_some() {
            Action::Focus
        } else {
            Action::Target
        };
        let mut space = MarkerSpace::new(g);
        // Look only at passengers in this seat's filtered view. Stable unit
        // IDs keep the same tags in front when a snapshot changes model order.
        let carriers = g.command_carriers();
        let towing: Vec<_> = s
            .units
            .iter()
            .filter(|u| u.hitched())
            .filter_map(|u| u.mounted)
            .collect();
        let team = g.team();
        let mut spacing = CounterSpacing::default();
        let mut badges = s
            .units
            .iter()
            .filter(|u| u.present())
            .filter_map(|u| {
                let pos = crate::field::miniature_position(g, u);
                let anchor = crate::field::unit_anchor(g, u, pos.into());
                // Let the nearest free row outside the weapons panel identify
                // a hostile contact, without shifting its actual map position.
                let behind_weapons = u.team != team && space.panels[4].contains(anchor);
                if !space.on_map(anchor, 0.) && !behind_weapons {
                    return None;
                }
                let selected = g.highlighted(u.id);
                let aboard = carriers.contains(&u.id);
                let command = aboard || catalog().units[u.kind].commander;
                let counter = crate::field::uses_counter(g, u);
                Some((u, anchor, selected, aboard, command, counter))
            })
            .collect::<Vec<_>>();
        let wide = g.zoom < 1.5;
        // A passing aircraft can move its own symbol, never the convoy.
        // Recompute this order identically for drawing, picking and replay.
        let flyover = |u: &Unit| !wide && u.airborne() && !g.highlighted(u.id);
        badges.sort_unstable_by_key(|&(u, _, selected, _, command, _)| {
            (
                flyover(u),
                !selected,
                u.team == team,
                !command,
                !u.routing,
                u.owner != team,
                u.id,
            )
        });
        // Group only quiet friendly units with a common role and owner.
        // Keep the lead symbol at its actual anchor and mark each other
        // position with a dot so individual units can still be picked.
        let mut counts = std::collections::HashMap::<u32, usize>::new();
        let mut groups = Vec::new();
        let mut shared_labels = std::collections::HashMap::<u32, usize>::new();
        let mut threats = Vec::new();
        let mut rear = std::collections::HashSet::new();
        for &(u, anchor, selected, _, command, counter) in &badges {
            if !counter {
                continue;
            }
            if wide
                && u.team == team
                && !selected
                && !command
                && !u.routing
                && !u.close.engaged
                && u.close.fuse == 0
                && u.close.planting == 0
                && u.close.flight_ticks == 0
                && !u.dug_in
                && !suppressed(u)
                && !matches!(u.orders.first(), Some(Command::DigIn))
                && Indicator::unit(u, s.tick).is_none()
            {
                let kind = &catalog().units[u.kind];
                // Quiet rear formations can share a slightly wider group.
                // Preserve the tighter grouping near visible opponents.
                let near_enemy = badges
                    .iter()
                    .any(|b| b.0.team != team && anchor.distance_squared(b.1) < 96. * 96.);
                if !near_enemy
                    && !u.airborne()
                    && badges
                        .iter()
                        .filter(|b| b.0.team == team && anchor.distance_squared(b.1) < 90. * 90.)
                        .nth(3)
                        .is_some()
                {
                    rear.insert(u.id);
                }
                // A pair of idle gun trains can share one counted tow
                // badge in the rear. Never fold a supply meter, separate
                // weapon, highlighted gun, damaged vehicle or combat tow.
                let tow = if towing.contains(&u.id) {
                    let gun = s
                        .units
                        .iter()
                        .find(|gun| gun.hitched() && gun.mounted == Some(u.id));
                    let Some(gun) = gun.filter(|gun| {
                        !near_enemy
                            && !g.highlighted(gun.id)
                            && !gun.routing
                            && !gun.close.engaged
                            && gun.hp >= catalog().units[gun.kind].hp
                            && u.hp >= kind.hp
                            && kind.supply_capacity == 0
                    }) else {
                        spacing.add(anchor);
                        continue;
                    };
                    Some((u.kind, gun.kind))
                } else {
                    None
                };
                let role = (
                    u.owner,
                    kind.category.as_str(),
                    icons::Icon::tactical(kind),
                    tow,
                );
                let support =
                    tow.is_some() || matches!(kind.category.as_str(), "LOG" | "ART" | "AA");
                let radius = if near_enemy {
                    if support { 46. } else { 34. }
                } else if rear.contains(&u.id) {
                    if support { 66. } else { 54. }
                } else if support {
                    58.
                } else {
                    45.
                };
                if let Some(&(_, _, id)) = groups.iter().find(|&&(key, p, _)| {
                    key == role && anchor.distance_squared(p) <= radius * radius
                }) {
                    *counts.entry(id).or_insert(1) += 1;
                    counts.insert(u.id, 0);
                    continue;
                }
                groups.push((role, anchor, u.id));
            }
            // Hostile units retain individual symbols and targets. Only
            // the text is shared by overlapping contacts of one type.
            if wide
                && u.team != team
                && !selected
                && !command
                && !u.routing
                && !u.close.engaged
                && u.close.fuse == 0
                && u.close.planting == 0
                && u.close.flight_ticks == 0
                && !u.dug_in
                && !towing.contains(&u.id)
            {
                if let Some(&(_, _, id)) = threats.iter().find(|&&(kind, p, _)| {
                    kind == u.kind && anchor.distance_squared(p) <= 18. * 18.
                }) {
                    *shared_labels.entry(id).or_insert(1) += 1;
                    shared_labels.insert(u.id, 0);
                } else {
                    threats.push((u.kind, anchor, u.id));
                }
            }
            if !flyover(u) {
                spacing.add(anchor);
            }
        }
        let height = |id, anchor, priority| {
            if priority {
                16.
            } else if rear.contains(&id) {
                12.
            } else {
                spacing.height(anchor).max(12.)
            }
        };
        // Counters can overlap even at sector zoom when an aircraft
        // crosses a convoy. Keep all individual icons and map picks at
        // these scales. Only the full-map view groups quiet units.
        // Command vehicles travelling abreast own the two outer flanks.
        // The inner gap can then open without either name changing rows.
        let mut flanks = std::collections::HashMap::new();
        if !wide {
            for &(u, p, _, _, command, counter) in &badges {
                if !counter || !command || flyover(u) {
                    continue;
                }
                let other = badges
                    .iter()
                    .filter(|b| {
                        b.4 && b.5
                            && b.0.team == u.team
                            && u.id != b.0.id
                            && !flyover(b.0)
                            && p.distance_squared(b.1) < 90. * 90.
                    })
                    .min_by(|a, b| p.distance_squared(a.1).total_cmp(&p.distance_squared(b.1)));
                if let Some(other) = other {
                    let left = (p.x, u.id) < (other.1.x, other.0.id);
                    flanks.insert(u.id, if left { -1. } else { 1. });
                }
            }
        }
        let mut theatre =
            theatre::Theatre::new(badges.iter().map(|b| (b.1, flyover(b.0))).collect());
        let roads = wide.then(|| theatre::Corridors::project(g));
        let mut reserve_flags = wide;
        for &(u, anchor, selected, _, _, counter) in &badges {
            if counter && !flyover(u) && counts.get(&u.id) != Some(&0) {
                // Selected counters go first and retain their exact positions.
                if reserve_flags && !selected {
                    theatre.flags(g, &mut space);
                    for &(unit, site, ..) in &badges {
                        if unit.building.is_some() {
                            theatre.garrison(site);
                        }
                    }
                    reserve_flags = false;
                }
                let size = height(u.id, anchor, selected || u.team != team);
                if let Some(roads) = &roads
                    && !selected
                    && !u.airborne()
                    && theatre.crowded(anchor)
                    && theatre.roadside(&space, roads, u.id, anchor, size)
                {
                    continue;
                }
                let layer = if let Some(roads) = &roads {
                    theatre::Layer::Map(roads)
                } else if let Some(&side) = flanks.get(&u.id) {
                    theatre::Layer::Flank(side)
                } else {
                    theatre::Layer::Ground
                };
                theatre.place(&space, u.id, anchor, size, layer);
            }
        }
        // Draw leaders below every icon. Only a displaced symbol needs
        // its own pick target. Other icons use normal ground picking.
        let mut symbols = Layout::default();
        let mut underlay = Layout::default();
        let leader_start = self.0.len();
        let mut hover = None;
        for &(u, anchor, selected, _, _, counter) in badges.iter().rev() {
            if !counter || flyover(u) {
                continue;
            }
            let tint = unit_tint(u, team);
            let centre = theatre.centre(u.id, anchor);
            if centre != anchor || counts.get(&u.id) == Some(&0) {
                if wide || centre == anchor {
                    space
                        .symbols
                        .push(Rect::from_center_size(anchor, Vec2::splat(6.)));
                } else if g.can_order() && !g.placing() {
                    symbols.preserve_anchor(anchor);
                }
                self.leader(anchor, centre, tint);
                if centre == anchor {
                    continue;
                }
            }
            let item = symbols.tactical_symbol(
                u.kind,
                centre,
                height(u.id, anchor, selected || u.team != team),
                tint,
            );
            item.fill = symbol_backing(u, team, wide);
            if wide && g.cursor.is_some_and(|p| item.rect.contains(p)) {
                hover = Some((centre, card_title(u.kind), tint));
            }
            if selected {
                item.edge = GOLD;
            }
            if centre != anchor && g.can_order() && !g.placing() {
                item.action = Some(Action::Select(u.id));
            }
            space.symbols.push(item.rect.inflate(1.5));
        }
        for &(_, anchor, selected, _, _, counter) in &badges {
            if !counter {
                let r = if selected { 18. } else { 11. };
                space
                    .symbols
                    .push(Rect::from_center_size(anchor, Vec2::splat(r * 2.)));
            }
        }
        if let Some(r) = &s.relay {
            self.relay_marker(g, r, &mut space, marker(r.pos));
            space.overlays = space.occupied.len();
        }
        // Reserve the objective before cursor-dependent ground information
        // so the relay shortcut stays underneath the pointer on hover.
        // Ground information is transient. Leave the area available to
        // orders and unit badges as soon as the pointer moves into it.
        if !g.docked() && g.history.cursor.is_none() && idle_orders(g) {
            let x = g.size.x - 228.;
            let y = hint_top(g) + 32.;
            let area = Rect::new(x, y, x + 216., y + 90.);
            if space
                .symbols
                .iter()
                .chain(&space.occupied)
                .all(|r| r.intersect(area).is_empty())
                && !g.cursor.is_some_and(|p| area.contains(p))
                && let Some(place) = inspected_place(g)
            {
                self.block([x, y, 216., 90.], INK);
                self.label([x + 11., y + 5., 194., 22.], place.title, 14., GOLD);
                self.label([x + 11., y + 27., 194., 18.], place.kind, 13., IVORY);
                self.label([x + 11., y + 45., 194., 18.], place.detail, 12., MUTED);
                self.label([x + 11., y + 63., 194., 18.], place.note, 12., MUTED);
                space.occupied.push(area.inflate(2.));
                space.overlays += 1;
            }
        }
        let field = space.field;
        if g.artillery_too_close() {
            let start = field.min + vec2(18., 14.);
            let w = 170.;
            if let Some(r) = space.reserve(
                start + Vec2::X * (w / 2.),
                vec2(w, 24.),
                [start.y, start.y + 28., start.y + 56.],
                false,
            ) {
                self.text(
                    [r.min.x, r.min.y, w, 24.],
                    "INSIDE MIN RANGE",
                    11.,
                    0xffb594,
                    0x381f20,
                )
                .edge = 0x974e3b;
            }
        }
        if s.phase == Phase::Playing
            && g.can_order()
            && (g.rail_card() || !g.choosing_destination() && !g.order_in_progress())
            && let Some(line) = isle_rules::freight_line(s.map_id, g.team())
        {
            // All stations share the same train and cooldown. Keep a single
            // clock on the first visible platform if the header is absent.
            let mut clock = station_clock(g).filter(|_| !rail_header(g));
            let connected = s.connected_stops(g.team());
            for (i, stop) in line.stops.iter().enumerate() {
                let p = g.project(stop.platform);
                if !field.contains(p) || i >= connected && !has_roster(g) && !g.rail_card() {
                    continue;
                }
                let detail = has_roster(g) || g.rail_card() || g.entry.station().is_some();
                let wide = detail || g.metres_per_pixel() < 1.5;
                let full = wide
                    .then(|| {
                        space.reserve(p, vec2(142., 40.), [p.y - 20., p.y + 12., p.y - 52.], true)
                    })
                    .flatten();
                let slot = full.or_else(|| {
                    let rows = [-11., 12., -34., 35., -57., 58., -80.].map(|dy| p.y + dy);
                    clock
                        .as_ref()
                        .and_then(|_| space.reserve(p, vec2(62., 22.), rows, true))
                        .or_else(|| space.reserve(p, vec2(23., 22.), rows, true))
                });
                if let Some(slot) = slot {
                    let timer = if i < connected && slot.width() > 50. {
                        clock.take()
                    } else {
                        None
                    };
                    self.station_marker(g, i, stop, slot, timer.as_deref());
                }
            }
        }
        for (zone, c) in g.map().zones.iter().zip(&s.zones) {
            let [x, y] = g.project(g.state().zone_position(zone.pos)).to_array();
            let top = y - 20. - (11. / g.metres_per_pixel()).max(22.);
            if !field.contains(vec2(x, top)) && !field.contains(vec2(x, y)) {
                continue;
            }
            let label = if c.contested {
                format!("{}  !", zone.name)
            } else {
                format!("{}  +{}", zone.name, zone.points)
            };
            // Keep the hit area stationary when the score becomes a contest alert.
            let w = zone.name.chars().count() as f32 * 6.75 + 36.;
            // Keep a label out of the neighbouring objective. At full
            // zoom even the default row above a flag can be inside the
            // next capture area (the airport and cathedral in particular).
            let reserved = space.symbols.len();
            let mut vertical = [false; 2];
            if wide {
                for other in g.map().zones.iter().filter(|z| z.pos != zone.pos) {
                    let p = Vec2::from(s.zone_position(other.pos));
                    let centre = g.project(p.into());
                    if (centre.x - x).abs() > w + 96. || (centre.y - y).abs() > 156. {
                        continue;
                    }
                    if (centre.x - x).abs() < w * 0.48 {
                        vertical[usize::from(centre.y > y)] = true;
                    }
                    let r = Vec2::from(other.size) * 0.5;
                    let mut area = Rect::from_center_size(centre, Vec2::ZERO);
                    for side in [r, -r, vec2(-r.x, r.y), vec2(r.x, -r.y)] {
                        let q = g.project((p + side).into());
                        area.min = area.min.min(q);
                        area.max = area.max.max(q);
                    }
                    space.symbols.push(area);
                }
            }
            // Three flags in one screen column can read as a single
            // stack of labels. Stagger the middle caption and keep
            // the runway itself clear, including after camera rotation.
            let stagger = if vertical == [true, true] && zone.name == "Airfield" {
                [1., -1.].into_iter().find_map(|side| {
                    let offset = vec2(x + side * (w * 0.5 + 23.), y);
                    space.reserve(
                        offset,
                        vec2(w, 22.),
                        [y + 20., top, y + 36., top - 16.],
                        false,
                    )
                })
            } else {
                None
            };
            let slot = stagger.or_else(|| space.zone(vec2(x, y), w, top));
            space.symbols.truncate(reserved);
            let Some(slot) = slot.or_else(|| space.zone(vec2(x, y), w, top)) else {
                continue;
            };
            let [left, top] = slot.min.to_array();
            // Trace remote names back to their capture dials. The stroke
            // sits underneath all counters and can never take a click.
            if wide {
                let flag = vec2(x, y);
                let end = flag.clamp(slot.min, slot.max);
                let d = end - flag;
                if stagger.is_some() || d.length() > 34. {
                    let start = flag + d.normalize() * 12.;
                    underlay.stroke(start, end, 2.6, INK);
                    underlay.stroke(start, end, 1.15, tint(c));
                }
            }
            self.text([left, top, w, 20.], label, 11., tint(c), INK)
                .action = Some(marker(zone.pos));
            if let Some(team) = c.capturing {
                self.block([left, top + 18., w, 2.], RAISED);
                self.block([left, top + 18., w * c.progress, 2.], TEAM[team]);
            }
        }

        let mut labels = std::collections::HashMap::new();
        let mut formations = Vec::new();
        let mut map_roles = Vec::new();
        for &(u, anchor, selected, aboard, command, counter) in &badges {
            let count = counts
                .get(&u.id)
                .or_else(|| shared_labels.get(&u.id))
                .copied()
                .unwrap_or(1);
            if count == 0 {
                continue;
            }
            let grouped = !wide
                && counter
                && !flyover(u)
                && (spacing.height(anchor) < 16. || theatre.centre(u.id, anchor) != anchor);
            let symbol_height = height(u.id, anchor, selected || u.team != team);
            let anchor = theatre.centre(u.id, anchor);
            let kind = &catalog().units[u.kind];
            let mine = u.owner == team;
            let side = unit_tint(u, team);
            let stock = (count == 1 && u.team == team && kind.supply_capacity > 0)
                .then(|| StockBar::new(kind.supply_capacity));
            let indicator = if u.team == team && s.phase == Phase::Playing {
                Indicator::unit(u, s.tick)
            } else {
                None
            };
            let supply_inset = stock.as_ref().map_or(0., StockBar::inset);
            let icon_start = supply_inset + if counter { 0. } else { BADGE_INSET };
            let inset = icon_start + if indicator.is_some() { 15. } else { 0. };
            let flight_track = anchor;
            // Flights sort last. Fit each symbol and caption as one piece
            // against the actual ground layout, including status and stock.
            let anchor = if counter && flyover(u) {
                let h = height(u.id, anchor, u.team != team);
                let centre = theatre.flight(&space, anchor, h, inset + 34.);
                let item = symbols.tactical_symbol(u.kind, centre, h, side);
                item.fill = INK;
                space.symbols.push(item.rect.inflate(1.5));
                if centre != anchor {
                    underlay.leader(anchor, centre, side);
                    if g.can_order() && !g.placing() {
                        item.action = Some(Action::Select(u.id));
                        symbols.preserve_anchor(anchor);
                    }
                }
                centre
            } else {
                anchor
            };
            let y = anchor.y;
            let warm = if selected { GOLD } else { side };
            let gap = if counter {
                10.
            } else {
                crate::field::label_gap(g, u)
            };
            let top = y - 17. - gap;
            let priority = command
                || selected
                || u.team != team
                || u.routing
                || u.close.fuse > 0
                || u.close.engaged
                || towing.contains(&u.id);
            let attempts = if priority {
                6
            } else if g.zoom < 1.5 {
                2
            } else {
                3
            };
            let rows = [top, y + gap, top - 18., y + gap + 18., top - 36., top - 54.]
                .into_iter()
                .take(attempts);
            let digging = mine && matches!(u.orders.first(), Some(Command::DigIn));
            let status = if u.close.fuse > 0 {
                Some("BOMB!")
            } else if u.close.planting > 0 {
                Some("ARM")
            } else if u.close.engaged {
                Some("MELEE")
            } else if u.close.flight_ticks > 0 {
                Some("JUMP")
            } else if kind.commander {
                Some(if u.routing { "CMD!" } else { "CMD" })
            } else if aboard {
                Some(if u.routing { "CMD+!" } else { "CMD+" })
            } else if u.routing {
                Some("!")
            } else if mine && suppressed(u) {
                Some("SUP")
            } else if digging {
                Some("DIG")
            } else if u.dug_in {
                Some("DUG")
            } else if u.building.is_some() {
                Some("IN")
            } else if towing.contains(&u.id) {
                Some("TOW")
            } else {
                None
            };
            // A close formation keeps every pickable symbol, but only
            // repeats a plain role tag once the group has spread out.
            if flyover(u) && counter && status.is_none() && indicator.is_none() && stock.is_none() {
                if formations.iter().any(|&(owner, model, p)| {
                    u.owner == owner
                        && u.kind == model
                        && flight_track.distance_squared(p) < 28. * 28.
                }) {
                    continue;
                }
                formations.push((u.owner, u.kind, flight_track));
            }
            // Never trade a warning for a name. Fall back to a compact role
            // if there isn't room for the full badge at close zoom.
            let role = match kind.category.as_str() {
                "REC" if kind.can_be_transported => "♟ REC",
                "REC" if kind.can_fly() => "✦ REC",
                "REC" => "◆ REC",
                "INF" if kind.capacity > 0 => "TRP",
                category => category,
            };
            // In busy formations the symbol already identifies the role.
            // Leave the adjacent terrain visible. Keep status, supply,
            // selection and group counts in their own labels.
            let plain = wide
                && counter
                && count == 1
                && status.is_none()
                && stock.is_none()
                && indicator.is_none()
                && !selected;
            let key = (side, role, icons::Icon::tactical(kind));
            if plain
                && (theatre.crowded(flight_track)
                    || map_roles
                        .iter()
                        .any(|&(other, p)| other == key && anchor.distance_squared(p) < 74. * 74.))
            {
                let width = if key.2 == icons::Icon::NatoSupplyBase {
                    symbol_height
                } else {
                    symbol_height * 1.4
                };
                let icon = Rect::from_center_size(anchor, vec2(width, symbol_height));
                labels.insert(u.id, icon);
                if g.settings.show_health(false) {
                    let hp = (u.hp / kind.hp).clamp(0., 1.);
                    if hp < 1. {
                        symbols.block([icon.min.x, icon.max.y, width, 1.5], 0x802b36);
                    }
                    symbols.block([icon.min.x, icon.max.y, (width * hp).max(1.), 1.5], side);
                }
                continue;
            }
            let group;
            let role = if count > 1 {
                group = format!("{} ×{count}", status.unwrap_or(role));
                &group
            } else {
                role
            };
            // Parallel tow teams run abreast of their captions. Use the
            // same far side while staggered so neither tag seesaws when
            // the trucks catch up to a command vehicle.
            let tandem = !wide
                && status == Some("TOW")
                && badges.iter().any(|other| {
                    other.0.team == u.team
                        && other.0.id != u.id
                        && towing.contains(&other.0.id)
                        && anchor.distance_squared(other.1) < 58. * 58.
                });
            let mut reserve = |width| {
                let size = vec2(width, 17.);
                // A jet can cover a whole label row in a single frame.
                // Reserve the space beside a wing for top-to-bottom
                // flyovers. A jet travelling across the screen needs its
                // normal overhead tag right up to the lateral exit.
                if !counter && u.plane() && (u.heading + g.yaw).sin().abs() > 0.75 {
                    for side in [-1., 1.] {
                        let offset = Vec2::X * side * (gap + width * 0.5);
                        let r = Rect::from_center_size(anchor + offset, size);
                        if space.free(r) {
                            space.occupied.push(r);
                            return Some(r);
                        }
                    }
                }
                // A centred label can cover the very road the symbol
                // just vacated. Prefer the outer edge of the column.
                if counter
                    && !selected
                    && !u.airborne()
                    && theatre.crowded(flight_track)
                    && let Some(roads) = &roads
                {
                    let dx = symbol_height * 0.7 + 3. + width * 0.5;
                    let dy = symbol_height * 0.5 + 3. + size.y * 0.5;
                    for offset in [vec2(0., -dy), vec2(0., dy), vec2(dx, 0.), vec2(-dx, 0.)] {
                        let r = Rect::from_center_size(anchor + offset, size);
                        if space.free(r)
                            && roads.shoulder(r.center(), size + Vec2::splat(5.)).is_none()
                        {
                            space.occupied.push(r);
                            return Some(r);
                        }
                    }
                }
                let adjacent = [top, y + gap];
                if counter {
                    // A vertical stack reads as a list. Keep its captions
                    // on the right and leave the other side for aircraft.
                    if grouped || flyover(u) || status == Some("TOW") || flanks.contains_key(&u.id)
                    {
                        let side = flanks
                            .get(&u.id)
                            .copied()
                            .unwrap_or(if flyover(u) || tandem { -1. } else { 1. });
                        let p = anchor + Vec2::X * side * (13. + width * 0.5);
                        // Let TOW slide along the truck's edge if a passing
                        // unit clips a corner of the preferred slot.
                        let offsets: &[f32] = if status == Some("TOW") {
                            &[0., -3., 3., -6., 6., -9., 9.]
                        } else {
                            &[0.]
                        };
                        for &dy in offsets {
                            let r = Rect::from_center_size(p + Vec2::Y * dy, size);
                            if space.free(r) {
                                space.occupied.push(r);
                                return Some(r);
                            }
                        }
                    }
                    if !wide && role == "LOG" && status.is_none() && stock.is_none() {
                        let p = anchor - Vec2::X * (13. + width * 0.5);
                        for dy in [0., 3., -3., 6., -6., 9., -9., 12., -12.] {
                            let r = Rect::from_center_size(p + Vec2::Y * dy, size);
                            if space.free(r) {
                                space.occupied.push(r);
                                return Some(r);
                            }
                        }
                    }
                    if let Some(r) = space.reserve(anchor, size, adjacent, false) {
                        return Some(r);
                    }
                    // At a contested flag a selected unit can have a contact
                    // on all four sides. Fit important tags in the corners
                    // before trying rows farther from the actual unit.
                    let offsets: &[f32] = if priority { &[0., -19., 19.] } else { &[0.] };
                    for &dy in offsets {
                        for dx in [1., -1.] {
                            let p = anchor + vec2(dx * (13. + width * 0.5), dy);
                            let r = Rect::from_center_size(p, size);
                            if space.free(r) {
                                space.occupied.push(r);
                                return Some(r);
                            }
                        }
                    }
                    // Fit the last few roles between neighbouring rows
                    // without pushing them out past another counter.
                    if wide {
                        for dy in [-1., 1.] {
                            for dx in [-0.34, 0.34] {
                                let centre = anchor + vec2(width * dx, dy * (gap + size.y * 0.5));
                                let r = Rect::from_center_size(centre, size);
                                if space.free(r) {
                                    space.occupied.push(r);
                                    return Some(r);
                                }
                            }
                        }
                    }
                    if !priority && count == 1 || wide && status.is_none() && !selected {
                        return None;
                    }
                    if priority && !wide {
                        // A tight ring can leave all eight adjacent slots
                        // occupied. Try one icon farther for critical tags.
                        for dx in [1., -1.] {
                            let p = anchor + Vec2::X * dx * (37. + width * 0.5);
                            let r = Rect::from_center_size(p, size);
                            if space.free(r) {
                                space.occupied.push(r);
                                return Some(r);
                            }
                        }
                    }
                }
                space.reserve(anchor, size, rows.clone(), priority)
            };
            let named =
                (status.is_none() && g.metres_per_pixel() <= 1.).then(|| card_title(u.kind));
            let compact = (wide && count > 1 && status.is_none()).then(|| format!("×{count}"));
            let Some((r, label)) = named
                .and_then(|name| {
                    let width = inset + 8. + 6.8 * name.chars().count() as f32;
                    reserve(width).map(|r| (r, name))
                })
                .or_else(|| {
                    let width = inset
                        + if count > 1 {
                            10. + 7. * role.chars().count() as f32
                        } else if aboard && u.routing {
                            40.
                        } else if (wide || counter && role == "LOG")
                            && status.unwrap_or(role).chars().count() <= 3
                        {
                            29.
                        } else {
                            34.
                        };
                    reserve(width).map(|r| {
                        (
                            r,
                            if count > 1 {
                                role
                            } else {
                                status.unwrap_or(role)
                            },
                        )
                    })
                })
                .or_else(|| {
                    let count = compact.as_deref()?;
                    reserve(23. + inset).map(|r| (r, count))
                })
            else {
                continue;
            };
            if plain {
                map_roles.push((key, anchor));
            }
            if wide && counter {
                underlay.caption_leader(anchor, r, warm);
            }
            labels.insert(u.id, r);
            let width = r.width();
            let fill = if u.routing {
                0x511f29
            } else {
                symbol_backing(u, team, wide)
            };
            let tag = self.text([r.min.x, r.min.y, width, 15.], label, 10., warm, fill);
            tag.text_inset = inset;
            if g.can_order() && !g.placing() {
                tag.action = Some(Action::Select(u.id));
            }
            if !counter {
                self.tactical_symbol(u.kind, r.min + vec2(supply_inset + 11., 7.), 13., warm);
            }
            if let Some(stock) = stock {
                stock.draw(self, r.min, u.supply_points);
            }
            if let Some(indicator) = indicator {
                indicator.draw(
                    self,
                    [r.min.x + icon_start + 3., r.min.y + 1., 12., 12.],
                    s.tick,
                );
            }
            // The top edge shows construction independently of the health
            // meter below, including on a commander or suppression badge.
            if digging {
                let progress = u.elapsed as f32 / DIG_IN_TICKS as f32;
                self.block([r.min.x, r.min.y, width, 2.], RULE);
                self.block(
                    [r.min.x, r.min.y, (width * progress).clamp(1., width), 2.],
                    GOLD,
                );
            }
            if count > 1 || !g.settings.show_health(selected) {
                continue;
            }
            // The status and meter share one pick target. Keep the side visible
            // below gold selection text, even in a mixed group of contacts.
            let fraction = (u.hp / kind.hp).clamp(0., 1.);
            if fraction < 1. {
                self.block([r.min.x, r.min.y + 13., width, 2.], 0x802b36);
            }
            self.block(
                [
                    r.min.x,
                    r.min.y + 13.,
                    (width * fraction).floor().max(1.),
                    2.,
                ],
                side,
            );
        }
        self.0.extend(symbols.0);
        // A hint has no action. Lay it out last so a passing cursor cannot
        // reflow labels or steal another unit's map pick.
        if let Some((p, name, side)) = hover
            && !g.order_in_progress()
            && !g.placing()
        {
            let w = 12. + 6.8 * name.chars().count() as f32;
            let size = vec2(w, 19.);
            let slot = [0., 0.5, -0.5].into_iter().find_map(|offset| {
                let rows = [23., 43., 63., 83., 103., 123.]
                    .into_iter()
                    .flat_map(|d| [p.y - d - 9.5, p.y + d - 9.5]);
                space.reserve(p + Vec2::X * offset * w, size, rows, false)
            });
            if let Some(r) = slot {
                underlay.caption_leader(p, r, side);
                self.text([r.min.x, r.min.y, w, 19.], name, 11., side, INK);
            }
        }
        self.0.splice(leader_start..leader_start, underlay.0);
        // Reserve labels first. Starting a volley must never move a click target.
        if s.phase == Phase::Playing && g.history.cursor.is_none() {
            let mut index = 0;
            badges.sort_unstable_by_key(|&(u, _, selected, ..)| (!selected, u.id));
            for &(u, _, selected, ..) in &badges {
                if u.owner != team || u.team != team {
                    continue;
                }
                let Some(dial) = rings::Dial::active(u, selected, index, field.width()) else {
                    continue;
                };
                let size = Vec2::splat(dial.diameter);
                let Some(label) = labels.get(&u.id) else {
                    continue;
                };
                let side = Vec2::X * (1. + (label.width() + size.x) * 0.5);
                let above = Vec2::Y * (1. + (label.height() + size.y) * 0.5);
                let base = label.center();
                let Some(r) = [base + side, base - side, base - above, base + above]
                    .into_iter()
                    .map(|p| Rect::from_center_size(p, size))
                    .find(|r| {
                        space.free(r.inflate(0.5))
                            && badges
                                .iter()
                                .all(|&(_, other, ..)| !r.inflate(6.).contains(other))
                    })
                else {
                    continue;
                };
                space.occupied.push(r.inflate(0.5));
                self.text([r.min.x, r.min.y, size.x, size.y], "", 1., CLEAR, CLEAR)
                    .dial = Some(dial);
                index += 1;
            }
        }
        let order = g.order_preview();
        let spread = g.gestures.artillery;
        if let Some(p) = spread
            .map(|aim| g.project(aim.center))
            .or_else(|| order.map(|(p, _)| p))
            && space.on_map(p, 12.)
        {
            // Open centre keeps a unit, flag or exact landing point visible.
            let queued = order.is_some_and(|(_, queued)| queued);
            let (caption, valid) = if order.is_some() {
                g.order_caption()
            } else {
                ("", true)
            };
            let color = if !valid {
                0xff8179
            } else if queued || spread.is_some_and(|aim| aim.guided) {
                GREEN
            } else {
                GOLD
            };
            let mut label = if queued && valid {
                format!("Queue · {caption}")
            } else {
                caption.to_owned()
            };
            let mut gap = 16.;
            if let Some(aim) = spread {
                if !label.is_empty() {
                    label.push_str(" · ");
                }
                label.push_str(&format!("Spread {:.0} m", aim.radius));
                if aim.guided {
                    label.push_str(" · Recon guided");
                }
                gap = (0.8 * aim.radius / g.metres_per_pixel() + 8.).max(gap);
            }
            let size = vec2(label.chars().count() as f32 * 7. + 14., 20.);
            let mut rows = [p.y + gap, p.y - gap - 20., p.y + 39., p.y - 59.];
            if g.cursor.is_some_and(|cursor| cursor.y > p.y) && g.facing_preview().is_some() {
                rows.swap(0, 1);
                rows.swap(2, 3);
            }
            if let Some(r) = space.reserve(p, size, rows, false) {
                self.text([r.min.x, r.min.y, size.x, size.y], label, 11., color, INK);
            }
            for d in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
                let center = p + d * 9.;
                let half = Vec2::ONE + d.abs() * 2.;
                self.block(
                    [
                        center.x - half.x,
                        center.y - half.y,
                        half.x * 2.,
                        half.y * 2.,
                    ],
                    color,
                );
            }
        } else if let Some(pos) = g.pending_orders.last().and_then(|order| order.destination)
            && g.can_order()
        {
            let p = g.project(pos);
            if space.on_map(p, 12.) {
                self.text([p.x - 12., p.y - 12., 24., 24.], "◇", 22., GOLD, CLEAR);
            }
        }
        for (_, pos) in g.formation_preview() {
            let p = g.project(pos);
            if space.on_map(p, 5.) {
                self.block([p.x - 5., p.y - 5., 10., 10.], INK);
                self.block([p.x - 3., p.y - 3., 6., 6.], GREEN);
            }
        }
        if let Some(r) = g.selection_box() {
            for x in [r.min.x, r.max.x] {
                self.block([x, r.min.y, 1.5, r.height()], GOLD);
            }
            for y in [r.min.y, r.max.y] {
                self.block([r.min.x, y, r.width(), 1.5], GOLD);
            }
        }
        space
    }

    fn contour_labels(
        &mut self,
        g: &Game,
        mut space: MarkerSpace,
        survey: &crate::elevation::Contours,
    ) {
        // The sight tool has its own reticle, which may snap to a roof.
        if g.sight.is_none()
            && let Some(pos) = g.cursor_terrain()
        {
            let cursor = g.project(pos.into());
            let map = g.map();
            let height = map.height(pos.into());
            let rise = |v: Vec2| map.height((pos + v).into()) - map.height((pos - v).into());
            // The terrain lattice is 100 m across. Report the grade in
            // percent over that span, independent of camera angle and zoom.
            let grade = vec2(rise(Vec2::X * 50.), rise(Vec2::Y * 50.)).length();
            let reference = g.selected.first().and_then(|&id| g.unit(id));
            let size = vec2(178., 52.);
            let rows = [20., 48., 76., 104.]
                .into_iter()
                .flat_map(|gap| [cursor.y + gap, cursor.y - gap - size.y]);
            if let Some(r) = space.reserve(cursor, size, rows, false) {
                let [x, y] = r.min.to_array();
                self.block([x, y, size.x, size.y], INK);
                self.block([x, y, 3., size.y], GOLD);
                self.label(
                    [x + 12., y + 4., 75., 22.],
                    format!("{height:.0} m"),
                    16.,
                    GOLD,
                );
                self.label(
                    [x + 88., y + 4., 87., 22.],
                    format!("{grade:.0}% grade"),
                    12.,
                    IVORY,
                );
                let note = if let Some(unit) = reference {
                    let delta = height.round() as i32 - map.height(unit.pos).round() as i32;
                    if delta > 0 {
                        format!("{delta} m above selection")
                    } else if delta < 0 {
                        format!("{} m below selection", -delta)
                    } else {
                        "Level with selection".to_owned()
                    }
                } else {
                    format!("Contours every {} m", survey.step)
                };
                self.label([x + 12., y + 26., 162., 21.], note, 12., MUTED);
            }
            if space.on_map(cursor, 8.) {
                for dir in [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y] {
                    let mark =
                        Rect::from_center_size(cursor + dir * 7., Vec2::splat(2.) + dir.abs() * 4.);
                    self.block([mark.min.x, mark.min.y, mark.width(), mark.height()], GOLD);
                }
            }
        }
        // Label index contours only. Keep numbers on their own line, and
        // let unit tags, objective badges and the cursor take priority.
        let mut labels: Vec<(Vec2, u32)> = Vec::new();
        let stride = survey.lines.len().div_ceil(1800).max(1);
        let ring_margin = 36. * g.metres_per_pixel();
        for line in survey
            .lines
            .iter()
            .filter(|line| line.major)
            .step_by(stride)
        {
            let point = line.a.midpoint(line.b);
            // A height printed on an optics ring reads like its range.
            if let Some(sight) = g.sight {
                let distance = point.distance(sight.origin.into());
                if sight
                    .rings()
                    .map(|(_, r, _)| r)
                    .chain(sight.air_ring.map(|(_, r)| r))
                    .any(|r| (distance - r).abs() < ring_margin)
                {
                    continue;
                }
            }
            let p = g.project(point.into());
            let r = Rect::from_center_size(p, vec2(50., 18.));
            if !space.free(r.inflate(6.))
                || labels.iter().any(|&(q, h)| {
                    let spacing = if h == line.height { 440. } else { 245. };
                    p.distance_squared(q) < spacing * spacing
                })
                || g.cursor
                    .is_some_and(|cursor| p.distance_squared(cursor) < 100. * 100.)
            {
                continue;
            }
            labels.push((p, line.height));
            self.text(
                [r.min.x, r.min.y, r.width(), r.height()],
                format!("{} m", line.height),
                11.,
                0xffdfaa,
                INK,
            );
        }
    }
    fn terrain_readout(&mut self, g: &Game) {
        let x = g.size.x - 228.;
        let y = g.size.y - 372.;
        let Some(p) = g
            .cursor
            .filter(|&pos| !panel_at(g, pos))
            .map(|pos| g.ground(pos))
        else {
            return;
        };
        self.block([x, y, 216., 96.], INK);
        let map = g.map();
        let wreck = g.state().sheltering_wreck(p);
        let (text, ink) = if p.iter().any(|n| n.abs() > map.size * 0.5) {
            ("Beyond map edge", MUTED)
        } else if !map.ground(p) {
            ("Open water", TEAM[0])
        } else if let Some(id) = g.state().building_at(p) {
            (
                map.facility_name(id).unwrap_or_else(|| {
                    map.roof(id)
                        .map_or("Dug in", |(_, _, town)| map.buildings[town].name)
                }),
                GOLD,
            )
        } else if !map.walkable(p) {
            ("Solid obstacle", GOLD)
        } else if wreck.is_some() {
            ("Wreck · infantry cover", GREEN)
        } else if map.infantry_cover(p) {
            ("Crater · infantry cover", GREEN)
        } else if map.shore(p) < 0. {
            ("Causeway", GOLD)
        } else if map.highway(p) {
            ("Highway", GOLD)
        } else if map.paved(p) {
            ("Local road", GOLD)
        } else if map.cover(p) > maps::WOODLAND_THRESHOLD {
            ("Woodland", GREEN)
        } else {
            ("Open ground", IVORY)
        };
        self.label([x + 12., y + 6., 198., 30.], text, 17., ink);
        self.label(
            [x + 12., y + 34., 198., 26.],
            format!(
                "E  {:.1}     S  {:.1}  km",
                (p[0] + map.size * 0.5) / 1000.,
                (p[1] + map.size * 0.5) / 1000.
            ),
            13.,
            MUTED,
        );
        self.label(
            [x + 12., y + 60., 198., 26.],
            if !map.walkable(p) {
                "No ground route".into()
            } else if let Some(wreck) = wreck {
                wreck_status(wreck)
            } else {
                "Ground route".into()
            },
            14.,
            ink,
        );
    }

    fn minimap(&mut self, g: &Game) {
        let r = mini(g);
        let x = r.min.x;
        let y = r.min.y;
        self.block([x - 4., y - 4., 216., 216.], INK);
        self.text([x, y, 208., 208.], "", 1., IVORY, NAVY).minimap = Some(g.map_id());
        if g.settings.fog
            && let Some(texture) = &g.fog_texture
        {
            self.text([x, y, 208., 208.], "", 1., IVORY, CLEAR).fog = Some(texture.clone());
        }
        let at = |p: Vec2| r.center() + p * 208. / g.map().size;
        for (zone, c) in g.map().zones.iter().zip(&g.state().zones) {
            let p = at(g.state().zone_position(zone.pos).into());
            self.block([p.x - 5., p.y - 5., 10., 10.], tint(c));
        }
        for u in g.state().units.iter().filter(|u| u.mounted.is_none()) {
            let p = at(u.pos.into());
            self.block(
                [p.x - 2., p.y - 2., 4., 4.],
                if g.highlighted(u.id) {
                    GOLD
                } else if u.team == g.team() && u.owner != g.team() {
                    GREEN
                } else {
                    TEAM[u.team]
                },
            );
        }
        // Mark the latest planned destination or next arriving wave without
        // intercepting a minimap click.
        let destination = {
            g.state()
                .deliveries
                .iter()
                .min_by_key(|d| d.tick)
                .map(|d| d.pos)
        };
        if g.history.cursor.is_none()
            && let Some(dest) = destination
        {
            let p = at(dest.into());
            self.text([p.x - 9., p.y - 9., 18., 18.], "◇", 18., GOLD, CLEAR);
        }
        let area = g.visible_world();
        let v = Rect::from_corners(at(area.min / g.scale()), at(area.max / g.scale())).intersect(r);
        // At street scale the view itself can be smaller than a minimap pixel.
        // Mark the centre separately without overstating the visible area.
        if v.width() < 9.0 {
            let p = v.center();
            for d in [Vec2::X, -Vec2::X, Vec2::Y, -Vec2::Y] {
                let c = p + d * 6.;
                let half = Vec2::splat(1.) + d.abs() * 2.;
                self.block([c.x - half.x, c.y - half.y, half.x * 2., half.y * 2.], GOLD);
            }
        }
        for x in [v.min.x, v.max.x] {
            self.block([x, v.min.y, 1., v.height()], MUTED);
        }
        for y in [v.min.y, v.max.y] {
            self.block([v.min.x, y, v.width(), 1.], MUTED);
        }
        if let Some(relay) = &g.state().relay
            && !relay.resolved
        {
            let p = at(relay.pos.into());
            let p = p.clamp(r.min + Vec2::splat(13.), r.max - Vec2::splat(13.));
            self.text([p.x - 13., p.y - 13., 26., 26.], "R", 17., INK, GOLD)
                .edge = INK;
        }
        self.minimap_alerts(g);
        for (gate, pos) in g.map().entries[g.team()].iter().enumerate() {
            let p = at((*pos).into());
            self.text(
                [p.x - 8., p.y - 8., 16., 16.],
                (gate + 1).to_string(),
                11.,
                INK,
                if g.entry.gate() == Some(gate) {
                    GOLD
                } else {
                    TEAM[g.team()]
                },
            );
        }
        self.minimap_pings(g);
        self.block([x - 4., y - 40., 216., 36.], INK);
        for (left, width, label, action) in [
            (x, 46., "−", Action::Zoom(0.77)),
            (x + 48., 112., "Home", Action::ResetView),
            (x + 162., 46., "+", Action::Zoom(1.3)),
        ] {
            self.text([left, y - 38., width, 32.], label, 14., IVORY, CLEAR)
                .action = Some(action);
        }
        self.block([x + 47., y - 30., 1., 16.], RULE);
        self.block([x + 160., y - 30., 1., 16.], RULE);
    }

    fn airwing_link(&mut self, g: &Game, rect: [f32; 4]) {
        let team = g.team();
        let count = g.state().air_slots(team).count();
        let ready = g
            .state()
            .hangar
            .iter()
            .any(|a| a.owner == team && a.ready <= g.state().tick);
        self.text(
            rect,
            format!("Airwing  {count}/{}", isle_rules::AIRWING_LIMIT),
            12.,
            if ready { GOLD } else { IVORY },
            RAISED,
        )
        .action = Some(Action::Airwing);
    }

    fn roster(&mut self, g: &Game) {
        if !has_roster(g) {
            return;
        }
        let s = g.state();
        let team = g.team();
        let deck = g.deck();
        let (faction, identity) = faction_style(deck.division);
        let title = format!("{faction}  ·  {}", deck.name);
        let rect = roster_area(g);
        let dock = g.docked();
        let y = rect.min.y;
        let cards = g.cards();
        let pages = cards.len().div_ceil(PAGE).max(1);
        self.block([rect.min.x, y, rect.width(), rect.height()], INK);
        self.block([rect.min.x, y, 3., 32.], TEAM[team]);
        if s.phase == Phase::Lobby && g.can_order() && !s.units.iter().any(|u| u.owner == team) {
            self.small([14., y + 4., 24., 24.], "‹", Action::Deck(-1), false);
            let next = if dock { 198. } else { 251. };
            self.text(
                [40., y + 3., next - 44., 26.],
                short(&title, if dock { 20 } else { 28 }),
                12.,
                identity,
                CLEAR,
            );
            self.small([next, y + 4., 24., 24.], "›", Action::Deck(1), false);
        } else {
            self.label([22., y + 3., 203., 26.], short(&title, 26), 13., identity);
        }
        if dock {
            self.label(
                [20., y + 31., 110., 28.],
                format!("{} cr", s.credits[team]),
                18.,
                GOLD,
            );
            self.text([121., y + 31., 102., 28.], income(g), 13., MUTED, CLEAR);
            self.airwing_link(g, [16., y + 113., 204., 32.]);
        }
        let (x, page_y, page_width) = if dock {
            (16., y + 76., 112.)
        } else {
            (285., y + 4., 62.)
        };
        self.small_if([x, page_y, 44., 26.], "‹", Action::Page(-1), pages > 1);
        self.text(
            [x + 46., page_y, page_width, 26.],
            format!("{}   /   {pages}", g.page + 1),
            13.,
            MUTED,
            CLEAR,
        );
        self.small_if(
            [x + page_width + 48., page_y, 44., 26.],
            "›",
            Action::Page(1),
            pages > 1,
        );
        for (i, c) in CATEGORIES.iter().enumerate() {
            let slot = if dock {
                [255. + i as f32 * 60., y + 9., 55., 32.]
            } else {
                [16. + i as f32 * 47., y + 34., 44., 26.]
            };
            let active = g.category == i;
            self.text(
                slot,
                *c,
                12.,
                if active { GOLD } else { IVORY },
                if active { SELECTED } else { NAVY },
            )
            .action = Some(Action::Category(i));
            if active {
                self.block([slot[0], slot[1] + slot[3] - 2., slot[2], 2.], GOLD);
            }
        }
        if cards.is_empty() {
            let x = if dock { 255. } else { 16. };
            self.label(
                [x, y + CARD_TOP, 400., CARD_HEIGHT],
                "No units in this category",
                13.,
                MUTED,
            );
        }
        for (row, &n) in cards.iter().skip(g.page * PAGE).take(PAGE).enumerate() {
            let c = deck.cards[n];
            let u = &catalog().units[c.unit];
            let bounds = roster_slot(dock, y, row);
            let [x, top] = bounds.min.to_array();
            let [width, height] = bounds.size().to_array();
            let text_y = top + (height - 35.) / 2.;
            let active = g.buying == Some(n);
            let count = g.available(n);
            let card = self.text(
                [x, top, width, height],
                "",
                1.,
                IVORY,
                if active { SELECTED } else { CLEAR },
            );
            card.disabled = count == 0 && !active;
            card.action = (!card.disabled).then_some(Action::Card(n));
            self.block([x + 4., top + height - 1., width - 8., 1.], RULE);
            if active {
                self.block([x, top + 1., 2., height - 2.], GOLD);
            }
            self.unit_title(
                [x + 6., text_y, width - 46., 18.],
                c.unit,
                card_title(c.unit),
                13.,
                if count == 0 {
                    MUTED
                } else if active {
                    GOLD
                } else {
                    IVORY
                },
            );
            self.text(
                [x + width - 40., text_y, 40., 18.],
                c.cost().to_string(),
                12.,
                if c.cost() <= s.credits[team] {
                    GOLD
                } else {
                    MUTED
                },
                CLEAR,
            );
            let mount = c
                .transport
                .map(card_title)
                .unwrap_or_else(|| u.slot_category());
            self.label(
                [x + 6., text_y + 17., width - 42., 16.],
                format!(
                    "{}  •  {}{}",
                    mount,
                    isle_rules::catalog::RANKS[c.veterancy as usize]
                        .chars()
                        .next()
                        .unwrap(),
                    if u.forward > 0. {
                        format!(" +{}k", u.forward / 1000.)
                    } else {
                        String::new()
                    }
                ),
                11.,
                MUTED,
            );
            self.text(
                [x + width - 40., text_y + 17., 40., 16.],
                format!("×{count}"),
                11.,
                if count == 0 { MUTED } else { TEAM[team] },
                CLEAR,
            );
        }
    }
    fn boarding(
        &mut self,
        g: &Game,
        x: f32,
        y: f32,
        train: &isle_rules::Train,
        stops: &[isle_rules::RailStop],
    ) {
        let station = train.station.unwrap();
        let count = train.cargo.len();
        let name = stops[station].name;
        let connected = g.state().connected_stops(g.team());
        let open = station < connected;
        let title = if !open {
            format!("Secure {}", g.map().zones[stops[connected].flag].name)
        } else if let Some(r) = g.rail_preview() {
            let eta = |tick| clock(tick - g.state().tick);
            format!("Rail {}  Road {}", eta(r.arrival), eta(r.road_arrival))
        } else {
            format!("Rail · {name}")
        };
        self.label(
            [x + 8., y + 1., 157., 19.],
            title,
            12.,
            if open { IVORY } else { GOLD },
        );
        self.text(
            [x + 165., y + 1., 43., 19.],
            format!("{count}/{TRAIN_CAPACITY}"),
            13.,
            GREEN,
            CLEAR,
        );
        let send = [x + 8., y + 21., 122., 26.];
        if open {
            self.small(send, "Send train", Action::SendTrain, true);
        } else {
            self.disabled(send, "Route cut");
        }
        self.small(
            [x + 135., y + 21., 73., 26.],
            "Refund",
            Action::RefundTrain,
            false,
        );

        // The manifest stays private and only expands while inspecting the controls.
        if g.cursor
            .is_some_and(|p| Rect::new(x, y, x + 216., y + 48.).contains(p - details_shift(g)))
        {
            let left = x - 248.;
            self.block([left, y, 242., 55. + 22. * count as f32], INK);
            self.label(
                [left + 10., y + 3., 222., 22.],
                format!("Aboard  ·  {name}"),
                14.,
                GOLD,
            );
            let mut cost = 0;
            for (i, d) in train.cargo.iter().enumerate() {
                let card = g.deck().cards[d.card];
                cost += card.cost();
                self.label(
                    [left + 10., y + 26. + i as f32 * 22., 222., 21.],
                    format!("{}   {}", i + 1, card_title(card.unit)),
                    13.,
                    IVORY,
                );
            }
            self.label(
                [left + 10., y + 28. + count as f32 * 22., 222., 20.],
                format!("Refund all  ·  {cost} cr"),
                12.,
                MUTED,
            );
        }
    }

    fn rail_status(&mut self, g: &Game, x: f32, y: f32) {
        let s = g.state();
        let team = g.team();
        let Some(line) = isle_rules::freight_line(s.map_id, team) else {
            return;
        };
        let train = s.train_for(team);
        let left = |tick: u32| clock(tick.saturating_sub(s.tick));
        if let Some(t) = train.filter(|t| t.depart.is_none()) {
            self.boarding(g, x, y, t, &line.stops);
            return;
        }
        let (title, detail, color) = if let Some(t) = train {
            let status = if t.derailed() {
                format!(
                    "Derailed · {}% HP",
                    compact_number(isle_rules::Train::DERAILMENT_HEALTH * 100.)
                )
            } else if t.cargo.is_empty() {
                "Train on cooldown".into()
            } else if let Some(until) = t.unload_at {
                format!("Unloading · {}", left(until))
            } else if let Some(i) = t.station {
                format!("{} to {}", t.cargo.len(), line.stops[i].name)
            } else {
                "Returning to entry".into()
            };
            (
                status,
                if let Some(ready) = t.ready().filter(|&tick| s.tick < tick) {
                    format!("Next train in {}", left(ready))
                } else {
                    "Available after unloading".into()
                },
                if t.derailed() { GOLD } else { IVORY },
            )
        } else if let Some(i) = g.entry.station()
            && let Some(reason) = g.station_blocker(i)
        {
            ("Station unavailable".into(), reason, GOLD)
        } else if let Some(r) = g.rail_preview() {
            (
                format!(
                    "{} · {}",
                    if g.choose_rail(&r) { "Rail" } else { "Road" },
                    r.stop.name
                ),
                format!("Rail {}   Road {}", left(r.arrival), left(r.road_arrival)),
                GREEN,
            )
        } else if let Some(i) = g.entry.station() {
            (
                format!("Rail · {}", line.stops[i].name),
                "Station selected".into(),
                GOLD,
            )
        } else {
            let n = s.connected_stops(team);
            if n == 0 {
                (
                    "Rail closed".into(),
                    format!("Secure {}", s.map().zones[line.stops[0].flag].name),
                    MUTED,
                )
            } else {
                (
                    format!("Rail to {}", line.stops[n - 1].name),
                    format!("{n} connected"),
                    GREEN,
                )
            }
        };
        self.text([x + 8., y + 3., 200., 22.], title, 13., color, CLEAR);
        self.text([x + 8., y + 25., 200., 20.], detail, 12., IVORY, CLEAR);
    }

    fn details(&mut self, g: &Game) {
        let x = g.size.x - 228.;
        let s = g.state();

        let top = 70. + unused_header(g);
        let bottom = details_bottom(g);
        if top >= bottom {
            return;
        }
        self.block([x, top, 216., bottom - top], INK);
        self.block([x, top, 216., 1.], RULE);
        if s.phase == Phase::Lobby {
            if g.can_order() {
                let count = s.units.iter().filter(|u| u.owner == g.team()).count();
                let deploying = g.deploying();
                let empty =
                    count == 0 && !deploying && !s.hangar.iter().any(|a| a.owner == g.team());
                if deploying {
                    self.disabled([x + 8., 79., 200., 37.], "Deploying…");
                } else if count > 0 {
                    self.text(
                        [x + 8., 79., 200., 37.],
                        format!("{count} units deployed"),
                        14.,
                        GREEN,
                        NAVY,
                    );
                } else {
                    self.small(
                        [x + 8., 79., 200., 37.],
                        "Deploy starter",
                        Action::Starter,
                        false,
                    );
                }
                let reset = [x + 8., 122., 200., 31.];
                if empty {
                    self.text(reset, short(&g.deck().name, 24), 13., TEAM[g.team()], CLEAR);
                } else {
                    self.small(reset, "Reset deployment", Action::Reset, false);
                }
                let start = match (g.session.is_some(), empty) {
                    (true, true) => "Ready (empty)",
                    (false, true) => "Start empty",
                    (true, false) => "Ready",
                    (false, false) => "Start battle",
                };
                self.small([x + 8., 159., 200., 40.], start, Action::Vote, true);
            } else {
                self.text(
                    [x + 9., 80., 198., 108.],
                    if !s.ready[g.seat()] {
                        "Synchronising your deck…".to_string()
                    } else {
                        format!(
                            "Ready   {}   •   Waiting for deployment",
                            presentation::ready_count(g)
                        )
                    },
                    16.,
                    GREEN,
                    NAVY,
                );
            }
        } else {
            let mut top = top;
            if rail_header(g) {
                self.rail_status(g, x, top);
                top += 48.;
            }
            if let Some(d) = s.deliveries.iter().min_by_key(|d| d.tick) {
                let gate = d.tick.saturating_sub(s.tick).div_ceil(HZ);
                let goal = match s.delivery_arrival_tick(d) {
                    Some(tick) => format!("Goal ~{}", clock(tick.saturating_sub(s.tick))),
                    None if d.crew.is_some() => "Fuel limit".into(),
                    None => "Goal —".into(),
                };
                self.text(
                    [x + 8., top + 3., 200., 22.],
                    format!("{} inbound", s.deliveries.len()),
                    13.,
                    IVORY,
                    CLEAR,
                );
                self.text(
                    [x + 8., top + 25., 200., 20.],
                    format!("Gate {gate}s · {goal}"),
                    12.,
                    GREEN,
                    CLEAR,
                );
            }
            if g.room == Room::Practice {
                self.small(
                    [x + 8., 166., 95., 32.],
                    if g.paused { "Resume" } else { "Pause" },
                    Action::Pause,
                    g.paused,
                );
                self.small(
                    [x + 109., 166., 99., 32.],
                    format!("{}× speed", g.speed),
                    Action::Speed,
                    false,
                );
            }
        }
        if bottom == HEADER_BOTTOM {
            return;
        }
        self.block([x + 10., HEADER_BOTTOM, 196., 1.], RULE);
        if let Some(index) = hovered_card(g) {
            self.roster_preview(g, x, index);
        } else if s.phase == Phase::Playing && g.placing() {
            if let Some(i) = g.buying {
                let c = g.deck().cards[i];
                self.label(
                    [x + 10., 217., 196., 36.],
                    short(&catalog().units[c.unit].name, 24),
                    14.,
                    GOLD,
                );
                self.metric(
                    [x + 10., 254., 196., 22.],
                    icons::Icon::Cost,
                    format!("{} cr     /     ENTRY POINT", c.cost()),
                    MUTED,
                    MUTED,
                );
            } else {
                self.label(
                    [x + 10., 217., 196., 36.],
                    format!("Airwing   ·   {} selected", g.selected_planes.len()),
                    14.,
                    GOLD,
                );
                self.label([x + 10., 254., 196., 22.], "ENTRY POINT", 12., MUTED);
            }
            let rail = g.rail_card();
            let gates = g.map().entries[g.team()].len();
            let width = if rail { 160. } else { 200. } / (gates + 1) as f32;
            for i in 0..=gates {
                let gate = i.checked_sub(1);
                self.small(
                    [x + 10. + i as f32 * width, 282., width - 4., 29.],
                    gate.map_or_else(|| "Auto".to_string(), |_| i.to_string()),
                    Action::Gate(gate),
                    g.entry.gate() == gate && !g.entry.rail(),
                );
            }
            if rail {
                let bounds = [x + 170., 282., 36., 29.];
                if s.connected_stops(g.team()) > 0
                    && s.train_for(g.team()).is_none_or(|t| t.can_load())
                {
                    self.small(bounds, "Rail", Action::Rail, g.entry.rail());
                } else {
                    self.disabled(bounds, "Rail");
                }
            }
            self.label([x + 10., 320., 196., 24.], "ARRIVAL ORDER", 12., MUTED);
            for (i, mode) in [Mode::Move, Mode::Fast, Mode::Reverse]
                .into_iter()
                .enumerate()
            {
                self.small(
                    [x + 10. + i as f32 * 67., 348., 64., 30.],
                    ["Move", "Fast", "Reverse"][i],
                    Action::Mode(mode),
                    g.mode == mode,
                );
            }
        } else if let Some(u) = g.inspected_unit() {
            self.inspector(g, x, u);
        } else if let Some(card) = g.buying {
            let c = g.deck().cards[card];
            let u = &catalog().units[c.unit];
            use icons::Icon;
            self.unit_title(
                [x + 11., 219., 194., 42.],
                c.unit,
                short(&u.name, 34),
                15.,
                GOLD,
            );
            let (icon, role) = if let Some(i) = c.transport {
                (Icon::Capacity, format!("+ {}", catalog().units[i].name))
            } else if u.category == "AIR" {
                (
                    Icon::Fuel,
                    format!("AIR   /   {}s fuel", tick_seconds(u.fuel_ticks())),
                )
            } else {
                (Icon::Category, u.category.clone())
            };
            self.metric([x + 11., 264., 194., 40.], icon, role, MUTED, IVORY);
            let mover = &catalog().units[c.transport.unwrap_or(c.unit)];
            let cursor = g
                .cursor
                .filter(|_| !g.airwing)
                .map(|p| p - details_shift(g));
            if mover.acceleration_mps2 > 0.
                && self.highlight_stat(cursor, [x + 74., 309., 132., 22.])
                && let Some(rates) = drive_rates(mover, c.veterancy)
            {
                self.stat_tooltip(g, x, 320., &mover.name, &rates.join("\n"));
            }
            let mut metric = |row: f32, offset: f32, width: f32, icon, value: String| {
                self.metric(
                    [x + 11. + offset, 309. + row * 23., width, 22.],
                    icon,
                    value,
                    MUTED,
                    MUTED,
                );
            };
            metric(0., 0., 63., Icon::Health, format!("{} HP", u.hp));
            metric(0., 63., 132., Icon::Speed, travel_speed(c));
            let (icon, sight) = if u.ground_sight().is_none() {
                (
                    Icon::Optics,
                    format!("Air only   {} m", u.sight.max(u.air_sight)),
                )
            } else if let Some(radius) = u.helicopter_sight() {
                (
                    Icon::Range,
                    format!("HEL {radius} m · AIR {} m", u.weapons[0].range),
                )
            } else if let Some(radius) = u.air_optics {
                (
                    Icon::Optics,
                    format!("Air {radius} m · Ground {} m", u.sight),
                )
            } else if let Some((label, radius)) = crate::sight::air_ring(u) {
                (
                    Icon::Optics,
                    format!("{label} {radius} m · Sight {} m", u.sight),
                )
            } else {
                (Icon::Optics, format!("Vision   {} m", u.sight))
            };
            metric(1., 0., 195., icon, sight);
            metric(
                2.,
                0.,
                98.,
                Icon::Deploys,
                format!("Stock   {}", g.available(card)),
            );
            metric(2., 98., 97., Icon::Cost, format!("{} cr", c.cost()));
            if let Some(w) = u.weapons.first().filter(|_| u.air_defence.is_some()) {
                if w.helicopter_range.is_some() {
                    metric(
                        3.,
                        0.,
                        98.,
                        Icon::Accuracy,
                        format!("{:.0}% hit", w.accuracy_at(c.veterancy) * 100.),
                    );
                    metric(
                        3.,
                        98.,
                        97.,
                        Icon::Damage,
                        format!("{} damage", w.damage_at(c.veterancy)),
                    );
                } else {
                    metric(3., 0., 98., Icon::Range, weapon_range(w));
                    if w.plane_aim.is_some() {
                        metric(3., 98., 97., Icon::Ammo, format!("{} missiles", w.ammo));
                    } else {
                        metric(3., 98., 97., Icon::AimTime, aa_aim(w, c.veterancy));
                    }
                }
                if w.plane_aim.is_some() {
                    metric(4., 0., 195., Icon::AimTime, aa_aim(w, c.veterancy));
                }
            } else if let Some(t) = u.deployment {
                let seconds = |s| crew_seconds(s, c.veterancy);
                metric(
                    3.,
                    0.,
                    195.,
                    Icon::Turn,
                    format!("Set {}s · Pack {}s", seconds(t.setup), seconds(t.pack)),
                );
                let mut label = format!("Aim {}s", seconds(u.weapons[0].aim));
                if t.hitch > 0. {
                    label.push_str(&format!(" · Hitch {}s", seconds(t.hitch)));
                }
                metric(4., 0., 195., Icon::AimTime, label);
            } else {
                metric(
                    3.,
                    0.,
                    195.,
                    Icon::Forward,
                    format!("Forward   +{} m", u.forward),
                );
            }
        } else if let Some(u) = g.selected.first().and_then(|&id| g.unit(id)) {
            self.inspector(g, x, u);
        } else if let Some(place) = inspected_place(g) {
            self.label([x + 11., 218., 194., 30.], place.title, 17., GOLD);
            self.label([x + 11., 248., 194., 25.], place.kind, 15., IVORY);
            self.label([x + 11., 278., 194., 26.], place.detail, 13., MUTED);
            self.label([x + 11., 304., 194., 26.], place.note, 13., MUTED);
        } else {
            self.label([x + 11., 249., 194., 64.], "No selection", 15., MUTED);
        }
    }
    fn inspector(&mut self, g: &Game, x: f32, u: &Unit) {
        use icons::Icon;
        let d = &catalog().units[u.kind];
        if u.owner != g.team() {
            self.unit_stats(g, x, u);
            self.contact_stats(g, x, u);
            return;
        }
        // The lead vehicle can be ineligible. Track the last squad to finish
        // separately from the lead unit's cargo, suppression and fire control.
        let selected = g.selected.len();
        let mut remaining = 0;
        let mut dug_in = 0;
        let mut concealed = 0;
        for unit in g.controlled_selection() {
            if selected > 1 && unit.concealment_delay(g.state()) == Some(0) {
                concealed += 1;
            }
            if unit.orders.first() == Some(&Command::DigIn) {
                remaining = remaining.max(DIG_IN_TICKS.saturating_sub(unit.elapsed));
            } else if unit.dug_in {
                dug_in += 1;
            }
        }
        let cover = if selected == 1 {
            u.concealment_delay(g.state())
        } else {
            None
        };
        let title = if remaining > 0 {
            let progress = 1. - remaining as f32 / DIG_IN_TICKS as f32;
            self.block([x + 11., 240., 194., 2.], RULE);
            self.block([x + 11., 240., (194. * progress).max(1.), 2.], GOLD);
            format!("{selected} SELECTED   ·   DIG {}s", remaining.div_ceil(HZ))
        } else if dug_in > 0 && selected > 1 {
            format!("{selected} SELECTED   ·   {dug_in} DUG IN")
        } else if u.dug_in {
            format!("{selected} SELECTED   ·   DUG IN")
        } else if concealed > 0 {
            format!("{concealed}/{selected} concealed")
        } else if let Some(ticks) = cover {
            if ticks > 0 {
                format!("{selected}  ·  Stealth in {}s", ticks.div_ceil(HZ))
            } else if d.covered_stealth > d.stealth {
                format!("Concealed  ·  +{} stealth", catalog().cover_stealth_tiers)
            } else {
                "Concealed  ·  Max stealth".into()
            }
        } else {
            match g.arrival.filter(|a| a.unit == u.id) {
                Some(crate::Arrival {
                    due: Some(tick), ..
                }) => format!(
                    "{selected} SELECTED   ·   ETA ~{}",
                    clock(tick.saturating_sub(g.state().tick))
                ),
                Some(_) if u.plane() => format!("{selected} SELECTED   ·   Fuel limit"),
                _ if selected == 1 && u.can_fly() => {
                    format!("1 SELECTED   ·   Flares {}/1", u8::from(!u.flares_spent))
                }
                _ => format!("{selected} SELECTED"),
            }
        };
        self.label(
            [x + 11., 218., 199., 26.],
            title,
            13.,
            if (cover == Some(0) || concealed > 0) && remaining == 0 && dug_in == 0 {
                GREEN
            } else {
                GOLD
            },
        );
        let cargo = g.state().units.iter().find(|v| v.mounted == Some(u.id));
        let pinned = suppressed(u) && !u.routing && !u.evacuating();
        let blocked = matches!(u.orders.first(), Some(Command::Attack(id)) if g.state().attack_blocked(u, *id));
        let firing = fire_control(g, u);
        let boarding = match u.orders.first() {
            Some(Command::Refilling { .. }) if u.path.is_empty() => Some("Refilling at FOB"),
            Some(Command::Refilling { .. }) => Some("Moving to FOB"),
            Some(Command::Resupply(_)) if u.path.is_empty() => Some("Resupplying"),
            Some(Command::Resupply(_)) => Some("Moving to resupply"),
            Some(Command::Mount(_)) if d.towed() => Some("Hitching gun"),
            Some(Command::Pickup(id))
                if g.unit(*id).is_some_and(|v| catalog().units[v.kind].towed()) =>
            {
                Some("Collecting gun")
            }
            Some(Command::Mount(_)) => Some("Boarding transport"),
            Some(Command::Pickup(_)) => Some("Picking up infantry"),
            _ => None,
        };
        let mut status_icon = None;
        let status = if u.close.fuse > 0 {
            format!(
                "Sticky! {:.1} s",
                u.close.fuse.saturating_sub(g.state().tick) as f32 / isle_rules::HZ as f32
            )
        } else if u.routing {
            "Routing".into()
        } else if u.evacuating() {
            "Evacuating".into()
        } else if pinned {
            "Suppressed · Cannot fire".into()
        } else if u.close.planting > 0 {
            format!(
                "Attaching · {:.1} s",
                (isle_rules::PLANT_TICKS - u.close.planting) as f32 / isle_rules::HZ as f32
            )
        } else if u.close.flight_ticks > 0 {
            "Jumping".into()
        } else if d.jump_pack()
            && u.building.is_none()
            && (u.close.engaged || boarding.is_none() && firing.is_none())
        {
            let left = u.close.jump_ready.saturating_sub(g.state().tick);
            let jump = if left > 0 {
                format!("{:.1} s", left as f32 / isle_rules::HZ as f32)
            } else {
                "ready".into()
            };
            if u.close.engaged {
                format!("Melee · jump {jump}")
            } else {
                format!("Jump {jump} · {} sticky", u.sticky_ammo())
            }
        } else if u.close.engaged {
            "Melee".into()
        } else if d.assault_bike() && boarding.is_none() && firing.is_none() {
            format!(
                "{} m charge · {} sticky",
                isle_rules::CHARGE_RUN_UP,
                u.sticky_ammo()
            )
        } else if blocked {
            if u.path.is_empty() {
                "Shot blocked"
            } else {
                "Repositioning"
            }
            .into()
        } else if let Some((icon, status)) = &firing {
            status_icon = Some(*icon);
            status.clone()
        } else if let Some(status) = boarding {
            status.into()
        } else if let Some(passenger) = cargo {
            if passenger.hitched() {
                format!(
                    "Towing {}",
                    short(&catalog().units[passenger.kind].name, 16)
                )
            } else if catalog().units[passenger.kind].commander {
                "Commander aboard".into()
            } else {
                short(&catalog().units[passenger.kind].name, 23)
            }
        } else if u.returning {
            "Returning".into()
        } else if u.landed() {
            "Landed".into()
        } else if u.landing_ticks > 0 {
            if u.path.is_empty() {
                "Landing"
            } else {
                "Taking off"
            }
            .into()
        } else if matches!(u.orders.first(), Some(Command::DigIn)) {
            "Digging in".into()
        } else if let Some(site) = u.building.and_then(|i| g.state().building(i)) {
            status_icon = Some(Icon::Health);
            if site.defensive {
                let name = if site.heavy { "Bunker" } else { "Trench" };
                format!("{name}   {:.0} HP", site.hp)
            } else {
                format!(
                    "Garrison · {:.0} HP · {}/{} tiers",
                    site.hp.ceil(),
                    site.tiers_left(),
                    site.tier_count()
                )
            }
        } else if u.team == g.team() && d.supply_capacity > 0 && u.supply_points == 0 {
            status_icon = Some(Icon::Resupply);
            if d.mobile_supply() {
                "Empty · refill at FOB"
            } else {
                "FOB depleted"
            }
            .into()
        } else if !u.plane() && d.limited_ammo() && u.ammo.first() == Some(&0) {
            status_icon = Some(Icon::Ammo);
            "Empty · resupply at gate".into()
        } else if u.return_fire {
            "Holding fire".into()
        } else if u.building.is_some() {
            "Garrisoned".into()
        } else if !u.path.is_empty() || u.drive_speed > 0. {
            "Moving".into()
        } else if d.category == "AIR" {
            "Circling".into()
        } else {
            "Holding".into()
        };
        let warning = pinned || u.routing || blocked;
        let color = if warning { GOLD } else { IVORY };
        let row = [x + 11., 361., 195., 22.];
        if u.plane() {
            let fuel = u.fuel_left(g.state().tick).div_ceil(HZ);
            let state = if pinned { "Suppressed" } else { &status };
            if let Some(icon) = status_icon {
                self.metric(
                    [x + 11., 361., 57., 22.],
                    Icon::Fuel,
                    format!("{fuel}s"),
                    MUTED,
                    color,
                );
                self.metric([x + 68., 361., 138., 22.], icon, state, MUTED, color);
            } else {
                self.metric(
                    row,
                    Icon::Fuel,
                    format!("Fuel {fuel}s · {state}"),
                    MUTED,
                    color,
                );
            }
        } else if let Some(icon) = status_icon {
            self.metric(row, icon, status, MUTED, color);
        } else {
            self.label([x + 11., 361., 195., 24.], status, 13., color);
        }
        self.unit_stats(g, x, u);
        if let Some((message, action)) = capture_status(g) {
            self.text(
                [x + 10., 389., 196., 29.],
                message,
                13.,
                if action.is_some() { INK } else { GOLD },
                if action.is_some() { GOLD } else { NAVY },
            )
            .action = action;
        } else if selected == 1 && !u.shelter.is_empty() {
            let protected = u.shelter.iter().filter(|p| p.cover.is_some()).count();
            self.metric(
                [x + 11., 389., 194., 22.],
                Icon::NatoInfantry,
                format!("{protected}/{} in cover", u.shelter.len()),
                if protected > 0 { GREEN } else { MUTED },
                IVORY,
            );
        }
    }

    // The filtered view deliberately omits hostile ammunition and orders.
    // Profile figures stay meaningful even when those live counters are absent.
    fn contact_stats(&mut self, g: &Game, x: f32, u: &Unit) {
        let d = &catalog().units[u.kind];
        let allied = u.team == g.team();
        let (side, tint) = if allied {
            ("ALLY", GREEN)
        } else {
            ("ENEMY", TEAM[u.team])
        };
        let status = if u.routing {
            "Routing"
        } else if suppressed(u) {
            "Suppressed"
        } else if u.dug_in {
            "Dug in"
        } else if u.building.is_some() {
            "Garrisoned"
        } else if u.landed() {
            "Landed"
        } else {
            &d.category
        };
        self.label(
            [x + 11., 216., 162., 28.],
            format!("{side}   /   {status}"),
            13.,
            tint,
        );
        self.small([x + 177., 215., 31., 29.], "×", Action::Clear, false);
        use icons::Icon;
        self.metric(
            [x + 11., 365., 194., 22.],
            Icon::Stealth,
            format!("Stealth   {}", d.stealth_rating),
            MUTED,
            MUTED,
        );
        let (icon, equipment) = if d.capacity > 0 {
            (
                Icon::Capacity,
                format!("Transport capacity   {}", d.capacity),
            )
        } else if let Some(w) = d.weapons.first() {
            (Icon::Weapon, short(&w.name, 23))
        } else {
            (Icon::Weapon, "Unarmed".into())
        };
        self.metric([x + 11., 389., 194., 22.], icon, equipment, MUTED, IVORY);
    }
    fn toolbar(&mut self, g: &Game) {
        use icons::Icon;
        let bar = toolbar_area(g);
        let hold = g.holding_fire();
        let dig = Action::Command(Command::DigIn);
        let evac = Action::Command(Command::Evacuate);
        let planes = if g.state().phase == Phase::Playing {
            g.selected
                .iter()
                .filter(|&&id| g.unit(id).is_some_and(Unit::plane))
                .count()
        } else {
            0
        };
        let mixed_air = planes > 0 && planes < g.selected.len();
        let deploying = g.state().phase == Phase::Lobby;
        let reposition = Action::Mode(Mode::Reposition);
        let sell = Action::Command(Command::Sell);
        let edits = [
            ("Redeploy", reposition, Icon::Move),
            ("Undeploy", sell, Icon::Sell),
        ];
        let movement = if deploying { "Plan move" } else { "Move" };
        let row = [
            (movement, Action::Mode(Mode::Move), Icon::Move),
            ("Fast", Action::Mode(Mode::Fast), Icon::Fast),
            (
                "Fire ground",
                Action::Mode(Mode::AttackGround),
                Icon::FireGround,
            ),
            ("Reverse", Action::Mode(Mode::Reverse), Icon::Reverse),
            ("Stop", Action::Command(Command::Stop), Icon::Stop),
            ("Dig in", dig, Icon::Dig),
            ("Evac", evac, Icon::Evac),
            ("Unload", Action::Command(Command::Unload), Icon::Unload),
            ("Unload at", Action::Mode(Mode::UnloadAt), Icon::UnloadAt),
            ("Sell", sell, Icon::Sell),
            (
                if hold { "Fire freely" } else { "Hold fire" },
                Action::Command(Command::ReturnFire(!hold)),
                if hold { Icon::Fire } else { Icon::Hold },
            ),
            ("Clear", Action::Clear, Icon::Clear),
        ];
        let mut context = self.smoke_controls(g);
        if has_toolbar(g) {
            self.block([bar.min.x, bar.min.y, bar.width(), bar.height()], INK);
            let hover = g.cursor.filter(|_| g.can_order());
            // Reserve extra width for the longer captions. Even with both
            // Dig in and Evac displayed, each target is at least 48 px.
            let extra = |action| match action {
                Action::Mode(Mode::AttackGround) => 14.,
                Action::Mode(Mode::UnloadAt) => 6.,
                Action::Mode(Mode::Reposition | Mode::Move) | Action::Command(Command::Sell)
                    if deploying =>
                {
                    10.
                }
                Action::Command(Command::ReturnFire(_)) => 10.,
                _ => 0.,
            };
            let orders = row.into_iter().filter(|&(_, action, _)| {
                (action != evac || planes > 0)
                    && (action != dig || planes == 0 || mixed_air)
                    && (action != sell || !deploying)
            });
            let row = edits.into_iter().filter(|_| deploying).chain(orders);
            let reserved = row.clone().map(|(_, a, _)| extra(a)).sum::<f32>();
            let columns = row.clone().count();
            let base = (bar.width() - 8. - reserved) / columns as f32;
            let font = (base * 0.21).min(12.);

            let mut x = bar.min.x + 4.;
            let y = bar.min.y + 4.;
            for (title, action, icon) in row {
                let count = g.eligible_count(action);
                let active = count > 0
                    && matches!(action, Action::Mode(mode) if mode == g.mode)
                    && (!deploying || g.choosing_destination());
                let ink = if count == 0 {
                    0x7c929f
                } else if active {
                    GOLD
                } else {
                    IVORY
                };
                let fill = if active {
                    SELECTED
                } else if deploying && count > 0 && (action == reposition || action == sell) {
                    RAISED
                } else {
                    CLEAR
                };
                let stride = base + extra(action);
                let item = self.text([x + 1., y, stride - 2., 56.], title, font, ink, fill);
                item.icon = Some(icon);
                item.action = (count > 0).then_some(action);
                item.disabled = count == 0;
                if hover.is_some_and(|p| item.rect.contains(p)) {
                    if count == 0 {
                        context = Some(g.blocked_reason(action).into());
                    } else if count < g.selected.len() {
                        context = Some(format!("{count} of {} eligible", g.selected.len()));
                    } else if deploying && action == sell {
                        let refund = g
                            .controlled_selection()
                            .map(|u| g.deck().cards[u.card].cost())
                            .sum::<u32>();
                        context = Some(format!("Refund {refund} cr and restore stock"));
                    } else if action == reposition {
                        context = Some("Pick a new starting position".into());
                    } else if deploying && action == Action::Mode(Mode::Move) {
                        context = Some("Move when the battle starts".into());
                    }
                }
                if active {
                    self.block([x + 1., y + 54., stride - 2., 2.], GOLD);
                }
                if matches!(icon, Icon::Reverse | Icon::UnloadAt) || deploying && action == sell {
                    self.block([x + stride, y + 5., 1., 46.], RULE);
                }
                x += stride;
            }
        }
        let Some(status) = context.or_else(|| stakes(g)) else {
            return;
        };
        if g.docked() {
            self.text([12., g.size.y - 406., 788., 28.], status, 13., IVORY, INK);
        } else {
            self.text(
                [g.size.x - 228., hint_top(g), 216., 24.],
                status,
                12.,
                GOLD,
                INK,
            );
        }
    }
}

/// Use the same rectangular boundaries and publicly visible capture state as
/// scoring. For a mixed selection, let the player isolate the command vehicle
/// first, so the contextual button never unloads the rest of a convoy.
fn capture_status(g: &Game) -> Option<(String, Option<Action>)> {
    let state = g.state();
    let (u, aboard) = state
        .units
        .iter()
        .filter(|u| u.owner == g.team() && u.alive() && catalog().units[u.kind].commander)
        .filter_map(|u| {
            let target = g.unit(u.mounted.unwrap_or(u.id))?;
            (target.owner == g.team() && target.present() && g.selected.contains(&target.id))
                .then_some((target, u.mounted.is_some()))
        })
        .min_by_key(|(u, aboard)| (u.routing, *aboard, u.id))?;
    if g.selected.len() > 1 {
        return Some((
            if aboard {
                "Select CMD+ transport"
            } else {
                "Select commander"
            }
            .into(),
            Some(Action::Select(u.id)),
        ));
    }
    if state.phase != Phase::Playing {
        return None;
    }
    let (_, flag) = g.map().zones.iter().zip(&state.zones).find(|(z, _)| {
        (Vec2::from(u.pos) - Vec2::from(state.zone_position(z.pos)))
            .abs()
            .cmple(Vec2::from(z.size) * 0.5)
            .all()
    })?;
    let text = if u.routing {
        "Routing · cannot capture"
    } else if flag.owner == Some(g.team()) && !flag.contested && flag.capturing.is_none() {
        "Flag secured"
    } else if aboard && !g.map().walkable(u.pos) {
        "Unload blocked"
    } else if aboard && g.eligible_command(u.id, Command::Unload) {
        return Some(("Unload CMD".into(), Some(Action::Command(Command::Unload))));
    } else if aboard {
        return Some((
            g.blocked_reason(Action::Command(Command::Unload)).into(),
            None,
        ));
    } else if u.airborne() {
        if !g.map().walkable(u.pos) {
            "Landing blocked"
        } else if u.orders.is_empty() {
            let seconds = isle_rules::LANDING_TICKS
                .saturating_sub(u.landing_ticks)
                .div_ceil(HZ);
            return Some((format!("Landing · {seconds}s to ground"), None));
        } else {
            return Some(("Stop to land".into(), Some(Action::Command(Command::Stop))));
        }
    } else if flag.contested {
        "Contested · no points"
    } else if flag.capturing == Some(g.team()) {
        return Some((format!("Capturing · {:.0}%", flag.progress * 100.), None));
    } else {
        return None;
    };
    Some((text.into(), None))
}

#[test]
fn solo_speed_controls_are_manual_and_arrival_times_are_read_only() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    for speed in [1, 2, 4, 8] {
        let items = layout(&g);
        assert!(!items.iter().any(|i| i.content.contains("next event")));
        assert!(!items.iter().any(|i| i.content.contains("No arrivals")));
        let button = items
            .iter()
            .find(|i| i.action == Some(Action::Speed))
            .unwrap();
        assert_eq!(button.content, format!("{speed}× speed"));
        g.perform(hit(&g, button.rect.center()).unwrap());
    }
    assert_eq!(g.speed, 1);
    g.view.state.deliveries.push(isle_rules::Delivery {
        tick: 3 * HZ,
        ..default()
    });
    for room in [Room::Practice, Room::Guest] {
        g.room = room;
        let items = layout(&g);
        let arrival = items.iter().find(|i| i.content == "1 inbound").unwrap();
        assert!(arrival.action.is_none() && hit(&g, arrival.rect.center()).is_none());
        assert_eq!(
            items.iter().any(|i| i.action == Some(Action::Pause)),
            room == Room::Practice
        );
    }
}

#[test]
fn ground_fire_and_unload_at_share_the_bottom_row_for_mixed_selections() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Starter);
    g.perform(Action::Vote);
    let plane = Unit {
        kind: catalog()
            .units
            .iter()
            .position(|d| d.category == "AIR")
            .unwrap(),
        hp: 10.,
        id: g.state().next_id,
        ..default()
    };
    g.selected.push(plane.id);
    g.view.state.units.push(plane);
    for size in [vec2(1280., 720.), vec2(1280., 1563.)] {
        g.size = size;
        let items = layout(&g);
        let mut icons = Vec::new();
        for (mode, name) in [
            (Mode::Move, "Move"),
            (Mode::AttackGround, "Fire ground"),
            (Mode::UnloadAt, "Unload at"),
        ] {
            let mut matches = items
                .iter()
                .filter(|i| i.action == Some(Action::Mode(mode)));
            let item = matches.next().unwrap_or_else(|| panic!("missing {name}"));
            assert!(matches.next().is_none());
            assert!(
                toolbar_area(&g).contains(item.rect.center()),
                "{name} outside toolbar"
            );
            assert!(item.rect.width() >= 48. && item.rect.height() >= 48.);
            assert_eq!(item.caption(), name);
            assert!(hit(&g, item.rect.center()) == item.action);
            let icon = item.icon.unwrap();
            assert!(!icons.contains(&icon) && icon != icons::Icon::Unload);
            icons.push(icon);
        }
        let row: Vec<_> = items
            .iter()
            .filter(|i| i.icon.is_some() && toolbar_area(&g).contains(i.rect.center()))
            .collect();
        assert_eq!(row.len(), 12);
        assert!(row.windows(2).all(|w| w[0].rect.max.x <= w[1].rect.min.x));
        assert!(row.last().unwrap().rect.max.x <= toolbar_area(&g).max.x);
        g.cursor = Some(
            row.iter()
                .find(|i| i.caption() == "Unload at")
                .unwrap()
                .rect
                .center(),
        );
        assert!(layout(&g).iter().any(|i| i.content.contains("eligible")));
    }
}

#[test]
fn ground_and_unload_at_require_a_weapon_and_passengers_or_a_queued_pickup() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    g.view.state.units = vec![Unit {
        kind: catalog()
            .units
            .iter()
            .position(|d| d.id == "sdf_transport_truck")
            .unwrap(),
        hp: 10.,
        id: 1,
        ..default()
    }];
    g.selected = vec![1];
    for (mode, name, why) in [
        (Mode::AttackGround, "Fire ground", "No ground weapon"),
        (Mode::UnloadAt, "Unload at", "No troops aboard"),
    ] {
        let items = layout(&g);
        let item = items.iter().find(|i| i.caption() == name).unwrap();
        assert!(item.disabled && item.action.is_none());
        g.cursor = Some(item.rect.center());
        assert_eq!(g.blocked_reason(Action::Mode(mode)), why);
        assert!(layout(&g).iter().any(|i| i.content == why));
    }
    g.view.state.units[0].orders.push(Command::Pickup(2));
    assert!(g.toolbar_enabled(Action::Mode(Mode::UnloadAt)));
    g.selected.clear();
    g.buying = Some(0);
    for mode in [Mode::AttackGround, Mode::UnloadAt] {
        assert!(!g.toolbar_enabled(Action::Mode(mode)));
    }
}

#[test]
fn minimap_gate_numbers_draw_above_the_viewport() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    let mut layout = Layout::default();
    layout.minimap(&g);
    let edge = layout.0.iter().rposition(|i| i.fill == MUTED).unwrap();
    for gate in 1..=g.map().entries[g.team()].len() {
        assert!(
            layout.0[edge + 1..]
                .iter()
                .any(|i| i.content == gate.to_string())
        );
    }
}

#[test]
fn minimap_shades_the_map_below_markers_only_when_enabled() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.fog_texture = Some(Handle::default());
    for enabled in [true, false] {
        g.settings.fog = enabled;
        let mut layout = Layout::default();
        layout.minimap(&g);
        let base = layout
            .0
            .iter()
            .position(|item| item.minimap.is_some())
            .unwrap();
        let layer = layout.0.iter().position(|item| item.fog.is_some());
        assert_eq!(layer, enabled.then_some(base + 1));
        if let Some(index) = layer {
            assert_eq!(layout.0[index].rect, layout.0[base].rect);
            assert!(index + 1 < layout.0.len());
        }
    }
}

#[test]
fn minimap_uses_a_single_background_for_the_full_road_network() {
    for id in 0..maps::COUNT {
        let mut g = Game {
            board: id,
            ..default()
        };
        g.launch(Room::Practice);
        let mut layout = Layout::default();
        layout.minimap(&g);
        assert_eq!(
            layout
                .0
                .iter()
                .filter(|item| item.minimap == Some(id))
                .count(),
            1
        );
        assert!(
            layout.0.len() < 40,
            "static map geometry took {} UI nodes",
            layout.0.len()
        );
    }
}

#[test]
fn relay_warnings_show_the_position_and_focus_it_from_offscreen() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    let pos = [-2000., -5200.];
    g.zoom = g.zoom_for_width(1500.);
    g.focus_point([0., 0.]);
    let opens = 600 * HZ;
    g.view.state.relay = Some(isle_rules::Relay {
        pos,
        opens,
        until: opens + 300 * HZ,
        ..default()
    });
    for (seconds, title) in [(120, "2 MIN"), (60, "1 MIN"), (7, "INBOUND"), (0, "OPEN")] {
        g.view.state.tick = opens - seconds * HZ + 1;
        let items = layout(&g);
        let warning = items
            .iter()
            .find(|i| i.caption().contains(title) && i.caption().contains("RELAY"))
            .expect("relay warning");
        assert!(warning.caption().contains("North Weir"));
        assert!(hit(&g, warning.rect.center()) == Some(Action::Focus(pos)));
        let marker = items
            .iter()
            .find(|i| i.action == Some(Action::Target(pos)))
            .unwrap();
        assert!(marker.rect.height() >= 30.);
        assert!(
            items
                .iter()
                .any(|i| i.caption() == "R" && i.rect.width() >= 24.)
        );
    }
}

#[test]
fn minimap_camera_outline_does_not_cross_the_relay_at_street_zoom() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    let pos = [-2000., -5200.];
    g.view.state.relay = Some(isle_rules::Relay { pos, ..default() });
    g.zoom = g.zoom_for_width(440.);
    g.focus_point(pos);
    let mut mini = Layout::default();
    mini.minimap(&g);
    let pin = mini.0.iter().position(|i| i.caption() == "R").unwrap();
    let letter = mini.0[pin].rect.inflate(-6.);
    assert!(
        mini.0[pin + 1..]
            .iter()
            .all(|i| i.rect.intersect(letter).is_empty())
    );
}

#[test]
fn offscreen_relay_shortcut_stays_clear_of_the_roster_and_minimap() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    g.zoom = g.zoom_for_width(1500.);
    g.focus_point([0., 0.]);
    for x in [-8000., 8000.] {
        for y in [-8000., 8000.] {
            let pos = [x, y];
            g.view.state.relay = Some(isle_rules::Relay { pos, ..default() });
            let items = layout(&g);
            let shortcut = items
                .iter()
                .find(|i| i.action == Some(Action::Target(pos)))
                .expect("offscreen recovery relay");
            assert!(hit(&g, shortcut.rect.center()) == shortcut.action);
            g.cursor = Some(shortcut.rect.center());
            for (team, action) in [
                (g.team(), "Pull zones 500 m"),
                (1 - g.team(), "Deny zone shift"),
            ] {
                g.view.state.relay.as_mut().unwrap().beneficiary = Some(team);
                let hovered = layout(&g);
                let item = hovered
                    .iter()
                    .find(|i| i.action == shortcut.action)
                    .unwrap();
                assert_eq!(item.rect, shortcut.rect);
                assert_eq!(item.caption(), action);
            }
            g.cursor = None;
            assert!(
                tactical_panels(&g)
                    .iter()
                    .all(|&panel| panel.intersect(shortcut.rect).is_empty())
            );
        }
    }
}

#[test]
fn commander_in_open_margin_remains_selectable() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    g.perform(Action::Clear);
    g.zoom = g.zoom_for_width(1500.);
    g.focus_point([-8000., 0.]);
    g.view.state.units = vec![Unit {
        id: 1,
        hp: 8.,
        kind: catalog()
            .units
            .iter()
            .position(|k| k.id == "sdf_command_squad")
            .unwrap(),
        ..default()
    }];
    for size in [vec2(1280., 720.), vec2(1920., 1080.)] {
        g.size = size;
        let panels = tactical_panels(&g);
        let minimap = panels[2];
        for anchor in [
            vec2(80., size.y * 0.7),
            vec2(minimap.min.x - 3., minimap.center().y),
            vec2(size.x * 0.5, size.y - 8.),
        ] {
            g.view.state.units[0].pos = g.ground(anchor);
            let items = layout(&g);
            let badge = items
                .iter()
                .find(|i| i.action == Some(Action::Select(1)))
                .expect("badge on unobstructed terrain");
            assert!(anchor.distance(badge.rect.center()) < 48.);
            assert!(panels.iter().all(|&p| p.intersect(badge.rect).is_empty()));
            assert!(hit(&g, badge.rect.center()) == badge.action);
        }
        g.view.state.units[0].pos = g.ground(minimap.center());
        assert!(
            !layout(&g)
                .iter()
                .any(|i| i.action == Some(Action::Select(1)))
        );
    }
}

#[test]
fn tactical_badge_keeps_team_strength_visible_and_clickable_on_selection() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    let pos = [-8020., 0.];
    g.zoom = g.zoom_for_width(1500.);
    g.focus_point(pos);
    let kind = catalog()
        .units
        .iter()
        .position(|u| u.id == "sdf_bastion_mbt")
        .unwrap();
    g.view.state.units = vec![Unit {
        id: 3,
        kind,
        pos,
        hp: catalog().units[kind].hp / 2.,
        morale: 100.,
        ..default()
    }];
    for selected in [false, true] {
        g.selected = if selected { vec![3] } else { Vec::new() };
        let items = layout(&g);
        let tag = items
            .iter()
            .find(|i| i.action == Some(Action::Select(3)))
            .unwrap();
        assert_eq!(tag.content, "TNK");
        assert_eq!(tag.ink, if selected { GOLD } else { TEAM[0] });
        let meter = items
            .iter()
            .find(|i| i.fill == TEAM[0] && tag.rect.contains(i.rect.center()))
            .expect("strength meter inside the unit button");
        assert!(meter.rect.height() <= 2.);
        assert!((meter.rect.width() - tag.rect.width() * 0.5).abs() <= 1.);
        assert!(hit(&g, meter.rect.center()) == tag.action);
    }
}

#[test]
fn empty_ammo_and_active_service_share_one_pulsing_badge_icon() {
    use icons::Icon;
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    let pos = [-8020., 0.];
    g.zoom = g.zoom_for_width(480.);
    g.focus_point(pos);
    let kind = catalog()
        .units
        .iter()
        .position(|u| u.id == "sdf_tremor_cannon")
        .unwrap();
    g.view.state.units = vec![Unit {
        id: 3,
        kind,
        pos,
        hp: 1.,
        morale: 100.,
        ammo: vec![0],
        ..default()
    }];
    let read = |g: &Game| {
        let mut items = Layout::default();
        items.markers(g);
        let tag = items
            .0
            .iter()
            .find(|i| i.action == Some(Action::Select(3)))
            .unwrap();
        let mut alerts = items.0.iter().filter(|i| {
            matches!(i.icon, Some(Icon::Ammo | Icon::Health | Icon::Fuel))
                && tag.rect.contains(i.rect.center())
        });
        let alert = alerts.next().map(|i| (i.icon.unwrap(), i.ink, i.rect));
        assert!(alerts.next().is_none());
        alert
    };
    let (icon, tint, rect) = read(&g).expect("empty artillery needs an ammo warning");
    assert_eq!(icon, Icon::Ammo);
    assert!(hit(&g, rect.center()) == Some(Action::Select(3)));
    g.view.state.tick = HZ / 2;
    assert_ne!(read(&g).unwrap().1, tint);
    g.view.state.units[0].supply = 1;
    g.view.state.tick = 0;
    let (icon, receiving, slot) = read(&g).unwrap();
    assert_eq!((icon, slot), (Icon::Ammo, rect));
    assert_ne!(receiving, tint);
    g.view.state.tick = HZ;
    assert_eq!(read(&g), Some((Icon::Health, receiving, rect)));
    g.view.state.units[0].team = 1;
    assert!(read(&g).is_none());
    g.view.state.units[0].team = 0;
    g.view.state.units[0].supply = 0;
    g.view.state.units[0].ammo[0] = 1;
    assert!(read(&g).is_none());
    let truck = &mut g.view.state.units[0];
    truck.kind = catalog()
        .units
        .iter()
        .position(|u| u.id == "support_truck")
        .unwrap();
    truck.ammo.clear();
    truck.refill_ticks = 1;
    assert_eq!(read(&g).unwrap().0, Icon::Fuel);
    g.view.state.units[0].refill_ticks = 0;
    assert!(read(&g).is_none());
}

#[test]
fn allied_supply_badges_fill_from_the_bottom_even_with_health_hidden() {
    use logistics::SUPPLY_ORANGE;
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    g.settings.health_bars = crate::settings::HealthBars::Never;
    let pos = [-8020., 0.];
    for (name, owner, team, width, fraction) in [
        ("support_truck_small", 0, 0, 480., Some(1.)),
        ("support_truck_heavy", 0, 0, 480., Some(0.5)),
        ("support_truck", 0, 0, 480., Some(1.)),
        ("support_heli", 2, 0, 480., Some(0.5)),
        ("support_fob", 2, 0, 480., Some(0.)),
        ("support_truck", 2, 0, 6000., Some(0.5)),
        ("support_truck", 1, 1, 480., None),
        ("sdf_bastion_mbt", 0, 0, 480., None),
    ] {
        g.zoom = g.zoom_for_width(width);
        g.focus_point(pos);
        let kind = catalog().units.iter().position(|u| u.id == name).unwrap();
        let data = &catalog().units[kind];
        g.view.state.units = vec![Unit {
            id: 3,
            kind,
            owner,
            team,
            pos,
            hp: data.hp,
            morale: 100.,
            supply_points: (data.supply_capacity as f32 * fraction.unwrap_or(1.)) as u32,
            ..default()
        }];
        let items = layout(&g);
        let tag = items
            .iter()
            .find(|i| i.action == Some(Action::Select(3)))
            .unwrap();
        let blocks = |colour| {
            items.iter().filter(move |i| {
                i.fill == colour && tag.rect.contains(i.rect.center()) && i.content.is_empty()
            })
        };
        let tracks: Vec<_> = blocks(RULE).collect();
        let Some(fraction) = fraction else {
            assert!(
                tracks.is_empty() && blocks(SUPPLY_ORANGE).next().is_none(),
                "{name}"
            );
            continue;
        };
        let section = if name == "support_fob" { 800 } else { 100 };
        assert_eq!(
            tracks.len(),
            data.supply_capacity.div_ceil(5 * section) as usize,
            "{name}"
        );
        let mut remaining = g.view.state.units[0].supply_points;
        let mut sections = 0;
        for track in tracks {
            assert!(track.rect.max.x <= tag.rect.min.x + tag.text_inset);
            assert!(hit(&g, track.rect.center()) == tag.action);
            let marks = blocks(INK)
                .filter(|i| {
                    track
                        .rect
                        .contains(vec2(track.rect.center().x, i.rect.center().y))
                        && i.rect.height() == 1.
                })
                .count();
            sections += marks + 1;
            let fill = blocks(SUPPLY_ORANGE).find(|i| i.rect.max == track.rect.max);
            assert_eq!(fill.is_some(), remaining > 0);
            if let Some(fill) = fill {
                assert!(fill.rect.height() <= track.rect.height());
            }
            remaining = remaining.saturating_sub(5 * section);
        }
        assert_eq!(sections, data.supply_capacity.div_ceil(section) as usize);
        let height = |colour| blocks(colour).map(|i| i.rect.height()).sum::<f32>();
        assert!((height(SUPPLY_ORANGE) - height(RULE) * fraction).abs() < 0.01);
    }
}

#[test]
fn moving_zone_label_and_minimap_follow_the_flag_but_orders_use_the_destination() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    let original = g.map().zones[5].pos;
    g.zoom = g.zoom_for_width(6400.);
    g.focus_point(original);
    let captured = 615 * HZ;
    for (side, shift) in [(0, -1), (1, 1)] {
        g.view.state.zone_shift = shift;
        let dest = g.map().zones[5].pos;
        g.view.state.relay = Some(isle_rules::Relay {
            side: Some(side),
            resolved: true,
            until: captured + isle_rules::RELAY_SLIDE_TICKS + isle_rules::RELAY_RESULT_TICKS,
            pos: [-2500., 0.],
            ..default()
        });
        for (elapsed, fraction) in [(0, 0.), (15 * HZ, 0.5), (30 * HZ, 1.)] {
            g.view.state.tick = captured + elapsed;
            let expected = Vec2::from(original).lerp(dest.into(), fraction);
            let items = layout(&g);
            let direction = if side == 0 { "WEST" } else { "EAST" };
            let verb = if fraction < 1. { "MOVING" } else { "MOVED" };
            assert!(items.iter().any(|i| {
                i.caption().contains(verb)
                    && i.caption().contains(direction)
                    && (fraction == 1. || i.caption().contains(&format!("{} s", 30 - elapsed / HZ)))
                    && i.action == Some(Action::Focus(dest))
            }));
            let label = items
                .iter()
                .find(|i| i.action == Some(Action::Target(dest)))
                .unwrap();
            assert!((label.rect.center().x - g.project(expected.into()).x).abs() < 0.1);
            assert!(hit(&g, label.rect.center()) == Some(Action::Target(dest)));
            let map = mini(&g);
            let pin = map.center() + expected * map.width() / g.map().size;
            assert!(
                items
                    .iter()
                    .any(|i| i.rect.size() == Vec2::splat(10.)
                        && i.rect.center().distance(pin) < 0.1)
            );
        }
    }
}

#[test]
fn fighting_for_a_flag_keeps_the_same_target_and_a_clickable_meter() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    let pos = g.map().zones[5].pos;
    g.zoom = g.zoom_for_width(12_000.);
    g.focus_point(pos);
    let button = |items: &[Item]| {
        items
            .iter()
            .find(|i| i.action == Some(Action::Target(pos)))
            .unwrap()
            .rect
    };
    let before = button(&layout(&g));
    g.view.state.zones[5].contested = true;
    assert_eq!(button(&layout(&g)), before);
    g.view.state.zones[5].contested = false;
    g.view.state.zones[5].capturing = Some(0);
    g.view.state.zones[5].progress = 0.5;
    let items = layout(&g);
    let meter = items
        .iter()
        .find(|i| before.contains(i.rect.center()) && i.fill == TEAM[0])
        .expect("capture meter inside flag button");
    assert!(meter.rect.height() <= 2.);
    assert!(hit(&g, meter.rect.center()) == Some(Action::Target(pos)));
}

#[test]
fn objective_and_command_badge_remain_clickable_by_a_banner_and_field_edge() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    let pos = g.map().zones[5].pos;
    g.zoom = g.zoom_for_width(12_000.);
    g.focus_point(pos);
    g.feedback.update(&g.view.state, 0, 0.);
    g.view.state.zones[5].owner = Some(g.team());
    g.feedback.update(&g.view.state, 0, 0.);
    let banner = alert::area(&g).unwrap();
    g.focus.y += (g.project(pos).y - banner.center().y - 46.) * g.span() / (0.8 * g.size.x);
    // With the roster folded, the map now extends all the way to the screen edge.
    let field = g.map_viewport();
    let at_edge = g.ground(vec2(field.min.x + 4., g.size.y * 0.5));
    g.view.state.units = vec![Unit {
        pos: at_edge,
        id: 32,
        kind: catalog()
            .units
            .iter()
            .position(|u| u.id == "sdf_command_squad")
            .unwrap(),
        hp: 8.,
        ..default()
    }];
    let items = layout(&g);
    for act in [Action::Target(pos), Action::Select(32)] {
        let button = items
            .iter()
            .find(|i| i.action == Some(act))
            .expect("missing label");
        assert!(hit(&g, button.rect.center()) == Some(act));
        assert_eq!(banner.intersect(button.rect).area(), 0.);
        assert!(field.contains(button.rect.min) && field.contains(button.rect.max));
        assert!(
            tactical_panels(&g)
                .iter()
                .all(|&panel| panel.intersect(button.rect).is_empty())
        );
    }
}

#[test]
fn crowded_helicopters_keep_their_nato_symbols_when_labels_do_not_fit() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    g.perform(Action::Clear);
    g.zoom = g.zoom_for_width(12_000.);
    g.focus_point([-5000., 1400.]);
    let kind = catalog()
        .units
        .iter()
        .position(|u| u.id == "sdf_falcon_gunship_at")
        .unwrap();
    let center = g.field_rect().center();
    g.view.state.units = (1..=10)
        .map(|id| Unit {
            id,
            kind,
            hp: catalog().units[kind].hp,
            morale: 100.,
            pos: g.ground(center + vec2(10., 1.5) * (id as f32 - 5.5)),
            ..default()
        })
        .collect();
    let mut markers = Layout::default();
    markers.markers(&g);
    let labels = markers.0.iter().filter(|i| i.content == "HEL").count();
    assert!(
        (1..g.state().units.len()).contains(&labels),
        "labels {labels} at zoom {}",
        g.zoom
    );
    let symbols: Vec<_> = markers
        .0
        .iter()
        .filter(|i| i.icon == Some(Icon::NatoAviation))
        .collect();
    assert_eq!(symbols.len(), g.state().units.len());
    for u in &g.state().units {
        let anchor = crate::field::unit_anchor(&g, u, u.pos);
        assert_eq!(g.waypoint(anchor), Some(u.id));
        let symbol = symbols
            .iter()
            .find(|s| {
                s.rect.center().distance(anchor) < 0.01 || s.action == Some(Action::Select(u.id))
            })
            .unwrap();
        if symbol.rect.center().distance(anchor) > 0.01 {
            assert!(hit(&g, symbol.rect.center()) == Some(Action::Select(u.id)));
            assert!(
                markers
                    .0
                    .iter()
                    .any(|i| i.fill == TEAM[u.team] && i.rect.center().distance(anchor) < 0.01)
            );
        }
        assert_eq!(symbol.ink, TEAM[u.team]);
        assert!(hit(&g, anchor).is_none(), "use normal map picking");
        assert!(
            markers
                .0
                .iter()
                .filter(|i| i.content == "HEL")
                .all(|i| i.rect.intersect(symbol.rect).is_empty())
        );
    }
}

#[test]
fn crowded_flag_keeps_commanders_selection_and_routing_ahead_of_riflemen() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    let pos = g.map().zones[5].pos;
    let unit = |id, name: &str| Unit {
        id,
        pos,
        hp: 4.,
        morale: 100.,
        kind: catalog().units.iter().position(|u| u.id == name).unwrap(),
        ..default()
    };
    let mut passenger = unit(33, "sdf_command_squad");
    passenger.mounted = Some(32);
    let mut routed = unit(35, "sdf_trooper");
    routed.routing = true;
    let units = &mut g.view.state.units;
    *units = (1..31).map(|id| unit(id, "sdf_trooper")).collect();
    units.extend([
        unit(31, "sdf_command_squad"),
        unit(32, "sdf_centurion_apc"),
        passenger,
        unit(34, "sdf_trooper"),
        routed,
    ]);
    g.selected = vec![34];
    for size in [vec2(1280., 720.), vec2(1440., 810.), vec2(1280., 1563.)] {
        g.size = size;
        for zoom in [1., g.zoom_for_width(12_000.)] {
            g.zoom = zoom;
            g.focus_point(pos);
            let items = layout(&g);
            let flag = items
                .iter()
                .find(|i| i.action == Some(Action::Target(pos)))
                .unwrap();
            for badge in items
                .iter()
                .filter(|i| matches!(i.action, Some(Action::Select(_))))
            {
                assert!(flag.rect.intersect(badge.rect).is_empty());
            }
            let mut labels = Vec::<Rect>::new();
            for (id, name) in [(31, "CMD"), (32, "CMD+"), (34, "INF"), (35, "!")] {
                let item = items
                    .iter()
                    .find(|i| i.action == Some(Action::Select(id)))
                    .unwrap_or_else(|| panic!("{name} missing at {size:?}, zoom {zoom}"));
                assert_eq!(item.content, name);
                assert!(labels.iter().all(|r| r.intersect(item.rect).area() == 0.));
                assert!(hit(&g, item.rect.center()) == item.action);
                labels.push(item.rect);
            }
        }
    }
}

#[test]
fn direct_attack_status_identifies_cover_and_yields_to_suppression() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    g.selected = vec![1];
    let [x, z] = g.atlas_position(-24., -38.4);
    let tank = |id, name: &str, pos, owner| Unit {
        id,
        owner,
        pos,
        team: owner,
        kind: catalog().units.iter().position(|u| u.id == name).unwrap(),
        hp: 9.,
        morale: 100.,
        ammo: vec![10, 10],
        ..default()
    };
    g.view.state.units = vec![
        tank(1, "sdf_bastion_mbt", [x - 145., z], 0),
        tank(2, "vanguard_hunter_tank", [x + 145., z], 1),
        tank(3, "sdf_bastion_mbt", [x + 150., z], 0),
    ];
    g.view.state.units[0].orders = vec![Command::Attack(2)];
    let shows = |g: &Game, text: &str| layout(g).iter().any(|i| i.content.starts_with(text));
    assert!(shows(&g, "Shot blocked"));
    g.view.state.units[0].path.push([x - 145., z + 10.]);
    assert!(shows(&g, "Repositioning"));
    g.view.state.units[0].morale = 15.;
    assert!(shows(&g, "Suppressed") && !shows(&g, "Repositioning"));
    g.view.state.units[0].morale = 100.;
    g.view.state.units.remove(1);
    assert!(!shows(&g, "Shot blocked") && !shows(&g, "Repositioning"));
}

#[test]
fn suppression_marks_an_armed_unit_only_while_firing_is_blocked() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    let pos = [-8020., 0.];
    g.zoom = g.zoom_for_width(1500.);
    g.focus_point(pos);
    g.selected = vec![4];
    let kind = catalog()
        .units
        .iter()
        .position(|u| u.id == "sdf_bastion_mbt")
        .unwrap();
    g.view.state.units = vec![Unit {
        id: 4,
        kind,
        pos,
        hp: 8.,
        ..default()
    }];
    for (level, routing, status, badge) in [
        (20.1, false, "Holding", "TNK"),
        (20., false, "Suppressed", "SUP"),
        (20.1, false, "Holding", "TNK"),
        (0., true, "Routing", "!"),
    ] {
        g.view.state.units[0].morale = level;
        g.view.state.units[0].routing = routing;
        let items = layout(&g);
        assert!(
            items.iter().any(|i| i.content.starts_with(status)),
            "{status}"
        );
        assert!(
            items
                .iter()
                .any(|i| i.content == badge && i.action == Some(Action::Select(4)))
        );
        assert_eq!(
            items.iter().any(|i| i.content.contains("Cannot fire")),
            status == "Suppressed"
        );
    }
}

#[test]
fn commander_inside_flag_explains_why_capture_has_not_started() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Starter);
    g.perform(Action::Vote);
    let pos = g.map().nearby_ground(g.map().zones[0].pos).unwrap();
    let unit = |id, name: &str| Unit {
        id,
        pos,
        hp: 4.,
        morale: 100.,
        kind: catalog().units.iter().position(|u| u.id == name).unwrap(),
        ..default()
    };
    let mut commander = unit(1, "sdf_command_squad");
    commander.mounted = Some(2);
    g.view.state.units = vec![
        commander,
        unit(2, "sdf_centurion_apc"),
        unit(3, "sdf_trooper"),
    ];
    g.selected = vec![2, 3];
    assert!(capture_status(&g).unwrap().1 == Some(Action::Select(2)));
    g.perform(Action::Select(2));
    g.view.state.units[1].pos = g.map().entries[g.team()][0];
    assert!(capture_status(&g).is_none());
    g.view.state.units[1].pos = pos;
    for size in [vec2(1280., 720.), vec2(1440., 810.), vec2(1280., 1563.)] {
        g.size = size;
        let items = layout(&g);
        let unload = items
            .iter()
            .find(|i| i.content.contains("Unload CMD"))
            .unwrap();
        assert!(unload.action == Some(Action::Command(Command::Unload)));
        assert!(unload.rect.max.cmple(size).all());
        assert_eq!(unload.rect.intersect(g.field_rect()).area(), 0.);
        assert!(
            items
                .iter()
                .filter(|i| i.action.is_some() && i.rect != unload.rect)
                .all(|i| i.rect.intersect(unload.rect).area() == 0.)
        );
    }

    g.view.state.units[0] = unit(1, "sdf_command_lift");
    g.perform(Action::Select(1));
    g.view.state.units[0].orders = vec![Command::Move(pos)];
    assert!(capture_status(&g).unwrap().1 == Some(Action::Command(Command::Stop)));
    g.view.state.units[0].orders.clear();
    g.view.state.units[0].landing_ticks = HZ;
    assert!(capture_status(&g).unwrap().0.contains("1s"));
    g.view.state.units[0].landing_ticks = isle_rules::LANDING_TICKS;
    g.view.state.units[0].routing = true;
    assert!(capture_status(&g).unwrap().0.contains("Routing"));
    g.view.state.units[0].routing = false;
    g.view.state.zones[0].contested = true;
    assert!(capture_status(&g).unwrap().0.contains("Contested"));
    g.view.state.zones[0].contested = false;
    g.view.state.zones[0].capturing = Some(g.team());
    g.view.state.zones[0].progress = 0.5;
    assert!(capture_status(&g).unwrap().0.contains("50%"));
}

#[test]
fn compact_titles_preserve_unit_and_transport_variants() {
    let mut seen = std::collections::HashSet::new();
    for (i, unit) in catalog().units.iter().enumerate() {
        let title = card_title(i);
        assert!(title.chars().count() <= 17, "{title}");
        let faction = unit.id.split('_').next().unwrap();
        assert!(seen.insert((faction, title)), "{title}");
    }
}

#[test]
fn responsive_picking_matches_the_visible_controls_on_both_layouts() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Starter);
    g.perform(Action::ResetView);
    for size in [vec2(1280., 800.), vec2(1920., 1200.)] {
        g.size = size;
        for overlay in [
            None,
            Some(Action::Menu),
            Some(Action::Airwing),
            Some(Action::Guide(Some(2))),
        ] {
            if let Some(action) = overlay {
                g.perform(action);
            }
            let items = layout(&g);
            let buttons = items
                .iter()
                .filter(|i| i.action.is_some())
                .collect::<Vec<_>>();
            assert!(!buttons.is_empty());
            for item in &buttons {
                let p = item.rect.center();
                let top = buttons.iter().rev().find(|i| i.rect.contains(p)).unwrap();
                assert!(
                    hit(&g, p) == top.action,
                    "dropped {} at {p} on {size}",
                    top.content
                );
            }
            g.confirm = false;
            g.airwing = false;
            g.guide = None;
        }
    }
}

#[test]
fn pending_reinforcements_show_the_next_destination_on_the_minimap() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Starter);
    g.perform(Action::Vote);
    let pos = g.map().zones[0].pos;
    g.view.state.deliveries.push(isle_rules::Delivery {
        pos,
        tick: 99,
        ..default()
    });
    let mut l = Layout::default();
    l.minimap(&g);
    let marker = l.0.iter().find(|i| i.content == "◇").unwrap();
    let m = mini(&g);
    let expected = m.center() + Vec2::from(pos) * m.width() / g.map().size;
    assert!(marker.rect.contains(expected) && marker.action.is_none());
}

#[test]
fn order_hints_follow_the_selection() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Starter);
    g.perform(Action::Vote);
    for has_selection in [true, false] {
        for size in [vec2(1280., 720.), vec2(1265., 1545.)] {
            g.size = size;
            let mut layout = Layout::default();
            layout.board(&g);
            assert!(!layout.0.iter().any(|i| i.content.contains("Plan wave")));
            for title in ["Stop", "Dig in"] {
                assert_eq!(
                    layout.0.iter().any(|item| item.content == title),
                    has_selection
                );
            }
            assert!(layout.0.iter().all(|item| {
                !item.content.contains("WASD") && item.action != Some(Action::All)
            }));
        }
        g.perform(Action::Clear);
    }
}

#[test]
fn settlement_names_and_roles_are_visible_on_wide_and_tall_screens() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Clear);
    for size in [vec2(1280., 720.), vec2(1280., 1563.)] {
        g.size = size;
        g.zoom = g.zoom_for_width(3200.);
        g.focus_point(g.map().buildings[1].pos);
        let centre = mini(&g).center();
        let at = |id: usize| {
            centre + Vec2::from(g.map().buildings[id].pos) * mini(&g).width() / g.map().size
        };
        let village = at(1);
        let hub = at(17);
        let city_edge = at(23) + vec2(0., 2.8);
        for (cursor, expected) in [
            (
                Some(g.field_rect().center()),
                ["Barley Cross", "Grain village"],
            ),
            (Some(village), ["Barley Cross", "Grain village"]),
            (Some(hub), ["Weirbridge", "Market town"]),
            (Some(city_edge), ["Kingsreach", "Financial city"]),
            (None, ["Barley Cross", "Grain village"]),
        ] {
            g.cursor = cursor;
            let mut hud = Layout::default();
            hud.board(&g);
            for label in expected {
                assert!(
                    hud.0.iter().any(|i| i.content == label),
                    "missing {label} on {size}"
                );
            }
        }
    }
}

#[test]
fn green_fold_barn_and_village_show_distinct_households_and_fields() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    let map = g.map();
    let id = map
        .buildings
        .iter()
        .position(|b| b.name == "Green Fold")
        .unwrap();
    let scenery = maps::scenery(g.map_id());
    let land = scenery.districts(g.map_id()).farmland(id);
    let scale = map.size / scenery.size;
    for (yard, fields) in land.yards.iter().zip([21, 6, 5, 9, 6, 6]) {
        let [house, barn, shed] = yard.buildings();
        for p in [
            house.centre,
            barn.centre,
            shed.centre,
            yard.centre,
            yard.bins().0,
        ] {
            let farm = inspect_ground(&g, p * scale, false).unwrap();
            assert_eq!(farm.title, "Green Fold");
            assert_eq!(farm.kind, "Dairy farm");
            assert_eq!(farm.detail, format!("1 home  ·  {fields} fields"));
            assert_eq!(farm.note, "Water  ·  Upper Weir");
        }
    }
    for radar in [false, true] {
        let village = inspect_ground(&g, map.buildings[id].pos.into(), radar).unwrap();
        assert_eq!(village.kind, "Dairy village");
        assert_eq!(village.detail, "5 village homes · 6 farmhouses");
        assert_eq!(village.note, "88 fields · Water · Upper Weir");
    }
}

#[test]
fn inspecting_a_damaged_roof_shows_when_a_heavy_hit_is_needed() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Clear);
    let roof = g.map().buildings[0].pos;
    g.zoom = g.zoom_for_width(260.);
    g.focus_point(roof);
    g.cursor = Some(g.project(roof));
    let hp = g.state().building(0).unwrap().max_hp;
    for (health, tiers, locked) in [(hp * 0.75 + 1., "4/4", true), (hp * 0.75, "3/4", false)] {
        g.sim.as_mut().unwrap().buildings[0] = health;
        g.sync();
        let place = inspected_place(&g).unwrap();
        assert!(place.detail.contains(tiers), "{}", place.detail);
        assert_eq!(place.note == "Heavy hit required", locked);
    }
}

#[test]
fn atlas_inspector_identifies_supply_fields_parks_and_freight() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Clear);
    let map = g.map();
    for (point, label) in [
        (g.map().buildings[1].pos, "fields"),
        (map.buildings[22].pos, map.supply(22).name),
        (g.atlas_position(-27.48, 4.872), "Kingsreach"),
        (map.parks[0].centre(map.size / 100.), map.parks[0].name),
        (
            map.reservoirs[0].centre(map.size / 100.),
            map.reservoirs[0].name,
        ),
        (g.atlas_position(0.4, -1.7), "Steel"),
        (g.atlas_position(-16.6, -47.), "North line"),
    ] {
        g.zoom = g.zoom_for_width(2000.);
        g.focus_point(point);
        g.cursor = Some(g.field_rect().center());
        let mut hud = Layout::default();
        hud.board(&g);
        assert!(!hud.0.iter().any(|i| i.content.contains("1 other places")));
        assert!(
            hud.0.iter().any(|i| i.content.contains(label)),
            "missing {label} at {point:?}"
        );
    }
}

#[test]
fn terrain_inspection_marks_the_wreck_and_its_infantry_cover() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.view.state.phase = Phase::Playing;
    g.view.state.tick = 120 * HZ;
    let pos = [-8600., -200.];
    g.view.state.wrecks.push(isle_rules::Wreck {
        id: 10,
        kind: catalog()
            .units
            .iter()
            .position(|u| u.id == "sdf_bastion_mbt")
            .unwrap(),
        pos,
        ..default()
    });
    g.zoom = g.zoom_for_width(480.);
    g.focus_point(pos);
    g.cursor = Some(g.project(pos));
    let mut hud = Layout::default();
    hud.terrain_readout(&g);
    for text in ["Wreck · infantry cover", "64/64 HP · vehicles detour"] {
        assert!(hud.0.iter().any(|item| item.content == text), "{text}");
    }
    let site = inspect_ground(&g, pos.into(), false).unwrap();
    assert_eq!(site.title, "Vehicle wreck");
    assert!(site.detail.contains("64/64 HP"));
    g.view.state.wrecks[0].hp = 6.5;
    assert!(
        inspect_ground(&g, pos.into(), false)
            .unwrap()
            .detail
            .contains("7/64 HP")
    );
    g.view.state.wrecks.clear();
    assert!(inspect_ground(&g, pos.into(), false).is_none_or(|p| p.title != site.title));
}

#[test]
fn buried_water_mains_do_not_intercept_terrain_inspection() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Clear);
    g.zoom = g.zoom_for_width(2000.);
    // Open ground on the old route from Ferry Mere to Ashhaven.
    let p = g.atlas_position(-26.195, 2.575);
    assert!(inspect_ground(&g, p.into(), false).is_none());
}

#[test]
fn command_badges_keep_clear_of_order_receipts_and_diagnostics() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    g.zoom = g.zoom_for_width(1500.);
    g.focus_point([-8000., 0.]);
    g.message("Move destination   ·   Accepted");
    g.diagnostics = Some("Frame timings".into());
    let items = layout(&g);
    let receipt = items
        .iter()
        .find(|item| item.content == g.notice)
        .unwrap()
        .rect;
    let timings = items
        .iter()
        .find(|item| item.rect.size() == vec2(500., 54.))
        .unwrap()
        .rect;
    g.view.state.units = vec![Unit {
        id: 1,
        hp: 8.,
        kind: catalog()
            .units
            .iter()
            .position(|k| k.id == "sdf_command_squad")
            .unwrap(),
        ..default()
    }];
    g.selected = vec![1];
    for panel in [receipt, timings] {
        for offset in 1..70 {
            let y = if panel == receipt {
                g.field_rect().max.y - offset as f32
            } else {
                panel.min.y + offset as f32
            };
            let p = vec2(panel.center().x, y);
            g.view.state.units[0].pos = g.ground(p);
            let items = layout(&g);
            let cmd = items
                .iter()
                .find(|item| item.action == Some(Action::Select(1)))
                .expect("visible commander badge");
            assert_eq!(
                panel.intersect(cmd.rect).area(),
                0.,
                "badge {:?} overlaps {panel:?}",
                cmd.rect
            );
            assert!(hit(&g, cmd.rect.center()) == Some(Action::Select(1)));
        }
    }
}

#[test]
fn digging_badges_show_own_progress_without_displacing_warnings_or_selection() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    g.settings.health_bars = crate::settings::HealthBars::Never;
    g.zoom = g.zoom_for_width(2000.);
    let pos = [-8200., 0.];
    g.focus_point(pos);
    let kind = |name: &str| catalog().units.iter().position(|k| k.id == name).unwrap();
    g.view.state.units = vec![Unit {
        id: 1,
        kind: kind("sdf_trooper"),
        pos,
        hp: 8.,
        morale: 100.,
        orders: vec![Command::DigIn],
        elapsed: isle_rules::DIG_IN_TICKS / 2,
        ..default()
    }];
    let check = |g: &Game, label: &str, progress: bool| {
        let items = layout(g);
        let tag = items
            .iter()
            .find(|i| i.action == Some(Action::Select(1)))
            .unwrap();
        assert_eq!(tag.content, label);
        let meter = items.iter().find(|i| {
            i.fill == GOLD
                && i.rect.width() == tag.rect.width() / 2.
                && tag.rect.contains(i.rect.center())
        });
        assert_eq!(meter.is_some(), progress);
        if let Some(meter) = meter {
            assert!(hit(g, meter.rect.center()) == Some(Action::Select(1)));
        }
    };
    check(&g, "DIG", true);
    g.view.state.units[0].owner = 2;
    check(&g, "INF", false);
    g.view.state.units[0].owner = 0;
    g.view.state.units[0].morale = 20.;
    check(&g, "SUP", true);
    g.view.state.units[0].kind = kind("sdf_command_squad");
    check(&g, "CMD", true);
}

#[test]
fn replay_badges_follow_known_boarding_and_recovery_in_both_directions() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.view.state.phase = Phase::Playing;
    let unit = |id, name: &str, x| Unit {
        id,
        pos: [x, 0.],
        hp: 8.,
        morale: 40.,
        kind: catalog().units.iter().position(|k| k.id == name).unwrap(),
        ..default()
    };
    g.view.state.units = vec![
        unit(1, "sdf_centurion_apc", -8500.),
        unit(2, "sdf_command_squad", -8200.),
        unit(3, "sdf_bastion_mbt", -7900.),
        unit(4, "sdf_trooper", -7700.),
    ];
    g.zoom = g.zoom_for_width(2000.);
    g.focus_point([-8200., 0.]);
    let badges = |g: &Game| {
        layout(g)
            .into_iter()
            .filter(|i| {
                g.field_rect().contains(i.rect.center())
                    && i.rect.height() == 15.
                    && !i.content.is_empty()
            })
            .map(|i| i.content)
            .collect::<Vec<_>>()
    };
    let mut samples = Vec::new();
    for (tick, mounted, morale) in [(0, None, 100.), (HZ, Some(1), 20.), (2 * HZ, None, 21.)] {
        g.view.state.tick = tick;
        g.view.state.units[1].mounted = mounted;
        g.view.state.units[2].morale = morale;
        if tick == HZ {
            let site = isle_rules::Defense {
                pos: g.view.state.units[3].pos,
                heading: 0.,
                heavy: false,
            };
            g.view.state.defenses.push(site);
            g.view.state.buildings.push(site.max_hp());
        }
        g.view.state.units[3].building = (tick == HZ).then_some(g.map().site_count());
        g.view.state.units[3].dug_in = tick == HZ;
        samples.push(badges(&g));
        g.history(0.);
    }
    assert!(samples[1].contains(&"CMD+".into()) && samples[1].contains(&"SUP".into()));
    assert!(samples[1].contains(&"DUG".into()));
    assert_eq!(samples[0], samples[2]);
    g.view.connected = false;
    g.perform(Action::Replay);
    for (step, frame) in [(0, 0), (1, 1), (1, 2), (-1, 1), (-1, 0)] {
        g.perform(Action::Seek(step));
        assert_eq!(badges(&g), samples[frame], "frame {frame}");
        if frame == 1 {
            assert!(
                g.unit(2).is_none(),
                "passenger must not appear on the ground"
            );
        }
    }
}

#[test]
fn fire_control_tracks_the_correct_aircraft_lock_and_reload() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    g.selected = vec![1];
    let kind = |name| catalog().units.iter().position(|d| d.id == name).unwrap();
    g.view.state.units = vec![
        Unit {
            id: 1,
            kind: kind("sdf_manpads"),
            hp: 4.,
            morale: 100.,
            ammo: vec![3],
            timers: vec![0.],
            aim: HZ,
            target: Some(2),
            ..default()
        },
        Unit {
            id: 2,
            team: 1,
            owner: 1,
            pos: [400., 0.],
            hp: 5.,
            kind: kind("vanguard_talon_interceptor"),
            ..default()
        },
    ];
    let shows = |g: &Game, text: &str| layout(g).iter().any(|i| i.content == text);
    assert!(shows(&g, "Locking 32% · 2.1s"));
    g.view.state.units[1].kind = kind("sdf_falcon_gunship_at");
    assert!(shows(&g, "Locked"));
    g.feedback.update(&g.view.state, 0, 0.);
    assert!(
        !g.feedback.lost_lock(1),
        "a completed lock is not a lost lock"
    );
    g.view.state.units[0].timers[0] = 1.25;
    assert!(shows(&g, "Reloading · 1.3s"));
    g.view.state.units[0].morale = 20.;
    assert!(shows(&g, "Suppressed · Cannot fire"));
    g.view.state.units[0].morale = 100.;
    g.view.state.units[0].timers[0] = 0.;
    g.view.state.units[0].orders = vec![Command::Attack(2)];
    g.view.state.units[1].pos = [4000., 0.];
    assert!(shows(&g, "Out of range"));
    g.view.state.units[1].pos = [400., 0.];
    g.view.state.units[1].kind = kind("vanguard_talon_interceptor");
    g.feedback.update(&g.view.state, 0, 0.);
    g.view.state.units.pop();
    let u = &mut g.view.state.units[0];
    u.aim = 0;
    u.target = None;
    u.orders.clear();
    g.view.state.tick += 1;
    g.feedback.update(&g.view.state, 0, 0.);
    assert!(shows(&g, "Lock lost"));
    g.view.state.tick += 2 * HZ;
    g.feedback.update(&g.view.state, 0, 0.);
    assert!(shows(&g, "Ready"));
    assert_eq!(stat_value(&layout(&g), icons::Icon::Accuracy), Some("30%"));
    assert_eq!(stat_value(&layout(&g), icons::Icon::Damage), Some("4 dmg"));
    let goal = [500., 0.];
    g.view.state.units[0].orders = vec![Command::Fast(goal)];
    g.view.state.units[0].path.push(goal);
    assert_eq!(stat_value(&layout(&g), icons::Icon::Accuracy), Some("-"));
}

#[test]
fn next_inbound_shows_gate_and_destination_countdowns_together() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    let s = &mut g.view.state;
    let pos = s.map().zones[5].pos;
    let mut d = isle_rules::Delivery {
        tick: s.tick + 4 * HZ,
        gate: 1,
        pos,
        movement: isle_rules::Travel::Fast,
        ..default()
    };
    let eta = clock(s.delivery_arrival_tick(&d).unwrap() - s.tick);
    s.deliveries.push(d.clone());
    d.tick -= HZ;
    d.pos = s.map().entries[0][1];
    s.deliveries.push(d);
    assert!(
        layout(&g)
            .iter()
            .any(|i| i.content == "Gate 3s · Goal ~00:03")
    );
    g.view.state.deliveries.pop();
    assert!(
        layout(&g)
            .iter()
            .any(|i| i.content == format!("Gate 4s · Goal ~{eta}"))
    );
}

#[test]
fn selected_reinforcement_keeps_a_live_estimate_after_entry() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    let kind = catalog()
        .units
        .iter()
        .position(|u| u.id == "sdf_transport_truck")
        .unwrap();
    let pos = g.map().entries[0][1];
    let dest = g.map().zones[5].pos;
    let path = g.map().route(pos, dest, true);
    g.selected = vec![1];
    g.view.state.units = vec![Unit {
        id: 1,
        pos,
        kind,
        hp: 4.,
        morale: 100.,
        path,
        orders: vec![Command::Fast(dest)],
        ..default()
    }];
    let eta = |g: &Game| {
        layout(g)
            .iter()
            .any(|i| i.content.starts_with("1 SELECTED   ·   ETA ~"))
    };
    g.update_arrival();
    assert!(eta(&g));
    let first = g.arrival.unwrap();
    g.view.state.tick += HZ - 1;
    g.update_arrival();
    assert_eq!(g.arrival.unwrap().measured, first.measured);
    g.view.state.units[0].orders[0] = Command::Reverse(dest);
    g.update_arrival();
    assert!(g.arrival.unwrap().due > first.due);
    g.view.state.units[0].path.clear();
    g.update_arrival();
    assert!(!eta(&g));
}

#[test]
fn fire_control_reports_rounds_between_shots_in_a_burst() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    let mut unit = Unit {
        kind: catalog()
            .units
            .iter()
            .position(|u| u.id == "sdf_bastion_mbt")
            .unwrap(),
        ammo: vec![4, 7],
        timers: vec![1., 0.1],
        weapons: vec![
            default(),
            isle_rules::WeaponState {
                aim: 30,
                required: 30,
                total: 10,
                left: 7,
                ..default()
            },
        ],
        orders: vec![Command::AttackGround([100., 0.])],
        ..default()
    };
    assert_eq!(
        fire_control(&g, &unit),
        Some((icons::Icon::Weapon, "Burst · 7/10 left".into()))
    );
    unit.weapons[1].turning = true;
    assert_eq!(
        fire_control(&g, &unit),
        Some((icons::Icon::Turn, "Turning turret".into()))
    );
}

#[test]
fn fire_control_follows_the_loaded_weapon_that_can_engage() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    let kind = |name| catalog().units.iter().position(|u| u.id == name).unwrap();
    let mut u = Unit {
        id: 1,
        kind: kind("vanguard_fortress_tank"),
        hp: 10.,
        morale: 100.,
        ammo: vec![0, 10, 0],
        timers: vec![0., 0., 0.],
        aim: HZ / 4,
        target: Some(2),
        ..default()
    };
    g.view.state.units = vec![Unit {
        id: 2,
        kind: kind("sdf_nova_fighter_asf"),
        hp: 5.,
        pos: [1100., 0.],
        owner: 1,
        team: 1,
        ..default()
    }];
    assert_eq!(
        fire_control(&g, &u),
        Some((icons::Icon::AimTime, "Aiming 50% · 0.3s".into()))
    );
    u.aim = HZ;
    u.timers[1] = 0.45;
    assert_eq!(
        fire_control(&g, &u),
        Some((icons::Icon::Reload, "Reloading · 0.5s".into()))
    );
    u.target = None;
    u.kind = kind("sdf_manpads");
    u.ammo = vec![3];
    g.view.state.phase = Phase::Lobby;
    assert!(fire_control(&g, &u).is_none());
}

#[test]
fn compact_battle_keeps_the_map_available_between_controls() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    g.perform(Action::Clear);
    for size in [vec2(1280., 720.), vec2(1440., 810.), vec2(1600., 900.)] {
        g.size = size;
        let field = g.field_rect();
        assert!(field.min.y <= 48. && field.height() >= size.y - 126.);
        let items = layout(&g);
        // The lower left of the screen and empty command bar are playable.
        for p in [vec2(80., size.y * 0.7), vec2(size.x / 2., size.y - 30.)] {
            assert!(!panel_at(&g, p), "{p} should accept orders");
        }
        assert!(
            !items
                .iter()
                .any(|i| i.disabled && i.content.contains("Move"))
        );
        assert!(items.iter().any(|i| i.action == Some(Action::Airwing)));
    }
}

#[test]
fn idle_inspector_leaves_the_map_open_below_solo_controls() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    let ui = layout(&g);
    let speed = ui.iter().find(|i| i.action == Some(Action::Speed)).unwrap();
    let below = speed.rect.center() + Vec2::Y * 42.;
    assert!(!panel_at(&g, below));
    assert!(ui.iter().all(|i| !i.rect.contains(below) || i.fill != INK));
}

#[test]
fn unused_space_below_the_inspector_accepts_map_clicks() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    let below = |g: &Game| vec2(g.size.x - 120., hint_top(g) + 12.);
    assert!(!panel_at(&g, below(&g)));
    g.perform(Action::Vote);
    assert!(!panel_at(&g, below(&g)));
    g.perform(Action::Card(g.cards()[0]));
    assert!(!panel_at(&g, below(&g)));
    g.view.state.tick = g.state().regulation() - HZ;
    assert!(panel_at(&g, below(&g)));
}

#[test]
fn starting_empty_keeps_card_actions_in_the_roster() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    let has_card = |g: &Game| {
        layout(g)
            .iter()
            .any(|item| matches!(item.action, Some(Action::Card(_))))
    };
    assert!(!has_card(&g));
    g.perform(Action::Roster);
    assert!(has_card(&g));
}

#[test]
fn compact_roster_folds_without_moving_the_map_or_losing_the_filter() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Starter);
    g.perform(Action::Vote);
    let home = g.project(g.map().zones[0].pos);
    let card = |g: &Game| {
        layout(g)
            .iter()
            .any(|i| matches!(i.action, Some(Action::Card(_))))
    };
    assert!(!card(&g));
    let click = |g: &mut Game, a: Action| {
        let center = layout(g)
            .iter()
            .find(|i| i.action == Some(a))
            .expect("roster action")
            .rect
            .center();
        assert!(hit(g, center) == Some(a));
        g.perform(a);
    };
    click(&mut g, Action::Roster);
    click(&mut g, Action::Category(3));
    assert!(card(&g));
    click(&mut g, Action::Roster);
    assert!(!card(&g));
    assert_eq!(g.category, 3);
    assert_eq!(home, g.project(g.map().zones[0].pos));
    g.perform(Action::Roster);
    assert!(card(&g));
}

#[test]
fn deployment_commands_keep_full_click_targets_with_auto_smoke_above_the_row() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Starter);
    let items = layout(&g);
    let buttons: Vec<_> = items
        .iter()
        .filter(|i| {
            matches!(
                i.action,
                Some(Action::Mode(_) | Action::Command(_) | Action::Clear)
            )
        })
        .collect();
    let mut main_buttons = 0;
    for item in buttons {
        if matches!(
            item.action,
            Some(Action::Command(
                Command::AutoSmoke(_) | Command::AutoEvade(_)
            ))
        ) {
            assert!(smoke_area(&g).contains(item.rect.center()));
            assert!(item.rect.max.y <= toolbar_area(&g).min.y);
            assert!(item.rect.width() >= 48. && item.rect.height() >= 28.);
        } else {
            main_buttons += 1;
            assert!(toolbar_area(&g).contains(item.rect.center()));
            assert!(item.rect.width() >= 48. && item.rect.height() >= 48.);
        }
        assert!(hit(&g, item.rect.center()) == item.action);
    }
    assert!(main_buttons >= 5);
}

#[test]
fn empty_deployment_does_not_reserve_an_inactive_command_strip() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    assert!(!panel_at(&g, toolbar_area(&g).center()));
    let has_commands = |g: &Game| {
        layout(g).iter().any(|i| {
            i.icon.is_some() && toolbar_area(g).contains(i.rect.center()) && i.action.is_some()
        })
    };
    assert!(!has_commands(&g));
    g.perform(Action::Starter);
    assert!(panel_at(&g, toolbar_area(&g).center()));
    assert!(has_commands(&g));
}

#[test]
fn panel_hit_regions_match_controls_at_each_interface_size() {
    use crate::settings::InterfaceSize;
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Starter);
    g.perform(Action::Vote);
    for density in [
        InterfaceSize::Adaptive,
        InterfaceSize::Compact,
        InterfaceSize::Large,
    ] {
        for window in [
            vec2(800., 480.),
            vec2(1280., 720.),
            vec2(1440., 810.),
            vec2(1920., 1080.),
            vec2(1265., 1545.),
            vec2(3440., 1440.),
        ] {
            g.size = window / density.scale(window);
            for expanded in [false, true] {
                g.roster_open = expanded;
                for item in layout(&g).into_iter().filter(|i| {
                    i.action.is_some()
                        && !matches!(
                            i.action,
                            Some(Action::Target(_) | Action::Focus(_) | Action::Select(_))
                        )
                }) {
                    assert!(
                        item.rect.min.cmpge(Vec2::ZERO).all()
                            && item.rect.max.cmple(g.size + Vec2::splat(0.01)).all(),
                        "{} {:?}",
                        item.content,
                        item.rect
                    );
                    let target = item.rect.center();
                    assert!(
                        panel_at(&g, target) != matches!(item.action, Some(Action::Station(_)))
                            && hit(&g, target) == item.action,
                        "unreachable {} on {window} {density:?}",
                        item.content
                    );
                }
            }
        }
    }
}

#[test]
fn layout_reserves_space_only_where_needed() {
    let mut g = Game {
        size: vec2(1440., 810.),
        ..default()
    };
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    for selected in [true, false] {
        if !selected {
            g.perform(Action::Clear);
        }
        let panels: f32 = tactical_panels(&g)
            .iter()
            .filter(|r| !r.is_empty())
            .map(Rect::area)
            .sum();
        let share = (g.map_viewport().area() - panels) / (g.size.x * g.size.y);
        eprintln!(
            "1440x810 · selected={selected} · {:.1}% outside reserved UI",
            share * 100.
        );
        assert!(share >= if selected { 0.76 } else { 0.84 });
    }
}

#[test]
fn left_edge_is_usable_from_the_first_deployment_on_every_board() {
    for board in 0..maps::COUNT {
        for size in [vec2(1280., 720.), vec2(1440., 810.), vec2(2320., 980.)] {
            let mut g = Game {
                board,
                size,
                ..default()
            };
            g.launch(Room::Practice);
            let gate = g.map().entries[g.team()][1];
            let border = g.project([-g.map().size * 0.5, gate[1]]).x;
            assert!(
                (0.0..=12.0).contains(&border),
                "board {board}, {size}, margin {border}"
            );
            for y in [70., 145., 300., size.y - 26.] {
                let p = vec2(68., y);
                assert!(!panel_at(&g, p));
                assert!(g.ground(p)[0] > -g.map().size * 0.5);
            }
            for team in 0..2 {
                g.view.state.view_team = Some(1 - team);
                g.deployment_view();
                let entry = g.project(g.map().entries[team][1]);
                assert!(!panel_at(&g, entry), "unreachable gate {entry} on {board}");
            }
        }
    }
}

#[test]
fn roster_ends_at_the_cards_without_saved_group_buttons() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Roster);
    for size in [vec2(1440., 810.), vec2(1265., 1545.)] {
        g.size = size;
        let items = layout(&g);
        assert!(!items.iter().any(|item| { item.content == "GROUPS" }));
        let wing = items
            .iter()
            .find(|i| i.action == Some(Action::Airwing))
            .unwrap();
        assert!(hit(&g, wing.rect.center()) == Some(Action::Airwing));
        let bottom = items
            .iter()
            .filter(|item| matches!(item.action, Some(Action::Card(_))))
            .map(|item| item.rect.max.y)
            .reduce(f32::max)
            .unwrap();
        if !g.docked() {
            let below = vec2(100., bottom + 16.);
            assert!(!over_roster(&g, below) && !panel_at(&g, below));
        }
    }
}

#[test]
fn left_drawer_folds_in_all_phases_without_disturbing_placement() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    for phase in [None, Some(Action::Vote)] {
        if let Some(action) = phase {
            g.perform(action);
        }
        let gate = g.map().entries[g.team()][1];
        let before = g.project(gate);
        let press = |g: &mut Game, action: Action| {
            let item = layout(g)
                .into_iter()
                .find(|i| i.action == Some(action))
                .expect("control is visible");
            assert!(hit(g, item.rect.center()) == Some(action));
            g.perform(action);
        };
        {
            assert!(!has_roster(&g));
            press(&mut g, Action::Roster);
        }
        assert!(has_roster(&g));
        assert!(roster_area(&g).height() < 300.);
        if phase.is_none() {
            for dir in [-1, 1] {
                assert!(
                    layout(&g)
                        .iter()
                        .any(|i| i.action == Some(Action::Deck(dir)))
                );
            }
        }
        let card = g.cards()[0];
        press(&mut g, Action::Card(card));
        assert_eq!(g.buying, Some(card));
        press(&mut g, Action::Roster);
        assert!(!has_roster(&g));
        assert_eq!(g.buying, Some(card));
        assert!(!panel_at(&g, vec2(76., 120.)));
        assert_eq!(before, g.project(gate));
        assert!(layout(&g).iter().any(|i| i.action == Some(Action::Airwing)));
        g.clear_task();
    }
}

#[test]
fn opening_gate_stays_below_expanded_cards_and_idle_controls_stay_short() {
    for board in 0..maps::COUNT {
        for size in [vec2(1280., 720.), vec2(1440., 810.), vec2(2320., 980.)] {
            let mut g = Game {
                board,
                size,
                ..default()
            };
            g.launch(Room::Practice);
            g.perform(Action::Roster);
            let entry = g.project(g.map().entries[g.team()][1]);
            assert!(
                !panel_at(&g, entry) && entry.y > roster_area(&g).max.y + 12.,
                "hidden gate on {board} {size} at {entry}"
            );
            assert!(!panel_at(&g, vec2(size.x - 75., 310.)));
            assert!(!layout(&g).iter().any(|i| i.action == Some(Action::All)));
            g.perform(Action::Vote);
            g.perform(Action::Clear);
            assert!(!panel_at(&g, vec2(size.x - 75., 310.)));
            assert!(!layout(&g).iter().any(|i| i.action == Some(Action::All)));
        }
    }
}

#[test]
fn starter_on_black_isle_keeps_both_approaches_clear_of_the_hud() {
    for size in [
        vec2(1280., 720.),
        vec2(1440., 810.),
        vec2(1600., 900.),
        vec2(2320., 980.),
    ] {
        let mut g = Game { size, ..default() };
        g.launch(Room::Practice);
        g.perform(Action::Starter);
        let field = g.field_rect();
        let gate = g.map().entries[g.team()][1];
        let mut checked = 0;
        for unit in g.state().units.iter().filter(|u| {
            u.owner == g.team() && u.present() && (u.pos[1] - gate[1]).abs() < g.map().size * 0.145
        }) {
            let p = g.project(unit.pos);
            assert!(
                p.y >= field.min.y + 12. && p.y <= field.max.y - 12.,
                "starter at {p} on {size}"
            );
            checked += 1;
        }
        assert!(checked >= 6);
    }
}

#[test]
fn dig_in_from_toolbar_shows_progress_and_protection_in_a_mixed_selection() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Starter);
    g.perform(Action::Vote);
    let (carrier, squad) = g
        .state()
        .units
        .iter()
        .find_map(|u| {
            let carrier = u.mounted?;
            (catalog().units[u.kind].category == "INF" && !catalog().units[u.kind].commander)
                .then_some((carrier, u.id))
        })
        .unwrap();
    g.selected = vec![carrier];
    let dig = Action::Command(Command::DigIn);
    assert_eq!(g.blocked_reason(dig), "Infantry aboard");
    g.perform(Action::Command(Command::Unload));
    g.zoom = g.zoom_for_width(480.);
    g.focus_point(g.unit(squad).unwrap().pos);
    let cards = layout(&g);
    for id in [carrier, squad] {
        let badge = card_title(g.unit(id).unwrap().kind);
        assert!(
            cards
                .iter()
                .any(|item| item.action == Some(Action::Select(id)) && item.content == badge),
            "missing {badge}"
        );
    }
    g.selected = vec![carrier, squad];
    let button = layout(&g)
        .into_iter()
        .find(|i| i.action == Some(dig))
        .unwrap();
    g.perform(hit(&g, button.rect.center()).unwrap());
    let shows = |g: &Game, text: &str| layout(g).iter().any(|i| i.content.contains(text));
    assert!(shows(&g, "DIG 30s"));
    let step = |g: &mut Game, ticks| {
        let sim = g.sim.as_mut().unwrap();
        for _ in 0..ticks {
            sim.step();
        }
        g.sync();
    };
    step(&mut g, 15 * HZ);
    assert!(shows(&g, "DIG 15s"));
    assert!(g.unit(carrier).unwrap().orders.is_empty());
    g.perform(dig);
    step(&mut g, 15 * HZ);
    assert!(shows(&g, "1 DUG IN"));
    assert!(g.unit(squad).unwrap().dug_in && !g.unit(carrier).unwrap().dug_in);
    g.perform(Action::Select(squad));
    assert!(shows(&g, "Trench") || shows(&g, "Bunker"));
    assert_eq!(g.blocked_reason(dig), "Already dug in");
    g.perform(Action::Command(Command::Unload));
    step(&mut g, 5 * HZ);
    assert!(!g.unit(squad).unwrap().dug_in);
    assert!(g.toolbar_enabled(dig));
}

#[test]
fn network_summary_and_duel_hover_stay_inside_the_top_right_corner() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.view.receipts.peers = vec![(1, 42, 23, Some(4))];
    for size in [vec2(1280., 720.), vec2(1280., 1563.)] {
        g.size = size;
        let corner = Rect::new(size.x - 228., 0., size.x, 42.);
        for cursor in [None, Some(vec2(size.x - 115., 31.))] {
            g.cursor = cursor;
            let items = layout(&g);
            for s in ["P2", "42 ms", "2.3%", "0.4%"] {
                let item = items
                    .iter()
                    .find(|item| item.content.contains(s))
                    .unwrap_or_else(|| panic!("missing {s} at {cursor:?}"));
                assert!(
                    corner.contains(item.rect.min) && corner.contains(item.rect.max),
                    "{s} outside header at {:?}",
                    item.rect
                );
            }
            assert!(
                items
                    .iter()
                    .filter(|item| matches!(item.action, Some(Action::Menu | Action::Inspect)))
                    .all(|item| item.rect.intersect(corner).is_empty())
            );
        }
    }
}

#[test]
fn peer_details_show_both_directions_and_distinguish_missing_samples() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.view.receipts.peers = vec![(1, 42, 23, Some(4)), (4, 16, 0, None)];
    g.cursor = Some(vec2(g.size.x - 115., 31.));
    let items = layout(&g);
    for s in ["P2", "P5", "42 ms", "2.3%", "0.4%", "Down", "Up", "—"] {
        assert!(items.iter().any(|i| i.content.contains(s)), "{s}");
    }
}

#[test]
fn network_hover_lists_a_full_room_only_above_the_inspector() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.size = vec2(1280., 720.);
    g.view.receipts.peers = (1..10).map(|id| (id, 158, 1000, Some(1000))).collect();
    g.cursor = Some(vec2(g.size.x - 115., 31.));
    let items = layout(&g);
    for id in 2..=10 {
        let label = items
            .iter()
            .find(|i| i.content == format!("P{id}"))
            .unwrap();
        assert!(label.rect.min.x >= g.size.x - 228.);
        assert!(label.rect.max.y <= 210.);
    }
    g.cursor = Some(g.field_rect().center());
    let items = layout(&g);
    assert!(!items.iter().any(|i| i.content == "P10"));
    for value in ["↓100.0%", "↑100.0%"] {
        assert!(items.iter().any(|i| i.content == value && i.ink == GOLD));
    }
}

#[test]
fn mixed_cards_report_strength_and_respond_to_tab() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Starter);
    let mut n = 0;
    for step in 0..2 {
        let items = layout(&g);
        let strengths: Vec<_> = items
            .iter()
            .filter(|i| i.content.ends_with("% HP"))
            .collect();
        if step == 0 {
            n = strengths.len();
            assert!(n > 1);
        }
        assert_eq!(strengths.len(), n);
        assert_eq!(
            strengths.iter().filter(|i| i.ink == GOLD).count(),
            if step == 0 { n } else { 1 }
        );
        assert!(g.cycle_type());
        if step == 1 {
            let item = items
                .iter()
                .find(|i| matches!(i.action, Some(Action::SelectType(_))))
                .unwrap();
            let Some(Action::SelectType(kind)) = hit(&g, item.rect.center()) else {
                panic!("card must take a click")
            };
            g.perform(Action::SelectType(kind));
            assert!(g.controlled_selection().all(|u| u.kind == kind));
        }
    }
}
#[test]
fn selected_squad_reports_shelter_without_hiding_suppression() {
    use isle_rules::{CoverKind, SoldierPose};
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    let mut squad = Unit {
        id: 1,
        kind: catalog()
            .units
            .iter()
            .position(|u| u.id == "sdf_trooper")
            .unwrap(),
        hp: 10.,
        morale: 15.,
        pos: [-8600., -200.],
        ..default()
    };
    let count = squad.soldier_count();
    squad.shelter = vec![
        SoldierPose {
            pos: squad.pos,
            cover: None,
            low: false
        };
        count
    ];
    squad.shelter[0].cover = Some(CoverKind::Crater);
    g.view.state.units = vec![squad];
    g.selected = vec![1];
    let items = layout(&g);
    for text in [
        format!("1/{count} in cover"),
        "Suppressed · Cannot fire".into(),
    ] {
        assert!(items.iter().any(|i| i.content == text), "{text}");
    }
    g.view.state.units[0].shelter.clear();
    assert!(!layout(&g).iter().any(|i| i.content.ends_with(" in cover")));
}

#[test]
fn woods_indicator_shows_when_quiet_stealth_returns() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Starter);
    g.perform(Action::Vote);
    let s = g.sim.as_mut().unwrap();
    let tree = (-90..90)
        .flat_map(|x| (-90..90).map(move |z| [x as f32 * 100., z as f32 * 100.]))
        .find(|&p| s.map().cover(p) > maps::WOODLAND_THRESHOLD && s.map().walkable(p))
        .unwrap();
    let unit = s
        .units
        .iter_mut()
        .find(|u| u.owner == 0 && catalog().units[u.kind].id == "sdf_trooper_mech")
        .unwrap();
    unit.mounted = None;
    unit.pos = tree;
    unit.shot = Some((0, tree));
    g.selected = vec![unit.id];
    for (tick, tag) in [
        (0, "Stealth in 3s"),
        (2 * HZ, "Stealth in 1s"),
        (3 * HZ, "Concealed  ·  +1 stealth"),
    ] {
        g.sim.as_mut().unwrap().tick = tick;
        g.sync();
        assert!(layout(&g).iter().any(|i| i.content.contains(tag)), "{tag}");
    }
    let vehicle = g
        .state()
        .units
        .iter()
        .find(|u| u.owner == g.team() && u.present() && catalog().units[u.kind].capacity > 0)
        .unwrap()
        .id;
    g.selected.push(vehicle);
    for _ in 0..2 {
        assert!(
            layout(&g)
                .iter()
                .any(|i| i.content.contains("1/2 concealed"))
        );
        g.selected.reverse();
    }
}

#[test]
fn artillery_reports_turning_before_setup_and_aim() {
    use isle_rules::Emplacement;
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    let mut gun = Unit {
        kind: catalog()
            .units
            .iter()
            .position(|u| u.id == "sdf_light_howitzer")
            .unwrap(),
        ammo: vec![18],
        timers: vec![0.],
        orders: vec![Command::AttackGround([0., 1000.])],
        weapons: vec![isle_rules::WeaponState {
            turning: true,
            ..default()
        }],
        ..default()
    };
    gun.battery.position = Emplacement::SettingUp(2 * HZ);
    assert_eq!(fire_control(&g, &gun).unwrap().1, "Turning gun");
    gun.weapons[0].turning = false;
    assert_eq!(fire_control(&g, &gun).unwrap().1, "Setting up · 2 s");
    gun.battery.position = Emplacement::Ready;
    gun.weapons[0].aim = HZ;
    gun.weapons[0].required = 5 * HZ;
    assert_eq!(fire_control(&g, &gun).unwrap().1, "Aiming 20% · 4.0s");
}

#[test]
fn sector_flyover_keeps_convoy_icons_and_labels_in_order() {
    let mut g = Game {
        board: 2,
        size: vec2(1440., 810.),
        ..default()
    };
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    g.selected = vec![1];
    g.zoom = g.zoom_for_width(3450.);
    g.focus_point([-4000., 1500.]);
    let centre = g.field_rect().center();
    for x in [-14., 17., 38., 57.] {
        let mut previous = None;
        for y in (-68..=68).step_by(4) {
            g.view.state.units = [
                (1, 0, "sdf_cloudguard", 0., 0.),
                (2, 0, "sdf_cloudguard", -4., 0.),
                (3, 0, "support_truck", 5., 0.),
                (4, 1, "sdf_nova_fighter_interceptor", x, y as f32),
            ]
            .map(|(id, team, name, dx, dy)| {
                let kind = catalog().units.iter().position(|d| d.id == name).unwrap();
                let p = centre + vec2(dx, dy);
                let mut u = Unit {
                    id,
                    kind,
                    team,
                    owner: team,
                    hp: catalog().units[kind].hp,
                    morale: 100.,
                    pos: g.ground(p),
                    ..default()
                };
                u.pos = g.ground(p + (p - crate::field::unit_anchor(&g, &u, u.pos)));
                u
            })
            .to_vec();
            let mut layout = Layout::default();
            layout.markers(&g);
            let convoy: Vec<_> = layout
                .0
                .iter()
                .filter(|i| matches!(i.action, Some(Action::Select(1..=3))))
                .map(|i| i.rect.center())
                .collect();
            assert!(convoy.len() >= 5);
            let air = layout.0.iter().find(|i| i.content == "AIR").unwrap();
            let icon = layout
                .0
                .iter()
                .find(|i| i.icon == Some(Icon::tactical(&catalog().units[g.unit(4).unwrap().kind])))
                .unwrap();
            assert!((icon.rect.center().x - air.rect.max.x - 13.).abs() < 0.1);
            assert!((icon.rect.center().y - air.rect.center().y - 1.).abs() < 0.1);
            if let Some(prior) = previous.replace(convoy.clone()) {
                assert_eq!(convoy, prior, "convoy shifted during flyover at {x}, {y}");
            }
        }
    }
}

#[test]
fn sector_commanders_stay_on_the_outer_edges_as_the_column_opens() {
    let mut g = Game {
        size: vec2(1920., 1080.),
        ..default()
    };
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    g.zoom = g.zoom_for_width(3450.);
    g.focus_point([-4000., 1500.]);
    g.selected.clear();
    let kind = catalog()
        .units
        .iter()
        .position(|u| u.id == "sdf_bastion_commander")
        .unwrap();
    let p = g.field_rect().center();
    for x in 22..48 {
        let delta = vec2(x as f32, 12. + (x - 22) as f32 * 0.5);
        g.view.state.units = [(1, 0, p), (2, 2, p + delta)]
            .map(|(id, owner, point)| Unit {
                id,
                owner,
                kind,
                hp: catalog().units[kind].hp,
                morale: 100.,
                pos: g.ground(point),
                ..default()
            })
            .to_vec();
        let mut layout = Layout::default();
        layout.markers(&g);
        for (id, side) in [(1, -1.), (2, 1.)] {
            let tag = layout
                .0
                .iter()
                .find(|i| i.content == "CMD" && i.action == Some(Action::Select(id)))
                .unwrap();
            let u = g.unit(id).unwrap();
            let offset = tag.rect.center() - crate::field::unit_anchor(&g, u, u.pos);
            assert!(
                offset.x * side > 26. && offset.y.abs() < 5.,
                "commander {id} at {delta} moved to {offset}"
            );
        }
    }
}

#[test]
fn sector_tow_stays_attached_when_a_formation_crosses_its_tag() {
    let mut g = Game {
        board: 3,
        size: vec2(1440., 810.),
        ..default()
    };
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    g.selected = vec![1];
    g.zoom = g.zoom_for_width(3450.);
    g.focus_point([-4000., 1500.]);
    let centre = g.field_rect().center();
    for x in [11., 14., 16., 18.] {
        g.view.state.units = [
            (1, "support_truck", 0.),
            (2, "sdf_centurion_apc", x),
            (3, "sdf_light_howitzer", -4.),
        ]
        .map(|(id, name, dx)| {
            let kind = catalog().units.iter().position(|d| d.id == name).unwrap();
            Unit {
                id,
                kind,
                hp: catalog().units[kind].hp,
                morale: 100.,
                mounted: (id == 3).then_some(1),
                pos: g.ground(centre + Vec2::X * dx),
                ..default()
            }
        })
        .to_vec();
        let mut layout = Layout::default();
        layout.markers(&g);
        let truck = g.unit(1).unwrap();
        let anchor = crate::field::unit_anchor(&g, truck, truck.pos);
        let tag = layout.0.iter().find(|i| i.content == "TOW").unwrap();
        assert!((tag.rect.min.x - anchor.x - 13.).abs() < 0.1);
        let crossing = g.unit(2).unwrap();
        assert!(hit(&g, crate::field::unit_anchor(&g, crossing, crossing.pos)).is_none());
    }
}

#[test]
fn sector_crossing_preserves_contacts_and_underlying_map_picks() {
    let mut g = Game {
        board: 2,
        size: vec2(1440., 810.),
        ..default()
    };
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    g.selected = vec![1];
    for width in [3450., 6400., 12000.] {
        g.zoom = g.zoom_for_width(width);
        g.focus_point([-4000., 1500.]);
        let centre = g.field_rect().center();
        for x in [-45., -9., 1., 9., 45.] {
            g.view.state.units = [
                (1, 0, "sdf_cloudguard", 0.),
                (2, 0, "sdf_cloudguard", -4.),
                (3, 0, "support_truck", 5.),
                (4, 1, "sdf_nova_fighter_interceptor", x),
                (5, 0, "support_truck", 140.),
            ]
            .map(|(id, team, name, dx)| {
                let kind = catalog().units.iter().position(|d| d.id == name).unwrap();
                let p = centre + Vec2::X * dx;
                let mut u = Unit {
                    id,
                    kind,
                    team,
                    owner: team,
                    hp: catalog().units[kind].hp,
                    morale: 100.,
                    pos: g.ground(p),
                    ..default()
                };
                let elevation = p - crate::field::unit_anchor(&g, &u, u.pos);
                u.pos = g.ground(p + elevation);
                u
            })
            .to_vec();
            let mut layout = Layout::default();
            layout.markers(&g);
            let mut icons = Vec::new();
            for u in &g.state().units {
                let anchor = crate::field::unit_anchor(&g, u, u.pos);
                assert_eq!(g.waypoint(anchor), Some(u.id));
                assert!(hit(&g, anchor).is_none());
                let item = layout
                    .0
                    .iter()
                    .find(|i| {
                        i.icon == Some(Icon::tactical(&catalog().units[u.kind]))
                            && (i.action == Some(Action::Select(u.id))
                                || i.rect.center().distance(anchor) < 0.01)
                    })
                    .unwrap();
                assert!(
                    icons.iter().all(|&r| item.rect.intersect(r).is_empty()),
                    "unit {} overlapped at {width} m",
                    u.id
                );
                icons.push(item.rect);
                if item.rect.center().distance(anchor) > 0.01 {
                    assert!(u.id != 1 && u.id != 5);
                    assert!(hit(&g, item.rect.center()) == Some(Action::Select(u.id)));
                }
            }
        }
    }
}

#[test]
fn theatre_keeps_each_mixed_contact_visible_at_a_contested_crossing() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    g.zoom = 1.;
    g.focus_point([0., 0.]);
    g.selected = vec![1];
    let centre = g.field_rect().center() - vec2(100., 85.);
    g.view.state.units = [
        (1, 0, 0, "sdf_bastion_mbt", 0.),
        (2, 1, 1, "sdf_falcon_gunship_at", 24.),
        (3, 1, 1, "sdf_falcon_gunship_at", 25.),
        (4, 1, 1, "sdf_centurion_apc", 29.),
        (5, 2, 0, "sdf_trooper", -12.),
        (6, 0, 0, "sdf_cloudguard", -17.),
    ]
    .map(|(id, owner, team, name, x)| {
        let kind = catalog().units.iter().position(|d| d.id == name).unwrap();
        Unit {
            id,
            owner,
            team,
            kind,
            pos: g.ground(centre + Vec2::X * x),
            morale: 100.,
            hp: catalog().units[kind].hp,
            ..default()
        }
    })
    .to_vec();
    let mut layout = Layout::default();
    layout.markers(&g);
    let counters: Vec<_> = layout
        .0
        .iter()
        .filter(|i| i.icon.is_some_and(Icon::is_tactical))
        .collect();
    assert_eq!(counters.len(), g.state().units.len());
    for (i, item) in counters.iter().enumerate() {
        assert!(
            counters[..i]
                .iter()
                .all(|other| item.rect.intersect(other.rect).is_empty()),
            "occluded {:?}",
            item.icon
        );
    }
    for u in &g.state().units {
        let anchor = crate::field::unit_anchor(&g, u, u.pos);
        let symbol = counters
            .iter()
            .find(|i| {
                let centre = i.rect.center();
                let picked = match hit(&g, centre) {
                    Some(Action::Select(id)) => Some(id),
                    None => g.waypoint(centre),
                    _ => None,
                };
                picked == Some(u.id)
            })
            .expect("unit symbol can be picked");
        assert_eq!(symbol.icon, Some(Icon::tactical(&catalog().units[u.kind])));
        assert_eq!(symbol.ink, unit_tint(u, g.team()));
        assert!(symbol.rect.center().distance(anchor) <= 36.);
        if u.id == 1 {
            assert!(symbol.rect.center().distance(anchor) < 0.01);
            assert_eq!(symbol.edge, GOLD);
        }
    }
    assert!(layout.0.iter().filter(|i| i.content == "HEL").count() <= 1);
    let selected = layout.0.iter().find(|i| i.content == "TNK").unwrap();
    assert!(
        selected.rect.width() <= 30.,
        "wide badge {:?}",
        selected.rect
    );
}

#[test]
fn theatre_shares_repeated_role_text_but_keeps_every_individual_tank() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    g.zoom = 1.;
    g.focus_point([0., 0.]);
    g.selected.clear();
    let kind = catalog()
        .units
        .iter()
        .position(|u| u.id == "sdf_bastion_mbt")
        .unwrap();
    let centre = g.field_rect().center() - vec2(100., 93.);
    g.view.state.units = [0., 53., 135.]
        .into_iter()
        .enumerate()
        .map(|(i, x)| Unit {
            id: i as u32 + 1,
            kind,
            pos: g.ground(centre + Vec2::X * x),
            team: 0,
            owner: 0,
            hp: catalog().units[kind].hp,
            morale: 100.,
            ..default()
        })
        .collect();
    let mut layout = Layout::default();
    layout.markers(&g);
    assert_eq!(
        layout
            .0
            .iter()
            .filter(|i| i.icon == Some(Icon::NatoArmour))
            .count(),
        3
    );
    assert_eq!(layout.0.iter().filter(|i| i.content == "TNK").count(), 2);
    g.selected = vec![2];
    let mut selected = Layout::default();
    selected.markers(&g);
    assert!(
        selected
            .0
            .iter()
            .any(|i| i.content == "TNK" && i.ink == GOLD)
    );
}

#[test]
fn theatre_groups_same_role_without_swallowing_selection_or_threats() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    g.zoom = 1.;
    g.focus_point([0., 0.]);
    let kind = catalog()
        .units
        .iter()
        .position(|d| d.id == "sdf_bastion_mbt")
        .unwrap();
    let center = g.field_rect().center() - vec2(90., 87.);
    g.view.state.units = (1..=4)
        .map(|id| Unit {
            id,
            kind,
            pos: g.ground(center + Vec2::X * (id as f32 * 10.)),
            team: usize::from(id == 4),
            owner: usize::from(id == 4),
            hp: catalog().units[kind].hp,
            morale: 100.,
            ..default()
        })
        .collect();
    g.selected = vec![3];
    let mut layout = Layout::default();
    layout.markers(&g);
    let items = layout.0;
    assert!(items.iter().any(|i| i.content == "TNK ×2"));
    for id in [3, 4] {
        let u = g.unit(id).unwrap();
        let anchor = crate::field::unit_anchor(&g, u, u.pos);
        assert!(items.iter().any(|i| i.icon == Some(Icon::NatoArmour)
            && (i.rect.center().distance(anchor) < 0.01
                || i.action == Some(Action::Select(id))
                    && items.iter().any(
                        |p| p.fill == TEAM[u.team] && p.rect.center().distance(anchor) < 0.01
                    ))
            && i.rect.height() >= 16.
            && i.ink == TEAM[u.team]));
    }
}

#[test]
fn connected_stations_share_one_turnaround_clock() {
    let mut g = Game {
        board: 3,
        size: vec2(1440., 810.),
        ..default()
    };
    g.launch(Room::Practice);
    g.view.state.phase = Phase::Playing;
    g.zoom = 1.;
    g.focus_point([0., 0.]);
    for zone in &mut g.view.state.zones {
        zone.owner = Some(0);
    }
    g.view.state.trains.push(isle_rules::Train {
        owner: 0,
        team: 0,
        depart: Some(0),
        engine: None,
        station: None,
        metres: 0.,
        unload_at: None,
        cargo: Vec::new(),
        wrecked_wagons: 0,
    });
    let time = station_clock(&g).unwrap();
    for expanded in [false, true] {
        g.roster_open = expanded;
        let items = layout(&g);
        assert!(
            items
                .iter()
                .filter(|i| matches!(i.action, Some(Action::Station(_))))
                .count()
                >= 2
        );
        assert_eq!(
            items.iter().filter(|i| i.content.contains(&time)).count(),
            1
        );
    }
}

#[test]
fn tactical_station_clears_contacts_and_keeps_a_click_target() {
    let mut g = Game {
        board: 1,
        size: vec2(1440., 810.),
        ..default()
    };
    g.launch(Room::Practice);
    g.view.state.phase = Phase::Playing;
    g.view.state.zones[0].owner = Some(0);
    g.view.state.zones[6].owner = Some(0);
    let stop = &isle_rules::freight_line(1, 0).unwrap().stops[0];
    g.zoom = g.zoom_for_width(16000.);
    g.focus_point([-3900., -4400.]);
    let kind = catalog()
        .units
        .iter()
        .position(|d| d.id == "vanguard_hunter_tank")
        .unwrap();
    g.view.state.units = vec![Unit {
        id: 10,
        owner: 1,
        team: 1,
        hp: 10.,
        kind,
        pos: stop.platform,
        ..default()
    }];
    let items = layout(&g);
    let station = items
        .iter()
        .find(|i| i.action == Some(Action::Station(0)))
        .unwrap();
    let footprint = Rect::from_center_size(g.project(stop.platform), vec2(22., 15.));
    assert!(station.rect.intersect(footprint).is_empty());
    assert!(station.rect.width() <= 65. && station.rect.height() >= 20.);
    assert!(hit(&g, station.rect.center()) == station.action);
}

#[test]
fn tactical_supply_gauges_do_not_span_other_counters() {
    assert!(StockBar::new(16_000).inset() <= 25.);
}

#[test]
fn a_unit_passing_the_edge_of_a_zone_tag_does_not_flip_it_over_the_flag() {
    let mut space = MarkerSpace::new(&Game::default());
    let flag = space.field.center();
    let top = flag.y - 42.;
    let mut last = flag.x;
    for i in 0..18 {
        let trp = Rect::from_center_size(flag + vec2(52. - i as f32, -23.), vec2(20., 15.));
        space.symbols = vec![trp];
        let zone = space.zone(flag, 70., top).unwrap();
        assert_eq!(zone.min.y, top);
        assert!((zone.center().x - last).abs() < 2.);
        assert!(zone.intersect(trp).is_empty());
        last = zone.center().x;
        space.occupied.pop();
    }
}

#[test]
fn neighbouring_tow_teams_keep_their_labels_on_one_side_of_the_column() {
    let mut g = Game {
        size: vec2(1440., 810.),
        ..default()
    };
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    g.zoom = g.zoom_for_width(3450.);
    g.focus_point([-2800., 1500.]);
    let centre = g.field_rect().center();
    let mut offsets = vec![];
    for i in 0..25 {
        let q = vec2(i as f32, i as f32 * 0.62);
        g.view.state.units = [
            (1, "sdf_transport_truck", q, None),
            (2, "sdf_transport_truck", q + vec2(27., 16.), None),
            (3, "sdf_light_howitzer", q, Some(1)),
            (4, "sdf_light_howitzer", q, Some(2)),
            (5, "sdf_centurion_apc", vec2(75., 46.), None),
        ]
        .map(|(id, name, d, mounted)| {
            let kind = catalog().units.iter().position(|v| v.id == name).unwrap();
            Unit {
                id,
                kind,
                mounted,
                pos: g.ground(centre + d),
                hp: catalog().units[kind].hp,
                ..default()
            }
        })
        .to_vec();
        let mut layout = Layout::default();
        layout.markers(&g);
        for id in [1, 2] {
            let u = g.unit(id).unwrap();
            let anchor = crate::field::unit_anchor(&g, u, u.pos);
            let label = layout
                .0
                .iter()
                .find(|i| i.action == Some(Action::Select(id)) && i.content == "TOW")
                .unwrap();
            let offset = label.rect.center() - anchor;
            if i == 0 {
                offsets.push(offset);
            }
            assert!(
                offset.distance(offsets[id as usize - 1]) < 5.,
                "tow {id} moved at {i} {offset}"
            );
        }
    }
}

#[test]
fn crowded_capture_label_can_use_an_open_flank() {
    let mut space = MarkerSpace::new(&Game::default());
    let flag = space.field.center();
    space
        .symbols
        .push(Rect::from_center_size(flag, vec2(39., 210.)));
    let slot = space
        .zone(flag, 90., flag.y - 42.)
        .expect("keep the objective visible");
    assert!(slot.intersect(space.symbols[0]).is_empty());
    assert!(slot.center().distance(flag) < 100.);
}

#[test]
fn street_jet_caption_tracks_the_wing_past_the_top_bar() {
    let mut g = Game {
        size: vec2(1920., 1080.),
        ..default()
    };
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    g.selected.clear();
    g.zoom = g.zoom_for_width(175.);
    g.focus_point([-4000., 1500.]);
    let kind = catalog()
        .units
        .iter()
        .position(|u| u.id == "sdf_nova_fighter_interceptor")
        .unwrap();
    let descending = [154., 285., 420., 565.].map(|y| (vec2(853., y), true));
    let exiting = [vec2(270., 978.), vec2(98., 905.)].map(|p| (p, false));
    for (p, vertical) in descending.into_iter().chain(exiting) {
        let mut jet = Unit {
            kind,
            heading: if vertical {
                std::f32::consts::FRAC_PI_2
            } else {
                -2.74
            } - g.yaw,
            id: 4,
            team: 1,
            owner: 1,
            pos: g.ground(p),
            hp: catalog().units[kind].hp,
            morale: 100.,
            ..default()
        };
        jet.pos = g.ground(p + (p - crate::field::unit_anchor(&g, &jet, jet.pos)));
        let anchor = crate::field::unit_anchor(&g, &jet, jet.pos);
        g.view.state.units = vec![jet];
        let mut layout = Layout::default();
        layout.markers(&g);
        let tag = layout
            .0
            .iter()
            .find(|item| item.action == Some(Action::Select(4)) && !item.content.is_empty())
            .unwrap();
        let gap = tag.rect.center() - anchor;
        if vertical {
            assert!(gap.x.abs() > 55. && gap.y.abs() < 3., "label offset {gap}");
        } else {
            assert!(gap.y < -55. && gap.x.abs() < 3., "exit offset {gap}");
        }
    }
}

#[test]
fn west_fort_keeps_its_name_when_armour_blocks_every_nearby_row() {
    let mut space = MarkerSpace::new(&Game::default());
    let flag = space.field.center();
    let armour = Rect::from_center_size(flag, vec2(185., 152.));
    space.symbols.push(armour);
    let slot = space
        .zone(flag, 90., flag.y - 42.)
        .expect("lost the objective name");
    assert!(slot.intersect(armour).is_empty());
    assert!(slot.center().distance(flag) < 109.);
    assert!(space.occupied.contains(&slot));
}

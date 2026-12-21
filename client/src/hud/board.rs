mod stats;

use super::*;
use crate::orders::{CATEGORIES, PAGE};
use isle_rules::{Control, DIG_IN_TICKS, INCOME_TICKS, Unit};

// Cards and draft rows share compact names. Preserve the distinguishing
// variant at the end of a title, especially for transports and fighters.
fn card_title(kind: usize) -> &'static str {
    let u = &catalog().units[kind];
    match u.id.as_str() {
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
fn has_roster(g: &Game) -> bool {
    g.docked() || g.roster_open
}

fn income(g: &Game) -> String {
    let s = g.state();
    if s.phase == Phase::Lobby {
        "DEPLOY".into()
    } else if s.tick / INCOME_TICKS + 1 < s.regulation() / INCOME_TICKS {
        let next = (INCOME_TICKS - s.tick % INCOME_TICKS).div_ceil(HZ);
        format!("+200 in {next}s")
    } else {
        "Final wave".into()
    }
}

fn has_toolbar(g: &Game) -> bool {
    !g.selected.is_empty() || g.placing()
}

fn idle_orders(g: &Game) -> bool {
    !has_toolbar(g) && g.inspected.is_none() && !g.wave.editing && g.wave.items.is_empty()
}

pub(super) fn hint_top(g: &Game) -> f32 {
    if idle_orders(g) { 234. } else { 414. }
}

fn toolbar_area(g: &Game) -> Rect {
    let mid = if g.docked() { 406. } else { g.size.x * 0.5 };
    Rect::new(mid - 376., g.size.y - 72., mid + 376., g.size.y - 8.)
}

// All inspector items and their hover targets share this translation.
fn details_shift(g: &Game) -> Vec2 {
    if g.docked() {
        vec2(-240., g.size.y - 442.)
    } else {
        vec2(0., -18.)
    }
}

fn tactical_panels(g: &Game) -> [Rect; 4] {
    if g.docked() {
        return [Rect::EMPTY; 4];
    }
    let [w, h] = g.size.to_array();
    let replay = g.history.cursor.is_some();
    let mut panels = [Rect::EMPTY; 4];
    if !replay {
        if has_roster(g) {
            panels[0] = roster_area(g).inflate(4.);
        }
        panels[1] = Rect::new(w - 232., 48., w - 4., hint_top(g) + 28.);
    }
    panels[2] = Rect::new(w - 232., h - 270., w - 4., h - 6.);
    if replay {
        panels[3] = Rect::new(w * 0.5 - 352., h - 108., w * 0.5 + 352., h - 10.);
    } else if has_toolbar(g) {
        panels[3] = toolbar_area(g).inflate(4.);
    }
    panels
}

pub(crate) fn panel_at(g: &Game, p: Vec2) -> bool {
    !g.map_viewport().contains(p) || tactical_panels(g).iter().any(|r| r.contains(p))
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
const GROUP_HEIGHT: f32 = 30.;
pub(crate) fn roster_area(g: &Game) -> Rect {
    if g.docked() {
        Rect::new(12., g.size.y - 372., 800., g.size.y - 104.)
    } else if has_roster(g) {
        let count = g.card_indices().skip(g.page * PAGE).take(PAGE).count();
        let rows = count.div_ceil(2).max(1);
        let groups = g.deck().groups.len().div_ceil(2);
        let h = CARD_TOP + rows as f32 * CARD_HEIGHT + groups as f32 * GROUP_HEIGHT + 8.;
        Rect::new(8., 48., 444., 48. + h)
    } else {
        roster_button()
    }
}

struct PlaceInfo {
    title: &'static str,
    kind: &'static str,
    detail: String,
    note: String,
}

fn inspect_ground(g: &Game, p: Vec2, radar: bool) -> Option<PlaceInfo> {
    let map = g.map();
    let scale = map.size / 100.;
    let rail = crate::terrain::railway(g.map_id());
    // Three minimap pixels are enough to find a small village or a dam.
    let radius = if radar {
        map.size * 3. / mini(g).width()
    } else {
        0.
    };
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
            .or_else(|| map.structure_at(p.into()))
    };
    if let Some(i) = site {
        let b = &map.buildings[i];
        let supply = map.supply(i);
        let detail = if b.settlement.is_farm() {
            let (homes, fields) = crate::terrain::farm_counts(g.map_id(), i);
            format!("{homes} homes  ·  {fields} fields")
        } else if let Some(line) = rail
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
            })
        {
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
        path.array_windows::<2>()
            .filter_map(|&[a, b]| {
                let d = b - a;
                let nearest = a + d * ((p - a).dot(d) / d.length_squared()).clamp(0., 1.);
                let distance = nearest.distance_squared(p);
                (distance <= tolerance * tolerance).then_some(distance)
            })
            .min_by(f32::total_cmp)
    };
    if let Some(route) = rail
        .routes
        .iter()
        .find(|r| close(&r.path).is_some())
        .or_else(|| {
            let i = rail.stops.iter().find(|s| s.contains(p))?.id;
            rail.routes.iter().find(|r| r.from == i || r.to == i)
        })
    {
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
    if let Some(exit) = rail.extensions.iter().find(|e| close(&e.path).is_some()) {
        return Some(PlaceInfo {
            title: exit.line,
            kind: "Freight railway",
            detail: map.buildings[exit.from].name.into(),
            note: "↔  Beyond the map".into(),
        });
    }
    if !radar && g.metres_per_pixel() > 45. {
        return None;
    }
    let (_, town) = crate::terrain::water_mains(g.map_id())
        .iter()
        .filter_map(|m| close(&m.path).map(|d| (d, m.town)))
        .min_by(|a, b| a.0.total_cmp(&b.0))?;
    Some(PlaceInfo {
        title: "Water main",
        kind: "Municipal supply",
        detail: map.supply(town).name.into(),
        note: format!("→  {}", map.buildings[town].name),
    })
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
    if field.width() * g.metres_per_pixel() <= 20000. {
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
fn fire_control(g: &Game, u: &Unit) -> Option<String> {
    if g.state().phase != Phase::Playing || u.owner != g.team() || g.history.cursor.is_some() {
        return None;
    }
    let d = &catalog().units[u.kind];
    let aa = d.air_defence.is_some();
    let ordered = match u.orders.first() {
        Some(Command::Attack(id)) => Some(*id),
        _ => None,
    };
    let contact = ordered.or(u.target).and_then(|id| g.unit(id));
    if (!aa && contact.is_none()) || !u.ammo.iter().any(|&n| n > 0) {
        return None;
    }
    let elapsed = contact
        .filter(|t| u.target == Some(t.id))
        .map_or(0, |_| u.aim);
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
            let required = match contact {
                Some(target) => w.lock_ticks(u, target)?,
                None => 0,
            };
            let aim = required.saturating_sub(elapsed) as f32 / HZ as f32;
            let reload = u.timers.get(slot).copied().unwrap_or_default();
            Some((required, aim, reload))
        })
        .min_by(|a, b| a.1.max(a.2).total_cmp(&b.1.max(b.2)));
    let Some((required, aim, reload)) = ready else {
        return ordered.map(|_| "Out of range".into());
    };
    let tenths = |s: f32| (s * 10. - 0.0001).ceil().max(1.) / 10.;
    if reload > aim.max(0.000001) && reload < f32::MAX {
        return Some(format!("Reloading · {:.1}s", tenths(reload)));
    }
    if aim > 0. {
        let what = if aa { "Locking" } else { "Aiming" };
        return Some(format!(
            "{what} {}% · {:.1}s",
            elapsed * 100 / required,
            tenths(aim)
        ));
    }
    if contact.is_some() {
        return Some(if aa { "Locked" } else { "Engaging" }.into());
    }
    if aa && !u.can_fly() && u.orders.is_empty() && !u.return_fire && u.building.is_none() {
        if g.feedback.lost_lock(u.id) {
            return Some("Lock lost".into());
        }
        let w = d.weapons.first()?;
        return Some(format!(
            "Ready · {:.0}% · {} dmg",
            w.accuracy_at(u.veterancy) * 100.,
            w.damage_at(u.veterancy)
        ));
    }
    None
}

fn sight_area(g: &Game, preview: crate::sight::Preview) -> Rect {
    let mut origin = g.field_rect().min + Vec2::splat(8.);
    let width = 182.;
    if g.diagnostics.is_some() {
        let timings = preferences::diagnostics_area(g);
        if origin.x + width > timings.min.x {
            origin.y = timings.max.y + 8.;
        }
    }
    if !g.docked() && has_roster(g) {
        origin.y = origin.y.max(roster_area(g).max.y + 8.);
    }
    let height = if preview.radius == 0. {
        82.
    } else if preview.air_ring.is_some() {
        103.
    } else if preview.optics.is_some() {
        82.
    } else {
        166.
    };
    Rect::from_corners(origin, origin + vec2(width, height))
}

struct MarkerSpace {
    field: Rect,
    panels: [Rect; 4],
    occupied: Vec<Rect>,
    overlays: usize,
}

impl MarkerSpace {
    fn new(g: &Game) -> Self {
        let occupied: Vec<_> = [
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
            && self.occupied.iter().all(|&b| r.intersect(b).is_empty())
    }

    fn reserve(
        &mut self,
        anchor: Vec2,
        size: Vec2,
        rows: impl IntoIterator<Item = f32>,
        priority: bool,
    ) -> Option<Rect> {
        let left = (anchor.x - size.x * 0.5).clamp(self.field.min.x, self.field.max.x - size.x);
        // A large legend can cover every normal row. Try its edges for
        // nearby high-priority markers, keeping a second row for escorts.
        let edges = self.occupied[..self.overlays]
            .iter()
            .filter(|panel| priority && panel.inflate(size.x * 0.5).contains(anchor))
            .flat_map(|panel| {
                let above = panel.min.y - size.y;
                let below = panel.max.y;
                [above, below, above - 28., below + 28.]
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

impl Layout {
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
            self.airwing_link(g, [212., 5., 92., 31.], true);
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
        self.text([center - 64., 3., 128., 20.], units, 11., IVORY, CLEAR);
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
            if s.overtime {
                "OVERTIME".into()
            } else {
                format!("{} TO WIN", s.goal())
            },
            10.,
            GOLD,
            CLEAR,
        );

        let (status, tint) = link(g);
        if live {
            self.text(
                [w - 401., 1., 186., 21.],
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
            self.text([w - 401., 21., 186., 17.], status, 11., tint, CLEAR);
        } else {
            self.text([w - 401., 2., 186., 37.], status, 12., tint, CLEAR);
        }
        self.small([w - 207., 5., 91., 31.], "Inspect", Action::Inspect, false);
        self.small([w - 111., 5., 103., 31.], "F1   Menu", Action::Menu, false);
    }

    pub(super) fn board(&mut self, g: &Game) {
        let [w, h] = g.size.to_array();
        let s = g.state();
        self.markers(g);
        if let Some(preview) = g.sight {
            let legend = sight_area(g, preview);
            let [x, y] = legend.min.to_array();
            self.block([x, y, legend.width(), legend.height()], INK);
            self.label(
                [x + 10., y + 4., 160., 23.],
                "C     LINE OF SIGHT",
                13.,
                GOLD,
            );
            if preview.radius == 0. {
                self.label(
                    [x + 10., y + 26., 164., 20.],
                    "Air contacts only",
                    13.,
                    0xffcb60,
                );
            } else {
                self.label([x + 10., y + 26., 82., 20.], "●  Visible", 13., 0x7ec5ff);
                self.label([x + 92., y + 26., 84., 20.], "●  Blocked", 13., 0xff8179);
            }
            let mut row = y + 51.;
            for (i, (name, radius, tint)) in crate::sight::RINGS.into_iter().enumerate() {
                if preview.radius == 0. || preview.optics.is_some_and(|k| k != i) {
                    continue;
                }
                let tint = if preview.optics.is_some() {
                    0x7ec5ff
                } else {
                    tint
                };
                self.block([x + 11., row + 8., 12., 3.], tint);
                self.label([x + 30., row, 86., 20.], name, 13., IVORY);
                self.label([x + 119., row, 58., 20.], format!("{radius} m"), 13., MUTED);
                row += 21.;
            }
            if let Some((label, radius)) = preview.air_ring {
                self.block([x + 11., row + 8., 12., 3.], 0xffcb60);
                self.label([x + 30., row, 86., 20.], label, 13., IVORY);
                self.label([x + 119., row, 58., 20.], format!("{radius} m"), 13., MUTED);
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
                ("−10s", Action::Seek(-10), 48.),
                (play, Action::Pause, 64.),
                ("+10s", Action::Seek(10), 48.),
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
        self.toolbar(g);
        self.combat_alert(g);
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
    fn markers(&mut self, g: &Game) {
        let s = g.state();
        let marker = if g.history.cursor.is_some() {
            Action::Focus
        } else {
            Action::Target
        };
        let mut space = MarkerSpace::new(g);
        // Ground information is transient. Leave the area available to
        // orders and unit badges as soon as the pointer moves into it.
        if !g.docked() && g.history.cursor.is_none() && idle_orders(g) {
            let x = g.size.x - 228.;
            let y = hint_top(g) + 32.;
            let area = Rect::new(x, y, x + 216., y + 90.);
            if !g.cursor.is_some_and(|p| area.contains(p))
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
        if let Some(r) = &s.relay {
            let p = g.project(r.pos);
            let (msg, tint) = if let Some(n) = r.recovered {
                (format!("Recovered  +{n}"), r.side.map_or(GOLD, |i| TEAM[i]))
            } else if r.opens > s.tick {
                (
                    format!("Relay opens  {}s", (r.opens - s.tick).div_ceil(HZ)),
                    GOLD,
                )
            } else if r.contested {
                ("Relay contested".into(), GOLD)
            } else if let Some(side) = r.side {
                (format!("Relay   {} / 15s", r.held / HZ), TEAM[side])
            } else {
                (
                    format!(
                        "Relay expires  {}s",
                        r.until.saturating_sub(s.tick).div_ceil(HZ)
                    ),
                    GOLD,
                )
            };
            // The relay doubles as an offscreen shortcut. Fall back to the
            // central area if a corner panel covers the clamped position.
            let label = [field, g.field_rect()].into_iter().find_map(|bounds| {
                let x = p.x.clamp(bounds.min.x + 69., bounds.max.x - 69.);
                let y = (p.y - 40.).clamp(bounds.min.y + 2., bounds.max.y - 54.);
                space.reserve(vec2(x, y), vec2(132., 22.), [y], true)
            });
            if let Some(slot) = label {
                self.text([slot.min.x, slot.min.y, 132., 22.], msg, 11., tint, INK)
                    .action = Some(marker(r.pos));
            }
        }
        for (zone, c) in g.map().zones.iter().zip(&s.zones) {
            let [x, y] = g.project(zone.pos).to_array();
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
            let Some(slot) = space.reserve(
                vec2(x, y),
                vec2(w, 22.),
                [top, y + 18., top - 24., y + 42., y + 66.],
                true,
            ) else {
                continue;
            };
            let [left, top] = slot.min.to_array();
            self.text([left, top, w, 20.], label, 11., tint(c), INK)
                .action = Some(marker(zone.pos));
            if let Some(team) = c.capturing {
                self.block([left, top + 18., w, 2.], RAISED);
                self.block([left, top + 18., w * c.progress, 2.], TEAM[team]);
            }
        }

        // Look only at passengers in this seat's filtered view. Stable unit
        // IDs keep the same tags in front when a snapshot changes model order.
        let carriers = g.command_carriers();
        let team = g.team();
        let mut badges = s
            .units
            .iter()
            .filter(|u| u.mounted.is_none() && u.hp > 0.)
            .filter_map(|u| {
                let pos = g.displayed.get(&u.id).copied().unwrap_or(u.pos.into());
                let anchor = crate::field::unit_anchor(g, u, pos.into());
                if !space.on_map(anchor, 0.) {
                    return None;
                }
                let selected = g.highlighted(u.id);
                let aboard = carriers.contains(&u.id);
                let command = aboard || catalog().units[u.kind].commander;
                Some((u, anchor, selected, aboard, command))
            })
            .collect::<Vec<_>>();
        badges.sort_unstable_by_key(|&(u, _, selected, _, command)| {
            (!command, !selected, !u.routing, u.owner != team, u.id)
        });
        for (u, anchor, selected, aboard, command) in badges {
            let y = anchor.y;
            let kind = &catalog().units[u.kind];
            let mine = u.owner == team;
            let side = if !mine && u.team == team {
                GREEN
            } else {
                TEAM[u.team]
            };
            let warm = if selected { GOLD } else { side };
            let gap = crate::field::label_gap(g, u);
            let top = y - 17. - gap;
            let priority = command || selected || u.routing;
            let attempts = if priority {
                6
            } else if g.zoom < 1.5 {
                2
            } else {
                3
            };
            let rows = [top, top - 18., top - 36., y + gap, top - 54., y + gap + 18.]
                .into_iter()
                .take(attempts);
            // Leave room for the full CMD+! warning without wrapping it.
            let width = if aboard && u.routing { 40. } else { 34. };
            let Some(r) = space.reserve(anchor, vec2(width, 17.), rows, priority) else {
                // The field already draws the unit's heading at this anchor.
                // Drop only the crowded label and leave the icon uncovered.
                continue;
            };
            let digging = mine && matches!(u.orders.first(), Some(Command::DigIn));
            let label = if kind.commander {
                if u.routing { "CMD!" } else { "CMD" }
            } else if aboard {
                if u.routing { "CMD+!" } else { "CMD+" }
            } else if u.routing {
                "!"
            } else if mine && suppressed(u) {
                "SUP"
            } else if digging {
                "DIG"
            } else if u.dug_in {
                "DUG"
            } else if u.building.is_some() {
                "IN"
            } else if kind.category == "INF" && kind.capacity > 0 {
                "TRP"
            } else {
                &kind.category
            };
            let fill = if u.routing { 0x511f29 } else { INK };
            let tag = self.text([r.min.x, r.min.y, width, 15.], label, 10., warm, fill);
            if g.can_order() && !g.placing() {
                tag.action = Some(Action::Select(u.id));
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
            if !g.settings.show_health(selected) {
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
        if let Some((p, queued)) = g.order_preview()
            && space.on_map(p, 12.)
        {
            // Open centre keeps a unit, flag or exact landing point visible.
            let (caption, valid) = g.order_caption();
            let color = if !valid {
                0xff8179
            } else if queued {
                GREEN
            } else {
                GOLD
            };
            let label = if queued && valid {
                format!("Queue · {caption}")
            } else {
                caption.to_owned()
            };
            let size = vec2(label.chars().count() as f32 * 7. + 14., 20.);
            let rows = [p.y + 16., p.y - 36., p.y + 39., p.y - 59.];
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
    }
    fn terrain_readout(&mut self, g: &Game) {
        let x = g.size.x - 228.;
        let y = g.size.y - 372.;
        self.block([x, y, 216., 96.], INK);
        let Some(p) = g
            .cursor
            .filter(|&pos| !panel_at(g, pos))
            .map(|pos| g.ground(pos))
        else {
            self.label([x + 12., y + 7., 198., 24.], "TERRAIN", 12., GOLD);
            self.label(
                [x + 12., y + 31., 198., 54.],
                "Hover over the map to check a crossing.",
                14.,
                MUTED,
            );
            return;
        };
        let map = g.map();
        let (text, ink) = if p.iter().any(|n| n.abs() > map.size * 0.5) {
            ("Beyond map edge", MUTED)
        } else if !map.ground(p) {
            ("Open water", TEAM[0])
        } else if !map.walkable(p) {
            ("Solid obstacle", GOLD)
        } else if map.shore(p) < 0. {
            ("Causeway", GOLD)
        } else if let Some(id) = g.state().building_at(p) {
            (map.buildings.get(id).map_or("Dug in", |b| b.name), GOLD)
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
            if map.walkable(p) {
                "Ground route"
            } else {
                "No ground route"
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
            let p = at(zone.pos.into());
            self.block([p.x - 5., p.y - 5., 10., 10.], tint(c));
        }
        for (gate, pos) in g.map().entries[g.team()].iter().enumerate() {
            let p = at((*pos).into());
            self.text(
                [p.x - 8., p.y - 8., 16., 16.],
                (gate + 1).to_string(),
                11.,
                INK,
                if g.gate == Some(gate) {
                    GOLD
                } else {
                    TEAM[g.team()]
                },
            );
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
        if let Some(relay) = &g.state().relay {
            let p = at(relay.pos.into());
            self.text([p.x - 9., p.y - 9., 18., 18.], "R", 11., INK, GOLD);
        }
        // Mark the latest planned destination or next arriving wave without
        // intercepting a minimap click.
        let destination = g.wave.items.last().map(|item| item.pos).or_else(|| {
            g.state()
                .deliveries
                .iter()
                .min_by_key(|d| d.tick)
                .map(|d| d.pos)
        });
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
        self.minimap_alerts(g);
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

    fn airwing_link(&mut self, g: &Game, rect: [f32; 4], compact: bool) {
        let team = g.team();
        let count = g.state().air_slots(team).count();
        let ready = g
            .state()
            .hangar
            .iter()
            .any(|a| a.owner == team && a.ready <= g.state().tick);
        let key = if compact { "" } else { "  [B]" };
        self.text(
            rect,
            format!("Airwing  {count}/{}{key}", isle_rules::AIRWING_LIMIT),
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
                short(&deck.name, if dock { 19 } else { 26 }),
                12.,
                TEAM[team],
                CLEAR,
            );
            self.small([next, y + 4., 24., 24.], "›", Action::Deck(1), false);
        } else {
            self.label(
                [22., y + 3., 203., 26.],
                short(&deck.name, 24),
                13.,
                TEAM[team],
            );
        }
        if dock {
            self.label(
                [20., y + 31., 110., 28.],
                format!("{} cr", s.credits[team]),
                18.,
                GOLD,
            );
            self.text([121., y + 31., 102., 28.], income(g), 13., MUTED, CLEAR);
            self.label([20., y + 106., 62., 25.], "GROUPS", 11., MUTED);
            self.airwing_link(g, [82., y + 106., 138., 25.], false);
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
            self.label(
                [x + 6., text_y, width - 46., 18.],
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
                    ["T", "V", "E"][c.veterancy.min(2) as usize],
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
        let groups_y = rect.max.y - 5. - deck.groups.len().div_ceil(2) as f32 * GROUP_HEIGHT;
        for (i, group) in deck.groups.iter().enumerate() {
            let (x, top) = if dock {
                (16., y + 135. + i as f32 * GROUP_HEIGHT)
            } else {
                (
                    16. + (i % 2) as f32 * 214.,
                    groups_y + (i / 2) as f32 * GROUP_HEIGHT,
                )
            };
            self.text(
                [x, top, 206., 27.],
                short(&group.name, 24),
                13.,
                IVORY,
                NAVY,
            )
            .action = Some(Action::Group(i));
        }
    }
    fn details(&mut self, g: &Game) {
        let x = g.size.x - 228.;
        let s = g.state();
        let shortage = g.wave_shortage();
        let compact = idle_orders(g) && !g.docked();
        self.block([x, 70., 216., if compact { 177. } else { 357. }], INK);
        self.block([x, 70., 216., 1.], RULE);
        if s.phase == Phase::Lobby {
            if g.can_order() {
                let count = s.units.iter().filter(|u| u.owner == g.team()).count();
                let deploying = g.deploying();
                let empty = count == 0 && !deploying;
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
                        "Deploy starter   [P]",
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
                    (true, true) => "Ready with starter",
                    (false, true) => "Play with starter",
                    (true, false) => "Ready",
                    (false, false) => "Start battle",
                };
                self.small(
                    [x + 8., 159., 200., 40.],
                    format!("{start}   [Enter]"),
                    Action::Vote,
                    true,
                );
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
            if g.wave.submitted.is_some() {
                self.disabled([x + 8., 79., 200., 36.], "Sending wave…");
            } else {
                self.small(
                    [x + 8., 79., 200., 36.],
                    if g.wave.confirmed {
                        "Edit confirmed wave   [N]"
                    } else if g.wave.editing {
                        "Finish planning   [N]"
                    } else {
                        "Plan wave   [N]"
                    },
                    Action::Plan,
                    g.wave.editing,
                );
            }
            if !g.wave.items.is_empty() {
                let budget = g.wave_budget();
                let note = match budget {
                    Some((0, cash)) => format!("{} cr · Now · {cash} left", g.wave_cost()),
                    Some((n, cash)) => format!(
                        "{} cr · {n} wave{} · {cash} left",
                        g.wave_cost(),
                        if n == 1 { "" } else { "s" }
                    ),
                    None if g.wave.items.len() > 64 => "64 orders per wave".into(),
                    None => format!("{} cr · Insufficient funds", g.wave_cost()),
                };
                self.text([x + 8., 117., 200., 24.], note, 12., GOLD, CLEAR);
                if g.wave.submitted.is_some() {
                    self.text(
                        [x + 8., 144., 200., 29.],
                        "Waiting for host",
                        14.,
                        GOLD,
                        CLEAR,
                    );
                } else if let Some(index) = shortage {
                    self.text(
                        [x + 8., 144., 200., 29.],
                        format!("Order {} · Out of stock", index + 1),
                        14.,
                        0xff8179,
                        NAVY,
                    );
                } else if g.wave.confirmed {
                    self.text(
                        [x + 8., 144., 200., 29.],
                        format!("Confirmed · {} orders", g.wave.items.len()),
                        14.,
                        GREEN,
                        CLEAR,
                    );
                } else if budget.is_some() {
                    self.small(
                        [x + 8., 144., 200., 29.],
                        format!("Confirm wave  ({})", g.wave.items.len()),
                        Action::ConfirmWave,
                        true,
                    );
                } else {
                    self.text(
                        [x + 8., 144., 200., 29.],
                        "Reduce wave size",
                        14.,
                        TEAM[1],
                        NAVY,
                    );
                }
                if g.wave.submitted.is_none() {
                    self.small([x + 8., 178., 97., 25.], "Undo", Action::Undo, false);
                    self.small(
                        [x + 111., 178., 97., 25.],
                        "Clear",
                        Action::ClearWave,
                        false,
                    );
                }
            } else {
                let next = s.deliveries.iter().min_by_key(|d| d.tick);
                let row = [x + 8., 120., 200., if next.is_some() { 25. } else { 31. }];
                let eta = next.map(|_| format!("{} inbound", s.deliveries.len()));
                if let Some(d) = next {
                    let gate = d.tick.saturating_sub(s.tick).div_ceil(HZ);
                    let goal = match s.delivery_arrival_tick(d) {
                        Some(tick) => format!("Goal ~{}", clock(tick.saturating_sub(s.tick))),
                        None if d.crew.is_some() => "Fuel limit".into(),
                        None => "Goal —".into(),
                    };
                    self.text(
                        [x + 8., 145., 200., 18.],
                        format!("Gate {gate}s · {goal}"),
                        12.,
                        GREEN,
                        CLEAR,
                    );
                }
                if g.room == Room::Practice && !g.paused {
                    let label = match (g.advancing, eta) {
                        (true, None) => "Return to 1×".into(),
                        (false, None) => "8× to next event".into(),
                        (true, Some(text)) => format!("1×   /   {text}"),
                        (false, Some(text)) => format!("8×   /   {text}"),
                    };
                    self.small(row, label, Action::Advance, g.advancing);
                } else {
                    self.text(
                        row,
                        eta.as_deref().unwrap_or("No arrivals pending"),
                        14.,
                        MUTED,
                        NAVY,
                    );
                }
                if g.room == Room::Practice {
                    self.small(
                        [x + 8., 164., 95., 32.],
                        if g.paused { "Resume" } else { "Pause" },
                        Action::Pause,
                        g.paused,
                    );
                    self.small(
                        [x + 109., 164., 99., 32.],
                        format!("{}× speed", g.speed),
                        Action::Speed,
                        false,
                    );
                }
            }
        }
        self.block([x + 10., 206., 196., 1.], RULE);
        if compact {
            if s.phase == Phase::Lobby && !s.units.iter().any(|u| u.owner == g.team()) {
                self.text(
                    [x + 8., 211., 200., 28.],
                    "Place behind your coloured line",
                    13.,
                    MUTED,
                    CLEAR,
                );
            } else {
                self.label([x + 11., 211., 82., 28.], "WASD  Pan", 12., MUTED);
                self.text(
                    [x + 88., 211., 120., 28.],
                    "Select all   Ctrl+A",
                    13.,
                    IVORY,
                    RAISED,
                )
                .action = Some(Action::All);
            }
        } else if s.phase == Phase::Playing && g.placing() {
            let cards = g.buying.as_slice().iter().chain(&g.pending_group);
            let total = cards
                .clone()
                .map(|&i| g.deck().cards[i].cost())
                .sum::<u32>();
            let label = if let Some(id) = g.relaunch {
                s.hangar
                    .iter()
                    .find(|a| a.id == id)
                    .map(|a| format!("Airwing  {:02}   /   Free", a.crew.slot + 1))
                    .unwrap_or_default()
            } else if let Some(i) = g.buying {
                let c = g.deck().cards[i];
                short(&catalog().units[c.unit].name, 24)
            } else {
                format!("{} reinforcements", cards.count())
            };
            self.label([x + 10., 217., 196., 36.], label, 14., GOLD);
            self.label(
                [x + 10., 254., 196., 24.],
                format!("{total} cr     /     ENTRY POINT"),
                12.,
                MUTED,
            );
            for i in 0usize..4 {
                let gate = i.checked_sub(1);
                self.small(
                    [x + 10. + i as f32 * 50., 282., 46., 29.],
                    ["Auto", "1", "2", "3"][i],
                    Action::Gate(gate),
                    g.gate == gate,
                );
            }
            self.label([x + 10., 320., 196., 24.], "ARRIVAL ORDER", 12., MUTED);
            for (i, mode) in [Mode::Move, Mode::Fast, Mode::Reverse, Mode::Attack]
                .into_iter()
                .enumerate()
            {
                self.small(
                    [
                        x + 10. + (i % 2) as f32 * 100.,
                        348. + (i / 2) as f32 * 34.,
                        96.,
                        30.,
                    ],
                    ["Move", "Fast", "Reverse", "Attack"][i],
                    Action::Mode(mode),
                    g.mode == mode,
                );
            }
        } else if let Some(u) = g.inspected_unit() {
            self.inspector(g, x, u);
        } else if g.wave.editing && !g.wave.items.is_empty() {
            let page = g.wave.page;
            let pages = g.wave.items.len().div_ceil(4);
            self.small_if(
                [x + 10., 219., 36., 30.],
                "‹",
                Action::WavePage(-1),
                pages > 1,
            );
            self.text(
                [x + 48., 219., 119., 30.],
                format!("DRAFT   {} / {pages}", page + 1),
                12.,
                GOLD,
                NAVY,
            );
            self.small_if(
                [x + 170., 219., 36., 30.],
                "›",
                Action::WavePage(1),
                pages > 1,
            );
            for (i, item) in g.wave.items.iter().enumerate().skip(page * 4).take(4) {
                let card = g.deck().cards[item.card];
                let y = 255. + (i % 4) as f32 * 41.;
                let tint = if shortage == Some(i) { 0xff8179 } else { IVORY };
                self.label(
                    [x + 11., y, 157., 18.],
                    format!("{}. {}", i + 1, card_title(card.unit)),
                    12.,
                    tint,
                );
                let gate = item
                    .gate
                    .map_or_else(|| "Auto".into(), |i| format!("Gate {}", i + 1));
                self.label(
                    [x + 11., y + 18., 157., 17.],
                    format!("{} cr · {gate} · {:?}", card.cost(), item.movement),
                    11.,
                    MUTED,
                );
                self.small([x + 173., y, 32., 34.], "×", Action::DropOrder(i), false);
            }
        } else if let Some(card) = g.buying {
            let c = g.deck().cards[card];
            let u = &catalog().units[c.unit];
            self.label([x + 11., 219., 194., 42.], short(&u.name, 34), 15., GOLD);
            self.label(
                [x + 11., 264., 194., 40.],
                c.transport
                    .map(|i| format!("+ {}", catalog().units[i].name))
                    .unwrap_or_else(|| {
                        if u.category == "AIR" {
                            format!("AIR   /   {}s fuel", u.fuel_ticks() / HZ)
                        } else {
                            u.category.clone()
                        }
                    }),
                13.,
                IVORY,
            );
            let aa = u.weapons.first().filter(|_| u.air_defence.is_some());
            let split_aim = aa.filter(|w| w.plane_aim.is_some()).map(aa_aim);
            let (height, size) = if split_aim.is_some() {
                (23., 13.)
            } else {
                (25., 14.)
            };
            for (i, t) in [
                format!("{} HP · {}", u.hp, travel_speed(c)),
                if u.ground_sight().is_none() {
                    format!("Air only   {} m", u.sight.max(u.air_sight))
                } else if let Some(radius) = u.helicopter_sight() {
                    format!("HEL {radius} m · AIR {} m", u.weapons[0].range)
                } else if let Some(radius) = u.air_optics {
                    format!("Air {radius} m · Ground {} m", u.sight)
                } else if let Some((label, radius)) = crate::sight::air_ring(u) {
                    format!("{label} {radius} m · Sight {} m", u.sight)
                } else {
                    format!("Vision   {} m", u.sight)
                },
                format!("Stock   {}   /   {} cr", g.available(card), c.cost()),
                if let Some(w) = aa {
                    if w.helicopter_range.is_some() {
                        format!(
                            "{:.0}% hit  •  {} damage",
                            w.accuracy_at(c.veterancy) * 100.,
                            w.damage_at(c.veterancy)
                        )
                    } else if split_aim.is_some() {
                        format!("{} m  •  {} missiles", w.range, w.ammo)
                    } else {
                        format!("{} m  /  {}", w.range, aa_aim(w))
                    }
                } else {
                    format!("Forward   +{} m", u.forward)
                },
            ]
            .into_iter()
            .chain(split_aim)
            .enumerate()
            {
                self.label(
                    [x + 11., 309. + i as f32 * height, 195., height],
                    t,
                    size,
                    MUTED,
                );
            }
        } else if let Some(u) = g.selected.first().and_then(|&id| g.unit(id)) {
            self.inspector(g, x, u);
        } else {
            if let Some(place) = inspected_place(g) {
                self.label([x + 11., 218., 194., 30.], place.title, 17., GOLD);
                self.label([x + 11., 248., 194., 25.], place.kind, 15., IVORY);
                self.label([x + 11., 278., 194., 26.], place.detail, 13., MUTED);
                self.label([x + 11., 304., 194., 26.], place.note, 13., MUTED);
            } else {
                self.label([x + 11., 218., 200., 28.], "ORDERS", 13., GOLD);
                self.label(
                    [x + 11., 249., 193., 94.],
                    if s.phase == Phase::Lobby {
                        "Deploy a starter or pick a card and click behind your coloured line."
                    } else {
                        "Drag to select. Right-click to move. Hold Shift to queue orders."
                    },
                    15.,
                    IVORY,
                );
            }
            self.label([x + 11., 341., 193., 24.], "WASD    Pan camera", 14., MUTED);
            self.small(
                [x + 10., 371., 196., 37.],
                "Select all    Ctrl+A",
                Action::All,
                false,
            );
        }
    }
    fn inspector(&mut self, g: &Game, x: f32, u: &Unit) {
        let d = &catalog().units[u.kind];
        self.unit_stats(g, x, u);
        if u.owner != g.team() {
            self.contact_stats(g, x, u);
            return;
        }
        // The lead vehicle can be ineligible. Track the last squad to finish
        // separately from the lead unit's cargo, suppression and fire control.
        let selected = g.selected.len();
        let mut remaining = 0;
        let mut dug_in = 0;
        for unit in g.controlled_selection() {
            if unit.orders.first() == Some(&Command::DigIn) {
                remaining = remaining.max(DIG_IN_TICKS.saturating_sub(unit.elapsed));
            } else if unit.dug_in {
                dug_in += 1;
            }
        }
        let title = if remaining > 0 {
            let progress = 1. - remaining as f32 / DIG_IN_TICKS as f32;
            self.block([x + 11., 240., 194., 2.], RULE);
            self.block([x + 11., 240., (194. * progress).max(1.), 2.], GOLD);
            format!("{selected} SELECTED   ·   DIG {}s", remaining.div_ceil(HZ))
        } else if dug_in > 0 && selected > 1 {
            format!("{selected} SELECTED   ·   {dug_in} DUG IN")
        } else if u.dug_in {
            "1 SELECTED   ·   DUG IN".into()
        } else {
            match g.arrival.filter(|a| a.unit == u.id) {
                Some(crate::Arrival {
                    due: Some(tick), ..
                }) => format!(
                    "1 SELECTED   ·   ETA ~{}",
                    clock(tick.saturating_sub(g.state().tick))
                ),
                Some(_) if u.plane() => "1 SELECTED   ·   Fuel limit".into(),
                _ => format!("{selected} SELECTED"),
            }
        };
        self.label([x + 11., 218., 199., 26.], title, 13., GOLD);
        let cargo = g.state().units.iter().find(|v| v.mounted == Some(u.id));
        let pinned = suppressed(u) && !u.routing && !u.evacuating();
        let blocked = matches!(u.orders.first(), Some(Command::Attack(id)) if g.state().attack_blocked(u, *id));
        let firing = fire_control(g, u);
        let boarding = match u.orders.first() {
            Some(Command::Mount(_)) => Some("Boarding transport"),
            Some(Command::Pickup(_)) => Some("Picking up infantry"),
            _ => None,
        };
        let status = if u.routing {
            "Routing".into()
        } else if u.evacuating() {
            "Evacuating".into()
        } else if pinned {
            "Suppressed · Cannot fire".into()
        } else if blocked {
            if u.path.is_empty() {
                "Shot blocked"
            } else {
                "Repositioning"
            }
            .into()
        } else if let Some(status) = &firing {
            status.clone()
        } else if let Some(status) = boarding {
            status.into()
        } else if let Some(passenger) = cargo {
            if catalog().units[passenger.kind].commander {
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
            let name = if !site.defensive {
                "Garrison"
            } else if site.heavy {
                "Bunker"
            } else {
                "Trench"
            };
            format!("{name}   {:.0} HP", site.hp)
        } else if !u.plane() && d.limited_ammo() && u.ammo.first() == Some(&0) {
            "Empty · resupply at gate".into()
        } else if u.return_fire {
            "Return fire only".into()
        } else if u.building.is_some() {
            "Garrisoned".into()
        } else if !u.path.is_empty() {
            "Moving".into()
        } else if d.category == "AIR" {
            "Circling".into()
        } else {
            "Holding".into()
        };
        let warning = pinned || u.routing || blocked;
        let status = if u.plane() {
            let fuel = u.fuel_left(g.state().tick).div_ceil(HZ);
            let state = if pinned { "Suppressed" } else { &status };
            format!("Fuel {fuel}s · {state}")
        } else if !warning
            && firing.is_none()
            && boarding.is_none()
            && let Some(w) = d
                .weapons
                .first()
                .filter(|w| w.helicopter_range.is_some() && u.ammo.first() != Some(&0))
        {
            format!(
                "{:.0}% · {} dmg · {status}",
                w.accuracy_at(u.veterancy) * 100.,
                w.damage_at(u.veterancy)
            )
        } else {
            status
        };
        self.label(
            [x + 11., 361., 195., 24.],
            status,
            13.,
            if warning { GOLD } else { IVORY },
        );
        let rect = [x + 10., 389., 196., 29.];
        if let Some((message, action)) = capture_hint(g) {
            self.text(
                rect,
                message,
                13.,
                if action.is_some() { INK } else { GOLD },
                if action.is_some() { GOLD } else { NAVY },
            )
            .action = action;
        } else {
            self.small(rect, "Select all   /   Ctrl+A", Action::All, false);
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
        self.label(
            [x + 11., 365., 194., 22.],
            format!("Stealth   {}", d.stealth_rating),
            13.,
            MUTED,
        );
        let equipment = if d.capacity > 0 {
            format!("Transport capacity   {}", d.capacity)
        } else if let Some(w) = d.weapons.first() {
            short(&w.name, 26)
        } else {
            "Unarmed".into()
        };
        self.label([x + 11., 389., 194., 23.], equipment, 13., IVORY);
    }
    fn toolbar(&mut self, g: &Game) {
        use icons::Icon;
        let bar = toolbar_area(g);
        let hold = g.holding_fire();
        let selected = g.selected_orders();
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
        let row = [
            ("Move   M", Action::Mode(Mode::Move), Icon::Move),
            ("Fast   F", Action::Mode(Mode::Fast), Icon::Fast),
            (
                if selected || g.placing() && g.state().phase == Phase::Playing {
                    "Attack   T"
                } else {
                    "Attack"
                },
                Action::Mode(Mode::Attack),
                Icon::Attack,
            ),
            ("Reverse   R", Action::Mode(Mode::Reverse), Icon::Reverse),
            (
                if selected { "Stop   Q" } else { "Stop" },
                Action::Command(Command::Stop),
                Icon::Stop,
            ),
            (
                if selected { "Dig in   Y" } else { "Dig in" },
                dig,
                Icon::Dig,
            ),
            ("Evac   V", evac, Icon::Evac),
            ("Unload   E", Action::Command(Command::Unload), Icon::Unload),
            ("Occupy   G", Action::Mode(Mode::Garrison), Icon::Occupy),
            ("Exit   U", Action::Command(Command::Ungarrison), Icon::Exit),
            (
                if g.state().phase == Phase::Lobby {
                    "Refund   L"
                } else {
                    "Sell   X"
                },
                Action::Command(Command::Sell),
                Icon::Sell,
            ),
            (
                if hold { "Fire freely   H" } else { "Hold   H" },
                Action::Command(Command::ReturnFire(!hold)),
                if hold { Icon::Fire } else { Icon::Hold },
            ),
            ("Clear", Action::Clear, Icon::Clear),
        ];
        let mut context = None;
        if has_toolbar(g) {
            self.block([bar.min.x, bar.min.y, bar.width(), bar.height()], INK);
            let hover = g.cursor.filter(|_| g.can_order());
            let stride = (bar.width() - 8.) / if mixed_air { 13. } else { 12. };
            let mut x = bar.min.x + 4.;
            let y = bar.min.y + 4.;
            for (title, action, icon) in row {
                if action == evac && planes == 0 || action == dig && planes > 0 && !mixed_air {
                    continue;
                }
                let count = g.eligible_count(action);
                let active = count > 0 && matches!(action, Action::Mode(mode) if mode == g.mode);
                let ink = if count == 0 {
                    0x7c929f
                } else if active {
                    GOLD
                } else {
                    IVORY
                };
                let fill = if active { SELECTED } else { CLEAR };
                let item = self.text([x + 1., y, stride - 2., 56.], title, 12., ink, fill);
                item.icon = Some(icon);
                item.action = (count > 0).then_some(action);
                item.disabled = count == 0;
                if hover.is_some_and(|p| item.rect.contains(p)) {
                    if count == 0 {
                        context = Some(g.blocked_reason(action).to_owned());
                    } else if count < g.selected.len() {
                        context = Some(format!("{count} of {} eligible", g.selected.len()));
                    } else if action == dig {
                        context = Some(format!("Build cover  ·  {}s", DIG_IN_TICKS / HZ));
                    }
                }
                if let Some(key) = item.caption().1 {
                    let key = key.to_owned();
                    self.text(
                        [x + stride - 16., y + 1., 14., 14.],
                        key,
                        10.,
                        if count > 0 { GOLD } else { ink },
                        CLEAR,
                    );
                }
                if active {
                    self.block([x + 1., y + 54., stride - 2., 2.], GOLD);
                }
                if matches!(icon, Icon::Reverse | Icon::Exit) {
                    self.block([x + stride, y + 5., 1., 46.], RULE);
                }
                x += stride;
            }
        }
        let standings;
        let (hint, compact) = if let Some(why) = context.as_deref() {
            (why, why)
        } else if g.relaunch.is_some() {
            (
                "Click a destination for the free sortie   •   Right-click or Esc cancels",
                "Free sortie  •  Pick destination",
            )
        } else if g.placing() {
            (
                "Click a destination   •   Shift repeats   •   Right-click or Esc cancels",
                "Shift repeats  •  Esc cancels",
            )
        } else if g.wave.editing {
            (
                "Choose a card or group, then click its destination.",
                "Pick cards and destinations",
            )
        } else if let Some(stakes) = g.stakes() {
            standings = stakes;
            (standings.as_str(), standings.as_str())
        } else {
            self.guidance(g);
            return;
        };
        if g.docked() {
            self.text([12., g.size.y - 406., 788., 28.], hint, 13., IVORY, INK);
        } else {
            self.text(
                [g.size.x - 228., hint_top(g), 216., 24.],
                compact,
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
fn capture_hint(g: &Game) -> Option<(String, Option<Action>)> {
    let state = g.state();
    let (u, aboard) = guidance::command_unit(g).filter(|(u, _)| g.selected.contains(&u.id))?;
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
    let zone = g
        .map()
        .zones
        .iter()
        .zip(&state.zones)
        .find(|(z, _)| guidance::inside(z, u.pos));
    let text = if state.phase == Phase::Lobby {
        if !u.orders.is_empty() {
            "Press Enter when ready"
        } else if aboard {
            "Capture on foot"
        } else if g.guidance_dismissed || state.round > 1 {
            "Right-click a flag"
        } else {
            "Hold a flag for 3s"
        }
    } else if u.routing {
        "Routing · cannot capture"
    } else if let Some((_, flag)) = zone {
        if flag.owner == Some(g.team()) && !flag.contested && flag.capturing.is_none() {
            "Flag secured"
        } else if aboard && !g.map().walkable(u.pos) {
            "Move to clear ground"
        } else if aboard && g.eligible_command(u.id, Command::Unload) {
            return Some((
                "Unload CMD to capture [E]".into(),
                Some(Action::Command(Command::Unload)),
            ));
        } else if aboard {
            g.blocked_reason(Action::Command(Command::Unload))
        } else if u.airborne() {
            if !g.map().walkable(u.pos) {
                "Find clear landing ground"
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
            "Hold for 3s to capture"
        }
    } else if aboard {
        "Capture on foot"
    } else {
        "Move CMD to a flag"
    };
    Some((text.into(), None))
}

#[test]
fn solo_speed_control_accelerates_to_next_event_and_cancels() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    let button = |g: &Game, label| {
        layout(g)
            .into_iter()
            .find(|i| i.content == label)
            .unwrap_or_else(|| panic!("missing {label}"))
    };
    let start = button(&g, "8× to next event");
    assert!(start.action.is_some() && start.action == hit(&g, start.rect.center()));
    g.perform(start.action.unwrap());
    assert_eq!(g.speed, 8);
    let stop = button(&g, "Return to 1×");
    g.perform(stop.action.unwrap());
    assert_eq!(g.speed, 1);
    g.view.state.deliveries.push(isle_rules::Delivery {
        tick: 3 * HZ,
        ..default()
    });
    let arrival = layout(&g)
        .into_iter()
        .find(|i| i.content.contains("inbound"))
        .unwrap();
    assert!(arrival.action == Some(Action::Advance));
    g.room = Room::Guest;
    assert!(!layout(&g).iter().any(|i| i.action == Some(Action::Advance)));
}

#[test]
fn deployment_prompt_does_not_hide_the_southern_boundary() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Starter);
    for size in [vec2(1280., 720.), vec2(1280., 1563.)] {
        g.size = size;
        let mut layout = Layout::default();
        layout.toolbar(&g);
        let prompt = layout
            .0
            .iter()
            .find(|i| i.action == Some(Action::DismissGuidance))
            .unwrap();
        assert!(prompt.rect.intersect(g.field_rect()).area() == 0.);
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
    g.guidance_dismissed = true;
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
fn crowded_helicopters_keep_their_arrows_when_labels_do_not_fit() {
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
            pos: g.ground(center + vec2(10., 1.5) * (id as f32 - 5.5)),
            ..default()
        })
        .collect();
    let mut markers = Layout::default();
    markers.markers(&g);
    let labels = markers.0.iter().filter(|i| i.content == "HEL").count();
    assert!((1..g.state().units.len()).contains(&labels));
    for u in &g.state().units {
        let anchor = crate::field::unit_anchor(&g, u, u.pos);
        assert_eq!(g.waypoint(anchor), Some(u.id));
        assert!(
            !markers
                .0
                .iter()
                .any(|i| i.fill != CLEAR && i.rect.contains(anchor)),
            "HUD obscures the direction of helicopter {}",
            u.id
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
            let mut labels = vec![
                items
                    .iter()
                    .find(|i| i.action == Some(Action::Target(pos)))
                    .unwrap()
                    .rect,
            ];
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
    g.view.state.units[0].suppression = 85.;
    assert!(shows(&g, "Suppressed") && !shows(&g, "Repositioning"));
    g.view.state.units[0].suppression = 0.;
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
        morale: 20.,
        ..default()
    }];
    for (level, routing, status, badge) in [
        (79., false, "Holding", "TNK"),
        (80., false, "Suppressed", "SUP"),
        (79., false, "Holding", "TNK"),
        (95., true, "Routing", "!"),
    ] {
        g.view.state.units[0].suppression = level;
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
    assert!(capture_hint(&g).unwrap().1 == Some(Action::Select(2)));
    g.perform(Action::Select(2));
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
    assert!(capture_hint(&g).unwrap().1 == Some(Action::Command(Command::Stop)));
    g.view.state.units[0].orders.clear();
    g.view.state.units[0].landing_ticks = HZ;
    assert!(capture_hint(&g).unwrap().0.contains("1s"));
    g.view.state.units[0].landing_ticks = isle_rules::LANDING_TICKS;
    g.view.state.units[0].routing = true;
    assert!(capture_hint(&g).unwrap().0.contains("Routing"));
    g.view.state.units[0].routing = false;
    g.view.state.zones[0].contested = true;
    assert!(capture_hint(&g).unwrap().0.contains("Contested"));
    g.view.state.zones[0].contested = false;
    g.view.state.zones[0].capturing = Some(g.team());
    g.view.state.zones[0].progress = 0.5;
    assert!(capture_hint(&g).unwrap().0.contains("50%"));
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
fn fixed_shortcuts_match_the_toolbar_and_field_guide() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Starter);
    g.perform(Action::Vote);
    let items = layout(&g);
    for title in ["Attack   T", "Stop   Q", "Dig in   Y", "Plan wave   [N]"] {
        assert!(items.iter().any(|i| i.content == title), "{title}");
    }
    for (page, tag) in [
        (2, "WASD always"),
        (3, "Tap or hold T"),
        (3, "Q stops"),
        (3, "Y digs in over 30s"),
        (6, "press N"),
    ] {
        g.guide = Some(page);
        assert!(layout(&g).iter().any(|i| i.content.contains(tag)), "{tag}");
    }
}

#[test]
fn wasd_hints_match_the_pause_menu_and_camera_settings() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Starter);
    g.perform(Action::Vote);
    let mut menu = Layout::default();
    menu.pause(&g);
    let mut preferences = Layout::default();
    preferences.preferences(&g);
    for panel in [menu, preferences] {
        for hint in ["WASD", "T attack move", "Q stop", "Y dig in", "N plan wave"] {
            assert!(panel.0.iter().any(|i| i.content.contains(hint)), "{hint}");
        }
        assert!(!panel.0.iter().any(|i| i.content.contains("Contextual")));
    }
}

#[test]
fn order_hints_follow_the_selection() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Starter);
    g.perform(Action::Vote);
    for has_selection in [true, false] {
        let mut layout = Layout::default();
        layout.board(&g);
        assert!(layout.0.iter().any(|i| i.content == "Plan wave   [N]"));
        for title in ["Attack   T", "Stop   Q", "Dig in   Y"] {
            assert_eq!(
                layout.0.iter().any(|item| item.content == title),
                has_selection
            );
        }
        assert_ne!(
            layout.0.iter().any(|item| item.content.contains("WASD")),
            has_selection
        );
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
fn inspect_the_main_between_a_pump_and_its_town() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Clear);
    g.zoom = g.zoom_for_width(2000.);
    let line = &crate::terrain::water_mains(0)[22];
    let p = line.path[0].lerp(line.path[1], 0.2);
    let tip = inspect_ground(&g, p, false).unwrap();
    assert_eq!(tip.title, "Water main");
    assert_eq!(tip.detail, g.map().supply(22).name);
    assert!(tip.note.contains(g.map().buildings[22].name));
}

#[test]
fn command_badges_keep_clear_of_order_receipts_and_diagnostics() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.perform(Action::Vote);
    g.guidance_dismissed = true;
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
    g.view.state.units[0].suppression = 80.;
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
            .filter(|i| g.field_rect().contains(i.rect.center()) && i.rect.size() == vec2(34., 15.))
            .map(|i| i.content)
            .collect::<Vec<_>>()
    };
    let mut samples = Vec::new();
    for (tick, mounted, suppression) in [(0, None, 0.), (HZ, Some(1), 80.), (2 * HZ, None, 79.)] {
        g.view.state.tick = tick;
        g.view.state.units[1].mounted = mounted;
        g.view.state.units[2].suppression = suppression;
        if tick == HZ {
            let site = isle_rules::Defense {
                pos: g.view.state.units[3].pos,
                heading: 0.,
                heavy: false,
            };
            g.view.state.defenses.push(site);
            g.view.state.buildings.push(site.max_hp());
        }
        g.view.state.units[3].building = (tick == HZ).then_some(g.map().buildings.len());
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
    g.view.state.units[0].suppression = 80.;
    assert!(shows(&g, "Suppressed · Cannot fire"));
    g.view.state.units[0].suppression = 0.;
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
    assert!(shows(&g, "Ready · 30% · 4 dmg"));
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
    assert_eq!(fire_control(&g, &u).as_deref(), Some("Aiming 50% · 0.3s"));
    u.aim = HZ;
    u.timers[1] = 0.45;
    assert_eq!(fire_control(&g, &u).as_deref(), Some("Reloading · 0.5s"));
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
fn compact_roster_folds_without_moving_the_map_or_losing_the_filter() {
    let mut g = Game::default();
    g.launch(Room::Practice);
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
    g.perform(Action::Plan);
    assert!(card(&g));
}

#[test]
fn commands_share_one_row_with_a_full_click_target() {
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
    assert!(buttons.len() >= 5);
    for item in buttons {
        assert!(toolbar_area(&g).contains(item.rect.center()));
        assert!(item.rect.width() >= 48. && item.rect.height() >= 48.);
        assert!(hit(&g, item.rect.center()) == item.action);
    }
}

#[test]
fn empty_deployment_does_not_reserve_an_inactive_command_strip() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    assert!(!panel_at(&g, toolbar_area(&g).center()));
    assert!(!layout(&g).iter().any(|i| i.icon.is_some()));
    g.perform(Action::Starter);
    assert!(panel_at(&g, toolbar_area(&g).center()));
    assert!(layout(&g).iter().any(|i| i.icon.is_some()));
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
                        panel_at(&g, target) && hit(&g, target) == item.action,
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
fn left_drawer_folds_in_all_phases_without_disturbing_placement() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    for phase in [None, Some(Action::Vote), Some(Action::Plan)] {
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
        if !g.wave.editing {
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
            assert!(layout(&g).iter().any(|i| i.action == Some(Action::All)));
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
        for unit in
            g.state().units.iter().filter(|u| {
                u.owner == g.team() && u.present() && (u.pos[1] - gate[1]).abs() < 6500.
            })
        {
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
    assert_eq!(g.blocked_reason(dig), "Unload infantry first [E]");
    g.perform(Action::Command(Command::Unload));
    g.zoom = g.zoom_for_width(480.);
    g.focus_point(g.unit(squad).unwrap().pos);
    let cards = layout(&g);
    for (id, badge) in [(carrier, "TRP"), (squad, "INF")] {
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
    assert_eq!(g.blocked_reason(dig), "Dug in · Exit [U]");
    g.perform(Action::Command(Command::Ungarrison));
    step(&mut g, 5 * HZ);
    assert!(!g.unit(squad).unwrap().dug_in);
    assert!(g.toolbar_enabled(dig));
}

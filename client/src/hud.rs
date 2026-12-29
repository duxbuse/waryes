mod airwing;
mod alert;
pub mod armoury;
mod board;
mod guide;
mod icons;
mod interaction;
mod logistics;
mod minimap;
mod preferences;
mod presentation;
mod rings;
mod teams;

use super::{Action, Command, Game, Hotkey, Mode, Room, hotkeys};
use bevy::prelude::*;
#[cfg(test)]
pub(super) use board::roster_area;
#[cfg(test)]
pub(super) use icons::Icon;

pub(super) use board::{hit, mini, over_roster, panel_at, selection_area, target_at};
pub(super) use interaction::{FieldHover, Target};
use isle_net::Path;
use isle_rules::{HZ, Phase, catalog::catalog, maps};

#[derive(Clone, Copy, PartialEq)]
enum ToggleState {
    On,
    Off,
    Mixed,
}

impl ToggleState {
    fn from_enabled(mut values: impl Iterator<Item = bool>) -> Self {
        let first = values.next().unwrap_or(false);
        if values.any(|v| v != first) {
            Self::Mixed
        } else if first {
            Self::On
        } else {
            Self::Off
        }
    }

    fn caption(self, title: &str) -> String {
        let state = match self {
            Self::On => "ON",
            Self::Off => "OFF",
            Self::Mixed => "MIXED",
        };
        format!("{title} · {state}")
    }
}

fn weapon_range(w: &isle_rules::catalog::Weapon) -> String {
    if w.artillery.is_some() {
        format!("{}–{} km", w.minimum_range() / 1000., w.range / 1000.)
    } else {
        format!("{} m", w.range)
    }
}

fn compact_number(value: f32) -> String {
    format!("{value:.2}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .into()
}

fn drive_rates(unit: &isle_rules::catalog::UnitType, rank: u32) -> Option<[String; 2]> {
    (unit.acceleration_mps2 > 0.).then(|| {
        // A two-decimal base rate can gain two more places from the crew bonus.
        let rate = |label: &str, value: f32| {
            let number = format!("{value:.4}");
            let number = number.trim_end_matches('0').trim_end_matches('.');
            format!("{label} {number} m/s²")
        };
        [
            rate("Acceleration", unit.acceleration(rank)),
            rate("Braking", unit.braking(rank)),
        ]
    })
}

fn drive_bonus(unit: &isle_rules::catalog::UnitType, rank: u32) -> Option<String> {
    (unit.acceleration_mps2 > 0.).then(|| {
        let bonus = isle_rules::catalog::UnitType::drive_bonus_percent(rank);
        format!("Acceleration & braking +{bonus}%")
    })
}

fn travel_speed(card: isle_rules::catalog::Card) -> String {
    let mover = &catalog().units[card.transport.unwrap_or(card.unit)];
    let label = if card.transport.is_some() {
        "Carrier"
    } else if mover.can_fly() {
        "Cruise"
    } else {
        "Road"
    };
    format!(
        "{label} {} km/h",
        compact_number(mover.road * mover.speed_factor(card.veterancy))
    )
}

fn tick_seconds(ticks: u32) -> String {
    compact_number(ticks as f32 / HZ as f32)
}

fn crew_seconds(seconds: f32, rank: u32) -> String {
    compact_number(isle_rules::catalog::crew_time(seconds, rank))
}

fn aa_aim(weapon: &isle_rules::catalog::Weapon, rank: u32) -> String {
    let aim = crew_seconds(weapon.aim, rank);
    match weapon.plane_aim {
        Some(plane) => format!("Aim  HEL {aim}s · AIR {}s", crew_seconds(plane, rank)),
        None => format!("{aim}s aim"),
    }
}

const INK: u32 = 0x0b151d;
const NAVY: u32 = 0x14232d;
const RAISED: u32 = 0x20333f;
const IVORY: u32 = 0xe9eff1;
const MUTED: u32 = 0xa7bbc4;
const GOLD: u32 = 0xeec076;
const GREEN: u32 = 0x81dfbd;
const TEAM: [u32; 2] = [0x66cefc, 0xff8d79];
const CLEAR: u32 = 0x1000000;
const MENU_SHADE: u32 = 0x1000001;
const RULE: u32 = 0x314553;
const SELECTED: u32 = 0x263d4b;
const SIDE: [&str; 2] = ["AZURE", "EMBER"];

/// Team colours describe battlefield ownership. Factions keep their own palette across sides.
pub(crate) fn faction_style(division: usize) -> (&'static str, u32) {
    match catalog().divisions[division].faction.as_str() {
        "sdf" => ("SDF", GREEN),
        "vanguard" => ("Vanguard", GOLD),
        _ => ("Independent", IVORY),
    }
}

pub(crate) fn color(hex: u32) -> Color {
    if matches!(hex, CLEAR | MENU_SHADE) {
        Color::NONE
    } else {
        Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
    }
}

#[derive(Resource)]
pub(crate) struct HudAssets {
    cursors: interaction::OrderCursors,
    icons: Handle<Image>,
    rings: Handle<Image>,
    weapons: Handle<Image>,
    bold: Handle<Font>,
    regular: Handle<Font>,
}

pub fn setup(
    mut commands: Commands,
    mut fonts: ResMut<Assets<Font>>,
    mut images: ResMut<Assets<Image>>,
) {
    commands.init_resource::<FieldHover>();
    commands.insert_resource(HudAssets {
        cursors: interaction::OrderCursors::new(&mut images),
        icons: images.add(icons::sheet()),
        rings: images.add(rings::sheet()),
        weapons: images.add(armoury::art::sheet()),
        bold: fonts.add(Font::from_bytes(
            include_bytes!("../fonts/DejaVuSansCondensed-Bold.ttf").to_vec(),
        )),
        regular: fonts.add(Font::from_bytes(
            include_bytes!("../fonts/DejaVuSansCondensed.ttf").to_vec(),
        )),
    });
}

#[derive(PartialEq)]
pub(crate) struct Item {
    pub rect: Rect,
    rotation: Rot2,
    pub action: Option<Action>,
    content: String,
    size: f32,
    ink: u32,
    fill: u32,
    edge: u32,
    disabled: bool,
    left: bool,
    text_inset: f32,
    icon: Option<icons::Icon>,
    dial: Option<rings::Dial>,
    weapon: Option<armoury::art::WeaponArt>,
    minimap: Option<usize>,
    fog: Option<Handle<Image>>,
}

impl Item {
    pub(crate) fn caption(&self) -> &str {
        &self.content
    }

    fn background(&self) -> Color {
        // Preserve contrast on small tactical badges and on the minimap.
        let alpha = match self.fill {
            INK if self.rect.height() >= 300. && self.rect.width() >= 320. => 0.98,
            INK if self.rect.height() >= 30. => 0.94,
            NAVY if self.minimap.is_none() => 0.92,
            RAISED => 0.95,
            _ => return color(self.fill),
        };
        color(self.fill).with_alpha(alpha)
    }

    fn regular(&self) -> bool {
        // Short map labels must remain readable over both snow and woods.
        self.size >= 11.
            && self.size <= 16.
            && (self.ink == MUTED || (self.size >= 13. && self.ink == IVORY && self.fill != GOLD))
            && !matches!(self.action, Some(Action::Select(_) | Action::Target(_)))
    }
}

#[derive(Default)]
struct Layout(Vec<Item>);

impl Layout {
    fn suspend_controls(&mut self) {
        for item in &mut self.0 {
            item.action = None;
            item.disabled = false;
        }
    }

    fn text(
        &mut self,
        [x, y, w, h]: [f32; 4],
        text: impl Into<String>,
        size: f32,
        ink: u32,
        fill: u32,
    ) -> &mut Item {
        self.0.push(Item {
            rect: Rect::new(x, y, x + w, y + h),
            rotation: Rot2::IDENTITY,
            action: None,
            content: text.into(),
            size,
            ink,
            fill,
            edge: CLEAR,
            disabled: false,
            left: false,
            text_inset: 0.,
            icon: None,
            dial: None,
            weapon: None,
            minimap: None,
            fog: None,
        });
        self.0.last_mut().unwrap()
    }
    fn label(&mut self, rect: [f32; 4], text: impl Into<String>, size: f32, ink: u32) {
        self.text(rect, text, size, ink, CLEAR).left = true;
    }
    fn block(&mut self, rect: [f32; 4], fill: u32) {
        self.text(rect, "", 1., IVORY, fill);
    }
    fn disabled(&mut self, rect: [f32; 4], title: impl Into<String>) {
        self.text(rect, title, 14., MUTED, NAVY).disabled = true;
    }
    fn small_if(&mut self, rect: [f32; 4], title: &str, action: Action, enabled: bool) {
        if enabled {
            self.small(rect, title, action, false);
        } else {
            self.disabled(rect, title);
        }
    }
    fn button(&mut self, rect: [f32; 4], title: &str, action: Action, primary: bool) {
        let (fg, bg) = if primary {
            (INK, GOLD)
        } else {
            (IVORY, RAISED)
        };
        self.text(rect, title, 16., fg, bg).action = Some(action);
    }
}
fn link(g: &Game) -> (String, u32) {
    if g.room == Room::Practice {
        return ("CPU  /  OFFLINE".into(), GREEN);
    }
    let tint = match g.view.path {
        Path::Waiting => MUTED,
        Path::Relay => GOLD,
        Path::Direct => GREEN,
    };
    let mut line = g.view.status.clone();
    if let Some(ms) = g.view.rtt_ms {
        if ms == 0 {
            line.push_str("   /   <1 ms");
        } else {
            line.push_str(&format!("   /   {ms} ms"));
        }
    }
    (line, tint)
}

#[derive(Default)]
pub(crate) struct Panels(Vec<(Entity, Entity, Item)>);

// Stable slots keep the HUD in the UI tree while markers and the clock move.
pub fn paint(
    g: Res<Game>,
    assets: Res<HudAssets>,
    mut pointer: interaction::Pointer,
    mut slots: Local<Panels>,
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut maps: Local<[Option<Handle<Image>>; maps::COUNT]>,
) {
    let mut items = layout(&g);
    pointer.present(&g, &mut items, &assets.cursors, &mut commands);
    rings::update(&items, &slots, &mut images, &assets.rings);
    while slots.0.len() > items.len() {
        commands.entity(slots.0.pop().unwrap().0).despawn();
    }
    for (i, item) in items.into_iter().enumerate() {
        let previous = slots.0.get(i);
        if previous.is_some_and(|(_, _, last)| *last == item) {
            continue;
        }
        let (panel, text) = if let Some((panel, text, _)) = previous {
            (*panel, *text)
        } else {
            let panel = commands.spawn(ZIndex(i as i32)).id();
            let text = commands.spawn(ChildOf(panel)).id();
            (panel, text)
        };
        let r = item.rect;
        let has_caption = item.icon.is_some() && !item.content.is_empty();
        commands.entity(panel).insert((
            Node {
                position_type: PositionType::Absolute,
                left: px(r.min.x),
                top: px(r.min.y),
                width: px(r.width()),
                height: px(r.height()),
                align_items: if has_caption {
                    AlignItems::End
                } else {
                    AlignItems::Center
                },
                padding: UiRect {
                    left: px(item.text_inset),
                    bottom: px(if has_caption { 5. } else { 0. }),
                    ..default()
                },
                justify_content: if item.left {
                    JustifyContent::Start
                } else {
                    JustifyContent::Center
                },
                border_radius: BorderRadius::all(px(if r.height() < 8. || r.width() < 8. {
                    0.
                } else {
                    2.
                })),
                ..default()
            },
            BackgroundColor(item.background()),
        ));
        // Restore the identity when this reusable panel stops being a leader.
        if item.rotation != Rot2::IDENTITY
            || previous.is_some_and(|(_, _, last)| last.rotation != Rot2::IDENTITY)
        {
            commands
                .entity(panel)
                .insert(UiTransform::from_rotation(item.rotation));
        }
        if item.fill == MENU_SHADE {
            let base = color(INK);
            commands
                .entity(panel)
                .insert(BackgroundGradient::from(LinearGradient::to_right(vec![
                    ColorStop::percent(base.with_alpha(0.98), 0.),
                    ColorStop::percent(base.with_alpha(0.93), 55.),
                    ColorStop::percent(base.with_alpha(0.), 100.),
                ])));
        } else if previous.is_some_and(|(_, _, last)| last.fill == MENU_SHADE) {
            commands.entity(panel).remove::<BackgroundGradient>();
        }
        if item.edge != CLEAR || previous.is_some_and(|(_, _, last)| last.edge != CLEAR) {
            commands
                .entity(panel)
                .insert(Outline::new(px(1.), px(0.), color(item.edge)));
        }
        if let Some(icon) = item.icon {
            commands.entity(panel).insert(ImageNode {
                image: assets.icons.clone(),
                color: color(item.ink),
                rect: Some(icon.rect()),
                image_mode: if icon.is_tactical() {
                    NodeImageMode::Stretch
                } else {
                    NodeImageMode::Auto
                },
                ..default()
            });
        } else if let Some(dial) = &item.dial {
            commands.entity(panel).insert(ImageNode {
                image: assets.rings.clone(),
                rect: Some(dial.rect()),
                ..default()
            });
        } else if let Some(weapon) = item.weapon {
            commands.entity(panel).insert(ImageNode {
                image: assets.weapons.clone(),
                rect: Some(weapon.rect()),
                ..default()
            });
        } else if let Some(id) = item.minimap {
            let handle = maps[id].get_or_insert_with(|| images.add(minimap::image(id)));
            commands
                .entity(panel)
                .insert(ImageNode::new(handle.clone()));
        } else if let Some(handle) = &item.fog {
            commands
                .entity(panel)
                .insert(ImageNode::new(handle.clone()));
        } else if previous.is_some_and(|(_, _, last)| {
            last.minimap.is_some()
                || last.fog.is_some()
                || last.icon.is_some()
                || last.dial.is_some()
                || last.weapon.is_some()
        }) {
            commands.entity(panel).remove::<ImageNode>();
        }
        if previous.is_none_or(|(_, _, last)| {
            last.icon != item.icon
                || last.content != item.content
                || last.size != item.size
                || last.ink != item.ink
                || last.regular() != item.regular()
        }) {
            commands.entity(text).insert((
                Text::new(item.caption()),
                TextFont {
                    font: if item.regular() {
                        assets.regular.clone()
                    } else {
                        assets.bold.clone()
                    }
                    .into(),
                    font_size: FontSize::Px(item.size),
                    ..default()
                },
                TextColor(color(item.ink)),
            ));
        }
        if let Some(slot) = slots.0.get_mut(i) {
            slot.2 = item;
        } else {
            slots.0.push((panel, text, item));
        }
    }
}

fn short(name: &str, limit: usize) -> String {
    if name.chars().count() <= limit {
        name.to_owned()
    } else {
        name.chars().take(limit - 1).chain(['…']).collect()
    }
}
impl Layout {
    fn small(&mut self, rect: [f32; 4], title: impl Into<String>, action: Action, primary: bool) {
        let (ink, fill) = if primary {
            (INK, GOLD)
        } else {
            (IVORY, RAISED)
        };
        self.text(rect, title, 14., ink, fill).action = Some(action);
    }
    fn pause(&mut self, g: &Game) {
        let x = g.size.x * 0.5 - 308.;
        let y = g.size.y * 0.5 - 90.;
        self.block([x, y, 616., 180.], INK);
        self.label([x + 26., y + 15., 370., 49.], "Match menu", 28., GOLD);
        self.small(
            [x + 395., y + 23., 195., 37.],
            "Field guide",
            Action::Guide(Some(0)),
            false,
        );
        self.label(
            [x + 26., y + 62., 570., 28.],
            if g.room == Room::Practice {
                "Solo play paused"
            } else {
                "Online battle continues"
            },
            16.,
            MUTED,
        );
        self.small(
            [x + 26., y + 110., 131., 44.],
            "Settings",
            Action::Settings,
            false,
        );
        let playing = g.view.state.phase == Phase::Playing && g.history.cursor.is_none();
        self.small(
            [x + 165., y + 110., 157., 44.],
            if playing { "Forfeit" } else { "Leave game" },
            if playing {
                Action::Forfeit
            } else {
                Action::Leave
            },
            false,
        );
        self.button(
            [x + 330., y + 110., 260., 44.],
            "Resume",
            Action::Resume,
            true,
        );
    }
}

pub(super) fn show_at(g: &Game, p: Vec2) -> bool {
    alert::area(g).is_some_and(|rect| rect.contains(p))
}

fn notice_area(g: &Game) -> Option<Rect> {
    if g.airwing || g.notice_time <= 0. {
        return None;
    }
    let width = (g.notice.chars().count() as f32 * 8.5 + 24.).clamp(164., 442.);
    let x = (g.size.x - width) * 0.5;
    let y = if g.field_open() {
        g.field_rect()
            .max
            .y
            .min(board::smoke_area(g).min.y)
            .min(selection_area(g).min.y)
    } else {
        g.size.y - 101.
    } - 49.;
    Some(Rect::new(x, y, x + width, y + 39.))
}

#[cfg(test)]
pub(super) fn stat_value(items: &[Item], icon: Icon) -> Option<&str> {
    items
        .array_windows()
        .find_map(|[symbol, value]| (symbol.icon == Some(icon)).then_some(value.content.as_str()))
}

pub(crate) fn layout(g: &Game) -> Vec<Item> {
    let mut l = Layout::default();
    let result = g.field_open()
        && (g.state().phase == Phase::Finished || !g.view.connected)
        && g.history.cursor.is_none();
    if g.guide.is_some() {
        l.guide(g);
    } else if g.options {
        l.preferences(g);
    } else if g.confirm {
        l.pause(g);
    } else if result {
        l.result(g);
    } else {
        if g.room == Room::Editor {
            armoury::draw(&mut l, g);
        } else if !g.field_open() {
            l.menu(g);
        } else {
            l.board(g);
        }
        if g.airwing {
            l.airwing(g);
        } else if let Some(r) = notice_area(g) {
            l.text(
                [r.min.x, r.min.y, r.width(), r.height()],
                &g.notice,
                15.,
                GOLD,
                INK,
            );
        }
    }
    l.diagnostics(g);
    l.0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn centred_dialogs_do_not_leave_cut_off_panels_behind_them() {
        let mut g = Game::default();
        let shows = |g: &Game, text: &str| layout(g).iter().any(|item| item.content == text);
        assert!(shows(&g, "STELLAR"));
        g.perform(Action::Settings);
        assert!(!shows(&g, "STELLAR"));
        let settings = layout(&g);
        for step in [-1, 1] {
            let change = Action::Adjust(crate::settings::INTERFACE, step);
            let control = settings.iter().find(|i| i.action == Some(change)).unwrap();
            assert!(hit(&g, control.rect.center()) == Some(change));
        }
        g.perform(Action::Settings);
        g.perform(Action::Guide(Some(0)));
        assert!(shows(&g, "FIELD GUIDE"));
        assert!(!shows(&g, "STELLAR"));
        g.perform(Action::Guide(None));
        assert!(shows(&g, "STELLAR"));
        g.launch(Room::Practice);
        g.perform(Action::Menu);
        g.perform(Action::Guide(Some(0)));
        assert!(!shows(&g, "Match menu"));
        g.perform(Action::Guide(None));
        assert!(shows(&g, "Match menu"));
        let labels = layout(&g)
            .into_iter()
            .filter(|item| !item.content.is_empty())
            .map(|item| item.content)
            .collect::<Vec<_>>();
        assert_eq!(
            labels,
            [
                "Match menu",
                "Field guide",
                "Solo play paused",
                "Settings",
                "Leave game",
                "Resume"
            ]
        );
    }

    #[test]
    fn the_starter_button_is_single_use_until_reset() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        let available = |g: &Game| layout(g).iter().any(|i| i.action == Some(Action::Starter));
        assert!(available(&g));
        g.perform(Action::Starter);
        assert!(!available(&g));
        g.perform(Action::Reset);
        assert!(available(&g));
    }
}

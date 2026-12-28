//! The selected unit's weapons follow the dial from outside to inside.
use super::*;
use icons::Icon;
use isle_rules::{
    WeaponPhase,
    catalog::{AirDefence, Weapon},
};

const LINE: f32 = 18.;
const WIDTH: f32 = 216.;

// A separate line keeps both target-specific aim times readable.
fn row_height(w: &Weapon) -> f32 {
    24. + LINE * if w.plane_aim.is_some() { 4. } else { 3. }
}

pub(super) fn area(g: &Game) -> Rect {
    let kind = if let Some(index) = hovered_card(g) {
        g.deck().cards[index].unit
    } else if g.history.cursor.is_none()
        && !g.placing()
        && let Some(u) = g
            .inspected_unit()
            .or_else(|| g.selected.first().and_then(|&id| g.unit(id)))
    {
        u.kind
    } else {
        return Rect::EMPTY;
    };
    let weapons = &catalog().units[kind].weapons;
    if weapons.is_empty() {
        return Rect::EMPTY;
    }
    let height = 26. + weapons.iter().map(row_height).sum::<f32>();
    let x = g.size.x - 228.;
    // Use the gap above the minimap when possible. Short windows use
    // the side of the inspector. In portrait the roster fills the dock,
    // so the fold button stays with the controls along the top edge.
    let top = if g.docked() {
        vec2(x, 47.)
    } else if hint_top(g) + 30. + height <= g.size.y - 270. {
        vec2(x, hint_top(g) + 30.)
    } else {
        vec2(x - WIDTH - 4., 52.)
    };
    let visible = if g.weapons_folded { 25. } else { height };
    Rect::from_corners(top, top + vec2(WIDTH, visible))
}

// Format only the hovered mount. The unit totals use different hover text.
fn hint(
    icon: Icon,
    u: &Unit,
    slot: usize,
    allied: bool,
    phase: WeaponPhase,
) -> (&'static str, String) {
    let d = &catalog().units[u.kind];
    let w = &d.weapons[slot];
    let fixed = d.air_defence == Some(AirDefence::Manpads);
    match icon {
        Icon::Damage if fixed => (
            "Damage",
            format!("{} HP per hit.\nIgnores armour.", w.damage_at(u.veterancy)),
        ),
        Icon::Damage => {
            let mut text = format!(
                "{} base damage per hit.\nClose hits can deal more.",
                w.damage_at(u.veterancy)
            );
            if w.ground {
                text.push_str(if w.can_breach() {
                    "\nCan break building tiers."
                } else {
                    "\nCannot break building tiers."
                });
            }
            ("Damage", text)
        }
        Icon::Penetration if fixed => ("Penetration", "These missiles bypass armour.".into()),
        Icon::Penetration => (
            "Penetration",
            format!(
                "{} base armour penetration.\nStronger at close range.",
                w.penetration
            ),
        ),
        Icon::Accuracy => {
            let falloff = w.uses_direct_falloff();
            let header = if w.guided {
                "Guided · All ranges"
            } else if falloff {
                "At 10% / 50% / 100% range"
            } else {
                "Base chance to hit"
            };
            let odds = |base: f32| {
                let percentages = [0.1, 0.5, 1.].map(|fraction| {
                    format!(
                        "{:.0}%",
                        100. * w.range_accuracy(base, fraction, u.veterancy)
                    )
                });
                percentages.join(" / ")
            };
            let (stationary, moving) = if falloff {
                (odds(w.accuracy), w.moving_accuracy.map(odds))
            } else {
                let percent = |a: f32| format!("{:.0}%", a * 100.);
                (
                    percent(w.accuracy_at(u.veterancy)),
                    w.moving_accuracy_at(u.veterancy).map(percent),
                )
            };
            let moving =
                moving.map_or_else(|| "Must stop to fire".into(), |a| format!("Moving   {a}"));
            let mut text = format!("{header}\nStationary   {stationary}\n{moving}");
            let bonus = w.accuracy_bonus(u.veterancy);
            if bonus > 0. {
                text.push_str(&format!("\nRank bonus included   +{:.0} pts", 100. * bonus));
            }
            ("Accuracy", text)
        }
        Icon::Range => {
            let mut lines = Vec::new();
            if w.ground {
                lines.push(format!("Ground   {}", weapon_range(w)));
            }
            if w.air {
                lines.push(format!(
                    "Helicopters   {} m",
                    w.helicopter_range.unwrap_or(w.range)
                ));
                lines.push(format!("Planes   {} m", w.range));
            }
            ("Weapon range", lines.join("\n"))
        }
        Icon::Ammo if !allied => ("Ammunition", "Hidden for enemy units".into()),
        Icon::Ammo => {
            let supply = if w.needs_supply(d) {
                "Resupply when empty."
            } else {
                "Reloads automatically."
            };
            let rounds = u
                .ammo
                .get(slot)
                .map_or_else(|| "Unknown".into(), |n| format!("{n} of {} rounds", w.ammo));
            (
                "Ammunition",
                format!("{rounds}\n{supply}\n{} supply per round", w.supply_cost),
            )
        }
        Icon::Reload => {
            let interval = compact_number(w.reload_interval());
            let detail = if matches!(phase, WeaponPhase::Reloading(_)) {
                "The clock shows time left."
            } else if w.burst_size() > 1 {
                "Starts after the last shot\nin a burst."
            } else {
                "Time between shots."
            };
            (
                "Reload time",
                format!("Full reload   {interval}s\n{detail}"),
            )
        }
        Icon::FireRate => {
            let burst = w.burst_size();
            let detail = if burst > 1 {
                format!("Rounds per minute in a burst.\n{burst} shots per burst.")
            } else {
                "Rounds per minute.".into()
            };
            ("Rate of fire", detail)
        }
        Icon::AimTime => {
            let aim = crew_seconds(w.aim, u.veterancy);
            let times = match w.plane_aim {
                Some(plane) => format!(
                    "Helicopters   {aim}s\nPlanes   {}s",
                    crew_seconds(plane, u.veterancy)
                ),
                None => format!("Current crew   {aim}s"),
            };
            ("Aim time", format!("Time to aim at a new target.\n{times}"))
        }
        Icon::Suppression => (
            "Suppression",
            format!(
                "{} base morale loss per hit.\nUnits at {} morale or less\ncannot fire.",
                w.morale_loss,
                Unit::SUPPRESSED_MORALE
            ),
        ),
        _ => unreachable!("non-weapon stat"),
    }
}

impl Layout {
    pub(super) fn weapon_stats(&mut self, g: &Game, u: &Unit, cursor: Option<Vec2>) {
        use WeaponPhase::*;
        let panel = area(g);
        if panel.is_empty() {
            return;
        }
        let shift = details_shift(g);
        let [x, top] = (panel.min - shift).to_array();
        self.block([x, top, WIDTH, panel.height()], INK);
        let header = self.text([x, top, WIDTH, 25.], "   WEAPONS", 13., GOLD, NAVY);
        header.left = true;
        if hovered_card(g).is_none() {
            header.action = Some(Action::ToggleWeapons);
            let toggle = if g.weapons_folded { "+" } else { "−" };
            self.text([x + WIDTH - 30., top, 30., 25.], toggle, 16., GOLD, CLEAR);
        }
        if g.weapons_folded {
            return;
        }
        let d = &catalog().units[u.kind];
        let moving = u.plane() || !u.path.is_empty();
        let hovered_ring = cursor.and_then(|p| self.ring_at(u.id, p + shift));
        let mut hover = None;
        let mut ring = 0;
        let mut y = top + 25.;
        for slot in rings::weapon_slots(u) {
            let w = &d.weapons[slot];
            let height = row_height(w);
            let phase = if u.owner == g.team() {
                u.weapon_phase(slot)
            } else {
                Idle
            };
            self.block([x + 10., y, 196., 1.], RULE);
            let mut highlighted = false;
            if let Some(color) = rings::active_color(phase) {
                highlighted = hovered_ring == Some(ring)
                    || cursor.is_some_and(|p| {
                        p.x >= x && p.x < x + WIDTH && p.y >= y && p.y < y + height
                    });
                if highlighted {
                    self.highlight_ring(u.id, ring);
                    self.block([x + 6., y + 2., WIDTH - 9., height - 4.], RAISED);
                }
                ring += 1;
                self.block([x + 2., y + 3., 3., height - 6.], color);
                let progress = match phase {
                    Aiming(f) | Reloading(f) => f,
                    Firing { left, total } => left as f32 / total.max(1) as f32,
                    _ => 1.,
                };
                self.block([x + 10., y, 196. * progress, 2.], color);
            }
            let name = if w.count > 1 {
                format!("{}× {}", w.count, w.name)
            } else {
                w.name.clone()
            };
            let (font, ink) = if name.len() > 28 {
                (11., MUTED)
            } else {
                (13., IVORY)
            };
            self.label(
                [x + 10., y + 2., 198., 18.],
                name,
                font,
                if highlighted { GOLD } else { ink },
            );
            let accuracy = if moving {
                w.moving_accuracy_at(u.veterancy)
            } else {
                Some(w.accuracy_at(u.veterancy))
            };
            let ammo = if u.team == g.team() {
                u.ammo
                    .get(slot)
                    .map(|rounds| format!("{rounds}/{}", w.ammo))
            } else {
                None
            };
            let reload = if matches!(phase, Reloading(_)) {
                (u.timers[slot] * 10.).ceil() / 10.
            } else {
                w.reload_interval()
            };
            // The shot interval also covers payloads defined only by a reload time.
            let rpm = compact_number(60. / w.shot_interval());
            let mut stat = |line: u8, dx: f32, width, icon, text| {
                let tint = if icon == Icon::Reload && matches!(phase, Reloading(_)) {
                    GREEN
                } else {
                    MUTED
                };
                let bounds = [x + 9. + dx, y + 21. + LINE * f32::from(line), width, LINE];
                let hot = self.highlight_stat(cursor, bounds);
                if hot {
                    hover = Some((icon, slot, phase, bounds[1] + LINE * 0.5));
                }
                self.metric(bounds, icon, text, if hot { GOLD } else { tint }, IVORY);
            };
            stat(
                0,
                0.,
                76.,
                Icon::Damage,
                format!("{} dmg", w.damage_at(u.veterancy)),
            );
            stat(
                0,
                76.,
                71.,
                Icon::Penetration,
                format!("{} pen", w.penetration),
            );
            stat(
                0,
                147.,
                57.,
                Icon::Accuracy,
                accuracy.map_or_else(|| "-".into(), |a| format!("{:.0}%", a * 100.)),
            );
            // Leave room for artillery intervals such as “2.5–25 km”.
            stat(1, 0., 84., Icon::Range, weapon_range(w));
            stat(1, 84., 63., Icon::Ammo, ammo.unwrap_or_else(|| "—".into()));
            stat(
                1,
                147.,
                57.,
                Icon::Reload,
                format!("{}s", compact_number(reload)),
            );
            stat(2, 0., 83., Icon::FireRate, format!("{rpm} rpm"));
            if w.plane_aim.is_some() {
                stat(
                    2,
                    83.,
                    120.,
                    Icon::Suppression,
                    format!("{} suppression", w.morale_loss),
                );
                stat(3, 0., 204., Icon::AimTime, aa_aim(w, u.veterancy));
            } else {
                stat(
                    2,
                    83.,
                    64.,
                    Icon::AimTime,
                    format!("{}s", crew_seconds(w.aim, u.veterancy)),
                );
                stat(2, 147., 57., Icon::Suppression, w.morale_loss.to_string());
            }
            y += height;
        }
        if let Some((icon, slot, phase, center)) = hover {
            let (title, text) = hint(icon, u, slot, u.team == g.team(), phase);
            self.stat_tooltip(g, x, center, title, &text);
        }
    }
}

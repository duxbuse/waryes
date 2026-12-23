//! Extra actions appear only for the selected equipment. Empty launchers
//! stay visible so the player can see when truck service restores a charge.
use super::*;

const WIDTH: f32 = 172.;

fn equipment(g: &Game) -> [bool; 6] {
    let mut available = [false; 6];
    if g.state().phase == Phase::Playing && g.selected_orders() && !g.placing() {
        for u in g.controlled_selection().filter(|u| u.present()) {
            available[0] |= catalog().units[u.kind]
                .weapons
                .iter()
                .any(|w| w.smoke.is_some());
            available[1] |= u.has_grenade();
            available[2] |= u.has_launcher();
            available[3] |= u.can_counter_battery();
            available[4] |= catalog().units[u.kind].mobile_supply();
        }
    }
    // Supply vehicles get both the manual trip and the automatic toggle.
    available[5] = available[4];
    available
}

pub(in crate::hud) fn area(g: &Game) -> Rect {
    let n = equipment(g).into_iter().filter(|v| *v).count();
    if n == 0 {
        return Rect::EMPTY;
    }
    let field = g.field_rect();
    Rect::from_center_size(
        vec2(field.center().x, field.max.y - 18.),
        vec2((n as f32 * WIDTH).min(field.width()), 34.),
    )
}

impl Layout {
    pub(super) fn smoke_controls(&mut self, g: &Game) -> Option<String> {
        let r = area(g);
        if r.is_empty() {
            return None;
        }
        let visible = equipment(g);
        let width = r.width() / visible.iter().filter(|&&v| v).count() as f32;
        let mut x = r.min.x;
        let y = r.min.y;
        self.block([x, y, r.width(), r.height()], INK);
        let mut hint = None;
        let watching = g
            .controlled_selection()
            .filter(|u| u.present() && u.can_counter_battery())
            .all(|u| u.battery.counter_battery);
        let auto_refill = g
            .controlled_selection()
            .filter(|u| u.present() && catalog().units[u.kind].mobile_supply())
            .all(|u| u.auto_refill);
        let actions = [
            (
                "Smoke shell",
                Action::Mode(Mode::SmokeShell),
                "One shared round per gun",
            ),
            (
                "Smoke grenade",
                Action::Mode(Mode::SmokeGrenade),
                "Throw up to 35 m · one use",
            ),
            (
                "Hull smoke",
                Action::Command(Command::HullSmoke),
                "Fire forward · one use",
            ),
            (
                "Counter-battery",
                Action::Command(Command::CounterBattery(!watching)),
                "Barrage spotted guns or the firing position of any shell your team detects",
            ),
            (
                "Refill & return",
                Action::Command(Command::Refill),
                "Refill at the nearest stocked friendly FOB and return to this position",
            ),
            (
                "Auto-refill",
                Action::Command(Command::AutoRefill(!auto_refill)),
                "When idle and empty, refill at stocked friendly FOBs and return to this post",
            ),
        ];
        let shortcut = g.smoke_shortcut();
        for (show, (title, action, tip)) in visible.into_iter().zip(actions) {
            if !show {
                continue;
            }
            let key = if shortcut == Some(action) && g.settings.keys.get(Hotkey::Smoke).is_some() {
                g.key_hint("{Smoke}   ")
            } else {
                String::new()
            };
            let toggle = match action {
                Action::Command(Command::CounterBattery(enable) | Command::AutoRefill(enable)) => {
                    Some(!enable)
                }
                _ => None,
            };
            let active = matches!(action, Action::Mode(m) if m == g.mode) || toggle == Some(true);
            let ready = g.eligible_count(action);
            let stock = if action == Action::Mode(Mode::SmokeShell) {
                g.controlled_selection()
                    .filter(|u| u.present())
                    .map(|u| {
                        catalog().units[u.kind]
                            .weapons
                            .iter()
                            .zip(&u.ammo)
                            .filter_map(|(w, n)| w.smoke.map(|_| *n))
                            .sum::<u32>()
                    })
                    .sum()
            } else {
                ready as u32
            };
            let ink = if ready == 0 {
                MUTED
            } else if active {
                GOLD
            } else {
                IVORY
            };
            let item = self.text(
                [x + 3., y + 3., width - 6., 28.],
                if let Some(enabled) = toggle {
                    format!("{title} · {}", if enabled { "ON" } else { "OFF" })
                } else {
                    format!("{key}{title}   ·   {stock}")
                },
                12.,
                ink,
                if active { SELECTED } else { RAISED },
            );
            item.action = (ready > 0).then_some(action);
            item.disabled = ready == 0;
            if g.cursor.is_some_and(|p| item.rect.contains(p)) {
                hint = Some(if ready == 0 {
                    g.blocked_reason(action)
                } else {
                    tip.to_owned()
                });
            }
            x += width;
        }
        hint
    }
}

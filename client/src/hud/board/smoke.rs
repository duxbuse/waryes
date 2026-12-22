//! Extra actions appear only for the selected equipment. Empty launchers
//! stay visible so the player can see when truck service restores a charge.
use super::*;

const WIDTH: f32 = 172.;

fn equipment(g: &Game) -> [bool; 3] {
    let mut available = [false; 3];
    if g.state().phase == Phase::Playing && g.selected_orders() && !g.placing() {
        for u in g.controlled_selection().filter(|u| u.present()) {
            available[0] |= catalog().units[u.kind]
                .weapons
                .iter()
                .any(|w| w.smoke.is_some());
            available[1] |= u.has_grenade();
            available[2] |= u.has_launcher();
        }
    }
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
        vec2(n as f32 * WIDTH, 34.),
    )
}

impl Layout {
    pub(super) fn smoke_controls(&mut self, g: &Game) -> Option<String> {
        let r = area(g);
        if r.is_empty() {
            return None;
        }
        let mut x = r.min.x;
        let y = r.min.y;
        self.block([x, y, r.width(), r.height()], INK);
        let mut hint = None;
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
        ];
        let shortcut = g.smoke_shortcut();
        for (show, (title, action, tip)) in equipment(g).into_iter().zip(actions) {
            if !show {
                continue;
            }
            let key = if shortcut == Some(action) && g.settings.keys.get(Hotkey::Smoke).is_some() {
                g.key_hint("{Smoke}   ")
            } else {
                String::new()
            };
            let active = matches!(action, Action::Mode(m) if m == g.mode);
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
                [x + 3., y + 3., WIDTH - 6., 28.],
                format!("{key}{title}   ·   {stock}"),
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
            x += WIDTH;
        }
        hint
    }
}

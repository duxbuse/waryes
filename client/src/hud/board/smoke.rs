//! Extra actions appear only for the selected equipment. Empty launchers
//! stay visible so the player can see when truck service restores a charge.
use super::*;

const WIDTH: f32 = 172.;

fn equipment(g: &Game) -> [bool; 9] {
    if !g.selected_orders() || g.placing() {
        return [false; 9];
    }
    let playing = g.state().phase == Phase::Playing;
    let mut shell = false;
    let mut grenade = false;
    let mut launcher = false;
    let mut aircraft = false;
    let mut manual_flares = false;
    let mut counter = false;
    let mut supply = false;
    for u in g.controlled_selection().filter(|u| u.present()) {
        launcher |= u.has_launcher();
        aircraft |= u.can_fly();
        if playing {
            manual_flares |= u.can_fly() && u.auto_evade_disabled;
            let data = &catalog().units[u.kind];
            shell |= data.weapons.iter().any(|w| w.smoke.is_some());
            grenade |= u.has_grenade();
            counter |= u.can_counter_battery();
            supply |= data.mobile_supply();
        }
    }
    // Crews can set their response during deployment and fire manually in battle.
    [
        shell,
        grenade,
        playing && launcher,
        launcher,
        manual_flares,
        aircraft,
        counter,
        supply,
        supply,
    ]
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
        let smoke = ToggleState::from_enabled(
            g.controlled_selection()
                .filter(|u| u.present() && u.has_launcher())
                .map(|u| !u.auto_smoke_disabled),
        );
        let evade = ToggleState::from_enabled(
            g.controlled_selection()
                .filter(|u| u.present() && u.can_fly())
                .map(|u| !u.auto_evade_disabled),
        );
        let actions = [
            ("Smoke shell", Action::Mode(Mode::SmokeShell)),
            ("Smoke grenade", Action::Mode(Mode::SmokeGrenade)),
            ("Hull smoke", Action::Command(Command::HullSmoke)),
            (
                "Auto smoke",
                Action::Command(Command::AutoSmoke(smoke != ToggleState::On)),
            ),
            ("Flares", Action::Command(Command::Flares)),
            (
                "Auto evade",
                Action::Command(Command::AutoEvade(evade != ToggleState::On)),
            ),
            (
                "Counter-battery",
                Action::Command(Command::CounterBattery(!watching)),
            ),
            ("Refill & return", Action::Command(Command::Refill)),
            (
                "Auto-refill",
                Action::Command(Command::AutoRefill(!auto_refill)),
            ),
        ];
        for (show, (title, action)) in visible.into_iter().zip(actions) {
            if !show {
                continue;
            }
            let toggle = match action {
                Action::Command(Command::AutoSmoke(_)) => Some(smoke),
                Action::Command(Command::AutoEvade(_)) => Some(evade),
                Action::Command(Command::CounterBattery(enable) | Command::AutoRefill(enable)) => {
                    Some(if enable {
                        ToggleState::Off
                    } else {
                        ToggleState::On
                    })
                }
                _ => None,
            };
            let active =
                matches!(action, Action::Mode(m) if m == g.mode) || toggle == Some(ToggleState::On);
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
                if let Some(state) = toggle {
                    state.caption(title)
                } else {
                    format!("{title}   ·   {stock}")
                },
                (width / 11.).min(12.),
                ink,
                if active { SELECTED } else { RAISED },
            );
            item.action = (ready > 0).then_some(action);
            item.disabled = ready == 0;
            if g.cursor.is_some_and(|p| item.rect.contains(p)) {
                if ready == 0 {
                    hint = Some(g.blocked_reason(action).into());
                } else if action == Action::Command(Command::Flares) {
                    hint = Some(format!(
                        "{} · Fire flares without dodging",
                        g.key_label(Hotkey::Smoke)
                    ));
                } else if let Action::Command(Command::AutoSmoke(enable)) = action {
                    let verb = if enable { "Enable" } else { "Disable" };
                    hint = Some(format!("{verb} auto smoke and reverse"));
                } else if let Action::Command(Command::AutoEvade(enable)) = action {
                    let verb = if enable { "Enable" } else { "Disable" };
                    hint = Some(format!("{verb} auto dodge and flares"));
                }
            }
            x += width;
        }
        hint
    }
}

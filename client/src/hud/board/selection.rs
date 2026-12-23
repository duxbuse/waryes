//! The visible cards and Tab share the same original selection. Statistics are
//! totals over live, dismounted units of each type in the filtered view.
use super::*;
use std::collections::BTreeMap;

#[derive(Default)]
struct Strength {
    count: usize,
    hp: f32,
    ammo: u32,
    active: bool,
}

fn cards(g: &Game) -> BTreeMap<usize, Strength> {
    let mut types = BTreeMap::<usize, Strength>::new();
    if g.selected.is_empty() || g.placing() || g.inspected.is_some() || g.history.cursor.is_some() {
        return types;
    }
    let mut add = |id, active| {
        if let Some(u) = g.unit(id).filter(|u| u.present() && u.owner == g.team()) {
            let s = types.entry(u.kind).or_default();
            s.count += 1;
            s.hp += u.hp;
            s.ammo += u.ammo.iter().sum::<u32>();
            s.active |= active;
        }
    };
    for &id in &g.selected {
        add(id, true);
    }
    let cycle = &g.gestures.cycle;
    if cycle.first() == Some(&g.selected) {
        for &id in cycle.iter().skip(1).flatten() {
            add(id, false);
        }
    }
    types
}

fn bounds(g: &Game, n: usize) -> (Rect, usize, f32) {
    if n < 2 {
        return (Rect::EMPTY, 1, 0.);
    }
    let field = g.field_rect();
    let left = if g.docked() {
        field.min.x
    } else {
        field.min.x.max(roster_area(g).max.x + 4.)
    };
    let width = field.max.x - left;
    let cols = (width / 184.).floor().max(1.) as usize;
    let cols = cols.min(n);
    let rows = n.div_ceil(cols);
    let stride = (width / cols as f32).min(208.);
    let x = left + (width - stride * cols as f32) / 2.;
    let h = ((field.height() - 96.) / rows as f32).clamp(31., 54.);
    let bottom = field.max.y.min(smoke::area(g).min.y) - 2.;
    (
        Rect::new(
            x,
            bottom - h * rows as f32,
            x + stride * cols as f32,
            bottom,
        ),
        cols,
        h,
    )
}

pub(crate) fn area(g: &Game) -> Rect {
    bounds(g, cards(g).len()).0
}

impl Layout {
    pub(super) fn selection_cards(&mut self, g: &Game) {
        let types = cards(g);
        if types.len() < 2 {
            return;
        }
        let (area, cols, h) = bounds(g, types.len());
        let stride = area.width() / cols as f32;
        for (i, (kind, s)) in types.into_iter().enumerate() {
            let d = &catalog().units[kind];
            let x = area.min.x + stride * (i % cols) as f32;
            let y = area.min.y + h * (i / cols) as f32;
            let w = stride - 4.;
            let health = (s.hp / (s.count as f32 * d.hp)).clamp(0., 1.);
            let tint = if s.active { GOLD } else { MUTED };
            let surface = if s.active { RAISED } else { INK };
            let panel = self.text([x, y, w, h - 4.], "", 1., CLEAR, surface);
            panel.action = Some(Action::SelectType(kind));
            panel.edge = if s.active { GOLD } else { RULE };
            self.unit_title(
                [x + 7., y + 2., w - 14., 20.],
                kind,
                format!("{} × {}", s.count, card_title(kind)),
                12.,
                if s.active { IVORY } else { MUTED },
            );
            if h >= 45. {
                let role = if d.commander {
                    "CMD"
                } else if d.capacity > 0 {
                    "TRP"
                } else {
                    d.category.as_str()
                };
                self.label([x + 7., y + 21., 33., 18.], role, 11., TEAM[g.team()]);
                self.label(
                    [x + 41., y + 21., 56., 18.],
                    format!("{:.0}% HP", health * 100.),
                    11.,
                    tint,
                );
                let ammo = d.weapons.iter().map(|w| w.ammo).sum::<u32>() * s.count as u32;
                if let Some(percent) = (s.ammo * 100).checked_div(ammo) {
                    self.text([x + w - 49., y + 21., 14., 16.], "", 1., MUTED, CLEAR)
                        .icon = Some(icons::Icon::Ammo);
                    self.text(
                        [x + w - 35., y + 21., 32., 17.],
                        format!("{percent}%"),
                        10.,
                        IVORY,
                        CLEAR,
                    );
                }
            }
            self.block([x + 6., y + h - 10., w - 12., 3.], RULE);
            self.block(
                [x + 6., y + h - 10., (w - 12.) * health, 3.],
                if health > 0.35 { GREEN } else { TEAM[1] },
            );
        }
    }
}

//! Sample each carriage independently so the train bends with the track.
//! Only the owner has a manifest. Other observers get closed coaches.
use super::*;

impl Painter<'_> {
    pub(super) fn trains(&self, art: &Art, mut place: impl FnMut(usize, Transform)) {
        let g = self.g;
        if g.metres_per_pixel() > 4. {
            return;
        }
        let scale = g.scale();
        let state = g.state();
        let live = state.units.iter().filter(|u| u.train()).map(|u| {
            let p = g.displayed.get(&u.id).copied().unwrap_or(u.pos.into());
            (
                u.team,
                p,
                state.trains.iter().find(|t| t.engine == Some(u.id)),
                None,
            )
        });
        let wrecks = g.feedback.burns.iter().filter_map(|b| {
            let owner = b.train_owner?;
            let team = if owner < 2 { owner } else { state.team(owner) };
            let wreck = state.train_for(owner).filter(|t| t.derailed());
            (b.age >= 0.).then_some((team, Vec2::from(b.pos), wreck, Some(b.age)))
        });
        for (team, p, manifest, age) in live.chain(wrecks) {
            let Some(line) = isle_rules::freight_line(state.map_id, team) else {
                continue;
            };
            let distance = line.distance_along(p.into());
            let cars = manifest.map_or(3, |t| t.cargo.len() + t.wrecked_wagons);
            for i in 0..=cars {
                let at = distance - i as f32 * 20.2;
                if at < 0. {
                    break;
                }
                let (centre, heading) = line.pose(at);
                let normal = Vec2::from_angle(heading).perp();
                let crash = age.map_or(0., |seconds| (seconds / 0.85).clamp(0., 1.));
                let side = if i % 2 == 0 { 1. } else { -1. };
                // The two running tracks are ten scenery metres off centre.
                let offset = 10. * g.map().size / maps::scenery(state.map_id).size;
                let p = (Vec2::from(centre) + normal * (offset + crash * side * 4.)) * scale;
                if !self.visible.inflate(12. * scale).contains(p) {
                    continue;
                }
                let pos = self.ground(p) + Vec3::Y * scale * (0.43 + crash * 1.3);
                let rotation = self.ground_rotation(p, 5. * scale, heading + side * crash * 0.38)
                    * Quat::from_rotation_x(side * crash * 1.1);
                let pose = Transform::from_translation(pos)
                    .with_rotation(rotation)
                    .with_scale(Vec3::splat(scale));
                if i == 0 {
                    place(art.freight[team][0], pose);
                    continue;
                }
                if age.is_some() && manifest.is_some() {
                    place(art.freight[team][1], pose);
                    continue;
                }
                let payload = manifest.map(|t| g.deck().cards[t.cargo[i - 1].card]);
                let role = payload
                    .map(|c| models::classify(&catalog().units[c.transport.unwrap_or(c.unit)]));
                if let Some(kind) = role.filter(|&k| k != models::Kind::Squad) {
                    place(art.freight[team][1], pose);
                    let rig = &art.rigs[team * models::KINDS.len() + kind as usize];
                    let load =
                        pose * Transform::from_xyz(0., 1.75, 0.).with_scale(Vec3::splat(1.4));
                    for part in [Some(rig.body), rig.mount, rig.barrel]
                        .into_iter()
                        .flatten()
                    {
                        place(part, load);
                    }
                } else {
                    place(art.freight[team][2], pose);
                }
            }
        }
    }
}

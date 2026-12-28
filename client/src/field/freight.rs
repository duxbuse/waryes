//! Sample each carriage independently so the train bends with the track.
//! Only the owner has a manifest. Other observers get closed coaches.
use super::*;

// A falling locomotive pulls each successive coupling tight. Limit the
// total delay so a long consist settles within the burn.
fn derailment(age: f32, car: usize) -> (f32, f32) {
    let delay = 0.065 * car.min(8) as f32;
    let t = ((age - delay) / 0.85).clamp(0., 1.);
    let progress = t * t * (3. - 2. * t);
    let lift = 4. * t * (1. - t);
    (progress, 1.3 * progress + 0.66 * lift)
}

#[test]
fn couplers_transmit_the_crash_from_front_to_back() {
    assert_eq!(derailment(0.12, 2), (0., 0.));
    assert!(derailment(0.12, 0).0 > derailment(0.12, 1).0);
    for car in 0..10 {
        assert_eq!(derailment(1.5, car), (1., 1.3));
    }
}

// Average the rail over the distance between bogies. A long engine
// should start steering as its front bogie enters a bend, then ease out
// after the rear truck clears the last kinks in the track polyline.
fn rail_frame(rear: Vec2, front: Vec2, heading: f32) -> (f32, f32) {
    let chord = front - rear;
    let axis = chord.try_normalize().unwrap_or(Vec2::from_angle(heading));
    let lean = axis
        .perp_dot(Vec2::from_angle(heading))
        .clamp(-0.067, 0.067);
    (axis.to_angle(), lean * 0.42)
}

// Rules report a centreline. Both the rolling stock and the burning engine
// must follow the same physical rail, including the sideways skid.
fn car_pose(
    g: &Game,
    sample: impl Fn(f32) -> (Point, f32),
    at: f32,
    age: Option<f32>,
    car: usize,
) -> (Vec2, f32, f32, f32) {
    let (centre, heading) = sample(at);
    let (heading, lean) = rail_frame(
        sample(at - 6.5).0.into(),
        sample(at + 6.5).0.into(),
        heading,
    );
    let normal = Vec2::from_angle(heading).perp();
    let (crash, lift) = age.map_or((0., 0.), |age| derailment(age, car));
    let side = if car.is_multiple_of(2) { 1. } else { -1. };
    let offset = 10. * g.map().size / maps::scenery(g.state().map_id).size;
    (
        Vec2::from(centre) + normal * (offset + crash * side * 4.),
        heading + side * crash * 0.38,
        side * crash * 1.1 + (1. - crash) * lean,
        0.43 + lift,
    )
}

pub(super) fn engine_anchor(g: &Game, owner: usize, pos: Point, age: f32) -> Vec2 {
    engine_frame(g, owner, pos, age).0
}

fn rail_team(g: &Game, owner: usize) -> usize {
    // Extra seat assignments belong to the match. A replay frame omits
    // the CPU roster, so looking there would always select the first line.
    if owner < 2 {
        owner
    } else {
        g.view.state.team(owner)
    }
}

pub(super) fn engine_frame(g: &Game, owner: usize, pos: Point, age: f32) -> (Vec2, f32, Vec3) {
    let team = rail_team(g, owner);
    let Some(line) = isle_rules::freight_line(g.state().map_id, team) else {
        return (pos.into(), 0., Vec3::ZERO);
    };
    let (pos, yaw, roll, lift) = car_pose(
        g,
        |at| line.pose(at),
        line.distance_along(pos),
        Some(age),
        0,
    );
    // Carry the fire with the forward fan even as the engine rolls over.
    let fan = models::engine_fans(0.)[1].translation;
    let vent = Quat::from_rotation_x(roll) * fan + Vec3::Y * lift;
    (pos, yaw, vent)
}

#[test]
fn the_wreck_and_its_fire_follow_the_correct_rail_through_the_skid() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    let line = isle_rules::freight_line(g.state().map_id, 1).unwrap();
    let pos = line.pose(540.).0;
    let (start, _, upright) = engine_frame(&g, 1, pos, 0.);
    let (end, _, rolled) = engine_frame(&g, 1, pos, 1.);
    assert!((start.distance(end) - 4.).abs() < 0.01);
    assert!(rolled.z > upright.z + 4. && rolled.y < upright.y);
}

#[test]
fn a_curve_reaches_the_front_truck_before_the_car_centre() {
    let (turn, roll) = rail_frame(vec2(-6.5, 0.), vec2(6.5, 1.), 0.);
    assert!(turn > 0. && turn < 0.12 && roll < 0.);
    assert_eq!(rail_frame(Vec2::ZERO, Vec2::X, 0.), (0., 0.));
}

impl Painter<'_> {
    pub(super) fn trains(&self, art: &Art, mut emit: impl FnMut(usize, Transform, u32)) {
        let g = self.g;
        if g.metres_per_pixel() > 4. {
            return;
        }
        let scale = g.scale();
        let state = g.state();
        let seconds = if g.history.cursor.is_some() {
            g.history.seconds()
        } else {
            state.tick as f32 / isle_rules::HZ as f32
        };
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
            let team = rail_team(g, owner);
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
                let (p, yaw, roll, lift) = car_pose(g, |at| line.pose(at), at, age, i);
                let p = p * scale;
                if !self.visible.inflate(12. * scale).contains(p) {
                    continue;
                }
                let pos = self.ground(p)
                    + Vec3::Y * scale * (lift - age.map_or(0., |t| 8. * wrecks::sink(t)));
                let rotation =
                    self.ground_rotation(p, 5. * scale, yaw) * Quat::from_rotation_x(roll);
                let pose = Transform::from_translation(pos)
                    .with_rotation(rotation)
                    .with_scale(Vec3::splat(scale));
                let tag = age.map_or(0, |t| wrecks::tag(if i == 0 { t } else { t + 9. }, 0.));
                let mut place = |part, transform| emit(part, transform, tag);
                if i == 0 {
                    place(art.freight[team][0], pose);
                    // Coast to a stop over the first half-second after impact.
                    let clock = age.map_or(seconds, |age| {
                        let coast = age.min(0.5);
                        seconds - age + coast * (1. - coast)
                    });
                    for fan in models::engine_fans(clock) {
                        place(art.impeller, pose * fan);
                    }
                    continue;
                }
                if age.is_some() && manifest.is_some() {
                    place(art.freight[team][1], pose);
                    continue;
                }
                let payload = manifest.map(|t| g.deck().cards[t.cargo[i - 1].card]);
                let role = payload.map(|c| c.transport.unwrap_or(c.unit));
                if let Some(kind) = role.filter(|&k| !models::classify(&catalog().units[k]).squad())
                {
                    place(art.freight[team][1], pose);
                    let index = team * catalog().units.len() + kind;
                    let rig = &art.rigs[index];
                    let load =
                        pose * Transform::from_xyz(0., 1.75, 0.).with_scale(Vec3::splat(1.4));
                    for part in [Some(rig.body), rig.mount, rig.barrel]
                        .into_iter()
                        .flatten()
                    {
                        place(part, load);
                    }
                    let class = models::classify(&catalog().units[kind]);
                    for fan in models::fans(class, 0.) {
                        place(art.impeller, load * fan);
                    }
                    art.tracks
                        .draw(class, self.metres_per_pixel, (0., 0.), load, &mut place);
                    art.wheels.draw(
                        class,
                        team,
                        self.metres_per_pixel,
                        (0., 0.),
                        load,
                        &mut place,
                    );
                    stations::draw(
                        &art.stations[index],
                        load,
                        |_| default(),
                        &mut place,
                        |_, _| {},
                    );
                } else {
                    place(art.freight[team][2], pose);
                }
            }
        }
    }
}

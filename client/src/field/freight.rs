//! Sample each carriage independently so the train bends with the track.
//! Only the owner has a manifest. Other observers get closed coaches.
use super::*;

const RAIL_HEIGHT: f32 = 0.43;
const SKID_DURATION: f32 = 0.85;

// A falling locomotive pulls each successive coupling tight. Limit the
// total delay so a long consist settles within the burn.
fn skid_age(age: f32, car: usize) -> f32 {
    age - 0.065 * car.min(8) as f32
}

fn skid_side(car: usize) -> f32 {
    if car.is_multiple_of(2) { 1. } else { -1. }
}

fn derailment(age: f32, car: usize) -> (f32, f32) {
    let t = (skid_age(age, car) / SKID_DURATION).clamp(0., 1.);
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
    let side = skid_side(car);
    let offset = 10. * g.map().size / maps::scenery(g.state().map_id).size;
    (
        Vec2::from(centre) + normal * (offset + crash * side * 4.),
        heading + side * crash * 0.38,
        side * crash * 1.1 + (1. - crash) * lean,
        RAIL_HEIGHT + lift,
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

#[test]
fn ballast_and_sparks_follow_the_couplers_and_stop_with_the_skid() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.view.state.phase = Phase::Playing;
    g.settings.quality = settings::Quality::High;
    for width in [120., 480.] {
        g.zoom = g.zoom_for_width(width);
        let sample = |g: &Game, age, car| {
            let mut air = atmosphere::Air::default();
            air.begin(g, 0.);
            let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
            let mut painter = Painter::begin(g, &mut mesh);
            let pose = Transform::from_scale(Vec3::splat(g.scale()));
            painter.wheel_slip(&mut air, pose, car, age);
            painter.ink.finish(&mut mesh);
            let points = mesh
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
                .unwrap();
            (air.effect_counts(), points.to_vec())
        };
        g.settings.reduced_flashes = false;
        assert_eq!(sample(&g, 0.18, 3), ((0, 0, 0), vec![]));
        let ((dust, flash, lights), fragments) = sample(&g, 0.18, 0);
        assert!(dust > 0 && !fragments.is_empty());
        assert_eq!((flash, lights), (0, 1));
        assert!(fragments.iter().all(|p| p[2] > 0.));
        let (_, following) = sample(&g, 0.245, 1);
        assert!(!following.is_empty() && following.iter().all(|p| p[2] < 0.));
        assert_eq!(sample(&g, 1.1, 3), ((0, 0, 0), vec![]));
        g.settings.reduced_flashes = true;
        let (effects, stones) = sample(&g, 0.18, 0);
        assert_eq!(effects, (dust, 0, 0));
        assert!(!stones.is_empty() && stones.len() < fragments.len());
        g.settings.reduced_flashes = false;
        g.history.cursor = Some(0);
        // Replay controls change the viewport. Match the field width so
        // the same pixel floors apply to each chip and spark.
        g.zoom = g.zoom_for_width(width);
        let (effects, replay) = sample(&g, 0.18, 0);
        assert_eq!(effects, (dust, 0, 0));
        assert_eq!(replay.len(), fragments.len());
        for (a, b) in replay.into_iter().zip(fragments) {
            assert!(Vec3::from(a).distance(b.into()) < 0.001 * g.scale());
        }
        g.history.cursor = None;
    }
}

impl Painter<'_> {
    // Only the low wheels rake the bed. Project the outer wheel of each
    // bogie from the rolling chassis, then follow the local ground slope.
    fn wheel_slip(&mut self, air: &mut atmosphere::Air, pose: Transform, car: usize, age: f32) {
        let time = skid_age(age, car);
        if !(0.0..SKID_DURATION).contains(&time)
            || self.metres_per_pixel > 1.5
            || atmosphere::wreck_detail(self.g) == 0.
        {
            return;
        }
        let m = pose.scale.x;
        let forward = (pose.rotation * Vec3::X).with_y(0.).normalize();
        let side = skid_side(car);
        let outward = forward.cross(Vec3::Y) * side;
        let dust = effects::dust_colour(self.g.map_id()).lerp(Vec3::splat(0.32), 0.46);
        let spark = vec3(6.4, 4.9, 1.9);
        for (axle, delay) in [(7.85, 0.06), (-7.85, 0.32)] {
            let t = time - delay;
            if !(0.0..0.53).contains(&t) {
                continue;
            }
            let wheel = pose.transform_point(vec3(axle, 0., side * 2.25));
            let point = |offset: Vec3| {
                let p = wheel.xz() + offset.xz() * m;
                vec3(
                    p.x,
                    terrain::surface(self.g, p) + (RAIL_HEIGHT + offset.y) * m,
                    p.y,
                )
            };
            let seed = car as f32 * 0.47 + delay * 1.6;
            // Keep the reflected light short enough that only one truck per
            // car lights the rail. The sparks outlive that first contact.
            if !self.g.settings.reduced_flashes && t < 0.24 {
                let pulse = t / 0.24;
                air.spill(
                    point(Vec3::ZERO) + (outward + Vec3::Y) * m,
                    5. * m,
                    spark,
                    0.82 * pulse * (1. - pulse),
                );
            }
            for i in 0..10 {
                let speed = (seed + i as f32 * 0.618).fract();
                let fan = (seed * 1.79 + i as f32 * 0.755).fract();
                let scatter = outward * (3.2 + 4.8 * speed) - forward * (0.9 + 5.1 * fan);
                if i < 3 {
                    let u = t / 0.53;
                    let spread = u * (2. - u);
                    let at = point(scatter * (0.78 * spread) + Vec3::Y * (0.5 + u));
                    air.billow(
                        at,
                        m * (1.05 + 0.71 * fan + 1.48 * u),
                        dust * (0.75 + 0.38 * speed),
                        0.77 * (1. - u) * (u * 9.).min(1.),
                        Some(fan * std::f32::consts::TAU + side * spread),
                    );
                }

                // Stones tumble in a low arc and fall clear of the finer dust.
                let elapsed = t - 0.14 * fan;
                let flight = 0.26 + 0.13 * speed;
                if (0.0..flight).contains(&elapsed) {
                    let u = elapsed / flight;
                    let p = point(scatter * u + Vec3::Y * (4.9 * elapsed * (flight - elapsed)));
                    let r =
                        ((0.12 + 0.14 * fan) * m).max(self.pixel * 0.9) * ((1. - u) * 5.).min(1.);
                    let (s, c) = (fan * 5. + 9. * u).sin_cos();
                    let a = (forward * c + outward * s) * r;
                    let b = a.cross(self.eye);
                    self.ink.tri(p + a, p - b, p - a, dust * 0.29);
                    self.ink
                        .tri(p + a, p + b, p - a, dust * (0.55 + 0.48 * speed));
                }

                // A tapered shaving of hot steel, with a cooler, narrow tail.
                let life = 0.13 + 0.09 * speed;
                if self.g.settings.reduced_flashes || !(0.0..life).contains(&elapsed) {
                    continue;
                }
                let u = elapsed / life;
                let ray = scatter * 1.24 + Vec3::Y * (0.38 + 1.6 * fan);
                let head = point(ray * u);
                let tail = point(ray * (u - 0.34).max(0.));
                let width = (0.078 * m).max(0.61 * self.pixel) * ((1. - u) * 3.).min(1.);
                let edge = (head - tail).cross(self.eye).normalize_or_zero() * width;
                let hot = spark * (1. - u * u);
                let cool = hot * vec3(0.74, 0.31, 0.11);
                self.ink.colored_quad([
                    (tail - edge * 0.19, cool),
                    (head - edge, hot),
                    (head + edge, hot),
                    (tail + edge * 0.19, cool),
                ]);
            }
        }
    }

    pub(super) fn trains(
        &mut self,
        art: &Art,
        air: &mut atmosphere::Air,
        mut emit: impl FnMut(usize, Transform, u32),
    ) {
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
                if let Some(age) = age {
                    self.wheel_slip(air, pose, i, age);
                }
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

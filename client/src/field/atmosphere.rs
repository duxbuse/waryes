//! Near-camera atmosphere. Only current, visible unit poses and confirmed
//! impact reports contribute. The transparent mesh never participates in picking.
use super::*;
mod pressure;
mod spill;
use std::collections::VecDeque;

const UP: Vec3 = vec3(0., 0.6, -0.8);
const MAX_WAKES: usize = 24;
const MAX_FLASHES: usize = 32;
const VAPOUR: Vec3 = vec3(0.78, 0.89, 1.);

struct TyrePrint {
    tick: u32,
    centre: Vec3,
    axle: Vec3,
    edge: Vec3,
}

// The contact shadow, displaced blades and trailing ruts follow the same
// model-local wheel centres and track pods. Hovercraft have neither.
struct RunningGear {
    stations: &'static [f32],
    track: f32,
    toe: f32,
    length: f32,
    width: f32,
}

impl RunningGear {
    fn for_kind(kind: models::Kind) -> Option<Self> {
        use models::Kind::*;
        let (stations, track, toe, length, width) = match kind {
            Bike => (&[-1.03, 1.03][..], 0., 0., 0.46, 0.39),
            SupplyTruck => (&[-1.91, -0.9, 1.7][..], 0.94, 0., 0.49, 0.48),
            Towed | FieldGun => (&[0.][..], 0.83, 0., 0.49, 0.48),
            Guard | Support | Radar | Array => (&[-1.09, -0.1, 1.02][..], 0.92, 0., 0.49, 0.48),
            Hunter | HunterCommand | HunterLaser | MissileTank => {
                (&[0.][..], 1.02, 0.22, 2.11, 0.59)
            }
            Carrier | TrackedAA => (&[0.][..], 1.1, 0., 2.2, 0.64),
            Behemoth => (&[0.][..], 1.22, 0., 2.29, 0.72),
            Titan | BastionCommand | BastionHunter | BastionRotary | BastionSiege | Battery => {
                (&[-0.98, 0.98][..], 1.19, 0., 1.14, 0.77)
            }
            _ => return None,
        };
        Some(Self {
            stations,
            track,
            toe,
            length,
            width,
        })
    }

    fn pads(&self, floor: Transform, mut stamp: impl FnMut(Vec3, Vec3, Vec3)) {
        let x = floor.rotation * Vec3::X * floor.scale.x;
        let z = floor.rotation * Vec3::Z * floor.scale.z;
        for side in [-1., 1.] {
            let along = (x - z * (side * self.toe)) * self.length;
            let across = (z + x * (side * self.toe)) * self.width;
            for &station in self.stations {
                let centre = floor.translation + x * station + z * side * self.track;
                stamp(centre, along, across);
            }
            if self.track == 0. {
                break;
            }
        }
    }
}

struct Exhaust {
    tick: u32,
    outlets: [Vec3; 2],
}

fn detail(g: &Game) -> f32 {
    if g.history.cursor.is_some() || g.settings.quality == settings::Quality::Low {
        return 0.;
    }
    wreck_detail(g)
}

pub(super) fn wreck_detail(g: &Game) -> f32 {
    if !g.field_open()
        || (g.history.cursor.is_none() && (!g.view.connected || g.state().phase != Phase::Playing))
    {
        return 0.;
    }
    ((3.5 - g.metres_per_pixel()) / 2.7).clamp(0., 1.)
}

#[derive(Default)]
pub(super) struct Air {
    clock: f32,
    detail: f32,
    impact_detail: f32,
    visible: bool,
    staging: Option<Mesh>,
    contrails: Sightings<VecDeque<Exhaust>>,
    ruts: Sightings<VecDeque<TyrePrint>>,
    launch_tips: Sightings<Option<Vec3>>,
    pressure: Sightings<pressure::Dust>,
    missile_samples: Vec<(Vec3, Vec3, f32)>,
    missile_trails: Vec<std::ops::Range<usize>>,
    contacts: Vec<(models::Kind, Transform, f32)>,
    pixel: f32,
    wakes: Vec<(Transform, f32, f32, u32)>,
    clouds: Vec<(Vec3, f32, Vec3, f32, Option<f32>)>,
    flashes: Vec<(Vec3, f32, Vec3, f32)>,
    lights: spill::Lights,
    reduced: bool,
}

impl Air {
    pub fn begin(&mut self, g: &Game, dt: f32) {
        self.clock = (self.clock + dt).rem_euclid(3600.);
        self.detail = detail(g);
        // Preserve the brief contact on Low and during replay. Ambient
        // trails, wakes and idle exhaust still use the full-detail gate.
        self.impact_detail = wreck_detail(g);
        self.contrails.begin(g, dt);
        self.ruts.begin(g, dt);
        self.launch_tips.begin(g, dt);
        self.missile_samples.clear();
        self.missile_trails.clear();
        self.contacts.clear();
        self.pixel = g.metres_per_pixel() * g.scale();
        self.wakes.clear();
        self.flashes.clear();
        self.clouds.clear();
        self.reduced = g.settings.reduced_flashes;
        self.lights.begin(self.detail, self.reduced);
        self.advance_pressure(g, dt);
    }

    // Keep all missiles in a single reusable buffer, separate from the smoke budget.
    pub fn missile_trail(&mut self, samples: impl Iterator<Item = (Vec3, Vec3, f32)>) {
        if self.detail == 0. || self.missile_trails.len() >= 64 {
            return;
        }
        let start = self.missile_samples.len();
        self.missile_samples.extend(samples);
        let end = self.missile_samples.len();
        if end > start + 1 {
            self.missile_trails.push(start..end);
        }
    }

    // Event IDs are unique within a round. Recoil, loss of sight and zoom
    // changes must not drag a travelling round along with the live barrel.
    pub(super) fn launch_tip(&mut self, event: u32, observed: Option<Vec3>) -> Option<Vec3> {
        let tip = self.launch_tips.previous.remove(&event).unwrap_or(observed);
        self.launch_tips.current.insert(event, tip);
        tip
    }

    pub fn exhaust(&mut self, p: Vec3, radius: f32, alpha: f32) {
        self.cloud(p, radius, vec3(0.66, 0.64, 0.60), alpha);
    }

    pub fn cloud(&mut self, p: Vec3, radius: f32, tint: Vec3, alpha: f32) {
        self.billow(p, radius, tint, alpha, None);
    }

    pub(super) fn billow(
        &mut self,
        p: Vec3,
        radius: f32,
        tint: Vec3,
        alpha: f32,
        roll: Option<f32>,
    ) {
        let (detail, budget) = if self.detail == 0. && roll.is_some() {
            (self.impact_detail, 32)
        } else {
            (self.detail, 320)
        };
        if detail > 0. && alpha > 0. && self.clouds.len() < budget {
            self.clouds.push((p, radius, tint, alpha * detail, roll));
        }
    }

    // Let the plume expand and lose density instead of shrinking solid
    // pieces towards their centres. The same hit seed reproduces each wisp
    // when paused and the existing cloud budget caps crowded firefights.
    pub(super) fn impact_smoke(&mut self, p: Vec3, view: Quat, scale: f32, age: f32, seed: f32) {
        if self.detail == 0. {
            return;
        }
        let fade = (1. - age).powi(2);
        let up = view * UP;
        let right = view * Vec3::X;
        for i in 0..9 {
            let angle = (seed + i as f32 * 0.382) * std::f32::consts::TAU;
            let (s, c) = angle.sin_cos();
            let size = 0.32 + 0.13 * s + 0.38 * age;
            let spread = c * (0.16 + 0.39 * age) + 0.36 * age;
            let rise = 0.13 + 0.12 * s + age * (0.89 + 0.21 * s);
            let centre = p + (right * spread + up * rise) * scale;
            let dark = vec3(0.038, 0.041, 0.051);
            let light = vec3(0.39, 0.344, 0.288);
            self.cloud(
                centre,
                scale * size,
                dark.lerp(light, 0.22 + 0.18 * s + 0.27 * age),
                fade * (0.53 + 0.095 * c),
            );
        }
    }

    pub fn flash(&mut self, floor: Vec3, radius: f32, tint: Vec3, intensity: f32) {
        if self.reduced || self.detail == 0. || intensity <= 0. || self.flashes.len() == MAX_FLASHES
        {
            return;
        }
        self.flashes.push((floor, radius, tint, intensity));
    }

    // Keep tracking a flyby until even its oldest exhaust is offscreen.
    pub fn trail_margin(&self, u: &Unit, metres_per_pixel: f32) -> f32 {
        if self.detail > 0. && u.plane() && !models::Kind::Jet.uses_icon(metres_per_pixel) {
            catalog().units[u.kind].road_mps() / metres_per_pixel
        } else {
            0.
        }
    }

    pub fn jet(&mut self, g: &Game, u: &Unit, body: Transform) {
        if self.detail == 0. {
            return;
        }
        // Sample both engine outlets after the airframe has banked.
        let tick = g.state().tick;
        let outlets = [-0.88, 0.88].map(|z| body.transform_point(vec3(-1.95, 1.1, z)));
        let mut trail = self.contrails.previous.remove(&u.id).unwrap_or_default();
        if let Some(last) = trail.back() {
            if position_jump(u, (outlets[0] - last.outlets[0]).xz() / g.scale()) {
                trail.clear();
            } else if last.tick == tick {
                // Interpolation can update the head several times per simulation tick.
                trail.pop_back();
            }
        }
        while trail.front().is_some_and(|p| tick - p.tick > HZ) {
            trail.pop_front();
        }
        trail.push_back(Exhaust { tick, outlets });
        self.contrails.current.insert(u.id, trail);
    }

    fn contact(&mut self, kind: models::Kind, ground: Transform, weight: f32) {
        // A few faint hull shadows also keep the blended pass ready for
        // the first strike when ambient effects are disabled.
        let (strength, cutoff) = if self.detail > 0. {
            (self.detail, 3.)
        } else if !kind.squad() && self.contacts.len() < MAX_WAKES {
            // Reserve the extra pass for close views on Low. At tactical
            // scale a small hull needs only the main marks mesh.
            (self.impact_detail * 0.6, 7.)
        } else {
            return;
        };
        // Let the contact disappear well before the model becomes a counter.
        let fade = ((ground.scale.x / self.pixel - cutoff) / 5.).clamp(0., 1.);
        let opacity = strength * weight * fade * fade * (3. - 2. * fade);
        if opacity > 0.002 {
            self.contacts.push((kind, ground, opacity));
        }
    }

    pub fn soldier(&mut self, pose: Transform) {
        self.contact(models::Kind::Squad, pose, 1.);
    }

    pub fn walker_foot(&mut self, ground: Transform, mut boot: Transform) {
        let normal = *ground.up();
        let height = (boot.translation - ground.translation).dot(normal);
        boot.translation -= height * normal;
        let lift = (height / (0.35 * ground.scale.x)).clamp(0., 1.);
        self.contact(models::Kind::Walker, boot, (1. - lift).powi(2));
    }

    // Use actual observed ground positions, so a bend leaves curved
    // impressions and a vehicle braking to a stop does not erase its path.
    // Sightings discards a path as soon as its unit leaves the player view.
    fn tyres(&mut self, g: &Game, u: &Unit, t: Transform, heading: f32) {
        let Some(gear) = RunningGear::for_kind(role(u)) else {
            return;
        };
        let tick = g.state().tick;
        let mut path = self.ruts.previous.remove(&u.id).unwrap_or_default();
        let centre = t.translation + Vec3::Y * (0.16 * g.scale());
        while path
            .front()
            .is_some_and(|p| tick.saturating_sub(p.tick) >= HZ * 3)
        {
            path.pop_front();
        }
        if let Some(last) = path.back() {
            let delta = (centre - last.centre).xz() / g.scale();
            if position_jump(u, delta) {
                path.clear();
            } else if delta.length_squared() < 0.85 * 0.85 {
                self.ruts.current.insert(u.id, path);
                return;
            } else if tick == last.tick {
                path.pop_back();
            }
        }
        if path.len() >= 72 {
            path.pop_front();
        }
        let lateral = vec3(-heading.sin(), 0., heading.cos()) * t.scale.x;
        path.push_back(TyrePrint {
            tick,
            centre,
            axle: lateral * gear.track,
            edge: lateral * (gear.width * 0.58),
        });
        self.ruts.current.insert(u.id, path);
    }

    pub fn vehicle(&mut self, g: &Game, u: &Unit, t: Transform, pose: motion::Pose) {
        if self.detail == 0. && (self.impact_detail == 0. || self.contacts.len() >= MAX_WAKES) {
            return;
        }
        let (speed, heading) = pose.travel();
        use models::Kind::*;
        let kind = role(u);
        let data = &catalog().units[u.kind];
        if !u.can_fly() && kind != Walker && u.close.flight_ticks == 0 {
            // Match the displayed heading without rocking with the suspension.
            let mut ground = t;
            ground.rotation *= Quat::from_rotation_y(u.heading - heading);
            // Some skimmers share wheeled meshes but hover above the road.
            self.contact(if data.skimmer() { Scout } else { kind }, ground, 1.);
        }
        if self.detail == 0. {
            return;
        }
        if self.wakes.len() < MAX_WAKES
            && speed.abs() > 0.07
            && !u.can_fly()
            && !kind.squad()
            && u.close.flight_ticks == 0
        {
            self.wakes.push((t, speed, heading, u.id));
        }
        if !u.can_fly()
            && !data.skimmer()
            && !u.hitched()
            && !matches!(kind, Walker | Base)
            && u.close.flight_ticks == 0
            && self.ruts.current.len() < MAX_WAKES
        {
            self.tyres(g, u, t, heading);
        }
        // Reserve most of the shared cloud budget for combat reports.
        let (time, idle) = pose.idle(u);
        if idle <= 0. || self.clouds.len() >= 96 || data.skimmer() {
            return;
        }
        let vent = match kind {
            Battery if motion::dismounted_gun(u) => return,
            Behemoth => vec3(-1.72, 1.35, 0.58),
            Hunter | HunterCommand | HunterLaser | MissileTank => vec3(-1.63, 0.88, 0.55),
            Titan | BastionCommand | BastionHunter | BastionRotary | BastionSiege | Carrier
            | TrackedAA | Battery => vec3(-1.52, 1.55, 0.42),
            Guard | Support | Radar | Array => vec3(-1.68, 0.65, 0.52),
            Base => vec3(1.85, 1.52, -1.45),
            _ => return,
        };
        let source = t.transform_point(vent);
        let jet = if kind == Base {
            Vec3::ZERO
        } else {
            t.rotation * Vec3::NEG_X
        };
        let wind = vec3(0.54, 0., 0.84);
        // Vent first, then rise and disperse in the same breeze as the trees.
        // Rebuild only from this frame's visible vehicles, so there is no
        // residual marker for an engine that has disappeared into the fog.
        for i in 0..4 {
            let age = (time * 0.71 + i as f32 * 0.25).fract();
            let drift =
                jet * (1. - (-3. * age).exp()) + Vec3::Y * age * 1.75 + wind * (age * age * 1.28);
            let plume = ((time - age / 0.71) * 3.1).sin();
            let opacity = (0.38 + 0.14 * plume) * (age * 8.).min(1.) * (1. - age).powi(2);
            self.cloud(
                source + drift * t.scale.x,
                (0.22 + age * 0.83) * t.scale.x,
                vec3(0.36, 0.39, 0.43),
                idle * opacity,
            );
        }
    }

    // Reuse only the visible near-camera poses and their uninterrupted
    // tyre history. The history already expires in simulation ticks, drops
    // unseen chassis and clears on a seek, disconnect or round change.
    pub fn trample(&self, g: &Game, tracks: &mut terrain::trampling::Tracks) {
        if !g.field_open() || self.impact_detail == 0. {
            return;
        }
        let pixel = g.metres_per_pixel();
        let width = pixel * g.field_rect().width();
        let weight = ((0.8 - pixel) / 0.45).min((1200. - width) / 640.).min(1.);
        if weight <= 0. {
            return;
        }
        let metres = 1. / g.scale();
        for &(kind, floor, _) in &self.contacts {
            if let Some(gear) = RunningGear::for_kind(kind) {
                gear.pads(floor, |at, along, across| {
                    // Turf only compresses inside the softer contact shadow.
                    let axis = along * 0.64;
                    tracks.press(
                        (at - axis).xz() * metres,
                        (at + axis).xz() * metres,
                        across.length() * 0.58 * metres,
                        weight,
                    );
                });
            }
        }
        for path in self.ruts.current.values() {
            let mut samples = path.iter().rev();
            let Some(mut b) = samples.next() else {
                continue;
            };
            for a in samples {
                // Several sub-metre ribbon samples can share one sweep.
                // Preserve bends but keep both sides within the cell budget.
                if a.tick != path[0].tick
                    && a.centre.distance_squared(b.centre) < (4. / metres).powi(2)
                    && a.axle.distance_squared(b.axle) < (0.45 / metres).powi(2)
                {
                    continue;
                }
                let age = (g.state().tick - b.tick) as f32 / (HZ * 3) as f32;
                for side in [-1., 1.] {
                    tracks.press(
                        (a.centre + a.axle * side).xz() * metres,
                        (b.centre + b.axle * side).xz() * metres,
                        b.edge.length() * metres,
                        weight * (1. - age).powi(2),
                    );
                    if b.axle == Vec3::ZERO {
                        break;
                    }
                }
                b = a;
            }
        }
    }

    pub fn draw(
        &mut self,
        g: &Game,
        camera: &Transform,
        art: &Art,
        meshes: &mut Assets<Mesh>,
        commands: &mut Commands,
        arrival: Option<relay::Arrival>,
    ) {
        let title = g.room == Room::Home && g.settings.quality != settings::Quality::Low;
        let burns = wreck_detail(g);
        let mut enabled = title
            || (burns > 0.
                && (!g.state().wrecks.is_empty()
                    || !g.feedback.burns.is_empty()
                    || !g.feedback.scorches.is_empty()))
            || arrival.is_some()
            || g.field_open() && !g.state().smoke.is_empty()
            || !self.contacts.is_empty()
            || !self.flashes.is_empty()
            || !self.clouds.is_empty()
            || !self.missile_trails.is_empty()
            || self.contrails.current.values().any(|trail| trail.len() > 1)
            || (self.detail > 0.
                && (self.ruts.current.values().any(|p| p.len() > 1) || !self.wakes.is_empty()));
        if enabled {
            if let Some(a) = &arrival {
                a.illuminate(g, self);
            }
            // Reuse two sets of buffers. A frame with only offscreen burns or
            // imperceptible dust must never upload an empty mesh to Bevy.
            let mesh = self.staging.get_or_insert_with(|| {
                Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all())
            });
            let mut ink = Marks::begin(mesh);
            ink.eye = -*camera.forward();
            if title {
                ash(&mut ink, g, camera, self.clock);
            } else {
                let scale = g.scale();
                // Compressed snow catches blue shade. On pavement the
                // much lighter pressure marks disappear ahead of the dust.
                let tint = match g.map_id() {
                    2 => vec3(0.086, 0.036, 0.022),
                    3 => vec3(0.13, 0.18, 0.24),
                    _ => vec3(0.045, 0.031, 0.019),
                };
                for path in self.ruts.current.values().filter(|p| p.len() > 1) {
                    for sign in [-1., 1.] {
                        ink.ribbon(
                            tint,
                            path.iter().map(|p| {
                                let age = (g.state().tick - p.tick) as f32 / (HZ * 3) as f32;
                                let strength = (1. - age).powi(2) * 0.57 * self.detail;
                                (p.centre + p.axle * sign, p.edge, strength)
                            }),
                        );
                        if path[0].axle == Vec3::ZERO {
                            break;
                        }
                    }
                }
                // Shade the ground before adding reflected muzzle light. Bias
                // along the eye ray so the contact stays at the sole in screen
                // space, even over raised lane paint.
                for &(kind, mut floor, opacity) in &self.contacts {
                    let paved = floor.translation.y - terrain::surface(g, floor.translation.xz())
                        > scale * 0.2;
                    let bias = if paved { 0.25 } else { 0.04 };
                    floor.translation -= *camera.forward() * scale * bias;
                    ground_contact(&mut ink, kind, floor, opacity);
                }
                // The pool of reflected light sits on the terrain below the
                // muzzle or impact. Models and tactical overlays occlude it.
                for &(floor, radius, tint, power) in &self.flashes {
                    // Concentrate the light at the centre, with a soft falloff
                    // even on a bare road where there is no texture to mask it.
                    for (size, weight) in [(1.18, 0.055), (0.77, 0.16), (0.46, 0.31)] {
                        ink.feather(
                            floor + Vec3::Y * scale * 0.5,
                            Vec3::X * radius * size,
                            Vec3::Z * radius * size,
                            tint * 0.61,
                            power * self.detail * weight,
                        );
                    }
                }
                if burns > 0. {
                    let view =
                        Rect::from_corners(Vec2::ZERO, g.size).inflate(95. / g.metres_per_pixel());
                    for (burn, persistent) in wrecks::sites(g) {
                        if burn.age < 0. {
                            continue;
                        }
                        let seed = feedback::shot_seed(burn.id) * std::f32::consts::TAU;
                        if let Some(fall) = burn.fall {
                            let size =
                                models::classify(&catalog().units[burn.kind]).metres() * scale;
                            let elapsed = burn.age - fall.duration();
                            // Cull at the moving fuselage, including the visible
                            // trail even after a jet crosses the field edge.
                            if elapsed < 1. {
                                descent(&mut ink, g, fall, burn.age, seed, burns, view);
                            }
                            if elapsed >= 0.
                                && g.map().ground(fall.touchdown())
                                && view.contains(g.project(fall.touchdown()))
                                && let Some(site) = wrecks::airframe(g, fall, burn.age)
                            {
                                let fade =
                                    ((feedback::AIR_WRECK_LIFETIME - elapsed) / 4.).clamp(0., 1.);
                                let floor = site + Vec3::Y * (0.55 * scale);
                                ink.feather(
                                    floor,
                                    Vec3::X * (11. * scale),
                                    Vec3::Z * (9. * scale),
                                    Vec3::splat(0.01),
                                    0.92 * burns * fade,
                                );
                                let vent = site + Vec3::Y * (0.59 * size);
                                self.lights.burn(vent, size, elapsed, seed);
                                wreck_fire(
                                    &mut ink,
                                    vent,
                                    size,
                                    elapsed,
                                    seed,
                                    burns,
                                    self.reduced,
                                );
                            }
                        } else if view.contains(g.project(burn.pos)) {
                            let site = BurnSite::new(g, &burn);
                            self.lights
                                .burn(site.vent(), 3. * site.floor.scale.x, burn.age, seed);
                            site.aftermath(&mut ink, burn.age, seed, burns);
                            if persistent {
                                site.smoulder(&mut ink, burn.age, seed, burns);
                            }
                        }
                    }
                }
                for &(p, radius, tint, alpha, roll) in &self.clouds {
                    let x = *camera.right() * radius;
                    let y = *camera.up() * radius;
                    if let Some(angle) = roll {
                        ink.plume(p, x, y, tint, alpha, angle);
                    } else {
                        ink.feather(p, x, y, tint, alpha);
                    }
                }
                let view =
                    Rect::from_corners(Vec2::ZERO, g.size).inflate(45. / g.metres_per_pixel());
                for trace in &g.feedback.scorches {
                    if trace.age >= 0. && view.contains(g.project(trace.pos)) {
                        let pos = Vec2::from(trace.pos) * scale;
                        let site = vec3(pos.x, terrain::surface(g, pos) + 0.62 * scale, pos.y);
                        match trace.residue {
                            feedback::Residue::Scorch => {
                                scorch(&mut ink, site, scale, trace, self.detail)
                            }
                            feedback::Residue::Blast { metres }
                                if burns > 0. && g.map().ground(trace.pos) =>
                            {
                                blast_smoke(
                                    &mut ink,
                                    site,
                                    scale * metres,
                                    trace.age,
                                    feedback::shot_seed(trace.id),
                                    burns,
                                );
                            }
                            _ => {}
                        }
                    }
                }
                smoke::screens(&mut ink, g, camera);
                if let Some(a) = arrival {
                    a.draw(g, camera, &mut ink);
                }
                for range in &self.missile_trails {
                    let samples = self.missile_samples[range.clone()]
                        .iter()
                        .map(|&(p, offset, opacity)| (p, offset, opacity * self.detail));
                    ink.ribbon(VAPOUR, samples);
                }
                for trail in self.contrails.current.values().filter(|t| t.len() > 1) {
                    contrail(&mut ink, g, *camera.forward(), trail, self.detail);
                }
                for &(body, speed, heading, id) in &self.wakes {
                    dust(
                        &mut ink,
                        body,
                        speed,
                        heading,
                        self.clock + id as f32 * 0.53,
                        self.detail,
                        g.map_id(),
                    );
                }
            }
            ink.finish_haze(mesh);
            enabled = mesh.count_vertices() > 0;
            if enabled {
                let mut target = meshes.get_mut(&art.haze).expect("atmosphere mesh");
                std::mem::swap(mesh, &mut *target);
            }
        }
        self.lights.sync(commands);
        if enabled != self.visible {
            self.visible = enabled;
            commands.entity(art.haze_entity).insert(if enabled {
                Visibility::Visible
            } else {
                Visibility::Hidden
            });
        }
    }
}

// A broad penumbra under the belly and shorter, denser strips where
// running gear actually meets the ground. All dimensions are model-local.
fn ground_contact(ink: &mut Marks, kind: models::Kind, floor: Transform, opacity: f32) {
    use models::Kind::*;
    let shade = vec3(0.004, 0.005, 0.009);
    let p = floor.translation;
    let x = floor.rotation * Vec3::X * floor.scale.x;
    let z = floor.rotation * Vec3::Z * floor.scale.z;
    let mut patch = |at: Vec3, along: Vec3, across: Vec3, density: f32| {
        ink.feather(at, along, across, shade, opacity * density);
    };
    match kind {
        Jet | Lift => return,
        Squad | JumpSquad => return patch(p + x * 0.05, x * 0.54, z * 0.38, 0.49),
        Walker => return patch(p + x * 0.05, x * 0.93, z * 0.61, 0.78),
        Scout => return patch(p, x * 2.24, z * 1.63, 0.39),
        Base => {
            for side in [-1., 1.] {
                patch(p + x * side * 2.64, z * 3.15, x * 0.62, 0.52);
                patch(p + z * side * 2.14, x * 3.67, z * 0.62, 0.52);
            }
            return;
        }
        _ => {}
    }
    let Some(gear) = RunningGear::for_kind(kind) else {
        return;
    };
    if !models::Tracks::fitted(kind) {
        let (length, width, weight, tyre) = match kind {
            Bike => (1.81, 0.59, 0.43, 0.67),
            SupplyTruck => (3.12, 1.66, 0.55, 0.71),
            Towed | FieldGun => (1.31, 1.66, 0.55, 0.71),
            _ => (2.42, 1.66, 0.55, 0.71),
        };
        patch(p, x * length, z * width, weight);
        gear.pads(floor, |at, along, across| patch(at, along, across, tyre));
        if matches!(kind, Towed | FieldGun) {
            for side in [-1., 1.] {
                patch(p - x * 2. + z * side * 0.85, x * 0.53, z * 0.47, 0.64);
            }
        }
        return;
    }
    // The Hunter tracks converge at the bow. A Bastion has four
    // independent pods, with a gap in the shadow at the articulation.
    patch(p, x * 2.61, z * (gear.track + 0.84), 0.62);
    gear.pads(floor, |centre, along, across| {
        let profile = [
            (-1., 0.),
            (-0.76, 0.54),
            (-0.5, 0.72),
            (0.5, 0.72),
            (0.76, 0.54),
            (1., 0.),
        ];
        ink.ribbon(
            shade,
            profile
                .into_iter()
                .map(|(distance, density)| (centre + along * distance, across, opacity * density)),
        );
    });
}

fn contrail(ink: &mut Marks, g: &Game, forward: Vec3, trail: &VecDeque<Exhaust>, detail: f32) {
    let scale = g.scale();
    let tick = g.state().tick;
    let start_width = 0.8_f32.max(g.metres_per_pixel());
    for side in 0..2 {
        let samples = trail.iter().enumerate().map(|(i, p)| {
            let prev = trail[i.saturating_sub(1)].outlets[side];
            let next = trail[(i + 1).min(trail.len() - 1)].outlets[side];
            let across = forward.cross(next - prev).normalize_or_zero();
            let age = (tick - p.tick) as f32 / HZ as f32;
            let drift = vec3(0.54, 0., 0.84) * (3. * age * age);
            let width = start_width + 3.6 * age;
            let opacity = detail * 0.62 * (1. - age).powi(2);
            (
                p.outlets[side] + drift * scale,
                across * width * scale,
                opacity,
            )
        });
        ink.ribbon(VAPOUR, samples);
    }
}

// Drift across the opening district in the camera plane. The irregular
// spacing and gentle fall are independent of mouse and game movement.
fn ash(ink: &mut Marks, g: &Game, camera: &Transform, time: f32) {
    let pixel = g.span() / g.size.x;
    let right = *camera.right() * pixel;
    let up = *camera.up() * pixel;
    for index in 0..70 {
        let n = index as f32;
        let depth = (n * 0.391).fract();
        let speed = 0.5 + depth;
        let x = ((n * 0.618).fract() * g.size.x + time * speed * 24.).rem_euclid(g.size.x);
        let y =
            ((n * 0.414).fract() * g.size.y + time * speed * 13. + (time * 0.76 + n).sin() * 6.)
                .rem_euclid(g.size.y);
        let p = camera.translation
            + *camera.forward() * 75.
            + right * (x - g.size.x * 0.5)
            + up * (g.size.y * 0.5 - y);
        let r = 0.7 + depth * 1.7;
        let glow = index % 8 == 0;
        let tint = if glow {
            vec3(1.95, 0.72, 0.19)
        } else {
            vec3(0.77, 0.76, 0.68)
        };
        if glow {
            ink.feather(p, right * 8., up * 8., tint, 0.065);
        }
        ink.feather(
            p,
            (right - up * 0.55) * r,
            up * r * 0.72,
            tint,
            0.22 + 0.38 * depth,
        );
    }
}

// The wake is tied to a current pose. A hidden or stationary vehicle
// cannot keep emitting a trail, and reversing moves it to the other end.
fn dust(
    ink: &mut Marks,
    body: Transform,
    speed: f32,
    heading: f32,
    time: f32,
    detail: f32,
    board: usize,
) {
    let k = body.scale.x;
    let axis = Vec2::from_angle(heading);
    let aft = vec3(-axis.x, 0., -axis.y) * speed.signum();
    let side = aft.cross(Vec3::Y);
    let strength = ((speed.abs() - 0.07) * 1.75).clamp(0., 1.);
    let (powder, tread) = match board {
        2 => (vec3(0.78, 0.43, 0.21), vec3(0.14, 0.065, 0.04)),
        3 => (vec3(0.87, 0.95, 1.), vec3(0.18, 0.25, 0.34)),
        _ => (vec3(0.68, 0.56, 0.37), vec3(0.115, 0.092, 0.06)),
    };
    // Keep the two tyre lines tight at the axle. The widening spray
    // beyond them makes motion visible through the gaps in a column.
    for wheel in [-1., 1.] {
        let start = body.translation + k * (side * (wheel * 0.76) + Vec3::Y * 0.12);
        let length = k * strength * 3.25;
        ink.feather(
            start + aft * (length + 1.55 * k),
            aft * length,
            side * k * 0.28,
            tread,
            0.61 * detail * strength,
        );
        for n in 0..8 {
            let t = (time * 0.77 + n as f32 / 8. + wheel * 0.023).fract();
            let curl = (time * 2.3 + wheel * 1.5 + t * 5.).sin();
            let r = (0.47 + 1.59 * t) * k;
            let p = start
                + k * (aft * (1.62 + t * 8.1 * strength)
                    + side * t * (wheel * 1.05 + curl * 0.7)
                    + Vec3::Y * (0.2 + t * (1.48 + 0.29 * curl))
                    + Vec3::X * (t * t * 1.32));
            let alpha = (1. - t).powf(1.55) * (t * 7.).min(1.) * 0.61 * strength;
            ink.feather(p, Vec3::X * r * 1.25, UP * r, powder, alpha * detail);
        }
    }
}

// Short, wind-blown dust over a feathered strike mark. Never follow a moving
// contact after the hit or use its current position to refresh the mark.
fn scorch(ink: &mut Marks, p: Vec3, metre: f32, trace: &feedback::Scorch, detail: f32) {
    let age = trace.age;
    let seed = trace.id as f32 * 2.4;
    let fade = detail * ((feedback::SCORCH_LIFETIME - age) / 6.).clamp(0., 1.);
    let ash = vec3(0.014, 0.010, 0.009);
    ink.feather(
        p,
        Vec3::X * metre * 4.8,
        Vec3::Z * metre * 3.8,
        ash,
        fade * 0.86,
    );
    for i in 0..6 {
        let a = seed + i as f32 * 2.4;
        let axis = vec3(a.cos(), 0., a.sin());
        let at = p + axis * metre * (1.2 + 0.6 * (a * 11.).sin());
        ink.feather(
            at,
            axis * metre * 2.7,
            axis.cross(Vec3::Y) * metre * 0.85,
            ash,
            fade * 0.53,
        );
        let t = age - i as f32 * 0.19;
        if (0.0..3.2).contains(&t) {
            let size = metre * (1.6 + 1.2 * t);
            let puff = at + vec3(t * (1.6 + t), 0.7 + 2.3 * t, t * 0.4) * metre;
            ink.feather(
                puff,
                Vec3::X * size,
                UP * size * 1.2,
                Vec3::splat(0.055 + t * 0.036),
                fade * 0.62 * (1. - t / 3.2).powi(2),
            );
        }
    }
}

// Reconstruct each hot wisp at its release point, even while scrubbing.
// A faster airframe sheds more closely spaced samples in time so the
// trail stays connected. Cut off the fuel stream on contact.
fn descent(
    ink: &mut Marks,
    g: &Game,
    fall: isle_rules::AircraftFall,
    age: f32,
    seed: f32,
    detail: f32,
    view: Rect,
) {
    let m = g.scale();
    let right = Vec3::Y.cross(ink.eye).normalize();
    let up = ink.eye.cross(right);
    let speed = Vec2::from(fall.velocity).length();
    let interval = (3.5 / speed.hypot(34.)).clamp(1. / 48., 1. / 14.);
    let start = ((age - 1.) / interval).ceil().max(0.) as u32;
    let end = (age.min(fall.duration()) / interval).floor() as u32;
    for i in start..=end {
        let when = i as f32 * interval;
        let Some(at) = wrecks::airframe(g, fall, when) else {
            break;
        };
        if !view.contains(g.project(fall.position(when))) {
            continue;
        }
        let t = age - when;
        let a = seed + i as f32 * 2.4;
        let drift = vec3(3. + a.sin(), 8.4 + 1.8 * a.cos(), 1.5 + a.cos()) * t;
        let centre = at + (Vec3::Y * 3.2 + drift) * m;
        let r = (3.9 + 4.1 * t + 0.6 * a.cos()) * m;
        let soot = vec3(0.031, 0.027, 0.024) + Vec3::splat(0.10 * t);
        let heat = (1. - t * 5.).max(0.).powi(2);
        let fire = vec3(1., 0.20, 0.032) * if g.settings.reduced_flashes { 0.8 } else { 2.4 };
        ink.plume(
            centre,
            right * r,
            up * r,
            soot + fire * heat,
            0.92 * (1. - t).powi(2) * detail,
            a + 0.7 * t,
        );
    }
}

// Local units for soot and fragments follow the observed chassis. Smoke
// bends in a common world-space wind and always faces the camera.
struct BurnSite {
    floor: Transform,
    rail_vent: Option<Vec3>,
    reduced: bool,
}

impl BurnSite {
    fn new(g: &Game, burn: &feedback::Burn) -> Self {
        let (centre, heading, size, rail_vent) = if let Some(owner) = burn.train_owner {
            let (centre, heading, vent) = freight::engine_frame(g, owner, burn.pos, burn.age);
            let size = 1.54;
            (centre, heading, size, Some((vent - Vec3::Y * 0.58) / size))
        } else {
            let kind = models::classify(&catalog().units[burn.kind]);
            (
                Vec2::from(burn.pos),
                burn.pose.heading,
                kind.metres() / 3.,
                None,
            )
        };
        let p = centre * g.scale();
        let point = vec3(p.x, terrain::surface(g, p) + g.scale() * 0.58, p.y);
        Self {
            floor: Transform::from_translation(point)
                .with_rotation(Quat::from_rotation_y(-heading))
                .with_scale(Vec3::splat(size * g.scale())),
            rail_vent,
            reduced: g.settings.reduced_flashes,
        }
    }

    fn vent(&self) -> Vec3 {
        self.floor
            .transform_point(self.rail_vent.unwrap_or(vec3(-2.6, 3.1, 0.)))
    }

    // As the dense fuel smoke lifts away, leave a few thin wisps drifting
    // from the engine deck. Battle time freezes them on pause and replay.
    fn smoulder(&self, ink: &mut Marks, age: f32, seed: f32, detail: f32) {
        let weight = ((age - 12.) / 5.).clamp(0., 1.) * detail;
        if weight <= 0. {
            return;
        }
        let right = Vec3::Y.cross(ink.eye).normalize();
        let up = ink.eye.cross(right);
        let m = self.floor.scale.x;
        let vent = self.vent();
        for i in 0..10 {
            let t = (age * 0.25 + seed + i as f32 / 10.).fract();
            let angle = seed + (age - t * 4.) * 0.91;
            let (s, c) = (angle + t * 2.).sin_cos();
            let drift = vec3(10. * t + 1.6 * s, 21. + 1.5 * c, 1.5 + c) * t;
            let r = (1.65 + 3.4 * t) * m;
            ink.plume(
                vent + drift * m,
                right * r,
                up * r * 1.2,
                vec3(0.34, 0.34, 0.33),
                0.29 * weight * (t * 6.).min(1.) * (1. - t * t),
                angle + t * 1.45,
            );
        }
    }

    fn aftermath(&self, ink: &mut Marks, age: f32, seed: f32, detail: f32) {
        let fade = ((feedback::BURN_LIFETIME - age) / 9.).clamp(0., 1.) * detail;
        if fade <= 0. {
            return;
        }
        let p = self.floor.translation;
        let m = self.floor.scale.x;
        let x = self.floor.rotation * Vec3::X * m;
        let z = x.cross(Vec3::Y);
        let soot = vec3(0.009, 0.008, 0.008);
        ink.feather(p, x * 10., z * 7., soot, 0.91 * fade);
        for i in 0..8 {
            let angle = seed + i as f32 * 2.4;
            let (s, c) = angle.sin_cos();
            let dir = x * c + z * s;
            let at = p + dir * (2.1 + 0.21 * i as f32);
            ink.feather(at, dir * 2.9, Vec3::Y.cross(dir) * 1.25, soot, 0.68 * fade);
        }
        if self.rail_vent.is_none() {
            wreck(ink, self.floor, seed, fade * (age * 6.).min(1.), age);
        }
        wreck_fire(ink, self.vent(), 3. * m, age, seed, detail, self.reduced);
    }
}

// World space keeps smoke tied to its vent when the camera turns. Advect
// older packets downwind, without moving the fire or the wreck with them.
fn wreck_fire(
    ink: &mut Marks,
    source: Vec3,
    size: f32,
    age: f32,
    seed: f32,
    strength: f32,
    reduced: bool,
) {
    const LAST_SMOKE: f32 = 21.;
    if !(0.0..LAST_SMOKE).contains(&age) || strength <= 0. {
        return;
    }
    let right = Vec3::Y.cross(ink.eye).normalize();
    let up = ink.eye.cross(right);
    let m = size / 3.;
    // Each packet thins independently as it cools. After the fuel is gone
    // the final grey wisps lift off, leaving the chassis visible below.
    for i in (0..25).rev() {
        let n = i as f32;
        let t = (age - n * 0.23).rem_euclid(5.75);
        let born = age - t;
        if born < -0.0001 {
            continue;
        }
        let density = ((LAST_SMOKE - 5.75 - born) / 6.5).clamp(0., 1.);
        if density <= 0. {
            continue;
        }
        let phase = t / 5.75;
        let a = seed + 2.4 * n + 0.9 * born;
        let (s, c) = (a + t * 1.05).sin_cos();
        let drift = vec3(
            t * (0.84 + t * 0.95) + t.min(1.) * 2.15 * s,
            t * (10.4 - 0.84 * t) + 1.22 * c,
            1.5 * c + t * 0.65,
        );
        let r = (3.8 + t * 2.55 + (0.65 + phase) * a.sin()) * m;
        let opacity = (1. - phase.powf(1.4)).powi(2) * (t * 3.).min(1.) * strength;
        let hot = vec3(0.016, 0.014, 0.016);
        let ash = vec3(0.19, 0.18, 0.17);
        let tint = hot.lerp(
            ash,
            (0.6 * phase + 0.38 * (1. - density)) * (0.77 + 0.21 * c),
        );
        ink.plume(
            source + drift * m,
            right * r,
            up * r * 1.18,
            tint,
            0.87 * opacity * density.sqrt(),
            a + 1.65 * phase,
        );
    }

    let heat = spill::flame_heat(age) * strength;
    if heat <= 0. {
        return;
    }
    let fire = if reduced { 1. } else { 2.22 };
    let ember = vec3(1., 0.135, 0.012);
    for i in 0..7 {
        let a = seed + i as f32 * 2.4;
        let root = source + vec3(1.25 * a.cos(), 0., 1.62 * a.sin()) * m;
        let flicker = 0.44 * (age * 6. + a).sin() + 0.27 * (age * 9.7 + 2. * a).sin();
        let h = (1.54 + flicker) * heat;
        let lean = (up + right * (0.23 + flicker * 0.27)) * h * m;
        ink.feather(root, right * m * 2.2, up * m * 2.45, ember, heat * 0.38);
        ink.plume(
            root + lean + ink.eye * 2.35 * m,
            right * m * 1.32,
            lean * 1.74,
            ember * fire,
            heat * 0.73,
            a + age * 0.93,
        );
        ink.plume(
            root + lean * 0.52 + ink.eye * 1.7 * m,
            right * m * 0.71,
            lean * 1.03,
            vec3(1., 0.48, 0.084) * fire,
            heat * 0.82,
            a - age * 1.27,
        );
        if !reduced {
            let loft = (0.80 * age + a).fract();
            let spark = root + vec3(loft * 3.6, loft * 9., 0.) * m + right * m * flicker;
            ink.feather(
                spark,
                right * m * 0.089,
                up * m * 0.26,
                vec3(3.2, 0.72, 0.04),
                heat * (1. - loft),
            );
        }
    }
}

// A finite soot cloud from the blast, independent of burning fuel. Keep
// newly ejected material low and dense, letting the leading edge shear off.
fn blast_smoke(ink: &mut Marks, site: Vec3, radius: f32, age: f32, seed: f32, detail: f32) {
    let right = Vec3::Y.cross(ink.eye).normalize();
    let up = ink.eye.cross(right);
    let t = age / feedback::BLAST_SMOKE_SECONDS;
    for i in 0..12 {
        let n = i as f32;
        let sample = (seed + n * 0.618).fract();
        let begin = 0.034 + 0.115 * sample;
        let progress = (t - begin) / (1. - begin);
        if !(0.0..1.0).contains(&progress) {
            continue;
        }
        let angle = std::f32::consts::TAU * seed + n * 2.4;
        let (s, c) = (angle + progress * 1.75).sin_cos();
        let spread = (0.46 + 0.36 * sample) * (0.77 + 1.4 * progress);
        let rise = (0.4 + 1.4 * sample) * (0.31 + 2.1 * progress);
        let draft = vec3(1.72, 0., 0.56) * progress.powf(1.55);
        let at = site + (vec3(c * spread, rise, s * spread) + draft) * radius;
        let width = radius * (0.59 + 0.39 * sample + 0.92 * progress);
        let density = (progress * 9.).min(1.) * (1. - progress).powf(1.5);
        let ash = vec3(0.044, 0.038, 0.033) + Vec3::splat(0.15 * progress + 0.062 * sample);
        ink.plume(
            at,
            right * width,
            up * width * 1.09,
            ash,
            density * 0.72 * detail,
            angle + progress * 2.15,
        );
    }
}

fn wreck(ink: &mut Marks, floor: Transform, seed: f32, opacity: f32, age: f32) {
    if opacity < 0.002 {
        return;
    }
    let p = floor.translation;
    let x = floor.rotation * Vec3::X * floor.scale.x;
    let z = x.cross(Vec3::Y);
    let y = Vec3::Y * floor.scale.y;
    let slag = vec3(0.017, 0.014, 0.016);
    let steel = vec3(0.12, 0.103, 0.09);
    // Torn skirt sections protrude on opposite sides of the real hull.
    for side in [-1., 1.] {
        for i in 0..3 {
            let bend = (seed + i as f32 * 2.1 + side).sin();
            let at = p + x * (i as f32 * 2.71 - 3.8) + z * side * (3.47 + bend * 0.74);
            let front = at + x * 1.73;
            let lift = y * (0.84 + bend * 0.41) + z * side * 0.24;
            let lip = front + lift * 0.74;
            ink.facet(at, front, lip, slag, opacity);
            ink.facet(at, lip, at + lift, slag * 1.5, opacity);
            ink.facet(at + lift, lip, lip + z * side * 0.36, steel, opacity);
        }
    }
    for i in 0..7 {
        let angle = seed + i as f32 * 2.4;
        let offset = x * angle.cos() + z * angle.sin();
        let side = Vec3::Y.cross(offset) * (0.31 + 0.17 * angle.sin());
        // Throw the same plates that remain visible after the fire dies.
        // Each lands at its recorded, deterministic resting point.
        let flight = 1. + 0.6 * angle.sin().abs();
        let elapsed = age.min(flight);
        let distance = 4.6 + 2.1 * angle.sin().abs();
        let edge = p
            + offset * (1.8 + (distance - 1.8) * elapsed / flight)
            + y * (4.905 * elapsed * (flight - elapsed));
        ink.facet(
            edge,
            edge + side * 2.,
            edge + offset * (0.98 + 0.45 * angle.cos()) + y * 0.39,
            slag,
            opacity,
        );
        ink.facet(edge, edge + y * 0.56, edge + side * 2., steel, opacity);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jet_scene() -> (App, Unit) {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        g.settings.quality = settings::Quality::High;
        g.zoom = g.zoom_for_width(600.);
        g.focus_point([0., 0.]);
        let jet = Unit {
            id: 12,
            hp: 12.,
            kind: catalog()
                .units
                .iter()
                .position(|u| u.id == "sdf_nova_aa")
                .unwrap(),
            ..default()
        };
        let mut clock = Time::<Real>::default();
        clock.advance_by(std::time::Duration::from_millis(33));
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<Assets<finish::Surface>>()
            .init_resource::<Assets<Image>>()
            .insert_resource(clock)
            .insert_resource(g)
            .add_systems(Startup, setup)
            .add_systems(Update, animate);
        (app, jet)
    }

    #[test]
    fn a_confirmed_behemoth_loss_keeps_the_last_heading_and_an_armoured_hull() {
        use isle_rules::{CombatEvent, CombatUnit, Impact, Outcome};
        let (mut app, mut tank) = jet_scene();
        // Match the visibility component normally installed by CameraPlugin.
        app.register_required_components::<Mesh3d, Visibility>();
        tank.kind = catalog()
            .units
            .iter()
            .position(|u| u.id == "sdf_behemoth")
            .unwrap();
        tank.heading = std::f32::consts::FRAC_PI_2;
        let g = &mut *app.world_mut().resource_mut::<Game>();
        g.view.state.units = vec![tank.clone()];
        g.feedback.update(&g.view.state, 0, 0.);
        app.update();
        let g = &mut *app.world_mut().resource_mut::<Game>();
        g.view.state.units.clear();
        g.view.state.wrecks.push(isle_rules::Wreck {
            seen: [false; 2],
            ..isle_rules::Wreck::from_unit(&tank, g.state().tick)
        });
        g.view.state.combat = vec![CombatEvent {
            id: 1,
            tick: g.state().tick,
            source: None,
            impact: Some(Impact {
                pos: tank.pos,
                unit: Some(CombatUnit::from(&tank)),
                outcome: Outcome::Destroyed,
            }),
        }];
        g.feedback.update(&g.view.state, 0, 0.);
        g.feedback.update(&g.view.state, 0, 2.);
        app.update();
        let world = app.world_mut();
        let art = world.resource::<Art>();
        let hull = art.chassis[art.rigs[tank.kind].body].clone();
        let scale = world.resource::<Game>().scale();
        assert!(
            world
                .query::<(&Mesh3d, &Transform, &bevy::mesh::MeshTag, &Visibility)>()
                .iter(world)
                .any(|(m, t, tag, v)| {
                    m.0 == hull
                        && tag.value != 0
                        && *v != Visibility::Hidden
                        && t.scale.x > 10. * scale
                        && (t.rotation * Vec3::X).z > 0.9
                })
        );
        // A second shell can clear the hull while the kill is still fresh.
        let g = &mut *world.resource_mut::<Game>();
        g.view.state.combat.clear();
        g.view.state.wrecks.clear();
        assert!(!g.feedback.burns.is_empty());
        app.update();
        let world = app.world_mut();
        assert!(
            world
                .query::<(&Mesh3d, &Visibility)>()
                .iter(world)
                .all(|(m, v)| m.0 != hull || *v == Visibility::Hidden)
        );
        // A rewind can immediately return the same hull to the same pool slot.
        let g = &mut *world.resource_mut::<Game>();
        g.feedback.burns.clear();
        g.view.state.units.push(tank);
        app.update();
        let world = app.world_mut();
        assert!(
            world
                .query::<(&Mesh3d, &bevy::mesh::MeshTag, &Visibility)>()
                .iter(world)
                .any(|(m, tag, v)| m.0 == hull && tag.value == 0 && *v != Visibility::Hidden)
        );
    }

    #[test]
    fn a_known_tank_wreck_keeps_one_hull_and_light_smoke_after_the_burn_expires() {
        use isle_rules::{CombatEvent, CombatUnit, Impact, Outcome, Wreck};
        let (mut app, mut tank) = jet_scene();
        app.register_required_components::<Mesh3d, Visibility>();
        tank.kind = catalog()
            .units
            .iter()
            .position(|u| u.id == "sdf_bastion_mbt")
            .unwrap();
        let g = &mut *app.world_mut().resource_mut::<Game>();
        g.settings.quality = settings::Quality::Low;
        g.view.state.wrecks.push(Wreck {
            id: tank.id,
            kind: tank.kind,
            pos: tank.pos,
            heading: 1.2,
            ..default()
        });
        g.view.state.combat.push(CombatEvent {
            id: 77,
            tick: 0,
            source: None,
            impact: Some(Impact {
                pos: tank.pos,
                unit: Some(CombatUnit::from(&tank)),
                outcome: Outcome::Destroyed,
            }),
        });
        g.feedback.update(&g.view.state, 0, 0.);
        let mut settled = None;
        for second in [3, 600] {
            let g = &mut *app.world_mut().resource_mut::<Game>();
            g.view.state.tick = second * HZ;
            g.view.state.combat.clear();
            g.feedback.update(&g.view.state, 0, second as f32);
            app.update();
            let world = app.world_mut();
            let art = world.resource::<Art>();
            let hull = art.chassis[art.rigs[tank.kind].body].clone();
            let poses: Vec<_> = world
                .query::<(&Mesh3d, &Transform, &bevy::mesh::MeshTag, &Visibility)>()
                .iter(world)
                .filter(|(m, _, tag, v)| m.0 == hull && tag.value != 0 && **v != Visibility::Hidden)
                .map(|(_, t, _, _)| *t)
                .collect();
            assert_eq!(poses.len(), 1);
            assert_eq!(poses[0], *settled.get_or_insert(poses[0]));
        }
        let world = app.world();
        let art = world.resource::<Art>();
        assert_eq!(
            *world.get::<Visibility>(art.haze_entity).unwrap(),
            Visibility::Visible
        );
        let mesh = world.resource::<Assets<Mesh>>().get(&art.haze).unwrap();
        let bevy::mesh::VertexAttributeValues::Float32x4(colors) =
            mesh.attribute(Mesh::ATTRIBUTE_COLOR).unwrap()
        else {
            panic!()
        };
        let bevy::mesh::VertexAttributeValues::Float32x2(uv) =
            mesh.attribute(Mesh::ATTRIBUTE_UV_0).unwrap()
        else {
            panic!()
        };
        let peak = colors
            .iter()
            .zip(uv)
            .filter(|(_, uv)| **uv != marks::WHITE_TEXEL)
            .map(|(c, _)| c[3])
            .fold(0., f32::max);
        assert!((0.035..0.3).contains(&peak));
    }

    #[test]
    fn a_newly_visible_bastion_has_ground_contact_under_all_four_tracks() {
        let (mut app, mut tank) = jet_scene();
        tank.kind = catalog()
            .units
            .iter()
            .position(|u| u.id == "sdf_bastion_mbt")
            .unwrap();
        tank.heading = std::f32::consts::FRAC_PI_2;
        let mut g = app.world_mut().resource_mut::<Game>();
        g.zoom = g.zoom_for_width(220.);
        g.view.state.units = vec![tank.clone()];
        app.update();
        let world = app.world();
        let art = world.resource::<Art>();
        assert_eq!(
            *world.get::<Visibility>(art.haze_entity).unwrap(),
            Visibility::Visible
        );
        let mesh = world.resource::<Assets<Mesh>>().get(&art.haze).unwrap();
        let points = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        let bevy::mesh::VertexAttributeValues::Float32x4(colors) =
            mesh.attribute(Mesh::ATTRIBUTE_COLOR).unwrap()
        else {
            panic!()
        };
        let g = world.resource::<Game>();
        let k = role(&tank).metres() * g.scale();
        for x in [-0.98, 0.98] {
            for z in [-1.19, 1.19] {
                let centre = vec2(-z, x);
                assert!(points.iter().zip(colors).any(|(&p, c)| {
                    c[3] > 0.4 && (Vec3::from(p).xz() / k - centre).length() < 0.6
                }));
            }
        }
        app.world_mut()
            .resource_mut::<Game>()
            .view
            .state
            .units
            .clear();
        app.update();
        let world = app.world();
        assert_eq!(
            *world
                .get::<Visibility>(world.resource::<Art>().haze_entity)
                .unwrap(),
            Visibility::Hidden
        );
    }

    #[test]
    fn contact_fades_before_the_unit_switches_to_a_counter() {
        let mut air = Air {
            detail: 1.,
            ..default()
        };
        let kind = models::Kind::Hunter;
        let ground = Transform::from_scale(Vec3::splat(kind.metres()));
        for px in [9., 5., 2.5] {
            air.pixel = kind.metres() / px;
            assert!(!kind.uses_icon(air.pixel));
            air.contact(kind, ground, 1.);
        }
        assert_eq!(air.contacts.len(), 2);
        assert_eq!(air.contacts[0].2, 1.);
        assert!((0.1..0.9).contains(&air.contacts[1].2));
    }

    #[test]
    fn a_lifting_walker_foot_fades_on_the_ground_plane() {
        let mut air = Air {
            pixel: 0.04,
            detail: 1.,
            ..default()
        };
        let slope = Transform::from_rotation(Quat::from_rotation_x(0.25));
        for lift in [0., 0.175, 0.35] {
            air.walker_foot(slope, slope * Transform::from_xyz(-0.6, lift, 0.84));
        }
        assert_eq!(air.contacts.len(), 2);
        assert!(air.contacts[1].2 < air.contacts[0].2);
        for (_, boot, _) in &air.contacts {
            assert!(
                boot.translation
                    .distance(slope.transform_point(vec3(-0.6, 0., 0.84)))
                    < 1e-5
            );
        }
    }

    #[test]
    fn contrails_follow_visible_jets_and_reset_on_lost_contact() {
        let (mut app, jet) = jet_scene();
        let mut frame = |x: Option<f32>| {
            let mut g = app.world_mut().resource_mut::<Game>();
            g.view.state.tick += 2;
            g.view.state.units = x
                .map(|x| Unit {
                    pos: [x, 0.],
                    ..jet.clone()
                })
                .into_iter()
                .collect();
            app.update();
            let world = app.world();
            let art = world.resource::<Art>();
            *world.get::<Visibility>(art.haze_entity).unwrap()
        };
        assert_eq!(frame(Some(0.)), Visibility::Hidden);
        assert_eq!(frame(Some(10.)), Visibility::Visible);
        assert_eq!(frame(None), Visibility::Hidden);
        assert_eq!(frame(Some(60.)), Visibility::Hidden);
        assert_eq!(frame(Some(70.)), Visibility::Visible);
    }

    #[test]
    fn contrails_form_two_soft_fading_tracks_through_a_turn() {
        use bevy::mesh::VertexAttributeValues;
        let (mut app, mut jet) = jet_scene();
        for i in 0..=36 {
            let mut g = app.world_mut().resource_mut::<Game>();
            g.view.state.tick += 2;
            jet.heading = 0.35 - i as f32 * 0.032;
            jet.pos = [
                -100. - 210. * jet.heading.sin(),
                210. * (jet.heading.cos() - 0.85),
            ];
            g.view.state.units = vec![jet.clone()];
            app.update();
        }
        let world = app.world();
        let art = world.resource::<Art>();
        let mesh = world.resource::<Assets<Mesh>>().get(&art.haze).unwrap();
        let VertexAttributeValues::Float32x4(colors) =
            mesh.attribute(Mesh::ATTRIBUTE_COLOR).unwrap()
        else {
            panic!()
        };
        let VertexAttributeValues::Float32x3(points) =
            mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap()
        else {
            panic!()
        };
        let n = colors.len() / 2;
        assert_eq!(n, (HZ as usize / 2 + 1) * 3);
        for track in colors.chunks_exact(n) {
            assert_eq!(track[1][3], 0.);
            assert!(track[n - 2][3] > 0.5);
            assert!(
                track
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .all(|row| row[0][3] == 0. && row[2][3] == 0.)
            );
        }
        let head = |i| Vec3::from(points[i]);
        let spacing = head(n - 2).distance(head(2 * n - 2)) / world.resource::<Game>().scale();
        assert!((7.3..7.5).contains(&spacing));
    }

    #[test]
    fn missile_contrail_has_a_bright_core_and_fades_after_impact() {
        use isle_rules::{CombatEvent, CombatUnit, Impact, Launch, Outcome};
        let (mut app, _) = jet_scene();
        let mut g = app.world_mut().resource_mut::<Game>();
        let gun = CombatUnit {
            id: 1,
            owner: 0,
            pos: [-280., 0.],
            airborne: false,
            kind: catalog()
                .units
                .iter()
                .position(|u| u.id == "sdf_centurion_mk3")
                .unwrap(),
        };
        let event = CombatEvent {
            id: 5,
            tick: 1,
            source: Some(Launch::new(gun, 2)),
            impact: Some(Impact {
                pos: [280., 0.],
                unit: None,
                outcome: Outcome::Unaffected,
            }),
        };
        g.feedback.playback(&[event], 0., true);
        let duration = g.feedback.active[0].flight.travel();
        let mut brightness = |age: f32| {
            app.world_mut().resource_mut::<Game>().feedback.active[0].age = age;
            app.update();
            let world = app.world();
            let art = world.resource::<Art>();
            if *world.get::<Visibility>(art.haze_entity).unwrap() == Visibility::Hidden {
                return 0.;
            }
            let mesh = world.resource::<Assets<Mesh>>().get(&art.haze).unwrap();
            let bevy::mesh::VertexAttributeValues::Float32x4(colors) =
                mesh.attribute(Mesh::ATTRIBUTE_COLOR).unwrap()
            else {
                panic!()
            };
            colors
                .iter()
                .filter(|c| c[2] > c[0] && c[2] >= 0.95)
                .map(|c| c[3])
                .fold(0., f32::max)
        };
        let flying = brightness(duration * 0.65);
        assert!(flying > 0.5);
        let fading = brightness(duration + feedback::SMOKE_FADE * 0.5);
        assert!(fading > 0. && fading < flying);
        assert_eq!(brightness(duration + feedback::SMOKE_FADE), 0.);
    }

    #[test]
    fn parked_tank_exhaust_freezes_on_pause_and_leaves_with_the_tank() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        g.settings.quality = settings::Quality::High;
        g.zoom = g.zoom_for_width(300.);
        let unit = Unit {
            id: 12,
            hp: 12.,
            kind: catalog()
                .units
                .iter()
                .position(|u| u.id == "sdf_bastion_mbt")
                .unwrap(),
            ..default()
        };
        let mut poses = motion::Poses::default();
        let mut air = Air::default();
        let mut sample = |g: &Game| {
            let dt = poses.begin(g, 0.1);
            let pose = poses.update(g, &unit, Vec2::ZERO, dt);
            air.begin(g, dt);
            air.vehicle(g, &unit, Transform::IDENTITY, pose);
            assert!(air.wakes.is_empty());
            air.clouds.clone()
        };
        for _ in 0..10 {
            sample(&g);
        }
        let before = sample(&g);
        assert!(!before.is_empty());
        assert!(before.iter().all(|(p, ..)| p.x < 0. && p.y > 1.));
        // At least one wisp clears the rear edge of the hull.
        assert!(
            before
                .iter()
                .any(|(p, _, _, a, _)| p.x < -1.87 && *a > 0.04)
        );
        let after = sample(&g);
        assert_ne!(before, after);
        g.paused = true;
        assert_eq!(sample(&g), after);
        air.begin(&g, 0.);
        assert!(air.clouds.is_empty());
    }

    #[test]
    fn offscreen_burns_hide_the_layer_without_uploading_an_empty_mesh() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        g.settings.quality = settings::Quality::High;
        g.zoom = g.zoom_for_width(300.);
        let pos = [-8020., 0.];
        g.focus_point(pos);
        g.feedback.burns.push_back(feedback::Burn {
            kind: catalog()
                .units
                .iter()
                .position(|u| u.id == "sdf_light_howitzer")
                .unwrap(),
            id: 1,
            pos,
            age: 2.,
            ..default()
        });
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<Assets<finish::Surface>>()
            .init_resource::<Assets<Image>>()
            .insert_resource(g)
            .add_systems(Startup, setup)
            .add_systems(Update, animate);
        app.update();
        let layer = |app: &App| {
            let world = app.world();
            let art = world.resource::<Art>();
            let mesh = world.resource::<Assets<Mesh>>().get(&art.haze).unwrap();
            (
                *world.get::<Visibility>(art.haze_entity).unwrap(),
                mesh.count_vertices(),
            )
        };
        let (visible, n) = layer(&app);
        assert_eq!(visible, Visibility::Visible);
        assert!(n > 3);
        app.world_mut()
            .resource_mut::<Game>()
            .focus_point([8020., 0.]);
        app.update();
        assert_eq!(layer(&app), (Visibility::Hidden, n));
        app.world_mut().resource_mut::<Game>().focus_point(pos);
        app.update();
        assert_eq!(layer(&app), (Visibility::Visible, n));
    }

    #[test]
    fn solo_pause_freezes_displayed_vehicle_positions_but_online_menus_do_not() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.perform(Action::Starter);
        g.sim = None;
        g.view.state.phase = Phase::Playing;
        let u = &g.view.state.units[0];
        let id = u.id;
        let old = Vec2::from(u.pos) - Vec2::X;
        g.displayed.insert(id, old);
        g.paused = true;
        let mut clock = Time::<()>::default();
        clock.advance_by(std::time::Duration::from_millis(20));
        let mut app = App::new();
        app.insert_resource(clock)
            .insert_resource(g)
            .init_resource::<UiScale>()
            .add_systems(Update, refresh);
        app.world_mut().spawn(Window::default());
        app.update();
        let mut g = app.world_mut().resource_mut::<Game>();
        assert_eq!(g.displayed[&id], old);
        g.paused = false;
        g.confirm = true;
        app.update();
        let mut g = app.world_mut().resource_mut::<Game>();
        assert_eq!(g.displayed[&id], old);
        g.room = Room::Guest;
        app.update();
        assert!(app.world().resource::<Game>().displayed[&id].x > old.x);
    }

    #[test]
    fn a_travelling_column_throws_a_visible_wake_behind_the_rear_axle_in_either_direction() {
        use bevy::mesh::VertexAttributeValues;
        for speed in [-1., 1.] {
            let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
            let mut ink = Marks::begin(&mut mesh);
            dust(&mut ink, Transform::IDENTITY, speed, 0., 2., 1., 2);
            ink.finish(&mut mesh);
            let Some(VertexAttributeValues::Float32x3(points)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!()
            };
            let Some(VertexAttributeValues::Float32x4(colors)) =
                mesh.attribute(Mesh::ATTRIBUTE_COLOR)
            else {
                panic!()
            };
            assert!(
                points
                    .iter()
                    .zip(colors)
                    .any(|(p, c)| p[0] * speed < -5. && c[3] > 0.09)
            );
        }
    }

    #[test]
    fn grass_follows_both_tracks_until_recovery_or_loss_of_sight() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        g.settings.quality = settings::Quality::Medium;
        g.zoom = g.zoom_for_width(220.);
        let u = Unit {
            id: 7,
            hp: 12.,
            kind: catalog()
                .units
                .iter()
                .position(|u| u.id == "sdf_bastion_mbt")
                .unwrap(),
            ..default()
        };
        let mut air = Air::default();
        let mut sample = |g: &Game, x: f32, visible: bool| {
            air.begin(g, 0.016);
            if visible {
                let t = Transform::from_xyz(x * g.scale(), 0., 4. * g.scale())
                    .with_scale(Vec3::splat(role(&u).metres() * g.scale()));
                air.contact(role(&u), t, 1.);
                air.tyres(g, &u, t, 0.);
            }
            let mut tracks = terrain::trampling::Tracks::default();
            air.trample(g, &mut tracks);
            tracks
        };
        // Both sides are in the same 8 m cell. A full history of dense
        // ribbon samples must still fit the shader's overlap budget.
        for i in 0..60 {
            g.view.state.tick += 2;
            sample(&g, i as f32, true);
        }
        let mut tracks = sample(&g, 60., true);
        let probe = vec2(41., 0.43);
        let fresh = tracks.pressure_at(probe);
        assert!(fresh > 0.5);
        assert_eq!(tracks.pressure_at(vec2(41., 7.57)), fresh);
        assert_eq!(tracks.pressure_at(vec2(41., 4.)), 0.);
        assert_eq!(tracks.pressure_at(vec2(63., 7.57)), 1.);
        g.paused = true;
        assert_eq!(sample(&g, 60., true).pressure_at(probe), fresh);
        g.paused = false;
        g.view.state.tick += HZ;
        let fading = sample(&g, 60., true).pressure_at(probe);
        assert!(fading > 0. && fading < fresh);
        assert_eq!(sample(&g, 60., false).pressure_at(probe), 0.);
        assert_eq!(sample(&g, 60., true).pressure_at(probe), 0.);
        g.zoom = g.zoom_for_width(1500.);
        assert_eq!(sample(&g, 60., true).pressure_at(vec2(63., 7.57)), 0.);
    }

    #[test]
    fn wheels_press_grass_but_skimmers_and_aircraft_leave_it_standing() {
        use models::Kind::*;
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        g.zoom = g.zoom_for_width(180.);
        let mut air = Air::default();
        let mut contact = |kind| {
            air.begin(&g, 0.);
            let t = Transform::from_scale(Vec3::splat(2.1 * g.scale()))
                .with_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2));
            air.contact(kind, t, 1.);
            let mut tracks = terrain::trampling::Tracks::default();
            air.trample(&g, &mut tracks);
            tracks.pressure_at(vec2(0.94, 1.91) * 2.1)
        };
        assert_eq!(contact(SupplyTruck), 1.);
        for kind in [Scout, Lift, Jet, Walker, Squad] {
            assert_eq!(contact(kind), 0.);
        }
    }

    #[test]
    fn tyre_marks_follow_only_continuously_visible_chassis_and_expire_at_rest() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        g.settings.quality = settings::Quality::High;
        g.zoom = g.zoom_for_width(300.);
        let u = Unit {
            id: 12,
            hp: 12.,
            kind: catalog()
                .units
                .iter()
                .position(|u| u.id == "sdf_bastion_mbt")
                .unwrap(),
            ..default()
        };
        let mut air = Air::default();
        let mut step = |g: &mut Game, x: f32, visible: bool| {
            g.view.state.tick += 4;
            air.begin(g, 0.06);
            if visible {
                let t = Transform::from_xyz(x * g.scale(), 0., 0.)
                    .with_scale(Vec3::splat(3. * g.scale()));
                air.tyres(g, &u, t, 0.);
            }
            air.ruts.current.get(&u.id).map_or(0, VecDeque::len)
        };
        for i in 0..35 {
            assert!(step(&mut g, i as f32, true) > 0);
        }
        assert!(step(&mut g, 35., true) >= 16);
        assert_eq!(step(&mut g, 36., false), 0);
        assert_eq!(step(&mut g, 37., true), 1);
        assert!(step(&mut g, 39., true) > 1);
        assert_eq!(step(&mut g, 400., true), 1);
        assert!(step(&mut g, 402., true) > 1);
        g.view.state.tick += HZ * 4;
        assert_eq!(step(&mut g, 402., true), 1);
    }

    #[test]
    fn low_keeps_confirmed_wrecks_and_a_bounded_impact_without_ambient_exhaust() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        g.zoom = g.zoom_for_width(300.);
        g.settings.quality = settings::Quality::Low;
        let mut air = Air::default();
        air.begin(&g, 0.);
        assert!(wreck_detail(&g) > 0.);
        let hull = Transform::from_scale(Vec3::splat(3. * g.scale()));
        air.contact(models::Kind::Hunter, hull, 1.);
        air.soldier(hull);
        assert_eq!(air.contacts.len(), 1);
        assert_eq!(air.contacts[0].0, models::Kind::Hunter);
        for _ in 0..MAX_WAKES {
            air.contact(models::Kind::Hunter, hull, 1.);
        }
        assert_eq!(air.contacts.len(), MAX_WAKES);
        air.exhaust(Vec3::ZERO, 1., 1.);
        assert!(air.clouds.is_empty());
        for _ in 0..64 {
            air.billow(Vec3::ZERO, 1., Vec3::ONE, 1., Some(0.));
        }
        assert_eq!(air.clouds.len(), 32);
        g.view.connected = false;
        air.begin(&g, 0.);
        air.billow(Vec3::ZERO, 1., Vec3::ONE, 1., Some(0.));
        assert!(air.clouds.is_empty());
    }

    #[test]
    fn no_dust_on_the_overview_or_from_inactive_units() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        g.zoom = g.zoom_for_width(300.);
        g.settings.quality = settings::Quality::High;
        assert!(detail(&g) > 0.9);
        g.zoom = 1.;
        assert_eq!(detail(&g), 0.);
        g.zoom = g.zoom_for_width(300.);
        g.history.cursor = Some(0);
        assert_eq!(detail(&g), 0.);
        g.history.cursor = None;
        g.view.connected = false;
        assert_eq!(detail(&g), 0.);
        g.view.connected = true;
        g.settings.quality = settings::Quality::Low;
        assert_eq!(detail(&g), 0.);
    }

    #[test]
    fn a_visible_barrel_casts_light_under_its_tip_even_with_no_target_report() {
        use isle_rules::{CombatEvent, CombatUnit, Launch};
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        g.settings.quality = settings::Quality::High;
        g.settings.reduced_flashes = false;
        g.zoom = g.zoom_for_width(480.);
        g.focus_point([0., 0.]);
        let unit = CombatUnit {
            id: 1,
            owner: 0,
            pos: [0., 0.],
            airborne: false,
            kind: catalog()
                .units
                .iter()
                .position(|u| u.id == "sdf_bastion_mbt")
                .unwrap(),
        };
        g.feedback.active.push(feedback::Effect {
            flight: Default::default(),
            event: CombatEvent {
                id: 1,
                tick: 1,
                source: Some(Launch::new(unit, 0)),
                impact: None,
            },
            age: 0.,
        });
        let mut air = Air::default();
        air.begin(&g, 0.);
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
        let mut painter = Painter::begin(&g, &mut mesh);
        let tip = vec3(8., 4., 1.) * g.scale();
        painter
            .muzzles
            .insert((unit.id, 0), (tip + OVERLAY * 1.02).into());
        painter.combat(&mut air);
        assert_eq!(air.flashes.len(), 1);
        assert!(air.flashes[0].0.xz().distance(tip.xz()) < 0.00001);
    }

    #[test]
    fn reflected_light_is_bounded_and_does_not_survive_a_frame_or_reduced_flashes() {
        let mut g = Game::default();
        g.launch(Room::Practice);
        g.view.state.phase = Phase::Playing;
        g.settings.quality = settings::Quality::High;
        g.zoom = g.zoom_for_width(1500.);
        let mut air = Air::default();
        for reduced in [false, true] {
            g.settings.reduced_flashes = reduced;
            air.begin(&g, 0.016);
            assert!(air.flashes.is_empty());
            for _ in 0..100 {
                air.flash(Vec3::ZERO, 10., Vec3::ONE, 0.5);
            }
            assert_eq!(air.flashes.len(), if reduced { 0 } else { MAX_FLASHES });
        }
    }

    #[test]
    fn hot_wrecks_smoulder_after_the_flames_go_out() {
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
        let mut stages = |age| {
            let mut ink = Marks::begin(&mut mesh);
            BurnSite {
                floor: Transform::IDENTITY,
                rail_vent: None,
                reduced: false,
            }
            .aftermath(&mut ink, age, 1., 1.);
            ink.finish(&mut mesh);
            let bevy::mesh::VertexAttributeValues::Float32x4(cols) =
                mesh.attribute(Mesh::ATTRIBUTE_COLOR).unwrap()
            else {
                panic!()
            };
            let hot = cols.iter().any(|c| c[0] > 0.75 && c[3] > 0.04);
            let plume = mesh
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
                .unwrap()
                .iter()
                .zip(cols)
                .any(|(p, c)| p[1] > 9. && c[3] > 0.035);
            (hot, plume)
        };
        assert_eq!(stages(2.), (true, true));
        assert_eq!(stages(10.), (true, true));
        assert_eq!(stages(17.), (false, true));
        assert_eq!(stages(22.), (false, false));
    }

    #[test]
    fn a_burn_keeps_grounded_fragments_after_the_smoke_clears() {
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
        let mut ink = Marks::begin(&mut mesh);
        BurnSite {
            floor: Transform::IDENTITY,
            rail_vent: None,
            reduced: false,
        }
        .aftermath(&mut ink, 22., 1., 1.);
        ink.finish(&mut mesh);
        let vertices = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        assert!(vertices.iter().all(|p| (0.0..=3.).contains(&p[1])));
        assert!(vertices.iter().any(|p| p[1] >= 1.));
    }

    #[test]
    fn broken_plates_fly_out_before_settling_around_the_wreck() {
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
        let mut highest = |age| {
            let mut ink = Marks::begin(&mut mesh);
            wreck(&mut ink, Transform::IDENTITY, 1., 1., age);
            ink.finish(&mut mesh);
            mesh.attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
                .unwrap()
                .iter()
                .map(|p| p[1])
                .fold(0., f32::max)
        };
        assert!(highest(0.45) > 3.);
        assert!(highest(1.7) < 2.);
    }

    #[test]
    fn wreck_has_broken_skirts_on_both_sides_of_the_hull() {
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
        let mut ink = Marks::begin(&mut mesh);
        wreck(&mut ink, Transform::IDENTITY, 0., 1., 2.);
        ink.finish(&mut mesh);
        let positions = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        for side in [-1., 1.] {
            assert!(positions.iter().any(|p| p[2] * side > 1.5 && p[1] > 0.75));
        }
        assert!(positions.iter().all(|p| p[1] <= 3. && p[1] >= 0.));
    }

    #[test]
    fn smoke_grows_then_disperses_before_the_mark_fades() {
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
        let mut count = |age| {
            let mut ink = Marks::begin(&mut mesh);
            BurnSite {
                floor: Transform::IDENTITY,
                rail_vent: None,
                reduced: false,
            }
            .aftermath(&mut ink, age, 1., 1.);
            ink.finish(&mut mesh);
            let bevy::mesh::VertexAttributeValues::Float32x4(cols) =
                mesh.attribute(Mesh::ATTRIBUTE_COLOR).unwrap()
            else {
                panic!()
            };
            assert!(cols.iter().all(|c| (0.0..=1.).contains(&c[3])));
            cols.len()
        };
        let smoke = count(3.);
        let stain = count(22.);
        assert!(smoke > stain && stain > 0);
        assert_eq!(count(46.), 0);
    }
}

#[test]
fn impact_smoke_disperses_into_translucent_clouds_below_the_label() {
    let mut air = Air {
        detail: 1.,
        ..default()
    };
    let mut last = f32::INFINITY;
    for age in [0.12, 0.45, 0.84, 1.] {
        air.clouds.clear();
        air.impact_smoke(Vec3::ZERO, Quat::IDENTITY, 1., age, 0.351);
        let mut sum = 0.;
        for &(p, radius, _, opacity, _) in &air.clouds {
            assert!(p.dot(UP) < 1.38 && (0.1..0.9).contains(&radius));
            assert!(opacity < 0.73);
            sum += opacity;
        }
        assert!(sum < last && (age == 1.) == (sum == 0.));
        last = sum;
    }
}

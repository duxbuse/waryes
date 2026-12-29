//! Shared low-poly meshes. A small render pool retains the high-water mark
//! across snapshots. Game IDs never double as indices into render storage.
mod atmosphere;
mod buildings;
mod crater;
mod daylight;
mod earthworks;
mod effects;
pub(crate) mod finish;
mod freight;
mod infantry;
mod stations;
pub(crate) use effects::Craters;
mod marks;
mod models;
mod motion;
mod muster;
pub(crate) use muster::{YardDrive, YardLayout};
mod occlusion;
pub(super) mod outline;
pub(crate) mod particles;
mod preview;
mod relay;
mod smoke;
mod squads;
mod wrecks;
use super::*;
use bevy::render::view::Tonemapping;
use bevy::{
    asset::RenderAssetUsages,
    camera::{ScalingMode, visibility::NoFrustumCulling},
    light::{
        CascadeShadowConfig, CascadeShadowConfigBuilder, DirectionalLightShadowMap, NotShadowCaster,
    },
    post_process::bloom::Bloom,
    render::render_resource::PrimitiveTopology,
};
use marks::*;
pub(crate) use models::deployed;
pub(super) use motion::Drive;

#[derive(Resource)]
pub(super) struct Art {
    chassis: Vec<Handle<Mesh>>,
    rigs: Vec<Rig>,
    supply_variants: HashMap<usize, usize>,
    stations: Vec<Vec<stations::Station>>,
    infantry: infantry::Infantry,
    walkers: HashMap<usize, models::Walker>,
    tracks: models::Tracks,
    wheels: models::Wheels,
    impeller: usize,
    riflemen: [Rig; 2],
    jumpers: [Rig; 2],
    previews: preview::Gallery,
    camps: muster::Camp,
    running: muster::Running,
    freight: [[usize; 3]; 2],
    relay: [usize; 3],
    earthworks: [earthworks::Rig; 2],
    paint: Handle<finish::Surface>,
    markings: Handle<Mesh>,
    haze: Handle<Mesh>,
    haze_entity: Entity,
    overlay: Entity,
}
const STEPS: usize = 32;
const CROUCH_STEPS: usize = 5;

#[derive(Clone)]
struct Rig {
    body: usize,
    mount: Option<usize>,
    barrel: Option<usize>,
    strides: Option<usize>,
    crouches: Option<usize>,
}

impl Rig {
    fn infantry(
        team: usize,
        leader: bool,
        jump: bool,
        store: &mut impl FnMut(Mesh) -> usize,
    ) -> Self {
        let body = store(infantry::body(team, leader, jump, None, 0.));
        for i in 0..STEPS {
            let phase = std::f32::consts::TAU * i as f32 / STEPS as f32;
            store(infantry::body(team, leader, jump, Some(phase), 0.));
        }
        for i in 1..=CROUCH_STEPS {
            store(infantry::body(
                team,
                leader,
                jump,
                None,
                i as f32 / CROUCH_STEPS as f32,
            ));
        }
        Self {
            body,
            mount: None,
            barrel: None,
            strides: Some(body + 1),
            crouches: Some(body + 1 + STEPS),
        }
    }
}

pub(super) fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut finishes: ResMut<Assets<finish::Surface>>,
    mut images: ResMut<Assets<Image>>,
) {
    let sky = daylight::MENU;
    commands.spawn((
        Camera3d::default(),
        Projection::Orthographic(OrthographicProjection {
            scaling_mode: ScalingMode::FixedHorizontal {
                viewport_width: 100.,
            },
            ..OrthographicProjection::default_3d()
        }),
        Transform::from_xyz(0., 80., 60.).looking_at(Vec3::ZERO, Vec3::Y),
        Bloom {
            intensity: 0.17,
            ..Bloom::OLD_SCHOOL
        },
        DistanceFog {
            color: sky.haze,
            directional_light_color: Color::NONE,
            falloff: FogFalloff::Linear {
                start: 95.,
                end: 165.,
            },
            ..default()
        },
    ));
    commands.insert_resource(GlobalAmbientLight {
        color: sky.ambient,
        brightness: sky.brightness,
        ..default()
    });
    commands.spawn((
        DirectionalLight {
            color: sky.sun,
            illuminance: sky.illuminance,
            shadow_maps_enabled: true,
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: 1,
            maximum_distance: 195.,
            ..default()
        }
        .build(),
        sky.pose(),
    ));
    let mut chassis = vec![];
    let mut rigs = Vec::new();
    let mut store = |part| {
        chassis.push(meshes.add(part));
        chassis.len() - 1
    };
    let shade = |mut mesh| {
        occlusion::shade(&mut mesh);
        mesh
    };
    let mut stations = Vec::new();
    let mut walkers = HashMap::new();
    let mut supply_variants = HashMap::new();
    // Keep the normal team/catalogue indices, then append only the shared
    // equipment that needs another set of body meshes and moving parts.
    let leaders: [_; 2] = std::array::from_fn(|team| {
        (
            Rig::infantry(team, true, false, &mut store),
            Rig::infantry(team, true, true, &mut store),
        )
    });
    for (team, alternate) in [(0, false), (1, false), (0, true), (1, true)] {
        let (soldier, jumper) = &leaders[team];
        for (index, data) in catalog().units.iter().enumerate() {
            if alternate {
                if !data.id.starts_with("support_") {
                    continue;
                }
                supply_variants.insert(team * catalog().units.len() + index, rigs.len());
            }
            let kind = models::classify(data);
            if kind.squad() || data.category == "RAIL" {
                rigs.push(if kind == models::Kind::JumpSquad {
                    jumper.clone()
                } else {
                    soldier.clone()
                });
                stations.push(Vec::new());
                continue;
            }
            if kind == models::Kind::Walker {
                walkers.insert(rigs.len(), models::Walker::fitted(team, data, &mut store));
            }
            let outfit = models::field_outfit(team, data, alternate);
            stations.push(stations::build(outfit.details, &mut store));
            let parts = outfit.parts;
            rigs.push(Rig {
                body: store(shade(parts.body)),
                mount: parts.mount.map(shade).map(&mut store),
                barrel: parts.barrel.map(shade).map(&mut store),
                strides: None,
                crouches: None,
            });
        }
    }
    let infantry = infantry::Infantry::new(&mut store);
    let tracks = models::Tracks::new(&mut store);
    let impeller = store(models::impeller());
    let wheels = models::Wheels::new(&mut store);
    let riflemen = std::array::from_fn(|team| Rig::infantry(team, false, false, &mut store));
    let jumpers = std::array::from_fn(|team| Rig::infantry(team, false, true, &mut store));
    let (previews, volume) = preview::Gallery::new(&mut store);
    let camps = muster::camps(&mut store);
    let running = muster::Running::new(&mut store);
    let freight =
        std::array::from_fn(|team| models::rolling_stock(team).map(shade).map(&mut store));
    let relay = models::relay().map(shade).map(&mut store);
    let earthworks = [false, true].map(|heavy| earthworks::Rig::new(heavy, &mut store));
    // The game can start in a menu. Keep a valid unlit vertex layout even
    // before the first active field frame fills this buffer.
    let mut overlay_mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
    let mut initial = Marks::begin(&mut overlay_mesh);
    initial.tri(Vec3::ZERO, Vec3::X, Vec3::Z, INK);
    initial.finish(&mut overlay_mesh);
    let mut haze_mesh = overlay_mesh.clone();
    haze_mesh.insert_attribute(
        Mesh::ATTRIBUTE_UV_0,
        vec![WHITE_TEXEL; haze_mesh.count_vertices()],
    );
    let haze = meshes.add(haze_mesh);
    let haze_entity = commands
        .spawn((
            Mesh3d(haze.clone()),
            MeshMaterial3d(mats.add(StandardMaterial {
                unlit: true,
                cull_mode: None,
                fog_enabled: false,
                base_color_texture: Some(images.add(haze_texture())),
                alpha_mode: AlphaMode::Blend,
                ..default()
            })),
            NoFrustumCulling,
            NotShadowCaster,
            Visibility::Hidden,
        ))
        .id();
    let markings = meshes.add(overlay_mesh);
    let overlay = commands
        .spawn((
            Mesh3d(markings.clone()),
            MeshMaterial3d(mats.add(StandardMaterial {
                unlit: true,
                cull_mode: None,
                fog_enabled: false,
                ..default()
            })),
            NoFrustumCulling,
            NotShadowCaster,
            Visibility::Hidden,
        ))
        .id();
    let highlights = outline::Rigs::spawn(&mut commands);
    commands.insert_resource(highlights);
    commands.insert_resource(Art {
        chassis,
        rigs,
        supply_variants,
        stations,
        infantry,
        walkers,
        tracks,
        wheels,
        impeller,
        riflemen,
        jumpers,
        previews,
        camps,
        running,
        freight,
        relay,
        earthworks,
        paint: finishes.add(finish::paint(&mut images, volume)),
        markings,
        haze,
        haze_entity,
        overlay,
    });
}

// Models inherit motion only from an uninterrupted, visible sighting.
// Discard both vehicle and squad histories on seeks, round changes or fog.
#[derive(Default)]
pub(crate) struct Sightings<T> {
    current: HashMap<u32, T>,
    previous: HashMap<u32, T>,
    key: Option<(u32, u32)>,
}

impl<T> Sightings<T> {
    fn begin(&mut self, g: &Game, seconds: f32) -> f32 {
        let state = g.state();
        std::mem::swap(&mut self.previous, &mut self.current);
        self.current.clear();
        let live = g.field_open()
            && g.view.connected
            && g.history.cursor.is_none()
            && state.phase == Phase::Playing;
        if !live
            || self
                .key
                .is_none_or(|(round, tick)| round != state.round || tick > state.tick)
        {
            self.previous.clear();
        }
        self.key = live.then_some((state.round, state.tick));
        if !live || g.solo_paused() {
            0.
        } else {
            seconds.min(0.1)
        }
    }
}

#[derive(Default)]
pub(super) struct Pool {
    slots: Vec<(Entity, usize, u32)>,
    visible: usize,
    field: bool,
    studio: bool,
    quality: Option<settings::Quality>,
    daylight: daylight::Cycle,
    poses: motion::Poses,
    air: atmosphere::Air,
}

impl Pool {
    fn place(
        &mut self,
        commands: &mut Commands,
        art: &Art,
        count: usize,
        kind: usize,
        t: Transform,
    ) {
        self.place_tagged(commands, art, count, kind, t, 0);
    }

    // Slots are shared by the studio, live units and wrecks. Reset the tag
    // even when a surviving unit reuses the same mesh as a previous loss.
    fn place_tagged(
        &mut self,
        commands: &mut Commands,
        art: &Art,
        count: usize,
        kind: usize,
        t: Transform,
        tag: u32,
    ) {
        use bevy::mesh::MeshTag;
        if count == self.slots.len() {
            let id = commands
                .spawn((
                    Mesh3d(art.chassis[kind].clone()),
                    MeshMaterial3d(art.paint.clone()),
                    MeshTag::new(tag),
                    t,
                ))
                .id();
            self.slots.push((id, kind, tag));
            if tag > muster::TAG {
                commands.entity(id).insert(NotShadowCaster);
            }
        } else {
            let (id, old, previous) = self.slots[count];
            let mut entity = commands.entity(id);
            if tag != previous {
                entity.insert(MeshTag::new(tag));
                self.slots[count].2 = tag;
                // The turntable is lit separately. Its floating floor
                // and model must never cast into the adjacent yard.
                if tag > muster::TAG && previous <= muster::TAG {
                    entity.insert(NotShadowCaster);
                } else if tag <= muster::TAG && previous > muster::TAG {
                    entity.remove::<NotShadowCaster>();
                }
            }
            if kind != old {
                entity.insert(Mesh3d(art.chassis[kind].clone()));
                self.slots[count].1 = kind;
            }
            if count >= self.visible {
                entity.insert(Visibility::Visible);
            }
            entity.insert(t);
        }
    }
}

fn pickup_axle(g: &Game, u: &Unit) -> Option<(Vec2, f32)> {
    let &Command::Pickup(id) = u.orders.first()? else {
        return None;
    };
    if u.airborne() {
        return None;
    }
    let gun = g
        .unit(id)
        .filter(|v| v.present() && catalog().units[v.kind].towed())?;
    let axle = g.displayed.get(&gun.id).copied().unwrap_or(gun.pos.into());
    Some((axle, Unit::TOW_SPACING))
}

// Point the coupling marker at the gun without changing the truck's heading.
fn drawbar_direction(g: &Game, u: &Unit, p: Vec2) -> Option<Vec2> {
    let (axle, clearance) = pickup_axle(g, u)?;
    let delta = axle - p;
    if delta.length_squared() >= (2. * clearance).powi(2) {
        return None;
    }
    delta.try_normalize()
}

// Pickup uses the same meeting radius for passengers and a towed gun.
// Leave room for the drawbar while the crew packs the gun. Rendering,
// counters and mouse picks share this visual position. Orders, range
// calculations and simulation interpolation keep the real truck position.
pub(super) fn miniature_position(g: &Game, u: &Unit) -> Vec2 {
    let p = g.displayed.get(&u.id).copied().unwrap_or(u.pos.into());
    let mpp = g.metres_per_pixel();
    if mpp >= 1. {
        return p;
    }
    let Some((axle, clearance)) = pickup_axle(g, u) else {
        return p;
    };
    let delta = p - axle;
    if delta.length_squared() >= clearance * clearance {
        return p;
    }
    let along = delta.normalize_or(Vec2::from_angle(u.heading));
    let close = ((1. - mpp) * 2.).clamp(0., 1.);
    p.lerp(axle + along * clearance, close)
}

// Keep miniature centres at their exact pick positions, even when a lane
// change or a passing column leaves less than a hull's width between them.
// Only visible ground vehicles can affect one another. Exclude the towed
// pair, infantry formations and the Behemoth's dedicated picking model.
fn convoy_scale(u: &Unit, pos: Vec2, visible: &[(&Unit, Vec2, bool)], scale: f32) -> f32 {
    let hull = |v: &Unit| {
        let kind = role(v);
        v.building.is_none()
            && !v.airborne()
            && !v.hitched()
            && !v.train()
            && !kind.squad()
            && !matches!(kind, models::Kind::Behemoth | models::Kind::Base)
    };
    if !hull(u) {
        return 1.;
    }
    let size = role(u).metres();
    let mut fit = 1_f32;
    for &(other, q, _) in visible {
        let delta = q - pos;
        if u.id == other.id || delta.length_squared() > (scale * 16.).powi(2) || !hull(other) {
            continue;
        }
        // A projected selection arc is wider than the corresponding hull.
        // Reserve space for it on either side of a selected vehicle.
        let radius = (size + role(other).metres()) * 2.35 * scale;
        fit = fit.min(delta.length() / radius);
    }
    fit.max(0.5)
}

fn role(u: &Unit) -> models::Kind {
    models::classify(&catalog().units[u.kind])
}

/// Allow normal snapshot gaps even at high game speeds, but do not animate
/// almost a second of missed travel as a short burst of acceleration.
pub(super) fn position_jump(u: &Unit, delta: Vec2) -> bool {
    let data = &catalog().units[u.kind];
    delta.length_squared()
        > (data.road_mps().max(data.field_mps()) * 0.9)
            .max(32.)
            .powi(2)
}

/// At street level the wearing surface is above the terrain under it.
/// The navigation road band includes verges, so measure the actual lane.
fn vehicle_lift(g: &Game, p: Vec2) -> f32 {
    let map = g.map();
    if map.cleared(p.into()) {
        return 0.;
    }
    let radius = terrain::PAVEMENT_METRES * 0.5;
    let at_gate = map
        .entries
        .iter()
        .flatten()
        .any(|&[x, z]| (p.x - x) * x.signum() >= 0. && (p.y - z).abs() <= radius);
    if at_gate || terrain::near_lane(map, p, false, 0.) {
        return 0.4;
    }
    if terrain::near_lane(map, p, true, 0.) {
        return 0.37;
    }
    if map.buildings.iter().any(|site| {
        (p - Vec2::from(site.pos))
            .abs()
            .cmple(Vec2::from(site.size) * 0.5)
            .all()
    }) {
        return 0.45;
    }
    0.
}

fn elevation(g: &Game, u: &Unit, p: Vec2) -> f32 {
    if u.close.flight_ticks > 0 {
        u.close.height()
    } else if u.airborne() || g.metres_per_pixel() > 3. {
        role(u).altitude() * (1. - u.landing_ticks as f32 / isle_rules::LANDING_TICKS as f32)
    } else {
        vehicle_lift(g, p)
    }
}

/// Picking and HUD tags follow the same vertical lift as the airframe.
pub(super) fn unit_anchor(g: &Game, u: &Unit, p: Point) -> Vec2 {
    g.project(p) - Vec2::Y * (0.6 * elevation(g, u, p.into()) / g.metres_per_pixel())
}

/// Close up, the Behemoth spans hundreds of pixels. Project its deck and
/// turret separately so the extra pick area rotates with the model.
pub(super) fn over_behemoth(g: &Game, u: &Unit, offset: Vec2) -> bool {
    let kind = role(u);
    if kind != models::Kind::Behemoth || kind.uses_icon(g.metres_per_pixel()) {
        return false;
    }
    let screen = offset * (g.metres_per_pixel() / kind.metres());
    let inverse = Vec2::from_angle(-u.heading - g.yaw);
    let over_hull = |height: f32| {
        let deck = (screen + Vec2::Y * (0.6 * height)) / vec2(1., 0.8);
        inverse.rotate(deck).abs().cmple(vec2(1.88, 1.62)).all()
    };
    over_hull(0.) || over_hull(1.25) || (screen + Vec2::Y * 1.24).length() < 1.05
}

/// The HUD replaces distant hulls at the same threshold as the model pool.
/// Garrisoned units retain the building's diamond at every zoom.
pub(super) fn uses_counter(g: &Game, u: &Unit) -> bool {
    u.building.is_none() && role(u).uses_icon(g.metres_per_pixel())
}

pub(super) fn label_gap(g: &Game, u: &Unit) -> f32 {
    let kind = role(u);
    let reach = if kind.altitude() > 0. { 3.75 } else { 2.8 };
    (reach * kind.metres() / g.metres_per_pixel() + 3.).max(12.)
}

// Advance overlays along the eye ray, keeping the projected pixel fixed
// even at street level. A fixed vertical lift would displace them uphill.
pub(super) const OVERLAY: Vec3 = vec3(0., 0.8, 0.6);

fn ground_tilt(g: &Game, p: Vec2, k: f32) -> Quat {
    let slope = |v| (terrain::surface(g, p - v * k) - terrain::surface(g, p + v * k)) / (2. * k);
    let up = vec3(slope(Vec2::X), 1., slope(Vec2::Y)).normalize();
    Quat::from_rotation_arc(Vec3::Y, up)
}

// Protect adjacent vehicles from the selected unit's overlay at street
// scale. Use the filtered view and the same position as the miniature.
struct Hull {
    id: u32,
    team: usize,
    centre: Vec3,
    radius: f32,
}

fn clearance(hulls: &[Hull], eye: Vec3, id: u32, team: usize, point: Vec3) -> f32 {
    hulls
        .iter()
        .filter(|h| h.id != id && h.team == team)
        .map(|h| (point - h.centre).cross(eye).length() - h.radius)
        .fold(f32::INFINITY, f32::min)
}

// Most effects need only the point. Multi-cell launchers also supply the
// direction of the animated tube when a shot has no visible target.
#[derive(Clone, Copy)]
struct Muzzle {
    tip: Vec3,
    forward: Vec2,
}

impl From<Vec3> for Muzzle {
    fn from(tip: Vec3) -> Self {
        Self {
            tip,
            forward: Vec2::ZERO,
        }
    }
}

struct Painter<'a> {
    hulls: Vec<Hull>,
    g: &'a Game,
    eye: Vec3,
    rotation: Quat,
    ink: Marks,
    pixel: f32,
    metres_per_pixel: f32,
    visible: Rect,
    muzzles: HashMap<(u32, usize), Muzzle>,
}
impl<'a> Painter<'a> {
    fn begin(g: &'a Game, mesh: &mut Mesh) -> Self {
        let pixel = g.span() / g.size.x;
        let rotation = Quat::from_rotation_y(g.yaw);
        let eye = rotation * OVERLAY;
        let mut ink = Marks::begin(mesh);
        ink.eye = eye;
        let visible = g.visible_world().inflate(24. * pixel);
        let mut hulls = Vec::new();
        if g.metres_per_pixel() < 1. {
            for u in g
                .state()
                .units
                .iter()
                .filter(|u| u.present() && !u.airborne() && u.building.is_none() && !u.train())
            {
                let p = miniature_position(g, u) * g.scale();
                if !visible.contains(p) || role(u).squad() {
                    continue;
                }
                let size = role(u).metres() * g.scale();
                hulls.push(Hull {
                    id: u.id,
                    team: u.team,
                    centre: vec3(p.x, terrain::surface(g, p) + size, p.y),
                    radius: size * 1.8,
                });
            }
        }
        Self {
            hulls,
            g,
            eye,
            rotation,
            ink,
            pixel,
            metres_per_pixel: pixel / g.scale(),
            muzzles: HashMap::new(),
            visible,
        }
    }

    fn ground(&self, p: Vec2) -> Vec3 {
        vec3(p.x, terrain::surface(self.g, p), p.y)
    }

    fn symbol(&self, p: Vec2, size: f32) -> Base {
        Base::flat(self.ground(p) + self.eye, size)
    }

    fn ground_rotation(&self, p: Vec2, k: f32, heading: f32) -> Quat {
        ground_tilt(self.g, p, k) * Quat::from_rotation_y(-heading)
    }

    fn order_pulse(&mut self) {
        use order_feedback::Response;
        let Some(mark) = self.g.order_feedback.pulse else {
            return;
        };
        let pos = Vec2::from(mark.pos) * self.g.scale();
        if !self.g.can_order() || !self.visible.contains(pos) {
            return;
        }
        let fade = 1. - mark.progress;
        let radius = 10. + 13. * fade * fade;
        let mut ring = self.symbol(pos, self.pixel);
        ring.p += self.eye * 0.045;
        let color = match mark.response {
            Response::Accepted => GOLD,
            Response::Queued => vec3(0.26, 1.24, 0.68),
            Response::Rejected => vec3(1.5, 0.15, 0.08),
            Response::Unconfirmed => BONE,
        };
        let color = if self.g.settings.reduced_flashes {
            color.min(Vec3::ONE)
        } else {
            color
        };
        if mark.response == Response::Rejected {
            for sign in [-1., 1.] {
                self.ink.line(
                    ring.at(-5., -5. * sign),
                    ring.at(5., 5. * sign),
                    self.pixel * 2.5 * fade.sqrt(),
                    color,
                );
            }
        }
        for n in 0..4 {
            let a = n as f32 * 0.25;
            ring.arc(
                &mut self.ink,
                radius,
                2.6 * fade.sqrt(),
                a - 0.075 * fade..a + 0.075 * fade,
                color,
            );
        }
        if mark.response == Response::Queued {
            ring.arc(&mut self.ink, radius + 4., 1.5 * fade, 0.0..1., color);
        }
    }

    // These are intentions, not a route through the terrain. Only the first
    // selected unit needs a connecting trail when a whole column is selected.
    fn queued_leg(&mut self, from: Vec2, to: Vec2, color: Vec3) {
        let Some((lo, hi)) = clip(self.visible, from, to) else {
            return;
        };
        let length = from.distance(to);
        if length < 16. * self.pixel {
            return;
        }
        let count = (length / (18. * self.pixel)).ceil();
        let forward = (to - from) / length;
        let along = |v: Vec2| vec3(v.x, 0., v.y) * self.pixel;
        for i in (lo * count).floor() as usize..(hi * count).ceil() as usize {
            let t = (i as f32 + 0.5) / count;
            let center = self.ground(from.lerp(to, t)) + self.eye;
            if i % 4 == 3 {
                Base {
                    p: center,
                    x: along(forward),
                    z: along(forward.perp()),
                }
                .chevron(&mut self.ink, 2., 3., color);
            } else {
                self.ink.diamond(center, 1.4 * self.pixel, color);
            }
        }
    }

    fn orders(&mut self, u: &Unit, mut p: Vec2) {
        let scale = self.g.scale();
        let mut facing_origin = p;
        let clock = self.g.state().tick as f32 / HZ as f32;
        let mut segment = |dest: Point, color: Vec3| {
            let end = Vec2::from(dest) * scale;
            let start = p;
            p = end;
            let distance = start.distance(end);
            if distance < 0.001 {
                return;
            }
            // A 70 km path can span hundreds of screens. Keep the animated
            // cadence tied to the whole leg, then emit just the visible dots.
            let Some((lo, hi)) = clip(self.visible, start, end) else {
                return;
            };
            let count = (distance / (15. * self.pixel)).ceil();
            let phase = (clock * 1.6).fract();
            for i in (lo * count).floor() as usize..(hi * count).ceil() as usize {
                let at = start.lerp(end, (i as f32 + phase) / count);
                let dot = self.ground(at) + self.eye;
                if clearance(&self.hulls, self.eye, u.id, u.team, dot) > 2.1 * self.pixel {
                    self.ink.diamond(dot, 2.1 * self.pixel, color);
                }
            }
        };
        let order = u.orders.first().copied();
        let color = match order {
            Some(
                Command::SmokeShell(_)
                | Command::AttackGround(_)
                | Command::FireAfterUnload(_)
                | Command::Attack(_)
                | Command::AttackBuilding(_),
            ) => vec3(2., 0.26, 0.1),
            Some(Command::Fast(_) | Command::UnloadAt(_)) => vec3(0.21, 1.34, 0.74),
            Some(Command::Reverse(_)) => BONE,
            _ => GOLD,
        };
        if u.path.is_empty()
            && let Some(
                Command::Move(p)
                | Command::Fast(p)
                | Command::SmokeShell(p)
                | Command::AttackGround(p)
                | Command::UnloadAt(p)
                | Command::Reverse(p),
            ) = order
        {
            segment(p, color);
        } else {
            for node in &u.path {
                segment(*node, color);
            }
        }
        let end = self.symbol(p, 7. * self.pixel);
        if !u.path.is_empty()
            || matches!(
                order,
                Some(
                    Command::Move(_)
                        | Command::Fast(_)
                        | Command::SmokeShell(_)
                        | Command::AttackGround(_)
                        | Command::UnloadAt(_)
                        | Command::Reverse(_)
                )
            )
        {
            end.arc(&mut self.ink, 0.98, 0.26, 0.0..1., color);
        }
        let lead = self.g.selected.first() == Some(&u.id);
        for (index, order) in u.orders.iter().enumerate() {
            match order {
                Command::Face(facing) => {
                    let dir = match facing {
                        isle_rules::Facing::Heading(angle) => Vec2::from_angle(*angle),
                        isle_rules::Facing::Towards(point) => {
                            (Vec2::from(*point) * scale - facing_origin).normalize_or_zero()
                        }
                    };
                    self.facing_arrow(facing_origin, dir, vec3(0.21, 1.34, 0.74));
                    continue;
                }
                Command::Move(pos)
                | Command::Fast(pos)
                | Command::Reverse(pos)
                | Command::UnloadAt(pos) => {
                    facing_origin = Vec2::from(*pos) * scale;
                }
                _ => {}
            }
            // The active refill already has a planned return leg.
            if index == 0 && !matches!(order, Command::Refilling { .. }) {
                continue;
            }
            let destination = match order {
                Command::Refilling { home: pos, .. }
                | Command::Move(pos)
                | Command::Fast(pos)
                | Command::UnloadAt(pos)
                | Command::SmokeShell(pos)
                | Command::AttackGround(pos)
                | Command::FireAfterUnload(pos)
                | Command::Reverse(pos) => *pos,
                Command::Mount(id) | Command::Attack(id) | Command::Resupply(id) if lead => {
                    let Some(target) = self.g.unit(*id) else {
                        continue;
                    };
                    target.pos
                }
                Command::Garrison(id) | Command::AttackBuilding(id) if lead => {
                    let Some(site) = self.g.state().building(*id).filter(|site| site.hp > 0.)
                    else {
                        continue;
                    };
                    site.pos
                }
                _ => continue,
            };
            let color = match order {
                Command::SmokeShell(_)
                | Command::AttackGround(_)
                | Command::FireAfterUnload(_)
                | Command::Attack(_)
                | Command::AttackBuilding(_) => vec3(1.5, 0.26, 0.1),
                _ => vec3(0.26, 1.24, 0.68),
            };
            let next = Vec2::from(destination) * scale;
            if lead {
                self.queued_leg(p, next, color * 0.75);
            }
            if self.visible.contains(next) {
                let mark = self.symbol(next, self.pixel);
                mark.arc(&mut self.ink, 5.5, 1.5, 0.0..1., color);
            }
            p = next;
        }
    }

    // The camera foreshortens the north-south axis and terrain height
    // changes the apparent bearing. Project the route first, then construct
    // both wings perpendicular to it in the camera plane.
    fn bearing(&self, u: &Unit, p: Vec2, body: Vec3, radius: f32) -> Base {
        let travel = if self.g.history.cursor.is_some() {
            self.g.history.travel(u.id)
        } else {
            self.g.travel.get(&u.id).copied()
        };
        // The crew can spend a while packing the gun after the truck
        // stops. Keep indicating the drawbar through this stationary phase.
        let dir = drawbar_direction(self.g, u, p / self.g.scale())
            .or_else(|| travel.and_then(Vec2::try_normalize))
            .unwrap_or_else(|| Vec2::from_angle(u.heading));
        let step = dir * (5. * self.g.scale());
        let slope = self.ground(p + step) - self.ground(p - step);
        let forward = (slope - self.eye * slope.dot(self.eye)).normalize_or(Vec3::X);
        Base {
            p: body + self.eye,
            x: forward * radius,
            z: forward.cross(self.eye) * radius,
        }
    }

    fn unit(&mut self, u: &Unit, p: Vec2, selected: bool, fit: f32) -> (usize, Transform) {
        let class = role(u);
        let k = class.metres() * self.g.scale() * fit;
        let flying = u.airborne();
        let ground = self.ground(p);
        let body = ground + Vec3::Y * (elevation(self.g, u, p / self.g.scale()) * self.g.scale());
        let face = Quat::from_rotation_y(-u.heading);
        let rotation = if flying {
            face
        } else {
            self.ground_rotation(p, k, u.heading)
        };
        if flying && (body.y - ground.y) > 15. * self.pixel {
            self.ink
                .line(ground + self.eye, body + self.eye, self.pixel, INK);
            self.symbol(p, 3. * self.pixel)
                .arc(&mut self.ink, 1., 0.45, 0.0..1., TEAM[u.team]);
        }
        if u.hitched() {
            if let Some(truck) = u.mounted.and_then(|id| self.g.unit(id)) {
                let at = self
                    .g
                    .displayed
                    .get(&truck.id)
                    .copied()
                    .unwrap_or(truck.pos.into());
                let hitch = self.ground(at * self.g.scale());
                let lift = Vec3::Y * (self.g.scale() * 1.1);
                self.ink.line(
                    body + lift,
                    hitch + lift,
                    self.g.scale() * 0.26,
                    vec3(0.26, 0.32, 0.4),
                );
            }
        } else if u.building.is_some() {
            let base = self.bearing(u, p, body, 4. * self.pixel);
            base.garrison(&mut self.ink, TEAM[u.team]);
        } else if !class.uses_icon(self.metres_per_pixel) {
            let radius = k * if flying { 1.5 } else { 1.08 };
            let base = self.bearing(u, p, body, radius);
            let coupling = drawbar_direction(self.g, u, p / self.g.scale()).is_some();
            base.token(
                &mut self.ink,
                u,
                selected,
                self.pixel,
                &self.hulls,
                coupling,
            );
        }
        let transform = Transform::from_translation(body)
            .with_scale(Vec3::splat(k))
            .with_rotation(rotation);
        (catalog().units.len() * u.team + u.kind, transform)
    }
}

/// The two axes of a site are measured across and along its frontage.
/// The models face +X with a common 3.94 unit width across Z.
fn earthwork_scale(size: Point, heavy: bool, scale: f32) -> Vec3 {
    let depth = if heavy { 3.42 } else { 2.01 };
    let width = size[0] / 3.94;
    vec3(size[1] / depth, width, width) * scale
}

// Slab intersection. Preserve the original segment parameter for dashes.
fn clip(bounds: Rect, a: Vec2, b: Vec2) -> Option<(f32, f32)> {
    let mut lo = 0_f32;
    let mut hi = 1_f32;
    for axis in 0..2 {
        let d = b[axis] - a[axis];
        let left = bounds.min[axis] - a[axis];
        let right = bounds.max[axis] - a[axis];
        if d == 0. {
            if left > 0. || right < 0. {
                return None;
            }
        } else {
            let (u, v) = (left / d, right / d);
            lo = lo.max(u.min(v));
            hi = hi.min(u.max(v));
        }
    }
    (lo < hi).then_some((lo, hi))
}

pub(super) fn animate(
    (g, clock): (Res<Game>, Option<Res<Time<Real>>>),
    mut commands: Commands,
    (art, mut rigs): (Res<Art>, ResMut<outline::Rigs>),
    (mut pool, mut squads, mut tracks): (
        Local<Pool>,
        Local<squads::Squads>,
        Option<ResMut<terrain::trampling::Tracks>>,
    ),
    (mut meshes, mut ambient, mut finishes): (
        ResMut<Assets<Mesh>>,
        ResMut<GlobalAmbientLight>,
        ResMut<Assets<finish::Surface>>,
    ),
    mut camera: Single<(Entity, &mut Transform, &mut Projection, &mut DistanceFog), With<Camera3d>>,
    mut sun: Single<
        (
            &mut DirectionalLight,
            &mut CascadeShadowConfig,
            &mut Transform,
        ),
        Without<Camera3d>,
    >,
) {
    let center = g.center();
    let (id, pose, projection, fog) = &mut *camera;
    let quality = g.settings.quality;
    let studio = g.room == Room::Editor;
    let changed = pool.studio != studio;
    if pool.quality != Some(quality) || changed {
        pool.studio = studio;
        commands.insert_resource(DirectionalLightShadowMap {
            size: quality.shadows(),
        });
        let mut view = commands.entity(*id);
        view.insert((
            quality.msaa(),
            if studio {
                Tonemapping::AgX
            } else {
                Tonemapping::default()
            },
        ));
        if let Some(max_mip_dimension) = quality.bloom() {
            view.insert(Bloom {
                max_mip_dimension,
                intensity: if studio { 0.018 } else { 0.17 },
                ..Bloom::OLD_SCHOOL
            });
        } else {
            view.remove::<Bloom>();
        }
        pool.quality = Some(quality);
    }
    if g.room == Room::Home {
        // Open on the actual district, with a lower angle for the skyline.
        let p = g.landmark();
        let at = vec3(p.x, terrain::surface(&g, p) + 12. * g.scale(), p.y);
        let eye = vec3(-0.48, 0.66, 0.84).normalize();
        let mut title = Transform::from_translation(at + eye * 100.).looking_at(at, Vec3::Y);
        title.translation -= *title.right() * g.span() * 222. / g.size.x;
        **pose = title;
    } else {
        let rotation = Quat::from_rotation_y(g.yaw);
        **pose = Transform::from_translation(rotation * vec3(center.x, 80., center.y + 60.))
            .looking_to(rotation * -OVERLAY, Vec3::Y);
    }
    if let Projection::Orthographic(ref mut projection) = **projection {
        // Reversed Z loses precision when the default far plane lies 900
        // scene units beyond a model. Budget for the lower edge of the tilted
        // view plus relief. The board is 100 units wide and the eye 100 away.
        let height = g.span() * g.size.y / g.size.x;
        projection.far = 116. + height;
        projection.scaling_mode = ScalingMode::FixedHorizontal {
            viewport_width: g.span(),
        };
    }
    let (light, shadows, sun_pose) = &mut *sun;
    if let Some(sky) = pool
        .daylight
        .advance(&g)
        .or_else(|| changed.then_some(daylight::MENU))
    {
        light.color = sky.sun;
        light.illuminance = sky.illuminance;
        **sun_pose = sky.pose();
        ambient.color = sky.ambient;
        ambient.brightness = sky.brightness;
        fog.color = sky.haze;
    }
    if studio {
        // Keep the afternoon sun at the same bearing on the muster
        // ground, even if the player rotated the map before entering.
        light.color = Color::srgb(1., 0.91, 0.79);
        light.illuminance = 6100.;
        ambient.color = Color::srgb(0.75, 0.84, 1.);
        ambient.brightness = 610.;
        sun_pose.rotation = pose.rotation
            * Quat::from_rotation_x(crate::hud::armoury::muster::ELEVATION)
            * Transform::from_xyz(-0.86, 0.95, -0.15)
                .looking_at(Vec3::ZERO, Vec3::Y)
                .rotation;
    }
    if light.shadow_maps_enabled != g.settings.shadows {
        light.shadow_maps_enabled = g.settings.shadows;
    }
    if light.shadow_maps_enabled {
        // Orthographic rays stay parallel. Centre a single cascade on the
        // relief in view instead of spending texels on the empty sky above.
        let depth = if studio {
            muster::DEPTH
        } else if g.room == Room::Home {
            100.
        } else {
            let mid = Vec2::from(g.ground(g.field_rect().center())) * g.scale();
            (pose.translation - vec3(mid.x, terrain::surface(&g, mid), mid.y))
                .dot(Quat::from_rotation_y(g.yaw) * OVERLAY)
        };
        let half = 0.15 + g.span().max(g.span() * g.size.y / g.size.x) * 0.9;
        shadows.minimum_distance = (depth - half).max(0.1);
        shadows.bounds[0] = (depth + half).min(195.);
        // Bias is a world-space distance, so it too must shrink in close-up.
        light.shadow_depth_bias = (g.span() * 0.45 / quality.shadows() as f32).min(0.02);
    }
    rigs.clear();
    let mut count = 0;
    if g.field_open() != pool.field {
        pool.field = g.field_open();
        commands.entity(art.overlay).insert(if pool.field {
            Visibility::Visible
        } else {
            Visibility::Hidden
        });
    }
    if studio {
        let elapsed = clock.as_ref().map_or(0., |t| t.elapsed_secs());
        muster::draw(&g, pose, &art, &mut finishes, |mesh, transform| {
            pool.place_tagged(&mut commands, &art, count, mesh, transform, muster::TAG);
            count += 1;
        });
        if let Some((id, faction)) = g.armoury.preview() {
            for (part, transform, tag) in art.previews.scene(&g, pose, id, faction, elapsed) {
                pool.place_tagged(&mut commands, &art, count, part, transform, tag);
                count += 1;
            }
        }
    }
    let seconds = clock.map_or(0., |t| t.delta_secs());
    let dt = pool.poses.begin(&g, seconds);
    squads.begin(&g, seconds);
    pool.air
        .begin(&g, if g.room == Room::Home { seconds } else { dt });
    let arrival = pool.field.then(|| relay::Arrival::at(&g)).flatten();
    if pool.field {
        let mut mesh = meshes.get_mut(&art.markings).expect("field markings");
        let mut painter = Painter::begin(&g, &mut mesh);
        painter.craters();
        painter.objectives();
        painter.building_borders();
        painter.order_pulse();
        painter.supply_ranges();
        painter.artillery_spread();
        painter.smoke_launches();
        let scale = g.scale();
        let mut visible = vec![];
        let margin = 20. + 16. / painter.metres_per_pixel;
        for u in g.state().units.iter().filter(|u| u.alive()) {
            let p = miniature_position(&g, u);
            if u.hitched() {
                if role(u).uses_icon(painter.metres_per_pixel) {
                    continue;
                }
            } else if u.mounted.is_some() {
                if squads::Squads::near(&g, p) && role(u).squad() {
                    squads.inside(u);
                }
                continue;
            }
            let selected = g.selected.contains(&u.id);
            if selected {
                painter.orders(u, p * scale);
            }
            let projected = unit_anchor(&g, u, p.into());
            // The Behemoth's gun can remain on screen well past the hull centre.
            let margin = margin.max(3.6 * role(u).metres() / painter.metres_per_pixel);
            let margin = margin.max(pool.air.trail_margin(u, painter.metres_per_pixel));
            if projected.min_element() < -margin || (g.size - projected).min_element() < -margin {
                continue;
            }
            visible.push((u, p * scale, selected || g.inspected == Some(u.id)));
        }
        for &(u, p, selected) in &visible {
            let close = ((1.0 - painter.metres_per_pixel) * 2.0).clamp(0., 1.);
            let fit = if close > 0. && visible.len() > 1 {
                1. - close * (1. - convoy_scale(u, p, &visible, scale))
            } else {
                1.
            };
            let (kind, t) = painter.unit(u, p, selected, fit);
            if u.train() {
                continue;
            }
            let class = role(u);
            let icon = class.uses_icon(painter.metres_per_pixel);
            // Keep jump jets visible just beyond the model cutoff, until
            // the camera pulls back to a metre or more per pixel.
            if icon && (class != models::Kind::JumpSquad || painter.metres_per_pixel >= 1.) {
                continue;
            }
            if u.building.is_some() {
                if class.squad() && !icon {
                    squads.inside(u);
                }
                continue;
            }
            let first = count;
            if class.squad() {
                let squad = squads.update(&g, u, p / scale, dt);
                squad.jump_wash(&g, &mut pool.air, tracks.as_deref_mut());
                if icon {
                    continue;
                }
                let mut tips = [None; 3];
                for (part, pose, tip, contact) in squad.figures(&painter, &art, u, kind) {
                    if let Some((slot, tip)) = tip {
                        tips[slot].get_or_insert(tip);
                    }
                    if contact && u.close.flight_ticks == 0 {
                        pool.air.soldier(pose);
                    }
                    pool.place(&mut commands, &art, count, part, pose);
                    count += 1;
                }
                rigs.record(&g, u, &pool.slots[first..count]);
                for (slot, tip) in tips.into_iter().enumerate() {
                    if let Some(tip) = tip {
                        painter
                            .muzzles
                            .insert((u.id, slot), (tip + painter.eye * 1.02).into());
                    }
                }
                continue;
            }
            let kind = if u.vanguard_supply {
                art.supply_variants.get(&kind).copied().unwrap_or(kind)
            } else {
                kind
            };
            let rig = &art.rigs[kind];
            let motion = pool.poses.update(&g, u, p / scale, dt);
            // An orbital uplink shares the battery class but has no
            // running gear and must leave no four-pod trail in the grass.
            let on_map = !catalog().units[u.kind]
                .tags
                .iter()
                .any(|tag| tag == "off_map");
            if on_map {
                pool.air.vehicle(&g, u, t, motion);
            }
            let details = |root,
                           pool: &mut Pool,
                           commands: &mut Commands,
                           painter: &mut Painter,
                           count: &mut usize| {
                stations::draw(
                    &art.stations[kind],
                    root,
                    |slot| motion.station(&g, u, slot),
                    |part, pose| {
                        pool.place(commands, &art, *count, part, pose);
                        *count += 1;
                    },
                    |slot, mut muzzle| {
                        muzzle.tip += painter.eye * 1.02;
                        painter.muzzles.insert((u.id, slot), muzzle);
                    },
                );
            };
            if class == models::Kind::Walker {
                let walker = &art.walkers[&kind];
                for (part, pose) in motion.walker(u, t, walker) {
                    if walker.is_torso(part) {
                        details(pose, &mut pool, &mut commands, &mut painter, &mut count);
                    }
                    if walker.is_foot(part) {
                        pool.air.walker_foot(t, pose);
                    }
                    pool.place(&mut commands, &art, count, part, pose);
                    count += 1;
                }
                rigs.record(&g, u, &pool.slots[first..count]);
                continue;
            }
            let (body, t) = motion.body(u, t, rig);
            if class == models::Kind::Jet {
                pool.air.jet(&g, u, t);
            }
            pool.place(&mut commands, &art, count, body, t);
            count += 1;
            let mut place = |part, pose| {
                pool.place(&mut commands, &art, count, part, pose);
                count += 1;
            };
            for fan in motion.fans(class) {
                place(art.impeller, t * fan);
            }
            if on_map {
                art.tracks.draw(
                    class,
                    painter.metres_per_pixel,
                    motion.odometry(),
                    t,
                    &mut place,
                );
                art.wheels.draw(
                    class,
                    u.team,
                    painter.metres_per_pixel,
                    motion.odometry(),
                    t,
                    place,
                );
            }
            if let Some(mount) = rig.mount {
                let (turret, barrel, muzzle) = motion.mounted(&g, u, class, t);
                pool.place(&mut commands, &art, count, mount, turret);
                count += 1;
                if let Some(gun) = rig.barrel {
                    pool.place(&mut commands, &art, count, gun, barrel);
                    count += 1;
                }
                if rig.barrel.is_some() || class == models::Kind::Battery {
                    painter
                        .muzzles
                        .insert((u.id, 0), (muzzle + painter.eye * 1.02).into());
                }
            }
            details(t, &mut pool, &mut commands, &mut painter, &mut count);
            rigs.record(&g, u, &pool.slots[first..count]);
        }
        let mut air = std::mem::take(&mut pool.air);
        let mut place = |part, transform, tag| {
            pool.place_tagged(&mut commands, &art, count, part, transform, tag);
            count += 1;
        };
        painter.trains(&art, &mut air, &mut place);
        squads.fallen(&g, art.infantry.roll, &mut place);
        painter.wrecks(&art, &mut place);
        if let Some(drop) = &arrival {
            painter.relay(&art, drop, |part, transform| place(part, transform, 0));
        }
        // The footprint of an empty or ruined site still matches its hit box.
        let state = g.state();
        for id in g.map().site_count()..state.buildings.len() {
            let Some(site) = state.building(id) else {
                continue;
            };
            if site.hp == 0. && site.pos == g.map().entries[g.team()][0] {
                continue;
            }
            let projected = g.project(site.pos);
            if projected.min_element() < -margin || (g.size - projected).min_element() < -margin {
                continue;
            }
            let p = Vec2::from(site.pos) * scale;
            if site.size[0] * scale < painter.pixel * 6. {
                let mut marker = painter.symbol(p, 3.5 * painter.pixel);
                let rotation = Quat::from_rotation_y(-site.heading - std::f32::consts::FRAC_PI_2);
                marker.x = rotation * marker.x;
                marker.z = rotation * marker.z;
                let color = if site.hp > 0. { BONE } else { INK };
                for side in [-1., 1.] {
                    painter.ink.line(
                        marker.at(-1., side),
                        marker.at(1., side),
                        painter.pixel * 1.6,
                        color,
                    );
                }
                continue;
            }
            let t = Transform::from_translation(painter.ground(p))
                .with_rotation(painter.ground_rotation(p, 2. * scale, site.heading))
                .with_scale(earthwork_scale(site.size, site.heavy, scale));
            art.earthworks[usize::from(site.heavy)].draw(&g, site, t, &mut place);
        }
        painter.combat(&mut air);
        pool.air = air;
        if let Some(preview) = g.sight {
            painter.optics(preview);
        }
        painter.ink.finish(&mut mesh);
    }
    if let Some(mut tracks) = tracks {
        pool.air.trample(&g, &mut tracks);
    }
    pool.air.draw(
        &g,
        pose,
        &art,
        &mut meshes,
        &mut commands,
        arrival.filter(relay::Arrival::emitting),
    );
    for &(id, ..) in pool.slots.iter().take(pool.visible).skip(count) {
        commands.entity(id).insert(Visibility::Hidden);
    }
    pool.visible = count;
}

#[test]
fn order_pulses_land_on_screen_expire_and_keep_queued_actions_distinct() {
    use order_feedback::Response;
    let mut g = Game::default();
    g.launch(Room::Practice);
    let pos = g.ground(g.field_rect().center());
    let draw = |g: &Game| {
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
        let mut painter = Painter::begin(g, &mut mesh);
        painter.order_pulse();
        painter.ink.finish(&mut mesh);
        mesh.count_vertices()
    };
    g.order_feedback.record(Response::Accepted, Some(pos));
    let accepted = draw(&g);
    assert!(accepted > 0);
    g.order_feedback.record(Response::Queued, Some(pos));
    assert!(draw(&g) > accepted);
    g.order_feedback.reject(Some(pos));
    assert!(draw(&g) > accepted);
    g.history.cursor = Some(0);
    assert_eq!(draw(&g), 0);
    g.history.cursor = None;
    g.order_feedback.advance(0.5);
    assert_eq!(draw(&g), 0);
}

#[test]
fn cycling_quality_updates_the_existing_camera_and_shadow_maps() {
    let mut app = App::new();
    app.init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .init_resource::<Assets<finish::Surface>>()
        .init_resource::<Assets<Image>>()
        .init_resource::<Game>()
        .add_systems(Startup, setup)
        .add_systems(Update, animate);
    for _ in 0..5 {
        app.update();
        let world = app.world_mut();
        let quality = world.resource::<Game>().settings.quality;
        let (msaa, bloom) = world
            .query_filtered::<(&Msaa, Option<&Bloom>), With<Camera3d>>()
            .single(world)
            .unwrap();
        assert_eq!(*msaa, quality.msaa());
        assert_eq!(bloom.map(|b| b.max_mip_dimension), quality.bloom());
        assert_eq!(
            world.resource::<DirectionalLightShadowMap>().size,
            quality.shadows()
        );
        world
            .resource_mut::<Game>()
            .settings
            .adjust(settings::QUALITY, 1);
    }
}

#[test]
fn behemoth_tracks_are_pickable_at_close_zoom() {
    let mut g = Game {
        room: Room::Practice,
        ..default()
    };
    g.view.connected = true;
    g.zoom = g.max_zoom();
    let kind = catalog()
        .units
        .iter()
        .position(|data| data.id == "sdf_behemoth")
        .unwrap();
    g.view.state.units = vec![Unit {
        id: 7,
        kind,
        hp: 42.,
        ..default()
    }];
    for yaw in [0., 1.2] {
        g.yaw = yaw;
        let centre = unit_anchor(&g, &g.state().units[0], [0., 0.]);
        let track = Vec2::from_angle(yaw).rotate(vec2(15., 14.)) * vec2(1., 0.8);
        let roof = centre - Vec2::Y * 22. / g.metres_per_pixel();
        assert_eq!(g.waypoint(roof), Some(7));
        assert_eq!(g.waypoint(centre + track / g.metres_per_pixel()), Some(7));
        assert_eq!(g.waypoint(centre + track * 2. / g.metres_per_pixel()), None);
    }
}

#[test]
fn a_carrier_keeps_the_same_length_in_metres_at_any_zoom() {
    let mut g = Game {
        room: Room::Practice,
        ..Default::default()
    };
    g.view.connected = true;
    let u = Unit {
        kind: catalog()
            .units
            .iter()
            .position(|kind| models::classify(kind) == models::Kind::Carrier)
            .unwrap(),
        ..Default::default()
    };
    let body = models::model(0, models::Kind::Carrier);
    let hull = body
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap();
    let length = hull.iter().map(|p| p[0]).fold(f32::NEG_INFINITY, f32::max)
        - hull.iter().map(|p| p[0]).fold(f32::INFINITY, f32::min);
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
    let mut baseline = None;
    for board in [0, 4] {
        g.view.state.map_id = board;
        for zoom in [1., 8., 100., 500.] {
            g.zoom = zoom;
            let mut painter = Painter::begin(&g, &mut mesh);
            let (_, t) = painter.unit(&u, Vec2::ZERO, false, 1.);
            let metres = length * t.scale.x / g.scale();
            assert!(
                (8.0..=12.0).contains(&metres),
                "board {board}, zoom {zoom}, length {metres} m"
            );
            assert!((metres - *baseline.get_or_insert(metres)).abs() < 0.01);
        }
    }
}

#[test]
fn street_level_shadows_fit_the_ground_under_the_camera() {
    let mut app = App::new();
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.settings.shadows = true;
    g.zoom = g.zoom_for_width(300.);
    g.focus_point([0., 0.]);
    app.init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .init_resource::<Assets<finish::Surface>>()
        .init_resource::<Assets<Image>>()
        .insert_resource(g)
        .add_systems(Startup, setup)
        .add_systems(Update, animate);
    app.update();
    let world = app.world_mut();
    let camera = world
        .query_filtered::<&Projection, With<Camera3d>>()
        .single(world)
        .unwrap();
    let Projection::Orthographic(projection) = camera else {
        panic!()
    };
    // Reversed floating-point depth must resolve millimetres of trim at
    // the 100-unit focus plane, including at the closest inspection angle.
    let separation = (projection.far - 100.) * f32::EPSILON / world.resource::<Game>().scale();
    assert!(separation < 0.001, "{separation} m lost at the hull");
    let (light, range) = world
        .query::<(&DirectionalLight, &bevy::light::CascadeShadowConfig)>()
        .single(world)
        .unwrap();
    let g = world.resource::<Game>();
    let depth_m = (range.bounds[0] - range.minimum_distance) / g.scale();
    assert!(depth_m < 1000., "shadow depth covers {depth_m} m");
    assert!(light.shadow_depth_bias / g.scale() < 0.5);
}

#[test]
fn a_vehicle_follows_the_bridge_and_an_aircraft_keeps_its_anchor() {
    let mut g = Game {
        board: 3,
        ..Default::default()
    };
    g.launch(Room::Practice);
    g.zoom = g.zoom_for_width(300.);
    let point = g.atlas_position(0., -4.);
    g.focus_point(point);
    let p = Vec2::from(point) * g.scale();
    for (kind, expected_lift) in [(models::Kind::Carrier, 0.4), (models::Kind::Jet, 64.)] {
        let u = Unit {
            kind: catalog()
                .units
                .iter()
                .position(|data| models::classify(data) == kind)
                .unwrap(),
            pos: point,
            ..Default::default()
        };
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
        let mut painter = Painter::begin(&g, &mut mesh);
        let (_, t) = painter.unit(&u, p, false, 1.);
        let lift = (t.translation.y - terrain::surface(&g, p)) / g.scale();
        assert!(
            (lift - expected_lift).abs() < 0.01,
            "{kind:?} lift {lift} m"
        );
        let anchor = unit_anchor(&g, &u, point);
        let expected = g.project(point) - Vec2::Y * (lift * 0.6 / g.metres_per_pixel());
        assert!(anchor.distance(expected) < 0.02);
    }
}

impl Painter<'_> {
    fn optics(&mut self, sight: crate::sight::Preview) {
        let scale = self.g.scale();
        let centre = Vec2::from(sight.origin) * scale;
        let pixel = self.pixel;
        let mut ring = |r: f32, rgb: u32| {
            let tint = Color::srgb_u8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8).to_linear();
            let tint = vec3(tint.red, tint.green, tint.blue);
            let sample =
                |i| centre + Vec2::from_angle(i as f32 * std::f32::consts::TAU / 256.) * r * scale;
            for i in 0..256 {
                let a = sample(i);
                let b = sample(i + 1);
                if a.abs().max_element().max(b.abs().max_element()) > 50. {
                    continue;
                }
                let lift = self.eye * 1.1;
                let start = self.ground(a) + lift;
                let end = self.ground(b) + lift;
                self.ink.line(start, end, pixel * 4., INK);
                let front = self.eye * 0.008;
                self.ink
                    .line(start + front, end + front, pixel * 2.25, tint);
            }
        };
        for (_, r, rgb) in sight.rings() {
            ring(r, rgb);
        }
        if let Some((_, radius)) = sight.air_ring {
            ring(radius, 0xffcb60);
        }
        let anchor = self.ground(centre) + self.eye * 1.15;
        // Leave the spot under the pointer unobstructed.
        for axis in [Vec3::X, vec3(0., 0.6, -0.8)] {
            let step = self.rotation * axis * pixel;
            for side in [-1., 1.] {
                let start = anchor + step * (side * 6.);
                let end = anchor + step * (side * 18.);
                self.ink.line(start, end, pixel * 5., INK);
                let front = self.eye * 0.008;
                self.ink
                    .line(start + front, end + front, pixel * 2., Vec3::ONE);
            }
        }
    }
}

#[test]
fn a_crater_survives_the_blast_and_seeking_back_hides_it_until_landing() {
    use isle_rules::{CombatEvent, CombatUnit, Impact, Launch, Outcome};
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.view.state.phase = Phase::Playing;
    g.history(0.);
    let pos = [-3480., 812.];
    let gun = CombatUnit {
        pos: [-3650., 812.],
        id: 8,
        owner: 0,
        airborne: false,
        kind: catalog()
            .units
            .iter()
            .position(|u| u.id == "sdf_tremor_cannon")
            .unwrap(),
    };
    g.view.state.tick = HZ;
    g.view.state.combat.push(CombatEvent {
        id: 1,
        tick: HZ,
        source: Some(Launch::new(gun, 0)),
        impact: Some(Impact {
            pos,
            unit: None,
            outcome: Outcome::Miss,
        }),
    });
    g.history(0.);
    g.feedback.update(&g.view.state, 0, 0.);
    g.zoom = g.zoom_for_width(160.);
    g.focus_point(pos);
    let count = |g: &Game| {
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
        let mut painter = Painter::begin(g, &mut mesh);
        painter.craters();
        painter.ink.finish(&mut mesh);
        mesh.count_vertices()
    };
    assert_eq!(count(&g), 0, "still in flight");
    g.view.state.tick += HZ;
    g.history(0.);
    g.feedback.update(&g.view.state, 0, 1.);
    let scar = count(&g);
    assert!(scar > 0, "the projectile left no crater");
    g.view.state.combat.clear();
    g.view.state.tick += 115 * HZ;
    g.feedback.update(&g.view.state, 0, 115.);
    g.history(0.);
    assert!(g.feedback.active.is_empty());
    assert_eq!(count(&g), scar);
    g.view.connected = false;
    g.perform(Action::Replay);
    g.focus_point(pos);
    assert_eq!(count(&g), 0);
    g.skip_replay(1);
    assert_eq!(
        count(&g),
        0,
        "seek to launch must not reveal future craters"
    );
    g.skip_replay(1);
    assert_eq!(count(&g), scar);
    g.skip_replay(-2);
    assert_eq!(count(&g), 0);
    g.launch(Room::Practice);
    assert_eq!(count(&g), 0);
}

#[test]
fn studio_grade_and_soft_bloom_are_local_to_the_armoury() {
    let mut app = App::new();
    let mut game = Game::default();
    game.settings.quality = settings::Quality::High;
    app.init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .init_resource::<Assets<finish::Surface>>()
        .init_resource::<Assets<Image>>()
        .insert_resource(game)
        .add_systems(Startup, setup)
        .add_systems(Update, animate);
    for room in [Room::Editor, Room::Home, Room::Editor] {
        app.world_mut().resource_mut::<Game>().room = room;
        app.update();
        let world = app.world_mut();
        let (tone, bloom) = world
            .query_filtered::<(&Tonemapping, &Bloom), With<Camera3d>>()
            .single(world)
            .unwrap();
        if room == Room::Editor {
            assert_eq!(*tone, Tonemapping::AgX);
            assert!(bloom.intensity < 0.05);
        } else {
            assert_eq!(*tone, Tonemapping::default());
            assert_eq!(bloom.intensity, 0.17);
        }
    }
}

#[test]
fn nearby_vehicle_models_share_clearance_without_moving_their_centres() {
    let kind = catalog()
        .units
        .iter()
        .position(|d| d.id == "sdf_bastion_mbt")
        .unwrap();
    let a = Unit {
        kind,
        hp: 10.,
        id: 1,
        ..default()
    };
    let b = Unit {
        kind,
        hp: 10.,
        id: 2,
        ..default()
    };
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.zoom = g.zoom_for_width(175.);
    for (spacing, should_fit) in [(6., true), (12., true), (22., false)] {
        let offset = Vec2::X * spacing * g.scale();
        let visible = [(&a, Vec2::ZERO, false), (&b, offset, true)];
        let k = convoy_scale(&a, Vec2::ZERO, &visible, g.scale());
        assert_eq!(k < 0.9, should_fit);
        assert_eq!(k, convoy_scale(&b, offset, &visible, g.scale()));
        assert!(k >= 0.5);
        assert_eq!(convoy_scale(&a, Vec2::ZERO, &visible[..1], g.scale()), 1.);
    }
}

#[test]
fn reversing_truck_stops_clear_of_the_gun_throughout_the_pickup() {
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.view.state.phase = Phase::Playing;
    g.zoom = g.zoom_for_width(230.);
    g.focus_point([0., 0.]);
    let kind = |s: &str| catalog().units.iter().position(|d| d.id == s).unwrap();
    let gun = Unit {
        id: 1,
        kind: kind("sdf_light_howitzer"),
        hp: 5.,
        orders: vec![Command::Mount(2)],
        ..default()
    };
    let truck = Unit {
        id: 2,
        kind: kind("sdf_transport_truck"),
        hp: 5.,
        orders: vec![Command::Pickup(1)],
        ..default()
    };
    g.view.state.units = vec![gun, truck];
    // A gun parked at normal tow spacing is already aligned when
    // Pickup starts. The visual stand-off must never push the cab forward.
    let parked = Vec2::X * Unit::TOW_SPACING;
    g.displayed.insert(2, parked);
    assert_eq!(miniature_position(&g, &g.view.state.units[1]), parked);
    for d in [16., 11., 7., 1., 0.] {
        g.displayed.insert(2, Vec2::X * d);
        let axle = |i| miniature_position(&g, &g.view.state.units[i]);
        let (gun, truck) = (axle(0), axle(1));
        assert!(truck.distance(gun) >= 10. && gun == Vec2::ZERO);
        assert_eq!(g.waypoint(g.project(truck.into())), Some(2));
        assert_eq!(g.waypoint(g.project(gun.into())), Some(1));
        assert_eq!(g.displayed[&2], Vec2::X * d);
    }
    // When the reversing truck stops, its order still points back at
    // the drawbar. Do not spin the bearing to the simulation heading.
    g.displayed.insert(2, Vec2::X * 7.);
    g.view.state.units[1].heading = -1.7;
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
    let painter = Painter::begin(&g, &mut mesh);
    let u = &g.view.state.units[1];
    let marker = painter.bearing(u, miniature_position(&g, u) * g.scale(), Vec3::ZERO, 1.);
    assert!(marker.x.dot(Vec3::NEG_X) > 0.95, "{:?}", marker.x);
    g.displayed.insert(2, Vec2::ZERO);
    g.zoom = 1.;
    assert_eq!(miniature_position(&g, &g.view.state.units[1]), Vec2::ZERO);
    g.zoom = g.zoom_for_width(230.);
    g.view.state.units[1].orders.clear();
    assert_eq!(miniature_position(&g, &g.view.state.units[1]), Vec2::ZERO);
}

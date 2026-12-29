//! Shared outdoor presentation of the current Armoury draft. The overview
//! projects the very same parking positions the editor uses for picking.
mod approach;
pub(crate) use approach::road::YardDrive;
mod camp;
pub(super) mod march;
mod running;

pub(super) use running::Running;

use super::*;
use crate::hud::armoury::muster::{
    CLOSE_WIDTH, ELEVATION, Formation, Mark, PICK_HEIGHT, SLOT_COLORS, WIDTH,
};
use models::Kind;

// Field damage occupies the lower 24 bits. The studio always has a positive
// scale of at least 2 in the top 12 bits. See finish.wesl.
pub(super) const TAG: u32 = 1 << 24;
pub(super) const DEPTH: f32 = 46.;
const CLOSE_ELEVATION: f32 = 0.58;

pub(super) struct Camp {
    bases: [usize; 2],
    parked: [usize; SLOT_COLORS.len()],
    open: [usize; SLOT_COLORS.len()],
    blocked: [usize; SLOT_COLORS.len()],
    pad: usize,
}

pub(super) fn camps(mut store: impl FnMut(Mesh) -> usize) -> Camp {
    Camp {
        bases: std::array::from_fn(|faction| store(camp::build(faction))),
        parked: SLOT_COLORS.map(|rgb| store(camp::marker(rgb, Mark::Parked))),
        open: SLOT_COLORS.map(|rgb| store(camp::marker(rgb, Mark::Open))),
        blocked: SLOT_COLORS.map(|rgb| store(camp::marker(rgb, Mark::Blocked))),
        pad: store(camp::pad()),
    }
}

/// A parked instance of the existing turntable mesh. Measure it once in
/// apron space, before the CPU copy of the vertices can be released.
#[derive(Clone, Copy)]
pub(super) struct Model {
    pub(super) mesh: usize,
    pose: Transform,
    // X, Z and projected Z, in ground units. Keeping both Z intervals
    // prevents barrel collisions as well as one row obscuring the next.
    lo: Vec3,
    hi: Vec3,
    radius: f32,
}

impl Model {
    pub(super) fn bake(
        mesh: Mesh,
        kind: Kind,
        span: f32,
        store: &mut impl FnMut(Mesh) -> usize,
    ) -> Self {
        let (yaw, scale) = match kind {
            Kind::Squad | Kind::JumpSquad => (-1.41, 0.63),
            Kind::Jet | Kind::Lift => (-1.95, 1.),
            Kind::FieldGun | Kind::Towed | Kind::Guard | Kind::Carrier => (-1.32, 0.9),
            Kind::Behemoth => (-1.25, 1.2),
            _ => (-1.10, 0.98),
        };
        let rotation = Quat::from_rotation_y(yaw);
        let mut lo = Vec3::splat(f32::INFINITY);
        let mut hi = Vec3::splat(f32::NEG_INFINITY);
        let mut bottom = f32::INFINITY;
        let mut radius_sq = 0_f32;
        let scale = span * scale;
        let slope = ELEVATION.tan().recip();
        for point in preview::positions(&mesh) {
            radius_sq = radius_sq.max(point.xz().length_squared());
            let v = rotation * point * scale;
            bottom = bottom.min(v.y);
            let p = vec3(v.x, v.z, v.z - v.y * slope);
            lo = lo.min(p);
            hi = hi.max(p);
        }
        let mid = (hi + lo) * 0.5;
        let origin = vec3(mid.x, mid.y, mid.y - bottom * slope);
        Self {
            mesh: store(mesh),
            pose: Transform::from_xyz(-mid.x, -bottom, -mid.y)
                .with_rotation(rotation)
                .with_scale(Vec3::splat(scale)),
            lo: lo - origin,
            hi: hi - origin,
            radius: radius_sq.sqrt(),
        }
    }

    fn shift(&mut self, x: f32, z: f32) {
        self.pose.translation += vec3(x, 0., z);
        self.lo += vec3(x, z, z);
        self.hi += vec3(x, z, z);
    }
}

#[derive(Clone, Copy)]
struct Parked {
    id: usize,
    mesh: usize,
    pose: Transform,
}

fn group(gallery: &preview::Gallery, faction: usize, bay: &Formation) -> (Parked, Option<Parked>) {
    arrange(bay, |id| gallery.parked(id, faction))
}

// The editor plans movement when a card changes, before the next draw.
// Measure the same models in local chassis coordinates, without GPU assets.
// Retain only their parking bounds for the lifetime of this draft.
pub(crate) struct YardLayout {
    faction: usize,
    models: HashMap<usize, Model>,
}

impl YardLayout {
    pub(crate) fn new(faction: usize) -> Self {
        Self {
            faction,
            models: HashMap::new(),
        }
    }

    pub(crate) fn drive(&mut self, bay: &Formation, outbound: bool) -> Option<YardDrive> {
        let id = bay.card.transport.unwrap_or(bay.card.unit);
        let data = &catalog().units[id];
        if data.road == 0. || data.turn_deg_per_sec == 0 {
            return None;
        }
        let mover = self.parked(bay);
        let radius = self.models[&id].radius * mover.pose.scale.x;
        Some(YardDrive::plan(bay, mover.pose, radius, outbound))
    }

    fn parked(&mut self, bay: &Formation) -> Parked {
        let (unit, ride) = arrange(bay, |id| {
            *self.models.entry(id).or_insert_with(|| {
                let data = &catalog().units[id];
                let mesh = preview::miniature(self.faction, data);
                Model::bake(mesh, models::classify(data), 1., &mut |_| id)
            })
        });
        ride.unwrap_or(unit)
    }
}

fn arrange(bay: &Formation, mut model: impl FnMut(usize) -> Model) -> (Parked, Option<Parked>) {
    let card = bay.card;
    let mut main = model(card.unit);
    let mut carrier = card.transport.map(model);
    let unit = &catalog().units[card.unit];
    let mut lo = main.lo;
    let mut hi = main.hi;
    if let Some(ride) = &mut carrier {
        if models::classify(unit).squad() && unit.troop_count() > 3 {
            // The complete squad stands in front of its vehicle. Offset
            // their centre lines so the carrier's nose is still visible.
            main.shift(-0.48, -main.lo.y + 0.1);
            ride.shift(0.48, -ride.hi.y - 0.1);
        } else {
            // A small team or towed gun can park abreast of its truck.
            main.shift(-main.hi.x - 0.1, 0.25);
            ride.shift(-ride.lo.x + 0.1, -0.25);
        }
        lo = main.lo.min(ride.lo);
        hi = main.hi.max(ride.hi);
    }

    let size = bay.size * 0.94;
    let lift = (PICK_HEIGHT - 0.025) / ELEVATION.tan();
    let span = hi - lo;
    // Match the raised pick rectangle while keeping every wheel on this
    // group's own slab. At scale s the depth intervals are s*[lo.y,hi.y]
    // and s*[lo.z,hi.z] + lift. Limit all four possible endpoint pairs.
    let scale = 1_f32
        .min(size.x / span.x)
        .min(size.y / span.y.max(span.z))
        .min((size.y - lift) / (hi.z - lo.y).max(0.001))
        .min((size.y + lift) / (hi.y - lo.z).max(0.001));
    let near = (scale * hi.y).max(scale * hi.z + lift);
    let far = (scale * lo.y).min(scale * lo.z + lift);
    let x = bay.center.x - (hi.x + lo.x) * 0.5 * scale;
    let z = bay.center.y - (near + far) * 0.5;
    let root = Transform::from_xyz(x, 0.025, z).with_scale(Vec3::splat(scale));
    let parked = |id, model: Model| Parked {
        id,
        mesh: model.mesh,
        pose: root * model.pose,
    };
    (
        parked(card.unit, main),
        card.transport
            .zip(carrier)
            .map(|(id, ride)| parked(id, ride)),
    )
}

pub(super) fn draw(
    game: &Game,
    camera: &Transform,
    art: &Art,
    surfaces: &mut Assets<finish::Surface>,
    mut place: impl FnMut(usize, Transform),
) {
    let editor = &game.armoury;
    let area = editor.muster_area();
    let offset = (game.size * 0.5 - vec2(600., 340.)).round();
    let min = (area.min + offset) / game.size;
    let max = (area.max + offset) / game.size;
    let clip = vec4(min.x, min.y, max.x, max.y);
    if surfaces.get(&art.paint).unwrap().extension.yard != clip {
        surfaces.get_mut(&art.paint).unwrap().extension.yard = clip;
    }
    let groups = editor.muster.formations();
    let focus = editor.muster_focus().and_then(|i| groups.get(i));
    let (angle, width, target) = if let Some(bay) = focus {
        (
            CLOSE_ELEVATION,
            CLOSE_WIDTH,
            vec3(bay.center.x, PICK_HEIGHT, bay.center.y),
        )
    } else {
        let view = editor.muster.view;
        (ELEVATION, view.width, view.target())
    };
    let center = area.center() + offset - game.size * 0.5;
    let pixel = game.span() / game.size.x;
    let frame = *camera
        * Transform::from_xyz(center.x * pixel, -center.y * pixel, -DEPTH)
            .with_rotation(Quat::from_rotation_x(angle))
            .with_scale(Vec3::splat(area.width() * pixel / width))
        * Transform::from_translation(-target);
    let faction = editor.faction();
    place(art.camps.bases[faction], frame);
    let on_ground = |center: Vec2, size: Vec2| {
        frame * Transform::from_xyz(center.x, 0., center.y).with_scale(vec3(size.x, 1., size.y))
    };
    // A departure can share its bay with an incoming replacement. Paint
    // the slot only once and always use its current draft status.
    for bay in editor.muster.bays() {
        let markers = match bay.mark {
            Mark::Parked => &art.camps.parked,
            Mark::Open => &art.camps.open,
            Mark::Blocked => &art.camps.blocked,
        };
        place(markers[bay.category], on_ground(bay.center, bay.size));
    }
    let animate = !game.settings.reduced_flashes;
    let leaving = editor.muster.departures().iter().filter(|_| animate);
    let live = groups.iter().map(|bay| (bay, None));
    for (bay, out) in live.chain(leaving.clone().map(|d| (&d.bay, Some(d)))) {
        if out.is_none() && leaving.clone().any(|d| d.bay.center == bay.center) {
            continue;
        }
        if bay.helicopter() {
            place(art.camps.pad, on_ground(bay.center, bay.size));
        }
        // Looking down a row from the service lane, a hull parked on our
        // side of it would sit between the lens and the selected group.
        if focus.is_some_and(|near| bay.center.y > near.center.y) {
            continue;
        }
        let mut emit = |part, pose: Transform| place(part, frame * pose);
        let (unit, ride) = group(&art.previews, faction, bay);
        if animate && (bay.arrival.is_some() || out.is_some()) {
            approach::draw(art, faction, bay, out, unit, ride, emit);
        } else {
            emit(unit.mesh, unit.pose);
            if let Some(ride) = ride {
                emit(ride.mesh, ride.pose);
            }
        }
    }
}

#[test]
fn the_armoury_shows_a_muster_even_before_inspection() {
    use crate::hud::armoury::Edit;
    use bevy::mesh::MeshTag;
    let mut app = App::new();
    let game = Game {
        room: Room::Editor,
        ..default()
    };
    // The desktop installs this requirement via VisibilityPlugin.
    app.register_required_components::<Mesh3d, Visibility>()
        .init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .init_resource::<Assets<finish::Surface>>()
        .init_resource::<Assets<Image>>()
        .insert_resource(game)
        .add_systems(Startup, setup)
        .add_systems(Update, animate);
    let starter = &catalog().starters[0];
    // One base plus one marker per category slot, even on empty drafts.
    let seventh_yard = 1 + 40;
    let airborne_yard = 1 + 47;
    let units = starter
        .cards
        .iter()
        .map(|card| {
            let lift = catalog().units[card.transport.unwrap_or(card.unit)].helicopter;
            1 + usize::from(card.transport.is_some()) + usize::from(lift)
        })
        .sum::<usize>();
    // Warm the two extra slots for the turntable, then reuse them when
    // switching between the full base and the smaller view in Inspect.
    let mut warmed = None;
    let views = (0..20).flat_map(|_| {
        [
            (Some(Edit::Inspect), units + seventh_yard, 2),
            (Some(Edit::Build), units + seventh_yard, 0),
        ]
    });
    for (action, expected, turntable) in std::iter::once((None, units + seventh_yard, 0))
        .chain(views)
        .chain([(Some(Edit::New), seventh_yard, 0)])
    {
        if let Some(edit) = action {
            app.world_mut()
                .resource_mut::<Game>()
                .armoury
                .change(edit)
                .unwrap();
        }
        app.update();
        let world = app.world_mut();
        let mut query = world.query::<(&MeshTag, &Visibility, Has<NotShadowCaster>)>();
        let mut visible = [0, 0];
        for (tag, show, unlit) in query.iter(world) {
            if *show == Visibility::Hidden {
                continue;
            }
            assert_eq!(unlit, tag.value != TAG);
            visible[usize::from(unlit)] += 1;
        }
        assert_eq!(visible, [expected, turntable]);
        let slots = world
            .query_filtered::<Entity, With<MeshTag>>()
            .iter(world)
            .count();
        let meshes = world.resource::<Assets<Mesh>>().len();
        if turntable > 0 || warmed.is_some() {
            assert_eq!(slots, units + seventh_yard + 2);
            assert_eq!(*warmed.get_or_insert(meshes), meshes);
        }
    }
    // Check the actual visible pad meshes, including helicopter transports.
    // The two maximum drafts have different pad counts in the same pool.
    let airborne = catalog()
        .divisions
        .iter()
        .position(|d| d.id == "sdf_101st_airborne")
        .unwrap();
    for (helicopters_first, count) in [(true, 22), (false, 20)] {
        let deck = crate::hud::armoury::muster::capacity::maximum(airborne, helicopters_first);
        app.world_mut().resource_mut::<Game>().armoury.stage(deck);
        app.update();
        let world = app.world_mut();
        let art = world.resource::<Art>();
        let pad = art.chassis[art.camps.pad].id();
        assert_eq!(
            world
                .query::<(&Mesh3d, &Visibility)>()
                .iter(world)
                .filter(|(mesh, visible)| mesh.id() == pad && **visible != Visibility::Hidden)
                .count(),
            count
        );
    }
    // Removing the last card must keep the lift, passengers and pad
    // visible during boarding, even though the draft is already empty.
    let mut deck = crate::hud::armoury::muster::capacity::maximum(airborne, true);
    deck.cards
        .retain(|c| c.transport.is_some_and(|id| catalog().units[id].helicopter));
    deck.cards.truncate(1);
    let mut game = app.world_mut().resource_mut::<Game>();
    game.armoury.stage(deck);
    game.armoury.change(Edit::Remove).unwrap();
    assert!(game.armoury.muster.formations().is_empty());
    let visible = |app: &mut App| {
        app.update();
        let world = app.world_mut();
        world
            .query::<(&MeshTag, &Visibility)>()
            .iter(world)
            .filter(|(tag, show)| tag.value == TAG && **show != Visibility::Hidden)
            .count()
    };
    app.world_mut()
        .resource_mut::<Game>()
        .settings
        .reduced_flashes = false;
    let boarding = visible(&mut app);
    app.world_mut()
        .resource_mut::<Game>()
        .armoury
        .muster
        .advance(2.35);
    let loaded = visible(&mut app);
    assert!(boarding > loaded && loaded > airborne_yard + 1);
    app.world_mut()
        .resource_mut::<Game>()
        .settings
        .reduced_flashes = true;
    assert_eq!(visible(&mut app), airborne_yard);
    app.world_mut()
        .resource_mut::<Game>()
        .settings
        .reduced_flashes = false;
    let mut game = app.world_mut().resource_mut::<Game>();
    let remaining = game.armoury.muster.departures()[0].remaining();
    game.armoury.muster.advance(remaining + 0.01);
    assert_eq!(visible(&mut app), airborne_yard);
    app.world_mut().resource_mut::<Game>().room = Room::Home;
    app.update();
    let world = app.world_mut();
    assert!(
        world
            .query_filtered::<&Visibility, With<MeshTag>>()
            .iter(world)
            .all(|v| *v == Visibility::Hidden)
    );
    assert_eq!(
        world.resource::<GlobalAmbientLight>().brightness,
        daylight::MENU.brightness
    );
}

#[test]
fn every_parked_model_rests_inside_its_own_pick_rectangle() {
    use isle_rules::catalog::Card;
    let mut layouts = [YardLayout::new(0), YardLayout::new(1)];
    let mut meshes = Vec::new();
    let (gallery, _) = preview::Gallery::new(|mesh| {
        meshes.push(mesh);
        meshes.len() - 1
    });
    let area = Rect::from_center_size(Vec2::ZERO, vec2(WIDTH, 28.));
    let (sin, cos) = ELEVATION.sin_cos();
    for division in &catalog().divisions {
        let faction = usize::from(division.faction != "sdf");
        for entry in &division.roster {
            let unit = &catalog().units[entry.unit];
            if unit.capacity > 0 {
                continue;
            }
            for transport in entry
                .transports
                .iter()
                .copied()
                .map(Some)
                .chain((entry.transports.is_empty() || unit.towed()).then_some(None))
            {
                let bay = Formation {
                    card: Card {
                        unit: entry.unit,
                        transport,
                        veterancy: 0,
                        quantity: 1,
                    },
                    arrival: None,
                    center: Vec2::ZERO,
                    size: vec2(4., 5.),
                };
                let projected = bay.rect(area);
                let mut footprints = Vec::new();
                let (unit_pose, ride) = group(&gallery, faction, &bay);
                let mover = ride.unwrap_or(unit_pose);
                let root = mover.pose * gallery.normalization(mover.id, faction);
                let parked = layouts[faction].parked(&bay).pose;
                assert!(
                    root.translation.abs_diff_eq(parked.translation, 0.0001),
                    "{}",
                    unit.id
                );
                assert!(root.rotation.abs_diff_eq(parked.rotation, 0.0001));
                assert!(root.scale.abs_diff_eq(parked.scale, 0.0001));
                for Parked { mesh, pose, .. } in std::iter::once(unit_pose).chain(ride) {
                    let mut ground = f32::INFINITY;
                    let mut footprint = Rect::EMPTY;
                    for v in preview::positions(&meshes[mesh]) {
                        let p = pose.transform_point(v);
                        footprint = footprint.union_point(p.xz());
                        ground = ground.min(p.y);
                        assert!(
                            projected.contains(vec2(p.x, p.z * sin - p.y * cos)),
                            "{} {p:?}",
                            unit.id
                        );
                    }
                    assert!((ground - 0.025).abs() < 0.001);
                    assert!(Rect::from_center_size(Vec2::ZERO, bay.size).contains(footprint.min));
                    assert!(Rect::from_center_size(Vec2::ZERO, bay.size).contains(footprint.max));
                    footprints.push(footprint);
                }
                if let [group, ride] = footprints.as_slice() {
                    assert_eq!(group.intersect(*ride).area(), 0.);
                }
            }
        }
    }
}

#[test]
fn removing_a_card_keeps_its_formation_only_until_it_leaves() {
    use crate::hud::armoury::Edit;
    let mut game = Game::default();
    let editor = &mut game.armoury;
    editor.change(Edit::New).unwrap();
    editor.change(Edit::Add).unwrap();
    editor.muster.settle();
    let parked = editor.muster.formations()[0].clone();
    editor.change(Edit::Remove).unwrap();
    assert!(editor.muster.formations().is_empty());
    assert_eq!(editor.muster.departures()[0].bay, parked);
    editor.muster.advance(1.);
    assert_eq!(editor.muster.departures().len(), 1);
    editor
        .muster
        .advance(editor.muster.departures()[0].remaining() + 0.01);
    assert!(editor.muster.departures().is_empty());
}

#[test]
fn an_arrival_has_time_to_reach_the_yard_from_the_gate() {
    use crate::hud::armoury::Edit;
    let mut game = Game::default();
    let editor = &mut game.armoury;
    editor.change(Edit::New).unwrap();
    editor.change(Edit::Add).unwrap();
    editor.muster.advance(1.);
    assert!(editor.muster.formations()[0].arrival.is_some());
    editor.change(Edit::Add).unwrap();
    editor.muster.advance(0.15);
    let pair = editor.muster.formations();
    assert!(pair[0].arrival.as_ref().unwrap().seconds > pair[1].arrival.as_ref().unwrap().seconds);
    let second = pair[1].clone();
    editor.change(Edit::Formation(0)).unwrap();
    editor.change(Edit::Remove).unwrap();
    let [remaining] = editor.muster.formations() else {
        panic!("only the second formation should remain");
    };
    remaining.check_same_arrival(&second);
    editor.muster.advance(remaining.duration());
    assert!(editor.muster.formations()[0].arrival.is_none());
    editor.change(Edit::Remove).unwrap();
    assert!(editor.muster.formations().is_empty());
}

#[test]
fn the_entire_yard_stays_between_the_lens_and_the_map() {
    use crate::hud::armoury::muster::MIN_WIDTH;
    let mut game = Game {
        room: Room::Editor,
        ..default()
    };
    let area = game.armoury.muster_area();
    let mesh = camp::build(0);
    let mut heights = [0_f32, 0_f32];
    for v in preview::positions(&mesh) {
        heights[0] = heights[0].min(v.y);
        heights[1] = heights[1].max(v.y);
    }
    for window in [
        vec2(800., 480.),
        vec2(1280., 720.),
        vec2(1265., 1545.),
        vec2(7680., 4320.),
    ] {
        game.size = window / game.settings.interface.scale(window);
        for (angle, width, height) in [
            (ELEVATION, WIDTH, PICK_HEIGHT),
            (ELEVATION, MIN_WIDTH, PICK_HEIGHT),
            (CLOSE_ELEVATION, CLOSE_WIDTH, PICK_HEIGHT),
        ] {
            let (sin, cos) = angle.sin_cos();
            let scale = area.width() / width * game.span() / game.size.x;
            let half = 0.5 * width * area.height() / area.width();
            // At a given height, view depth is linear between the top
            // and bottom of the panel. Bound even the tallest tree tip.
            for y in heights {
                for edge in [-half, half] {
                    let depth = DEPTH - scale * (y - height - edge * cos) / sin;
                    assert!((0.1..75.).contains(&depth), "{window:?} depth {depth}");
                }
            }
        }
    }
}

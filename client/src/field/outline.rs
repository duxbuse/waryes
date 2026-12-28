//! Only live parts placed by the filtered field renderer participate. The
//! same pool also gets reused by wrecks, the Armoury and other units.
use super::*;
use bevy::ecs::entity::EntityHashMap;
use bevy_mod_outline::{InheritOutline, OutlinePlaneDepth, OutlineVolume};

#[derive(Resource)]
pub(crate) struct Rigs {
    parts: Vec<(Entity, u32, bool)>,
    selection: Entity,
    friendly: Entity,
    attack: Entity,
}

impl Rigs {
    pub(super) fn clear(&mut self) {
        self.parts.clear();
    }

    pub(super) fn record(&mut self, g: &Game, unit: &Unit, slots: &[(Entity, usize, u32)]) {
        // Leave the smaller models and tactical counters to the existing
        // selection arcs. A two-pixel edge would swallow a narrow chassis.
        if role(unit).metres() < 5. * g.metres_per_pixel() {
            return;
        }
        let selected = unit.team == g.team() && g.selected.contains(&unit.id);
        if selected || g.cursor.is_some() {
            self.parts.extend(
                slots
                    .iter()
                    .map(|&(entity, ..)| (entity, unit.id, selected)),
            );
        }
    }
}

// Share an identity parent and a single depth plane per colour, so the
// silhouette wraps the combined hull, gun and tracks without interior seams.
// All part transforms are already in world space.
impl Rigs {
    pub(super) fn spawn(commands: &mut Commands) -> Self {
        let mut group = |colour, width| {
            commands
                .spawn((
                    Transform::IDENTITY,
                    Visibility::Inherited,
                    OutlinePlaneDepth::default(),
                    OutlineVolume {
                        visible: true,
                        width,
                        colour,
                    },
                ))
                .id()
        };
        Self {
            parts: Vec::new(),
            selection: group(Color::linear_rgb(2.2, 1.15, 0.17), 2.0),
            friendly: group(Color::linear_rgb(2.3, 2.3, 2.3), 1.8),
            attack: group(Color::linear_rgb(2.7, 0.17, 0.09), 2.2),
        }
    }
}

pub(crate) fn apply(
    mut commands: Commands,
    rigs: Res<Rigs>,
    hover: Res<hud::FieldHover>,
    camera: Single<&Transform, With<Camera3d>>,
    mut planes: Query<&mut OutlinePlaneDepth>,
    previous: Query<(Entity, &ChildOf), With<InheritOutline>>,
    mut next: Local<EntityHashMap<Entity>>,
) {
    for &(part, id, selected) in &rigs.parts {
        let parent = if selected {
            rigs.selection
        } else if let Some((_, enemy)) = hover.0.filter(|&(target, _)| target == id) {
            if enemy { rigs.attack } else { rigs.friendly }
        } else {
            continue;
        };
        next.insert(part, parent);
    }
    if !next.is_empty() {
        // The world origin can be outside the camera's near/far range at
        // the corners of a map. Keep the shared plane inside this view.
        let origin = camera.translation + camera.forward() * 10.;
        for group in [rigs.selection, rigs.friendly, rigs.attack] {
            let mut plane = planes.get_mut(group).unwrap();
            if plane.model_plane_origin != origin {
                plane.model_plane_origin = origin;
            }
        }
    }
    // Only change the hierarchy when a pooled slot changes highlights.
    for (part, parent) in &previous {
        if let Some(group) = next.remove(&part) {
            if group != parent.parent() {
                commands.entity(part).insert(ChildOf(group));
            }
        } else {
            commands.entity(part).remove::<(ChildOf, InheritOutline)>();
        }
    }
    for (part, group) in next.drain() {
        commands
            .entity(part)
            .insert((ChildOf(group), InheritOutline));
    }
}

#[test]
fn selected_rig_gets_one_outline_and_reused_parts_lose_it() {
    let mut app = App::new();
    let mut g = Game::default();
    g.launch(Room::Practice);
    g.zoom = g.max_zoom();
    g.focus_point([0., 0.]);
    let kind = catalog()
        .units
        .iter()
        .position(|data| models::classify(data) == models::Kind::Hunter)
        .unwrap();
    g.view.state.units = vec![Unit {
        id: 17,
        kind,
        hp: 18.,
        ..default()
    }];
    g.selected = vec![17];
    app.init_resource::<Assets<Mesh>>()
        .init_resource::<Assets<StandardMaterial>>()
        .init_resource::<Assets<finish::Surface>>()
        .init_resource::<Assets<Image>>()
        .insert_resource(g)
        .add_systems(Startup, setup)
        .init_resource::<hud::FieldHover>()
        .add_systems(Update, (animate, apply).chain());
    app.update();
    let world = app.world_mut();
    let mut marked = world.query_filtered::<&ChildOf, With<Mesh3d>>();
    let parents: Vec<_> = marked.iter(world).map(ChildOf::parent).collect();
    assert!(
        parents.len() >= 3,
        "hull, turret and gun must share the outline"
    );
    let gold = world.resource::<Rigs>().selection;
    let white = world.resource::<Rigs>().friendly;
    let red = world.resource::<Rigs>().attack;
    assert!(parents.iter().all(|&parent| parent == gold));
    world.resource_mut::<Game>().view.state.units[0].id = 18;
    app.update();
    assert_eq!(marked.iter(app.world()).count(), 0);

    // The same slots can be a different contact on the following snapshot.
    for (enemy, group) in [(false, white), (true, red)] {
        let mut game = app.world_mut().resource_mut::<Game>();
        game.cursor = Some(game.project([0., 0.]));
        game.view.state.units[0].team = usize::from(enemy);
        app.world_mut().resource_mut::<hud::FieldHover>().0 = Some((18, enemy));
        app.update();
        assert_eq!(
            marked
                .iter(app.world())
                .filter(|p| p.parent() == group)
                .count(),
            parents.len()
        );
    }
    // An old hover is insufficient once the filtered view drops a unit.
    app.world_mut()
        .resource_mut::<Game>()
        .view
        .state
        .units
        .clear();
    app.update();
    assert_eq!(marked.iter(app.world()).count(), 0);
}

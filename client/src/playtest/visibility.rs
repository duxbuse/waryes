//! Follow one air observer across known ground, then inspect the same
//! diagonal bearing with a detailed vehicle and a strategic symbol.
use super::*;
use bevy::time::TimeUpdateStrategy;
use std::time::Duration;

const TICKS_PER_FRAME: i32 = 8;

pub(super) fn install(app: &mut App, folder: PathBuf) {
    let mut g = app.world_mut().resource_mut::<Game>();
    g.settings = Settings::default();
    g.settings.edge = 0;
    g.settings.fog = true;
    g.launch(Room::Practice);
    g.sim = None;
    g.guidance_dismissed = true;
    g.opening_view = false;
    let unit = |kind: &str| {
        let k = catalog().units.iter().position(|v| v.id == kind).unwrap();
        let data = &catalog().units[k];
        Unit {
            id: 1,
            kind: k,
            hp: data.hp,
            ammo: data.weapons.iter().map(|w| w.ammo).collect(),
            morale: 100.,
            ..default()
        }
    };
    g.view.state.phase = Phase::Playing;
    g.view.state.units = vec![unit("sdf_falcon_gunship_rotary")];
    let centre = Vec2::from(g.atlas_position(-28., -26.));
    let bearing = Vec2::from(g.atlas_position(-40., -13.));
    g.zoom = g.zoom_for_width(6600.);
    g.focus_point(centre.into());
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
        1. / 30.,
    )))
    .add_systems(
        Update,
        (move |mut g: ResMut<Game>,
               mut index: Local<i32>,
               mut commands: Commands,
               mut exit: MessageWriter<AppExit>| {
            let f = *index - 45;
            *index += 1;
            g.view.state.tick = (*index * TICKS_PER_FRAME) as u32;
            if f < 120 {
                let u = &mut g.view.state.units[0];
                let direction = vec2(23., 4.).normalize();
                let seconds = ((f.max(0) - 60) * TICKS_PER_FRAME) as f32 / HZ as f32;
                let cruise = catalog().units[u.kind].road_mps();
                u.pos = (centre + direction * cruise * seconds).into();
                u.heading = direction.to_angle();
            } else if f == 120 {
                g.view.state.units.clear();
            } else if f == 150 {
                g.settings.fog = false;
                g.zoom = g.zoom_for_width(240.);
                g.focus_point(bearing.into());
                g.view.state.units = vec![unit("sdf_centurion_apc")];
            } else if f == 189 {
                g.zoom = g.zoom_for_width(3000.);
            }
            if f >= 150 {
                let v = vec2(1., 0.58);
                let u = &mut g.view.state.units[0];
                u.pos = (bearing + v * (f - 177) as f32).into();
                u.heading = v.to_angle();
            }
            let name = match f {
                0..120 => format!("vision-{f:03}"),
                135 => "vacated".into(),
                177 => "bearing-close".into(),
                215 => "bearing-far".into(),
                250 => {
                    exit.write(AppExit::Success);
                    return;
                }
                _ => return,
            };
            commands
                .spawn(Screenshot::primary_window())
                .observe(save_to_disk(folder.join(format!("{name}.png"))));
        })
        .before(refresh),
    );
}

//! The skimmer shell is baked by tools/scout.py. Group faces by finish so
//! the armoury and both field liveries can use the same Blender geometry.
use super::*;
use std::sync::LazyLock;

#[derive(serde::Deserialize)]
struct Surface(Vec<[f32; 3]>, Vec<[usize; 3]>);

#[derive(serde::Deserialize)]
struct Shell {
    paint: Surface,
    stripe: Surface,
    dark: Surface,
    rim: Surface,
    glass: Surface,
    steel: Surface,
}

static SCOUT: LazyLock<Shell> =
    LazyLock::new(|| serde_json::from_str(include_str!("scout.json")).expect("baked scout shell"));

impl Hull {
    pub(super) fn scout(&mut self, paint: u32, light: u32) {
        for (surface, color) in [
            (&SCOUT.paint, paint),
            (&SCOUT.stripe, BONE),
            (&SCOUT.dark, DARK),
            (&SCOUT.rim, GUNMETAL),
            (&SCOUT.steel, STEEL),
        ] {
            let Surface(vertices, triangles) = surface;
            self.facets(
                triangles.iter().map(|t| t.map(|i| Vec3::from(vertices[i]))),
                color,
            );
        }

        let Surface(vertices, triangles) = &SCOUT.glass;
        let (roof, sides): (Vec<_>, Vec<_>) = triangles
            .iter()
            .map(|t| t.map(|i| Vec3::from(vertices[i])))
            .partition(|&[a, b, c]| (b - a).cross(c - a).normalize().y > 0.85);
        self.facets(roof, 0x48859e);
        self.facets(sides, GLASS);

        // A protected rangefinder above the gimballed search camera.
        self.armour(
            vec3(1.696, 0.709, 0.),
            vec3(0.172, 0.208, 0.474),
            Quat::IDENTITY,
            0.038,
            GUNMETAL,
        );
        self.panel([1.787, 0.73, 0.], [0.031, 0.098, 0.393], DARK);
        self.panel([1.803, 0.73, 0.], [0.018, 0.042, 0.295], light);
        self.collar(vec3(1.373, 0.534, 0.), 0.164, 0.222, GUNMETAL);
        self.tube(vec3(1.519, 0.512, 0.), 0.124, 0.098, DARK);
        self.tube(vec3(1.588, 0.512, 0.), 0.029, 0.067, STEEL);
        self.tube(vec3(1.61, 0.512, 0.), 0.024, 0.047, light);
        self.radiator(vec3(-1.025, 1.07, 0.), 0.237);
        aircraft::ducts(self, Kind::Scout, paint, light);
        for side in [-1., 1.] {
            for (x, radius, length, color) in [
                (-1.36, 0.163, 0.31, GUNMETAL),
                (-1.53, 0.146, 0.065, STEEL),
                (-1.567, 0.111, 0.025, DARK),
                (-1.586, 0.078, 0.021, light),
            ] {
                self.tube(vec3(x, 0.712, 0.216 * side), length, radius, color);
            }
            // Louvres on the sloping forward intakes.
            let rake = Quat::from_rotation_y(side * 0.745) * Quat::from_rotation_z(0.117);
            let grille = vec3(0.365, 0.898, side * 0.888);
            self.plate(grille, vec3(0.48, 0.061, 0.155), rake, DARK);
            for i in -2..=2 {
                self.plate(
                    grille + rake * vec3(i as f32 * 0.081, 0.03, 0.),
                    vec3(0.036, 0.037, 0.136),
                    rake,
                    STEEL,
                );
            }
            let turn = Quat::from_rotation_y(side * 0.36);
            let rail = vec3(0.81, 0.703, 0.641 * side);
            self.armour(rail, vec3(1.44, 0.306, 0.285), turn, 0.053, paint);
            self.plate(
                rail + turn * Vec3::X * 0.718,
                vec3(0.086, 0.17, 0.208),
                turn,
                DARK,
            );
            self.plate(
                rail + turn * Vec3::X * 0.765,
                vec3(0.034, 0.086, 0.146),
                turn,
                BONE,
            );
            for x in [0.295, 0.411] {
                self.plate(
                    rail + turn * vec3(x, 0.155, 0.),
                    vec3(0.071, 0.021, 0.161),
                    turn,
                    BONE,
                );
            }
        }
    }
}

#[test]
fn scout_has_twin_swept_stabilisers_above_the_hover_pods() {
    let mesh = model(0, Kind::Scout);
    for side in [-1., 1.] {
        assert!(mesh.triangles().unwrap().any(|f| {
            f.vertices
                .iter()
                .all(|p| p.x < -0.7 && p.z * side > 0.85 && p.y > 1.29)
        }));
    }
}

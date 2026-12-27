//! Blender-baked leadwork, trim and open lanterns, scaled to the existing
//! eaves. The lamps use the same lighting pass as the windows below them.
use super::*;
use std::sync::LazyLock;

#[derive(serde::Deserialize)]
struct Roof(Vec<[f32; 3]>, Vec<[usize; 4]>);

static ROOFS: LazyLock<[Roof; 3]> =
    LazyLock::new(|| serde_json::from_str(include_str!("belfries.json")).expect("baked belfries"));

#[derive(Clone, Copy)]
pub(super) struct Belfry {
    profile: usize,
    lead: u32,
    trim: u32,
}

impl Belfry {
    pub(super) fn new(name: &str, id: usize) -> Self {
        let (profile, lead, trim) = match name {
            "Lantern Hold" | "Beacon Rock" | "Saint Orra" | "The Cloister" | "West Skell" => {
                (1, 0x418079, 0xd59847)
            }
            "The Ramparts" | "Black Rampart" | "South Bastion" | "Ferry Hold" | "Deep Watch" => {
                (2, 0x573b3f, 0xb97443)
            }
            "Lockfast" | "East Barbican" | "Bellhaven" | "High Skell" | "South Shaft" => {
                (0, 0x324362, 0x9aaabe)
            }
            _ => [
                (0, 0x373847, 0x806d59),
                (2, 0x3c4d62, 0x9c846b),
                (1, 0x904639, 0xc38954),
            ][id % 3],
        };
        Self {
            profile,
            lead,
            trim,
        }
    }

    pub(super) fn install(
        self,
        stone: &mut Batch,
        lights: &mut Batch,
        foot: Vec3,
        radius: f32,
        height: f32,
    ) {
        let Roof(points, triangles) = &ROOFS[self.profile];
        let scale = vec3(radius, height, radius);
        for &[paint, i, j, k] in triangles {
            let [a, b, c] = [i, j, k].map(|n| foot + scale * Vec3::from(points[n]));
            if paint == 2 {
                lights.tri(a, b, c, 0xffbb54);
            } else {
                stone.tri(a, b, c, [self.lead, self.trim, 0, 0x333039][paint]);
            }
        }
    }
}

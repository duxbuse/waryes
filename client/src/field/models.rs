//! Shared vertex-coloured chassis, articulated parts and stride poses.
//! No individual unit needs to allocate or rebuild geometry while moving.
use bevy::prelude::*;
use isle_rules::catalog::{AirDefence, UnitType};
use std::f32::consts::FRAC_PI_2;

mod aircraft;
pub(super) use aircraft::{fans, flight, impeller};
pub(super) mod assault;
mod motor;
pub(super) use motor::ride;
pub(super) use tanks::gun_cycle;
mod ordnance;
mod relay;
mod scout;
mod sites;
pub(super) use relay::relay;
pub(super) use sites::earthwork;
mod tanks;
mod tracks;
mod transport;
pub(super) use tracks::Tracks;
pub(super) use transport::Wheels;
mod walker;
pub(super) use walker::Walker;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Scout,
    Guard,
    Titan,
    BastionCommand,
    BastionHunter,
    BastionRotary,
    BastionSiege,
    Behemoth,
    Hunter,
    HunterCommand,
    HunterLaser,
    MissileTank,
    Squad,
    Lift,
    Jet,
    Support,
    Array,
    Battery,
    Walker,
    Carrier,
    Towed,
    TrackedAA,
    Radar,
    Base,
    FieldGun,
    SupplyTruck,
    Bike,
    JumpSquad,
}
#[cfg(test)]
pub(super) const KINDS: [Kind; 28] = [
    Kind::Scout,
    Kind::Guard,
    Kind::Titan,
    Kind::BastionCommand,
    Kind::BastionHunter,
    Kind::BastionRotary,
    Kind::BastionSiege,
    Kind::Behemoth,
    Kind::Hunter,
    Kind::HunterCommand,
    Kind::HunterLaser,
    Kind::MissileTank,
    Kind::Squad,
    Kind::Lift,
    Kind::Jet,
    Kind::Support,
    Kind::Array,
    Kind::Battery,
    Kind::Walker,
    Kind::Carrier,
    Kind::Towed,
    Kind::TrackedAA,
    Kind::Radar,
    Kind::Base,
    Kind::FieldGun,
    Kind::SupplyTruck,
    Kind::Bike,
    Kind::JumpSquad,
];

impl Kind {
    pub(super) fn squad(self) -> bool {
        matches!(self, Self::Squad | Self::JumpSquad)
    }
    /// Metres per local mesh unit. Hulls share modelling conventions, but a
    /// squad's helmet height and a crawler's wheelbase are different rulers.
    pub(super) fn metres(self) -> f32 {
        match self {
            Self::Squad | Self::JumpSquad => 1.2,
            Self::Bike => 1.,
            Self::Scout | Self::SupplyTruck => 2.1,
            Self::Guard
            | Self::Carrier
            | Self::TrackedAA
            | Self::Towed
            | Self::FieldGun
            | Self::Radar => 2.4,
            Self::Walker | Self::Support | Self::Array => 2.6,
            Self::Base => 2.4,
            Self::Behemoth => 11.5,
            Self::Battery
            | Self::Titan
            | Self::BastionCommand
            | Self::BastionHunter
            | Self::BastionRotary
            | Self::BastionSiege
            | Self::Hunter
            | Self::HunterCommand
            | Self::HunterLaser
            | Self::MissileTank => 3.,
            Self::Lift => 3.8,
            Self::Jet => 4.2,
        }
    }

    /// Use a tactical symbol when a typical hull spans less than eight pixels.
    pub(super) fn uses_icon(self, metres_per_pixel: f32) -> bool {
        self.metres() * 3.7 < 8. * metres_per_pixel
    }

    pub(super) fn altitude(self) -> f32 {
        match self {
            Self::Lift => 42.,
            Self::Jet => 64.,
            _ => 0.,
        }
    }
}

pub(super) fn classify(data: &UnitType) -> Kind {
    match data.category.as_str() {
        _ if data.helicopter => Kind::Lift,
        "AIR" => Kind::Jet,
        _ if data.id == "vanguard_plasma_mortar" => Kind::Squad,
        _ if data.skimmer() => Kind::Scout,
        _ if data.id == "vanguard_recon_bike" => Kind::Bike,
        "LOG" if data.id == "support_fob" => Kind::Base,
        "LOG" if data.supply_capacity > 0 => Kind::SupplyTruck,
        "LOG" => Kind::Support,
        "AA" => match data.air_defence {
            Some(AirDefence::Manpads) => Kind::Squad,
            Some(AirDefence::Gun) if data.can_be_transported => Kind::Towed,
            Some(AirDefence::Gun) => Kind::TrackedAA,
            _ if data.plane_sight > 0. => Kind::Radar,
            _ => Kind::Array,
        },
        "ART" if data.towed() => Kind::FieldGun,
        "ART" => Kind::Battery,
        _ if data.id.contains("_walker") || data.id.starts_with("vanguard_exo_armor") => {
            Kind::Walker
        }
        _ if data.id.starts_with("sdf_centurion") || data.id.starts_with("vanguard_heavy_ifv") => {
            Kind::Carrier
        }
        _ if data.capacity > 0 => Kind::Guard,
        "REC" if data.can_be_transported => Kind::Squad,
        "REC" => Kind::Scout,
        "TNK" => match data.id.as_str() {
            "sdf_bastion_commander" => Kind::BastionCommand,
            "sdf_bastion_mbt_hunter" => Kind::BastionHunter,
            "sdf_bastion_mbt_rotary" => Kind::BastionRotary,
            "sdf_bastion_mbt_siege" => Kind::BastionSiege,
            "sdf_behemoth" => Kind::Behemoth,
            "vanguard_hunter_tank" => Kind::Hunter,
            "vanguard_hunter_command" => Kind::HunterCommand,
            "vanguard_hunter_tank_laser" => Kind::HunterLaser,
            "vanguard_missile_tank" => Kind::MissileTank,
            _ => Kind::Titan,
        },
        "INF" if data.jump_pack() => Kind::JumpSquad,
        "INF" if data.assault_bike() => Kind::Bike,
        "INF" if data.can_be_transported => Kind::Squad,
        _ => Kind::Scout,
    }
}

// The catalogue's model_count sets damage thresholds, not a count of
// independently controlled hulls. Only squads deploy multiple figures.
pub(crate) fn deployed(unit: &UnitType) -> String {
    match classify(unit) {
        Kind::Squad | Kind::JumpSquad => {
            let n = troop_count(unit);
            format!("{n} troop{}", if n == 1 { "" } else { "s" })
        }
        Kind::Jet | Kind::Lift => "1 aircraft".into(),
        Kind::Walker => "1 walker".into(),
        Kind::Towed | Kind::FieldGun => "1 gun".into(),
        Kind::Battery if unit.id == "sdf_orbital_lance_strike" => "1 targeting station".into(),
        Kind::Battery if unit.can_be_transported => "1 mortar".into(),
        Kind::Base => "1 base".into(),
        _ => "1 vehicle".into(),
    }
}

const LIVERY: [u32; 2] = [0x3085bf, 0xcd5436];
const DARK: u32 = 0x1c222d;
const GUNMETAL: u32 = 0x364454;
const AZURE: u32 = 0x65eaff;
const EMBER: u32 = 0xff9937;
const STEEL: u32 = 0x647587;
const GLASS: u32 = 0x10334c;
const BONE: u32 = 0xfff6ca;
const MINT: u32 = 0x9effdc;
const GOLD: u32 = 0xffda90;
pub(super) const HALF_STEP: f32 = 0.28;

// UV1 carries a finish index and height in the part's own modelling space.
// All three corners carry the same index, including across mesh merges. See
// finish.wesl. No splitting a moving unit into draw calls for each material.
fn finish_index(rgb: u32) -> f32 {
    match rgb {
        STEEL | GUNMETAL | 0x607287 | 0x9fadb7 => 1.,
        DARK | 0x303743 | 0x292d35 => 2.,
        GLASS | 0x48859e | 0x275978 | 0x205676 | 0x2c6584 => 3.,
        AZURE | EMBER | MINT | GOLD => 4.,
        0x369882 | 0xd79139 | 0x2673ae | 0xb4452c => 6.,
        _ if LIVERY.contains(&rgb) => 6.,
        _ => 0.,
    }
}

#[derive(Default)]
struct Hull(Option<Mesh>);

// The foot travels backwards relative to the body while planted. The other
// foot clears the ground and comes back under the corresponding hip.
fn step(phase: Option<f32>, side: f32) -> (f32, f32) {
    let Some(t) = phase else {
        return (side * 0.48, 0.);
    };
    // A sinusoid makes a planted boot slip at the ends of the stride.
    // Match the distance driven by cadence() during the stance half.
    let cycle = (t / std::f32::consts::TAU + if side < 0. { 0.5 } else { 0. }).rem_euclid(1.);
    if cycle < 0.5 {
        (1. - 4. * cycle, 0.)
    } else {
        let u = 2. * cycle - 1.;
        (2. * u * u * (3. - 2. * u) - 1., 4. * u * (1. - u))
    }
}

impl Hull {
    /// Extrude a convex deck polygon. Mirrored armour uses the same list
    /// of corners, so restore outward winding after reflecting across Z.
    fn prism<const N: usize>(&mut self, points: [[f32; 2]; N], bottom: f32, top: f32, rgb: u32) {
        debug_assert!(N >= 3 && top > bottom);
        let mut cap = points.map(|[x, z]| vec3(x, top, z));
        if (cap[1] - cap[0]).cross(cap[2] - cap[0]).y < 0. {
            cap.reverse();
        }
        let base = cap.map(|p| p.with_y(bottom));
        let mut faces = Vec::with_capacity(4 * N - 4);
        for i in 2..N {
            faces.push([cap[0], cap[i - 1], cap[i]]);
            faces.push([base[0], base[i], base[i - 1]]);
        }
        for i in 0..N {
            let j = (i + 1) % N;
            faces.push([cap[i], base[i], base[j]]);
            faces.push([cap[i], base[j], cap[j]]);
        }
        self.facets(faces, rgb);
    }

    /// Stencil in the plane of a panel. +X points toward the nose and
    /// +Y is the outward normal. Only four triangles, even on moving parts.
    fn insignia(&mut self, centre: Vec3, rotation: Quat, length: f32, width: f32, vanguard: bool) {
        let mark = if vanguard {
            [[0.5, 0.], [-0.12, 0.5], [-0.5, 0.5], [0.12, 0.]]
        } else {
            [[0.5, 0.15], [0.5, 0.5], [-0.5, 0.5], [-0.5, 0.15]]
        };
        let lift = (width * 0.012).clamp(0.0015, 0.006);
        self.facets(
            [-1., 1.].into_iter().flat_map(|side| {
                let [a, b, c, d] =
                    mark.map(|[x, z]| centre + rotation * vec3(x * length, lift, z * width * side));
                if side > 0. {
                    [[a, c, b], [a, d, c]]
                } else {
                    [[a, b, c], [a, c, d]]
                }
            }),
            BONE,
        );
    }

    fn limb(&mut self, a: Vec3, b: Vec3, width: f32, depth: f32, rgb: u32) {
        self.plate(
            (a + b) * 0.5,
            vec3(width, a.distance(b) + 0.04, depth),
            Quat::from_rotation_arc(Vec3::Y, (b - a).normalize()),
            rgb,
        );
    }

    fn add(&mut self, mut mesh: Mesh, pose: Transform, rgb: u32) {
        let color = Color::srgb_u8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8).to_linear();
        let finish = finish_index(rgb);
        let power = if finish == 4. {
            3.6
        } else if rgb == BONE {
            1.55
        } else {
            1.
        };
        mesh.transform_by(pose);
        let positions = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        let normals = mesh
            .attribute(Mesh::ATTRIBUTE_NORMAL)
            .unwrap()
            .as_float3()
            .unwrap();
        let mut uvs = Vec::with_capacity(positions.len());
        let mut coatings = Vec::with_capacity(positions.len());
        let mut colors = Vec::with_capacity(positions.len());
        for (&[x, y, z], &[nx, up, nz]) in positions.iter().zip(normals) {
            // Keep scratches fixed through aim and recoil. Avoid stretching
            // on steep faces by projecting along the dominant normal.
            let uv = if up.abs() > nx.abs().max(nz.abs()) {
                vec2(x, z)
            } else if nz.abs() > nx.abs() {
                vec2(x, y)
            } else {
                vec2(z, y)
            };
            uvs.push((uv * 0.58).to_array());
            coatings.push([finish, y]);
            let shade = if power > 1. {
                power
            } else {
                let lift = (0.64 + 0.25 * y).clamp(0.28, 1.);
                lift * (0.86 + 0.17 * up)
            };
            colors.push([
                color.red * shade,
                color.green * shade,
                color.blue * shade,
                // Edges facing up take the most abuse. Opaque vertex alpha
                // is free for the wear mask and interpolates around curves.
                (4. * up * (1. - up)).clamp(0., 1.),
            ]);
        }
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, coatings);
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
        if let Some(body) = &mut self.0 {
            body.merge(&mesh).expect("compatible primitive meshes");
        } else {
            self.0 = Some(mesh);
        }
    }

    fn panel(&mut self, pos: [f32; 3], size: [f32; 3], rgb: u32) {
        self.plate(pos.into(), size.into(), Quat::IDENTITY, rgb);
    }

    fn plate(&mut self, p: Vec3, size: Vec3, rotation: Quat, color: u32) {
        if size.min_element() >= 0.15 && size.max_element() >= 0.55 {
            // Cut back the perimeter of each face without changing the
            // outside dimensions. The thin edge catches a moving highlight.
            let bevel = (size.min_element() * 0.16).min(0.055);
            let half = size * 0.5;
            let core = half - bevel;
            let mut faces = Vec::with_capacity(44);
            let mut face = |a: Vec3, b: Vec3, c: Vec3, normal: Vec3| {
                let tri = if (b - a).cross(c - a).dot(normal) > 0. {
                    [a, b, c]
                } else {
                    [a, c, b]
                };
                faces.push(tri.map(|v| p + rotation * v));
            };
            for [x, y, z] in [
                [Vec3::X, Vec3::Y, Vec3::Z],
                [Vec3::Y, Vec3::Z, Vec3::X],
                [Vec3::Z, Vec3::X, Vec3::Y],
            ] {
                for side in [-1., 1.] {
                    let n = x * side;
                    let mid = n * half;
                    let u = y * core;
                    let v = z * core;
                    face(mid - u - v, mid + u - v, mid + u + v, n);
                    face(mid + u + v, mid - u + v, mid - u - v, n);
                    for sign in [-1., 1.] {
                        let next = y * sign;
                        let a = mid + u * sign;
                        let b = n * core + next * half;
                        face(a - v, a + v, b + v, n + next);
                        face(b + v, b - v, a - v, n + next);
                    }
                }
            }
            for x in [-1., 1.] {
                for y in [-1., 1.] {
                    for z in [-1., 1.] {
                        let normal = vec3(x, y, z);
                        let corner = normal * core;
                        let [a, b, c] =
                            [Vec3::X, Vec3::Y, Vec3::Z].map(|axis| corner + axis * normal * bevel);
                        face(a, b, c, normal);
                    }
                }
            }
            self.facets(faces, color);
            return;
        }
        self.add(
            Cuboid::default().into(),
            Transform::from_translation(p)
                .with_rotation(rotation)
                .with_scale(size),
            color,
        );
    }

    // Custom faces follow the same indexed layout as the stock primitives.
    // Keep each triangle's vertices separate for crisp armour folds.
    fn facets(&mut self, triangles: impl IntoIterator<Item = [Vec3; 3]>, rgb: u32) {
        use bevy::mesh::{Indices, PrimitiveTopology};
        let points: Vec<_> = triangles
            .into_iter()
            .flatten()
            .map(|p| p.to_array())
            .collect();
        let n = points.len();
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
            .with_computed_flat_normals()
            .with_inserted_indices(Indices::U32((0..n as u32).collect()));
        self.add(mesh, Transform::IDENTITY, rgb);
    }

    // Keep the bevels crisp but smooth each band around its circumference.
    fn ring_band<const N: usize>(&mut self, from: &[Vec3; N], to: &[Vec3; N], color: u32) {
        use bevy::mesh::{Indices, PrimitiveTopology};
        let n = N as u32;
        let indices = (0..n)
            .flat_map(|i| {
                let j = (i + 1) % n;
                [i, j, j + n, i, j + n, i + n]
            })
            .collect();
        let positions: Vec<_> = from.iter().chain(to).map(Vec3::to_array).collect();
        let band = Mesh::new(PrimitiveTopology::TriangleList, default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
            .with_inserted_indices(Indices::U32(indices))
            .with_computed_smooth_normals();
        self.add(band, Transform::IDENTITY, color);
    }

    fn collar(&mut self, p: Vec3, radius: f32, height: f32, color: u32) {
        self.add(
            Cylinder::new(radius, height).mesh().resolution(8).build(),
            Transform::from_translation(p),
            color,
        );
    }

    // The armoury groups bodies in one mesh. On the battlefield each
    // member uses the same geometry at its own position and stride.
    fn soldiers(
        &mut self,
        paint: u32,
        light: u32,
        stride: Option<f32>,
        crouch: f32,
        jump: bool,
        positions: impl IntoIterator<Item = (f32, f32, bool)>,
    ) {
        for position in positions {
            self.trooper(paint, light, stride, crouch, jump, position);
        }
    }

    // Sloped glacis, two continuous track belts, troop hatches and a bright
    // roof stripe distinguish a tracked carrier from the four-pod crawler.
    fn carrier(&mut self, paint: u32, light: u32) {
        self.carrier_hull(paint, light, true);
    }

    fn carrier_hull(&mut self, paint: u32, light: u32, closed: bool) {
        self.panel([0., 0.52, 0.], [3.58, 0.72, 1.98], DARK);
        self.panel([-0.21, 1.04, 0.], [2.93, 0.84, 1.84], paint);
        let bow = vec3(1.45, 1., 0.);
        let rake = Quat::from_rotation_z(-0.64);
        self.plate(bow, vec3(1.03, 0.44, 1.76), rake, GUNMETAL);
        self.panel([0.06, 1.464, 0.], [0.25, 0.017, 1.82], BONE);
        self.panel([-1.68, 0.92, 0.], [0.12, 0.92, 1.44], GUNMETAL);
        self.towing_eyes(1.783, 0.48);
        // A recessed grille between the glacis lifting lugs.
        let grille = bow + rake * vec3(0.306, 0.228, 0.);
        self.plate(grille, vec3(0.24, 0.071, 0.987), rake, DARK);
        for n in -3..=3 {
            self.plate(
                grille + rake * vec3(0., 0.046, 0.136 * n as f32),
                vec3(0.192, 0.037, 0.058),
                rake,
                STEEL,
            );
        }
        for side in [-1., 1.] {
            let window = bow + rake * vec3(-0.133, 0.234, 0.38 * side);
            for (dx, h, size, color) in [
                (0., 0., vec3(0.397, 0.063, 0.7), DARK),
                (0., 0.035, vec3(0.293, 0.029, 0.622), GLASS),
                (-0.169, 0.051, vec3(0.084, 0.095, 0.723), STEEL),
                (0.14, 0.048, vec3(0.029, 0.051, 0.598), GUNMETAL),
            ] {
                self.plate(window + rake * vec3(dx, h, 0.), size, rake, color);
            }
            self.plate(
                window + rake * vec3(0.043, 0.058, side * 0.051),
                vec3(0.022, 0.022, 0.433),
                rake * Quat::from_rotation_y(-0.165 * side),
                DARK,
            );
            self.plate(
                bow + rake * vec3(0.29, 0.26, 0.64 * side),
                vec3(0.19, 0.13, 0.1),
                rake,
                STEEL,
            );
            if closed {
                // Split loading ramp, viewing ports and exposed lower hinges.
                self.panel([-1.782, 0.886, 0.34 * side], [0.103, 0.923, 0.64], paint);
                self.panel([-1.84, 1.18, 0.34 * side], [0.045, 0.148, 0.431], GLASS);
                self.panel([-1.84, 0.908, 0.108 * side], [0.059, 0.199, 0.064], STEEL);
                self.panel([-1.84, 0.48, 0.34 * side], [0.122, 0.116, 0.376], GUNMETAL);
            }
            let track = side * 1.1;
            self.panel([0., 0.93, track], [3.66, 0.19, 0.62], STEEL);
            self.panel([1.825, 0.92, track], [0.15, 0.191, 0.49], DARK);
            self.panel([1.9, 0.92, track], [0.06, 0.105, 0.36], light);
            for n in 0..6 {
                let x = n as f32 * 0.6 - 1.5;
                self.panel([x, 0.79, side * 1.4], [0.55, 0.27, 0.09], GUNMETAL);
                self.armour(
                    vec3(x, 0.827, side * 1.453),
                    vec3(0.53, 0.077, 0.242),
                    Quat::from_rotation_x(side * FRAC_PI_2),
                    0.036,
                    if n == 4 { BONE } else { paint },
                );
            }
            // A continuous fender with a narrow tread plate, a stowage lid
            // at the rear and a painted recognition band by the headlight.
            let step = side * 1.159;
            // Hold the rails close to the upper hull above the walkway.
            self.panel([-0.045, 1.339, 1.017 * side], [1.45, 0.051, 0.052], STEEL);
            for x in [-0.735, 0., 0.644] {
                self.panel([x, 1.333, 0.967 * side], [0.068, 0.086, 0.168], GUNMETAL);
            }
            self.panel([0., 1.04, step], [3.54, 0.07, 0.444], paint);
            self.panel([-0.07, 1.077, step], [1.47, 0.03, 0.26], GUNMETAL);
            self.panel([-1.32, 1.094, step], [0.79, 0.084, 0.404], GUNMETAL);
            self.panel([-1.32, 1.138, step], [0.707, 0.046, 0.346], paint);
            for x in [-1.58, -1.06] {
                self.panel([x, 1.151, step], [0.055, 0.056, 0.36], STEEL);
            }
            self.panel([0.91, 1.077, step], [0.235, 0.027, 0.428], BONE);
            // Hinged roof hatches sit below the traversing AA mount.
            let hatch = vec3(-0.62, 1.51, side * 0.47);
            self.collar(hatch, 0.36, 0.13, GUNMETAL);
            self.collar(hatch + Vec3::Y * 0.08, 0.284, 0.074, paint);
            self.panel([-0.85, 1.62, side * 0.47], [0.097, 0.095, 0.33], STEEL);
            self.carrier_fittings(side, paint);
            self.radiator(vec3(-1.33, 1.46, side * 0.41), 0.292);
        }
        self.armour(
            vec3(0.75, 1.54, 0.),
            vec3(0.94, 0.34, 1.46),
            Quat::IDENTITY,
            0.11,
            GUNMETAL,
        );
        self.panel([1.153, 1.56, 0.], [0.09, 0.084, 0.91], light);
        self.armour(
            vec3(0.75, 1.735, 0.),
            vec3(0.77, 0.09, 1.22),
            Quat::IDENTITY,
            0.03,
            paint,
        );
        for side in [-1., 1.] {
            self.panel([0.78, 1.793, 0.32 * side], [0.34, 0.055, 0.399], DARK);
            self.panel([0.682, 1.826, 0.32 * side], [0.099, 0.031, 0.292], GLASS);
            self.panel([0.923, 1.596, 0.698 * side], [0.216, 0.136, 0.071], DARK);
            self.panel([0.923, 1.606, 0.735 * side], [0.163, 0.079, 0.018], GLASS);
            self.panel([0.89, 1.82, 0.32 * side], [0.088, 0.036, 0.41], STEEL);
        }
    }

    // The original six-wheeled Black Isle rover, with a roof stripe.
    fn guard(&mut self, paint: u32) {
        self.panel([0., 0.52, 0.], [3.35, 0.39, 1.44], DARK);
        self.panel([0., 0.8, 0.], [3.22, 0.45, 1.75], paint);
        self.towing_eyes(1.66, 0.487);
        self.panel([1.611, 0.82, 0.], [0.102, 0.295, 1.52], GUNMETAL);
        self.panel([1.651, 0.62, 0.], [0.124, 0.113, 1.84], STEEL);
        for z in [-0.23, -0.08, 0.08, 0.23] {
            self.panel([1.66, 0.82, z], [0.055, 0.204, 0.07], DARK);
        }
        self.armour(
            vec3(0.3, 1.21, 0.),
            vec3(1.98, 0.45, 1.58),
            Quat::IDENTITY,
            0.125,
            GLASS,
        );
        self.plate(
            vec3(1.23, 1.21, 0.),
            vec3(0.105, 0.46, 0.08),
            Quat::from_rotation_z(0.27),
            GUNMETAL,
        );
        self.armour(
            vec3(0.22, 1.47, 0.),
            vec3(1.98, 0.15, 1.6),
            Quat::IDENTITY,
            0.048,
            paint,
        );
        self.panel([0.18, 1.548, 0.], [0.32, 0.018, 1.48], BONE);
        self.collar(vec3(0.69, 1.57, -0.27), 0.265, 0.092, GUNMETAL);
        self.collar(vec3(0.69, 1.62, -0.27), 0.204, 0.058, paint);
        self.panel([0.57, 1.65, -0.27], [0.075, 0.065, 0.22], STEEL);
        for x in [0.52, 0.66, 0.8, 0.94] {
            self.panel([x, 1.56, 0.26], [0.075, 0.063, 0.38], GUNMETAL);
        }
        for side in [-1., 1.] {
            self.cab_fittings(side, paint);
            self.panel([1.665, 0.84, 0.57 * side], [0.065, 0.16, 0.315], BONE);
            self.panel([1.668, 0.84, 0.57 * side], [0.087, 0.187, 0.036], DARK);
            // Angular shoulders extend over the front tyres.
            let rake = Quat::from_rotation_z(-0.21);
            let shoulder = vec3(1.382, 1.026, side * 0.573);
            self.armour(shoulder, vec3(0.548, 0.119, 0.593), rake, 0.029, paint);
            for i in [-1., 0., 1.] {
                self.plate(
                    shoulder + rake * vec3(i * 0.084, 0.061, 0.),
                    vec3(0.042, 0.026, 0.273),
                    rake,
                    GUNMETAL,
                );
            }
            self.panel([0.047, 1.032, side * 0.827], [1.217, 0.196, 0.127], paint);
            self.panel([-0.158, 1.068, side * 0.90], [0.22, 0.052, 0.061], GUNMETAL);
            self.panel([-1.62, 0.84, 0.57 * side], [0.06, 0.18, 0.26], 0xff5539);
            // The equipment rack also carries the field support module.
            self.panel([-1.14, 1.27, 0.39 * side], [0.81, 0.54, 0.69], GUNMETAL);
            self.panel([-1.14, 1.548, 0.39 * side], [0.85, 0.077, 0.72], paint);
            self.panel([-1.14, 1.29, 0.39 * side], [0.11, 0.61, 0.76], STEEL);
            self.panel([-1.557, 1.304, 0.39 * side], [0.038, 0.172, 0.311], DARK);
            self.panel([-1.58, 1.311, 0.39 * side], [0.05, 0.061, 0.218], STEEL);
            for x in [-0.32, 0.37, 0.79] {
                self.plate(
                    vec3(x, 1.21, 0.73 * side),
                    vec3(0.088, 0.46, 0.088),
                    Quat::from_rotation_x(-side * 0.27),
                    paint,
                );
            }
            self.panel([0., 0.89, side * 0.91], [2.858, 0.089, 0.331], GUNMETAL);
            for x in [-1.09, -0.1, 1.02] {
                self.road_wheel(x, 1.07 * side, 0.415, paint);
                self.panel([x, 0.92, side * 1.021], [0.646, 0.111, 0.306], paint);
                for end in [-1., 1.] {
                    self.plate(
                        vec3(x + end * 0.386, 0.82, side * 1.021),
                        vec3(0.226, 0.091, 0.307),
                        Quat::from_rotation_z(-end * 0.894),
                        paint,
                    );
                }
            }
        }
    }

    // Cab-over six-wheeler. Keep the load visible above the low drop sides.
    fn supply_truck(&mut self, paint: u32, light: u32) {
        self.truck_chassis(paint, light, false);
        for side in [-1., 1.] {
            self.road_wheel(-0.9, side * 1.105, 0.46, GUNMETAL);
        }
        self.drums();
        self.pallet(-1.82, 0.72);
        self.pallet(0.24, 0.85);
    }

    fn truck_chassis(&mut self, paint: u32, light: u32, extended: bool) {
        self.panel([0., 0.63, 0.], [4.78, 0.38, 1.42], DARK);
        self.panel([-0.79, 0.99, 0.], [3.31, 0.2, 2.04], GUNMETAL);
        self.panel([1.64, 1.16, 0.], [1.49, 0.62, 1.94], paint);
        self.armour(
            vec3(1.6, 1.72, 0.),
            vec3(1.46, 0.59, 1.92),
            Quat::IDENTITY,
            0.114,
            GLASS,
        );
        self.armour(
            vec3(1.6, 2.06, 0.),
            vec3(1.49, 0.18, 2.),
            Quat::IDENTITY,
            0.065,
            paint,
        );
        let rake = Quat::from_rotation_z(0.19);
        self.plate(
            vec3(2.29, 1.73, 0.),
            vec3(0.074, 0.59, 0.084),
            rake,
            GUNMETAL,
        );
        self.panel([2.249, 2.084, 0.], [0.29, 0.09, 1.39], GUNMETAL);
        // Roof escape hatch and the pressed ribs either side of it.
        self.collar(vec3(1.572, 2.17, 0.), 0.362, 0.089, GUNMETAL);
        self.collar(vec3(1.572, 2.22, 0.), 0.295, 0.052, paint);
        self.panel([1.36, 2.24, 0.], [0.084, 0.085, 0.34], STEEL);
        self.panel([2.41, 0.78, 0.], [0.19, 0.23, 2.05], STEEL);
        self.towing_eyes(2.389, 0.569);
        self.panel([2.375, 1.18, 0.], [0.052, 0.535, 1.169], STEEL);
        for y in [1.01, 1.17, 1.33] {
            self.panel([2.39, y, 0.], [0.06, 0.09, 1.12], DARK);
        }
        for side in [-1., 1.] {
            for z in [0.493, 0.682] {
                self.panel([1.572, 2.17, z * side], [0.84, 0.06, 0.066], STEEL);
            }
            let beacon = vec3(2.048, 2.166, 0.72 * side);
            self.collar(beacon, 0.112, 0.097, DARK);
            self.collar(beacon + Vec3::Y * 0.087, 0.083, 0.103, 0xff9824);
            self.panel([2.389, 1.12, side * 0.77], [0.076, 0.287, 0.36], GUNMETAL);
            self.panel([2.39, 1.12, side * 0.77], [0.09, 0.19, 0.29], light);
            self.panel([2.456, 0.793, side * 0.77], [0.144, 0.254, 0.147], DARK);
            self.plate(
                vec3(2.275, 1.73, 0.559 * side),
                vec3(0.092, 0.59, 0.1),
                rake,
                paint,
            );
            self.plate(
                vec3(1.963, 1.73, 0.9 * side),
                vec3(0.087, 0.59, 0.1),
                Quat::from_rotation_x(-side * 0.19),
                paint,
            );
            self.panel([1.11, 1.7, side * 0.861], [0.22, 0.68, 0.17], paint);
            self.panel([1.99, 1.66, side * 1.04], [0.056, 0.068, 0.4], STEEL);
            self.panel([2., 1.75, side * 1.21], [0.103, 0.27, 0.13], GUNMETAL);
            self.panel([1.7, 0.98, side * 0.92], [1.22, 0.13, 0.4], GUNMETAL);
            let out = Quat::from_rotation_y(if side > 0. { 0. } else { std::f32::consts::PI });
            self.panel(
                [1.578, 1.234, side * 0.972],
                [0.763, 0.361, 0.049],
                GUNMETAL,
            );
            self.panel([1.578, 1.234, side * 1.002], [0.702, 0.311, 0.038], paint);
            self.stencil(vec3(1.65, 1.24, side * 1.028), out, 0.195, 52);
            self.handrail(
                vec3(1.59, 0.67, side * 1.067),
                Quat::from_rotation_x(FRAC_PI_2 * side),
                0.427,
                STEEL,
            );
            self.plate(
                vec3(2.287, 1.66, 0.302 * side),
                vec3(0.055, 0.027, 0.466),
                rake * Quat::from_rotation_x(0.19 * side),
                DARK,
            );
            self.panel([1.27, 1.32, side * 1.032], [0.22, 0.054, 0.055], DARK);
            if !extended {
                self.panel([0.19, 0.68, side * 0.86], [1.01, 0.46, 0.39], STEEL);
                for x in [-0.1, 0.48] {
                    self.panel([x, 0.68, side * 0.86], [0.093, 0.49, 0.42], GUNMETAL);
                }
            }
            for x in [-1.91, 1.7] {
                self.road_wheel(x, 1.105 * side, 0.46, GUNMETAL);
            }
            self.panel([-2.406, 0.722, 0.903 * side], [0.074, 0.533, 0.43], DARK);
            self.panel([-2.45, 0.527, 0.903 * side], [0.039, 0.063, 0.398], BONE);
            self.panel([-0.79, 1.27, side * 0.97], [3.31, 0.38, 0.1], paint);
            self.panel([-0.79, 1.46, side * 0.97], [3.328, 0.069, 0.13], STEEL);
            self.panel([-2.46, 1.11, side * 0.79], [0.06, 0.14, 0.25], 0xff5539);
        }
        for x in [-2.39, 0.8] {
            self.panel([x, 1.29, 0.], [0.1, 0.41, 1.87], paint);
        }
        for z in [-0.547, 0., 0.547] {
            self.panel([-2.442, 1.287, z], [0.067, 0.383, 0.091], GUNMETAL);
            self.panel([-2.471, 1.114, z], [0.099, 0.11, 0.224], STEEL);
        }
    }

    fn drums(&mut self) {
        // The two drums stay low between the strapped pallet rows.
        for z in [-0.45, 0.45] {
            self.collar(vec3(-0.79, 1.477, z), 0.392, 0.791, 0x975036);
            for y in [1.55, 1.807] {
                self.collar(vec3(-0.79, y, z), 0.407, 0.075, 0xe2b277);
            }
            self.collar(vec3(-0.79, 1.871, z), 0.348, 0.019, 0xb66140);
            self.collar(vec3(-0.61, 1.893, z), 0.072, 0.039, STEEL);
        }
    }

    fn pallet(&mut self, x: f32, height: f32) {
        const TIMBER: u32 = 0xb48954;
        const LID: u32 = 0xd8af74;
        const BATTEN: u32 = 0x956d45;
        for z in [-0.45, 0.45] {
            self.panel([x, 1.09 + height * 0.5, z], [0.93, height, 0.82], TIMBER);
            self.panel([x, 1.13 + height, z], [0.96, 0.1, 0.85], LID);
            for dx in [-0.355, 0.355] {
                self.panel([x + dx, 1.19 + height, z], [0.083, 0.066, 0.84], BATTEN);
            }
            self.panel(
                [x + 0.19, 1.181 + height, z - 0.2],
                [0.146, 0.025, 0.215],
                0xe9d5af,
            );
        }
        self.panel([x, 1.2 + height, 0.], [0.131, 0.06, 2.08], DARK);
        for side in [-1., 1.] {
            self.panel(
                [x, 1.08 + height * 0.5, side * 1.02],
                [0.14, height + 0.25, 0.06],
                DARK,
            );
            self.panel([x, 1.25, side * 1.06], [0.18, 0.16, 0.04], STEEL);
            self.panel([x, 1.25, side * 1.086], [0.111, 0.073, 0.025], DARK);
            for offset in [-0.344, 0.344] {
                self.panel(
                    [x + offset, 1.085 + height * 0.5, 0.866 * side],
                    [0.081, height, 0.059],
                    BATTEN,
                );
            }
            self.panel(
                [x + 0.204, 0.973 + height, 0.865 * side],
                [0.176, 0.122, 0.019],
                0xe9d5af,
            );
            for offset in [-0.431, 0.431] {
                self.panel(
                    [x + offset, 1.291, side * 1.027],
                    [0.088, 0.441, 0.057],
                    GUNMETAL,
                );
            }
        }
    }

    // Heavy crawler with four articulated pods and a hexagonal power core.
    fn titan(&mut self, paint: u32, light: u32) {
        self.armour(
            vec3(0., 0.66, 0.),
            vec3(3.6, 0.72, 2.32),
            Quat::IDENTITY,
            0.,
            DARK,
        );
        self.armour(
            vec3(-0.04, 1.14, 0.),
            vec3(3.63, 0.55, 2.16),
            Quat::IDENTITY,
            0.17,
            paint,
        );
        self.bastion_glacis(paint, light);
        for side in [-1., 1.] {
            self.radiator(vec3(-1.36, 1.42, 0.33 * side), 0.264);
            self.panel([-1.78, 0.817, 0.41 * side], [0.16, 0.301, 0.522], GUNMETAL);
            self.panel([-1.87, 0.821, 0.41 * side], [0.034, 0.19, 0.417], DARK);
            let slope = Quat::from_rotation_z(-0.30);
            let mid = vec3(-1.78, 1.175, 0.35 * side);
            self.plate(mid, vec3(0.066, 0.322, 0.6), slope, DARK);
            for y in [-0.1, 0., 0.1] {
                self.plate(
                    mid + slope * vec3(-0.036, y, 0.),
                    vec3(0.066, 0.049, 0.544),
                    slope,
                    STEEL,
                );
            }
            self.bastion_pods(side, paint);
        }
        for (radius, y, color) in [
            (1.04, 1.43, GUNMETAL),
            (0.95, 1.56, paint),
            (0.84, 1.69, DARK),
            (0.81, 1.76, STEEL),
        ] {
            self.add(
                Cylinder::new(radius, 0.19).mesh().resolution(6).build(),
                Transform::from_xyz(0., y, 0.),
                color,
            );
        }
    }
}

/// A weapon station or piece of equipment, authored in chassis coordinates.
/// The gallery samples the same animation as the field in its resting pose.
pub(super) struct Detail {
    pub mesh: Mesh,
    pub slot: usize,
    pub tip: Option<Vec3>,
    pub motion: fn(&Action) -> Transform,
}

pub(super) struct Outfit {
    pub parts: Parts,
    pub details: Vec<Detail>,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Action {
    /// Seconds since a visible launch on this slot. Inactive by default.
    pub age: f32,
    pub yaw: f32,
    pub aimed: bool,
    pub pitch: f32,
    pub bank: f32,
    /// Main turret heading relative to the chassis, independent of slot yaw.
    pub turret: f32,
    pub stow: f32,
    pub land: f32,
    pub time: f32,
    pub speed: f32,
    /// Ordinal of the active launch point within the slot.
    pub index: usize,
    pub kick: f32,
    pub service: f32,
    pub distance: f32,
    pub turn: f32,
    pub load: f32,
}

impl Default for Action {
    fn default() -> Self {
        Self {
            age: 1000.,
            aimed: false,
            turret: 0.,
            stow: 0.,
            yaw: 0.,
            pitch: 0.,
            bank: 0.,
            land: 0.,
            time: 0.,
            speed: 0.,
            index: 0,
            kick: 0.,
            service: 0.,
            distance: 0.,
            turn: 0.,
            load: 1.,
        }
    }
}

/// A short strike, progressive hydraulic return and a small damped overshoot.
/// The recoil is normalised so the same curve can drive a breech and its jack.
fn stroke(age: f32, travel: f32) -> f32 {
    let t = (age / travel).clamp(0., 1.);
    if t < 0.1 {
        (FRAC_PI_2 * t * 10.).sin()
    } else {
        let u = (t - 0.1) / 0.9;
        (1. - u).powi(2) * (1. + 2. * u - 5. * u * u)
    }
}

/// Short, guided recoil with a smooth, positive stop at battery. Weapon
/// and projectile timing are still driven by the visible launch event.
fn slide_return(age: f32, travel: f32) -> f32 {
    let t = (age / travel).clamp(0., 1.);
    if t < 0.115 {
        (t * FRAC_PI_2 / 0.115).sin()
    } else {
        let u = ((t - 0.115) / 0.72).min(1.);
        (1. - u).powi(3) * (1. + 3. * u)
    }
}

/// Rotate a chassis-space mesh around its own hinge.
fn hinge(at: Vec3, rotation: Quat) -> Transform {
    Transform::from_translation(at - rotation * at).with_rotation(rotation)
}

pub(super) fn spool(age: f32) -> f32 {
    let t = (1. - age / 0.54).clamp(0., 1.);
    -std::f32::consts::TAU * 2. * t * t
}

impl Outfit {
    fn new(parts: Parts) -> Self {
        Self {
            parts,
            details: vec![],
        }
    }

    fn add(
        &mut self,
        mesh: Mesh,
        slot: usize,
        tip: Option<Vec3>,
        motion: fn(&Action) -> Transform,
    ) {
        self.details.push(Detail {
            mesh,
            slot,
            tip,
            motion,
        });
    }

    pub(super) fn assembled(self) -> Mesh {
        let mut body = self.parts.assembled();
        for mut part in self.details {
            let pose = (part.motion)(&Action::default());
            if pose.scale != Vec3::ZERO {
                part.mesh.transform_by(pose);
                body.merge(&part.mesh).expect("matching station layout");
            }
        }
        body
    }
}

pub(super) fn troop_count(u: &UnitType) -> u32 {
    if u.id.starts_with("vanguard_heavy_support_") {
        5
    } else if matches!(
        u.id.as_str(),
        "vanguard_plasma_mortar" | "vanguard_recon_sniper"
    ) {
        2
    } else {
        u.model_count.max(1)
    }
}

pub(super) struct Parts {
    pub body: Mesh,
    pub mount: Option<Mesh>,
    pub barrel: Option<Mesh>,
}

#[cfg(test)]
pub(super) fn outfit(team: usize, u: &UnitType) -> Outfit {
    field_outfit(team, u, false)
}

pub(super) fn field_outfit(team: usize, u: &UnitType, vanguard_supply: bool) -> Outfit {
    equipped(u, LIVERY[team], [AZURE, EMBER][team], vanguard_supply)
}

fn equipped(u: &UnitType, paint: u32, light: u32, vanguard_supply: bool) -> Outfit {
    let vanguard =
        u.id.starts_with("vanguard_") || (u.id.starts_with("support_") && vanguard_supply);
    let optic = if vanguard { GOLD } else { MINT };
    let kind = classify(u);
    match kind {
        Kind::Lift | Kind::Jet => aircraft::refit(u, paint, light, vanguard),
        Kind::Guard
        | Kind::Carrier
        | Kind::Support
        | Kind::SupplyTruck
        | Kind::Base
        | Kind::Radar
        | Kind::Array
        | Kind::Bike
        | Kind::Scout => motor::refit(u, kind, paint, vanguard),
        Kind::FieldGun | Kind::Battery | Kind::Towed | Kind::TrackedAA => {
            ordnance::refit(u, kind, paint, optic)
        }
        Kind::Walker => walker::refit(u, paint, optic),
        _ => tanks::refit(u, kind, paint, optic),
    }
}

pub(super) const SHOWROOM: [(u32, u32); 2] = [(0x369882, MINT), (0xd79139, GOLD)];

pub(super) fn showroom_outfit(faction: usize, u: &UnitType) -> Outfit {
    let (paint, light) = SHOWROOM[faction];
    equipped(u, paint, light, faction == 1)
}

pub(super) fn showroom_tread(faction: usize) -> Mesh {
    assault::bike_tread(SHOWROOM[faction].0)
}

pub(super) fn showroom(faction: usize, u: &UnitType) -> Mesh {
    if u.category == "RAIL" {
        let [mut engine, _, _] = rolling_stock(faction);
        for pose in engine_fans(0.) {
            let mut blades = impeller();
            blades.transform_by(pose);
            engine.merge(&blades).unwrap();
        }
        return engine;
    }
    let kind = classify(u);
    let mut body = showroom_outfit(faction, u).assembled();
    for pose in fans(kind, 0.) {
        let mut blades = impeller();
        blades.transform_by(pose);
        body.merge(&blades).unwrap();
    }
    if !u.tags.iter().any(|t| t == "off_map") {
        tracks::parked(&mut body, kind);
        transport::parked(&mut body, kind, SHOWROOM[faction].0);
    }
    body
}

#[cfg(test)]
pub(super) fn soldier(
    team: usize,
    leader: bool,
    jump: bool,
    stride: Option<f32>,
    crouch: f32,
) -> Mesh {
    let mut hull = Hull::default();
    hull.soldiers(
        LIVERY[team],
        [AZURE, EMBER][team],
        stride,
        crouch,
        jump,
        [(0., 0., leader)],
    );
    hull.0.unwrap()
}

#[cfg(test)]
pub(super) fn parts(team: usize, kind: Kind, stride: Option<f32>) -> Parts {
    painted_parts(kind, stride, LIVERY[team], [AZURE, EMBER][team])
}

/// Preview colours identify a faction before the player picks a team.
#[cfg(test)]
pub(super) fn preview(faction: usize, kind: Kind, troops: u32) -> Mesh {
    let (paint, light) = [(0x369882, 0x9effdc), (0xd79139, 0xffda90)][faction];
    if kind.squad() {
        let mut hull = Hull::default();
        let across = troops.min(3);
        // Keep the rows staggered so the rear rank is visible during the turn.
        let positions = (0..troops).map(|i| {
            let row = i / across;
            let width = (troops - row * across).min(across);
            let x = -1.38 * row as f32;
            let z = (i % across) as f32 - (width - 1) as f32 / 2.;
            (x, z * 1.32 + (row % 2) as f32 * 0.34, i == 0)
        });
        hull.soldiers(paint, light, None, 0., kind == Kind::JumpSquad, positions);
        hull.0.unwrap()
    } else {
        let mut model = painted_parts(kind, None, paint, light).assembled();
        for pose in fans(kind, 0.) {
            let mut blades = impeller();
            blades.transform_by(pose);
            model.merge(&blades).unwrap();
        }
        tracks::parked(&mut model, kind);
        transport::parked(&mut model, kind, paint);
        model
    }
}

fn painted_parts(kind: Kind, stride: Option<f32>, paint: u32, light: u32) -> Parts {
    let mut hull = Hull::default();
    let mut mount = Hull::default();
    tracks::housings(&mut hull, kind);
    match kind {
        Kind::Scout => hull.scout(paint, light),
        Kind::Guard => hull.guard(paint),
        Kind::SupplyTruck => hull.supply_truck(paint, light),
        Kind::Carrier => hull.carrier(paint, light),
        Kind::Titan
        | Kind::BastionCommand
        | Kind::BastionHunter
        | Kind::BastionRotary
        | Kind::BastionSiege
        | Kind::Behemoth
        | Kind::Hunter
        | Kind::HunterCommand
        | Kind::HunterLaser
        | Kind::MissileTank => {
            return tanks::build(kind, paint, light, hull);
        }
        Kind::Bike => hull.bike(paint, light),
        Kind::Squad | Kind::JumpSquad => hull.soldiers(
            paint,
            light,
            stride,
            0.,
            kind == Kind::JumpSquad,
            [(0., 0., true)],
        ),
        Kind::Walker => hull.0 = Some(walker::assembled(paint, light, stride)),
        Kind::Towed | Kind::TrackedAA | Kind::FieldGun | Kind::Battery => {
            return ordnance::artillery(kind, hull, paint, light);
        }
        Kind::Radar => hull.radar(&mut mount, paint, light),
        Kind::Array => hull.array(paint, light),
        Kind::Lift | Kind::Jet => return aircraft::build(kind, paint, light),
        Kind::Base => hull.depot(paint, light),
        Kind::Support => {
            hull.guard(paint);
            hull.service_rack(paint);
            // The light banks sit below the steel rails. The split frame
            // leaves a dark cooling channel between them at tactical zoom.
            hull.armour(
                vec3(-0.82, 1.815, 0.),
                vec3(1.58, 0.54, 1.65),
                Quat::IDENTITY,
                0.068,
                GUNMETAL,
            );
            hull.panel([-0.82, 2.094, 0.], [0.29, 0.059, 1.1], DARK);
            for rib in -3..=3 {
                hull.panel(
                    [-0.82, 2.128, rib as f32 * 0.145],
                    [0.254, 0.069, 0.06],
                    STEEL,
                );
            }
            for side in [-1., 1.] {
                let x = -0.82 + 0.34 * side;
                hull.panel([x, 2.112, 0.], [0.34, 0.092, 1.2], DARK);
                for dx in [-0.121, 0.121] {
                    hull.panel([x + dx, 2.16, 0.], [0.063, 0.15, 1.14], STEEL);
                }
                for z in [-0.345, 0., 0.345] {
                    hull.panel([x, 2.163, z], [0.118, 0.052, 0.222], light);
                }
                for z in [-0.534, -0.173, 0.173, 0.534] {
                    hull.panel([x, 2.177, z], [0.208, 0.094, 0.081], paint);
                }
                let end = -0.82 + 0.72 * side;
                for z in [-0.235, 0., 0.235] {
                    hull.panel([end, 1.887, z], [0.142, 0.44, 0.131], paint);
                }
                hull.panel([-0.82, 1.838, 0.792 * side], [0.88, 0.24, 0.104], paint);
            }
        }
    }
    Parts {
        body: hull.0.expect("each class has a chassis"),
        mount: mount.0,
        barrel: None,
    }
}

#[cfg(test)]
pub(super) fn model(team: usize, kind: Kind) -> Mesh {
    parts(team, kind, None).assembled()
}

impl Parts {
    fn assembled(mut self) -> Mesh {
        for part in [self.mount, self.barrel].into_iter().flatten() {
            self.body
                .merge(&part)
                .expect("compatible articulated meshes");
        }
        self.body
    }
}

#[test]
fn fortifications_keep_their_frontage_after_destruction() {
    for heavy in [false, true] {
        let intact = earthwork(heavy, false);
        let ruined = earthwork(heavy, true);
        let extent = |mesh: &Mesh| {
            let points = mesh
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
                .unwrap();
            points
                .iter()
                .map(|p| Vec3::from(*p).abs())
                .fold(Vec3::ZERO, Vec3::max)
        };
        let [a, b] = [&intact, &ruined].map(extent);
        assert!(b.y < a.y * 0.5);
        assert!((b.z - a.z).abs() < 0.5);
        assert!(a.z >= a.x);
    }
}

#[test]
fn tracked_wheeled_and_dismounted_infantry_do_not_share_models() {
    let kind = |id: &str| {
        classify(
            isle_rules::catalog::catalog()
                .units
                .iter()
                .find(|u| u.id == id)
                .unwrap(),
        )
    };
    let tracked = kind("sdf_centurion_apc");
    let wheeled = kind("sdf_wheeled_apc_mk1");
    let squad = kind("sdf_trooper");
    assert_ne!(tracked, wheeled);
    assert_ne!(tracked, squad);
    assert_ne!(wheeled, squad);
}

#[test]
fn both_sides_of_transport_running_gear_rest_on_the_ground() {
    for (kind, contact) in [
        (Kind::Guard, &[-1.09, -0.1, 1.02][..]),
        (Kind::SupplyTruck, &[-1.91, -0.9, 1.7][..]),
        (Kind::Carrier, &[-1.65, 1.65][..]),
    ] {
        let body = parts(0, kind, None).body;
        let points = body
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        assert!(points.iter().all(|p| p[1] >= -0.001));
        for side in [-1., 1.] {
            for x in contact {
                assert!(
                    points
                        .iter()
                        .any(|p| { (p[0] - x).abs() < 0.08 && p[1] < 0.001 && p[2] * side > 0.8 }),
                    "{kind:?} floats at {x} on side {side}"
                );
            }
        }
    }
}

#[test]
fn resupply_truck_has_a_distinct_long_cargo_bed() {
    let units = &isle_rules::catalog::catalog().units;
    let truck = classify(units.iter().find(|d| d.id == "support_truck").unwrap());
    assert!(
        units
            .iter()
            .filter(|d| d.supply_radius() == 0.)
            .all(|d| classify(d) != truck)
    );
    let mesh = model(0, truck);
    let points = mesh
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap();
    assert!(points.iter().any(|p| p[0] < -2. && p[1] > 1.5));
}

#[test]
fn support_lights_sit_below_their_protective_rims() {
    let roof = model(0, Kind::Support);
    let points = roof
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap();
    let bevy::mesh::VertexAttributeValues::Float32x4(colours) =
        roof.attribute(Mesh::ATTRIBUTE_COLOR).unwrap()
    else {
        panic!("missing paint")
    };
    for x in [-1.16, -0.48] {
        let mut lens = 0_f32;
        let mut guard = 0_f32;
        for (p, c) in points.iter().zip(colours) {
            if (p[0] - x).abs() < 0.24 {
                if c[2] > 1. {
                    lens = lens.max(p[1]);
                } else {
                    guard = guard.max(p[1]);
                }
            }
        }
        assert!(lens > 2. && guard > lens, "lens at {lens}, rim at {guard}");
    }
}

#[test]
fn carrier_provides_a_clear_walking_strip_above_each_track() {
    let body = parts(0, Kind::Carrier, None).body;
    for side in [-1., 1.] {
        assert!(
            body.triangles().unwrap().any(|face| {
                let [a, b, c] = face.vertices;
                [a, b, c].iter().all(|p| p.y > 1. && p.z * side > 0.92)
                    && (b - a).cross(c - a).y > 0.4
            }),
            "no continuous step over track on side {side}"
        );
    }
}

#[test]
fn logistics_roof_stripes_leave_a_gap_in_the_middle() {
    for (kind, centre, roof) in [(Kind::Support, -0.82, 2.175), (Kind::Base, -0.8, 1.84)] {
        let mesh = model(0, kind);
        for face in mesh.triangles().unwrap() {
            if face.vertices.iter().all(|v| v.y > roof + 0.001) {
                assert!(
                    face.vertices.iter().all(|v| v.x < centre)
                        || face.vertices.iter().all(|v| v.x > centre),
                    "{kind:?} has a panel bridging the roof stripes"
                );
            }
        }
    }
}

#[test]
fn planted_feet_compensate_for_body_travel_at_constant_speed() {
    use std::f32::consts::TAU;
    for side in [1., -1.] {
        let phase = if side > 0. { 0. } else { 0.5 };
        for i in 0..=8 {
            let t = i as f32 / 16.;
            let (x, lift) = step(Some((phase + t) * TAU), side);
            assert!((x + 4. * t - 1.).abs() < 1e-5 && lift < 1e-5);
        }
    }
}

#[test]
fn rifle_stays_in_front_of_the_armour_in_every_stride_pose() {
    for i in 0..super::STEPS {
        let phase = i as f32 * std::f32::consts::TAU / super::STEPS as f32;
        let mesh = soldier(0, false, false, Some(phase), 0.);
        let tip = mesh
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap()
            .iter()
            .map(|p| p[0])
            .fold(0., f32::max);
        assert!((0.85..1.15).contains(&tip), "reach {tip}");
    }
}

#[test]
fn surface_finish_is_constant_per_face_and_preserved_when_parts_merge() {
    use bevy::mesh::VertexAttributeValues;
    let mut hull = Hull::default();
    for rgb in [LIVERY[0], STEEL, DARK, GLASS, AZURE] {
        hull.panel([0., 0.5, 0.], [1.; 3], rgb);
    }
    let mesh = hull.0.unwrap();
    let Some(VertexAttributeValues::Float32x2(data)) = mesh.attribute(Mesh::ATTRIBUTE_UV_1) else {
        panic!("missing surface finishes")
    };
    let mut tags = std::collections::BTreeSet::new();
    for face in mesh
        .indices()
        .unwrap()
        .iter()
        .collect::<Vec<_>>()
        .as_chunks::<3>()
        .0
    {
        let tag = data[face[0]][0];
        assert!(face.iter().all(|&i| data[i][0] == tag));
        tags.insert(tag as u32);
    }
    assert_eq!(tags.len(), 5);
}

#[test]
fn armour_panels_catch_light_on_their_edges_without_growing() {
    let mut hull = Hull::default();
    hull.panel([0.; 3], [2., 1., 1.], STEEL);
    let mesh = hull.0.unwrap();
    let mut volume = 0.;
    for triangle in mesh.triangles().unwrap() {
        let [a, b, c] = triangle.vertices;
        assert!(a.abs().cmple(vec3(1., 0.5, 0.5)).all());
        let weight = a.dot(b.cross(c));
        assert!(weight > 0., "panel face is inside out");
        volume += weight / 6.;
    }
    assert!((1.9..1.9999).contains(&volume), "{volume}");
}

#[test]
fn every_battlefield_role_has_a_distinct_silhouette() {
    // Separate variants also need distinguishable geometry.
    let meshes: Vec<_> = KINDS.iter().map(|kind| model(0, *kind)).collect();
    let mut signatures = std::collections::HashSet::new();
    for mesh in meshes {
        let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap();
        signatures.insert(points.get_bytes().to_vec());
    }
    assert_eq!(signatures.len(), KINDS.len());
}

#[test]
fn each_team_can_render_all_chassis_as_single_meshes() {
    for team in 0..2 {
        for (index, kind) in KINDS.into_iter().enumerate() {
            assert_eq!(index, kind as usize);
            let mesh = model(team, kind);
            let count = mesh.count_vertices();
            assert!(count > 0);
            assert!(mesh.attributes().all(|(_, data)| data.len() == count));
            assert!(mesh.indices().unwrap().iter().all(|i| i < count));
        }
    }
}

#[test]
fn chassis_and_infantry_dimensions_use_the_same_metre_as_the_map() {
    for kind in KINDS {
        let body = model(0, kind);
        let points = body
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        let mut lo = Vec3::splat(f32::INFINITY);
        let mut hi = Vec3::splat(f32::NEG_INFINITY);
        for &p in points {
            lo = lo.min(p.into());
            hi = hi.max(p.into());
        }
        let size = (hi - lo) * kind.metres();
        println!(
            "{kind:?} length {:.2} m, height {:.2} m, width {:.2} m",
            size.x, size.y, size.z
        );
        assert!(size.is_finite());
        match kind {
            Kind::Squad => {
                assert!((1.7..=2.1).contains(&size.y));
                assert!(
                    size.z < 1.4,
                    "each independently placed soldier needs a single body"
                );
            }
            Kind::Bike => assert!((2.8..=3.2).contains(&size.x) && size.y < 2.),
            Kind::JumpSquad => assert!((1.9..=2.3).contains(&size.y) && size.z < 1.9),
            Kind::Walker => assert!((6.0..=10.).contains(&size.y)),
            Kind::Behemoth => assert!((53.0..=59.).contains(&size.x)),
            Kind::BastionHunter => assert!((15.0..=16.).contains(&size.x)),
            Kind::Lift | Kind::Jet => assert!((15.0..=30.).contains(&size.max_element())),
            _ => assert!((6.0..=14.).contains(&size.max_element())),
        }
    }
}

#[test]
fn air_defence_models_distinguish_towed_tracked_radar_and_foot_units() {
    let class = |id: &str| {
        classify(
            isle_rules::catalog::catalog()
                .units
                .iter()
                .find(|u| u.id == id)
                .unwrap(),
        )
    };
    assert_eq!(class("sdf_manpads"), Kind::Squad);
    let variants = [
        "sdf_skywatch",
        "sdf_skysweeper",
        "sdf_horizon",
        "sdf_cloudguard",
    ]
    .map(class);
    for (i, k) in variants.iter().enumerate() {
        assert!(!variants[..i].contains(k));
    }
}

#[test]
fn behemoth_has_its_own_hull_at_four_times_bastion_scale() {
    let hull = |id: &str| {
        let unit = isle_rules::catalog::catalog()
            .units
            .iter()
            .find(|u| u.id == id)
            .unwrap();
        let kind = classify(unit);
        let mesh = parts(0, kind, None).body;
        let positions = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap();
        let mut lo = Vec3::splat(f32::INFINITY);
        let mut hi = Vec3::splat(f32::NEG_INFINITY);
        for &p in positions.as_float3().unwrap() {
            lo = lo.min(p.into());
            hi = hi.max(p.into());
        }
        (positions.get_bytes().to_vec(), (hi - lo) * kind.metres())
    };
    let (standard, size) = hull("sdf_bastion_mbt");
    let (heavy, giant) = hull("sdf_behemoth");
    assert!(heavy != standard, "Behemoth still shares the Bastion hull");
    for factor in (giant / size).xz().to_array() {
        assert!((3.8..=4.2).contains(&factor), "{factor}x");
    }
}

#[test]
fn tank_variants_have_distinct_armoury_models() {
    let mut seen = std::collections::HashSet::new();
    for id in [
        "sdf_bastion_mbt",
        "sdf_bastion_commander",
        "sdf_bastion_mbt_hunter",
        "sdf_bastion_mbt_rotary",
        "sdf_bastion_mbt_siege",
        "sdf_behemoth",
        "vanguard_hunter_tank",
        "vanguard_hunter_command",
        "vanguard_hunter_tank_laser",
        "vanguard_missile_tank",
    ] {
        let unit = isle_rules::catalog::catalog()
            .units
            .iter()
            .find(|u| u.id == id)
            .unwrap();
        let mesh = preview(0, classify(unit), 1);
        let positions = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap();
        assert!(
            seen.insert(positions.get_bytes().to_vec()),
            "{id} repeats another tank"
        );
    }
}

#[test]
fn tank_has_a_barrel_ahead_of_the_chassis() {
    let mesh = model(0, Kind::Titan);
    let points = mesh
        .attribute(Mesh::ATTRIBUTE_POSITION)
        .unwrap()
        .as_float3()
        .unwrap();
    assert!(
        points.iter().any(|p| p[0] > 2.5 && p[1] > 1.85),
        "the main gun should extend past the tracks"
    );
}

#[test]
fn suppression_poses_lower_the_helmets_and_keep_both_feet_planted() {
    let mut last = f32::INFINITY;
    for i in 0..=super::CROUCH_STEPS {
        let m = soldier(0, false, false, None, i as f32 / super::CROUCH_STEPS as f32);
        let vertices = m
            .attribute(Mesh::ATTRIBUTE_POSITION)
            .unwrap()
            .as_float3()
            .unwrap();
        let height = vertices.iter().map(|p| p[1]).fold(0., f32::max);
        assert!(height < last);
        assert!(
            vertices
                .iter()
                .map(|p| p[1])
                .fold(f32::INFINITY, f32::min)
                .abs()
                < 0.001
        );
        last = height;
    }
    assert!(last < 1.25);
}

#[test]
fn gait_frames_alternate_grounded_feet_and_keep_the_original_height_range() {
    for kind in [Kind::Walker, Kind::Squad] {
        let mut distinct = std::collections::HashSet::new();
        for i in 0..super::STEPS {
            let phase = std::f32::consts::TAU * i as f32 / super::STEPS as f32;
            let mesh = parts(0, kind, Some(phase)).body;
            let vertices = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap();
            let points = vertices.as_float3().unwrap();
            let min = points.iter().map(|p| p[1]).fold(f32::INFINITY, f32::min);
            assert!(min.abs() < 0.001, "{kind:?} must stay on the ground");
            assert!(points.iter().flatten().all(|v| v.is_finite()));
            distinct.insert(vertices.get_bytes().to_vec());
        }
        assert_eq!(distinct.len(), super::STEPS);
    }
}

mod train;
pub(super) use train::{engine_fans, rolling_stock};

#[test]
fn shared_logistics_have_distinct_faction_silhouettes() {
    for unit in isle_rules::catalog::catalog()
        .units
        .iter()
        .filter(|u| u.id.starts_with("support_"))
    {
        let [sdf, vanguard] = [0, 1].map(|f| showroom(f, unit));
        fn positions(m: &Mesh) -> &[[f32; 3]] {
            m.attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
                .unwrap()
        }
        assert!(positions(&sdf) != positions(&vanguard), "{}", unit.id);
    }
}

#[test]
fn heavy_vehicle_optics_keep_faction_colours_on_either_team() {
    use bevy::mesh::VertexAttributeValues;
    for u in &isle_rules::catalog::catalog().units {
        if !matches!(u.category.as_str(), "TNK" | "ART") || classify(u).squad() {
            continue;
        }
        for team in 0..2 {
            let model = outfit(team, u).assembled();
            let VertexAttributeValues::Float32x4(c) =
                model.attribute(Mesh::ATTRIBUTE_COLOR).unwrap()
            else {
                unreachable!()
            };
            let (r, g, b) = if u.id.starts_with("vanguard_") {
                (255, 218, 144)
            } else {
                (158, 255, 220)
            };
            let tint = Color::srgb_u8(r, g, b).to_linear();
            let tint = vec3(tint.red, tint.green, tint.blue) * 3.6;
            assert!(
                c.iter()
                    .any(|&[x, y, z, _]| vec3(x, y, z).distance(tint) < 0.001),
                "{} on team {team}",
                u.id
            );
        }
    }
}

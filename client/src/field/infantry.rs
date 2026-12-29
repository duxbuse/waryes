//! Shared infantry kits and shoulder articulation for the field and the Armoury.
//! Poses only use visible state and slot-specific launch feedback.
use super::*;
use isle_rules::{CoverKind, catalog::UnitType};
use models::assault::{self, Harness, Kit};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
struct Loadout {
    kit: Kit,
    slot: usize,
    harness: Harness,
    vanguard: bool,
}

fn loadout(data: &UnitType, i: usize) -> Loadout {
    use Kit::*;
    let slot = data.troop_weapon(i);
    let kit = if data.commander && i >= data.weapons[0].count as usize {
        if i.is_multiple_of(2) {
            Kit::Tablet
        } else {
            Kit::Observer
        }
    } else if i > 0
        && i >= data.weapons[0].count as usize
        && data.weapons.len() == 1
        && !data.commander
    {
        match data.weapons[0].id.as_str() {
            "aa_manpads" | "sdf_manpad_missile" => MissileCarrier,
            "sdf_heavy_laser_cannon_tripod" => CellCarrier,
            _ => Loader,
        }
    } else if data.commander && i == 0 {
        Command
    } else if data.jump_pack() {
        if i == 0 { Jump } else { Charge }
    } else {
        match data.weapons[slot].id.as_str() {
            "sdf_laser_rifle" => Rifle,
            "sdf_laser_rifle_militia" => Militia,
            "sdf_heavy_laser_rifle" => Storm,
            "vanguard_kinetic_rifle" => Kinetic,
            "vanguard_kinetic_carbine" => Scout,
            "vanguard_kinetic_pistol" => Pistol,
            "sdf_sniper_rifle" | "vanguard_sniper_rifle" => Sniper,
            "aa_manpads" | "sdf_manpad_missile" => Seeker,
            "sdf_at_launcher" | "vanguard_at_launcher" => Launcher,
            "sdf_flamer" => Flame,
            "sdf_heavy_auto_cannon_tripod" | "vanguard_heavy_auto_cannon" => Auto,
            "sdf_heavy_laser_cannon_tripod" | "vanguard_heavy_laser_cannon" => Laser,
            "vanguard_fusion_gun" => Fusion,
            "vanguard_ion_rifle" => Ion,
            "sdf_infantry_mortar" => Mortar,
            "vanguard_plasma_mortar_weapon" => Plasma,
            _ => Rifle,
        }
    };
    let harness = if data.id.ends_with("_mech") || data.id.ends_with("_motorised") {
        Harness::Mechanized
    } else if data.id.ends_with("_airborne") {
        Harness::Airborne
    } else if data.id.ends_with("_reserve") {
        Harness::Reserve
    } else if data.id.ends_with("_sf") || data.id.ends_with("_recon") {
        Harness::Recon
    } else if data.id.ends_with("_assault") {
        Harness::Assault
    } else if data.id.starts_with("vanguard_") {
        Harness::Vanguard
    } else {
        Harness::Regular
    };
    Loadout {
        kit,
        slot,
        harness,
        vanguard: data.id.starts_with("vanguard_"),
    }
}

pub(super) fn body(
    team: usize,
    leader: bool,
    jump: bool,
    stride: Option<f32>,
    crouch: f32,
) -> Mesh {
    assault::body_mesh(assault::paint(team), leader, jump, stride, crouch)
}

// The weapon, support arm and headgear are shared across every torso pose.
// Each visual action has a continuous driver. Only the hand's reach and
// opening of the legs are sampled, like the existing boots.
const REACH: usize = 9;
const DEPLOY: usize = CROUCH_STEPS + 1;
struct Gear {
    plates: usize,
    heads: [usize; 2],
    arms: usize,
    tip: Vec3,
    extra: Option<usize>,
    round: Option<usize>,
}

pub(super) struct Infantry {
    kits: [HashMap<Loadout, Gear>; 2],
    teams: Vec<Vec<Loadout>>,
    exhaust: [usize; 2],
    pulse: [usize; 2],
    hose: usize,
    pub(super) roll: usize,
    fins: [usize; 2],
    offhand: [[usize; REACH]; 2],
    stands: [[[usize; DEPLOY]; 2]; 2],
}

impl Infantry {
    pub(super) fn solid(&self, mesh: usize) -> bool {
        !self.exhaust.contains(&mesh) && !self.pulse.contains(&mesh)
    }

    pub(super) fn new(store: &mut impl FnMut(Mesh) -> usize) -> Self {
        let teams: Vec<Vec<_>> = catalog()
            .units
            .iter()
            .map(|u| {
                if models::classify(u).squad() {
                    (0..u.troop_count() as usize)
                        .map(|i| loadout(u, i))
                        .collect()
                } else {
                    Vec::new()
                }
            })
            .collect();
        let kits = std::array::from_fn(|team| {
            let mut kits = HashMap::new();
            let mut plates = HashMap::new();
            let paint = assault::paint(team);
            for entry in teams.iter().flatten() {
                kits.entry(*entry).or_insert_with(|| {
                    let (mesh, tip) =
                        assault::arms(entry.kit, entry.harness, entry.vanguard, paint);
                    Gear {
                        plates: *plates
                            .entry((entry.harness, entry.vanguard, entry.kit.shoulder_tube()))
                            .or_insert_with(|| {
                                store(assault::plates(
                                    entry.harness,
                                    entry.vanguard,
                                    entry.kit.shoulder_tube(),
                                    paint.0,
                                ))
                            }),
                        heads: [false, true].map(|leader| {
                            store(assault::head(
                                entry.kit,
                                entry.harness,
                                entry.vanguard,
                                leader,
                                paint,
                            ))
                        }),
                        arms: store(mesh),
                        round: entry
                            .kit
                            .mortar()
                            .then(|| store(assault::mortar_round(entry.kit, paint.1))),
                        tip,
                        extra: assault::equipment(entry.kit, entry.harness, paint).map(&mut *store),
                    }
                });
            }
            kits
        });
        let exhaust = std::array::from_fn(|team| store(assault::exhaust(team)));
        // Reuse a canvas roll from the field kit, centred on its own
        // axle so it can tumble independently of the shoulder harness.
        let mut roll =
            assault::equipment(Kit::Militia, Harness::Regular, assault::paint(0)).unwrap();
        roll.transform_by(Transform::from_xyz(0.306, 0.001, 0.));
        Self {
            kits,
            teams,
            exhaust,
            roll: store(roll),
            hose: store(assault::hose()),
            fins: std::array::from_fn(|team| store(assault::fins(assault::paint(team)))),
            pulse: std::array::from_fn(|team| store(assault::pulse(team))),
            offhand: std::array::from_fn(|team| {
                std::array::from_fn(|i| {
                    store(assault::offhand(
                        assault::paint(team).0,
                        i as f32 / (REACH - 1) as f32,
                    ))
                })
            }),
            stands: std::array::from_fn(|team| {
                [false, true].map(|mortar| {
                    std::array::from_fn(|i| {
                        store(assault::stand(
                            mortar,
                            i as f32 / (DEPLOY - 1) as f32,
                            assault::paint(team).0,
                        ))
                    })
                })
            }),
        }
    }
}

fn stance(kit: Kit) -> f32 {
    f32::from(kit.mortar() || kit.heavy() || kit.loader() || kit == Kit::Sniper)
}

pub(super) fn deploys_at_rest(data: &UnitType) -> bool {
    stance(loadout(data, 0).kit) > 0.
}

fn brace(kit: Kit, index: usize) -> f32 {
    // Stagger the two launcher heights to leave both sight lines clear.
    if kit == Kit::Launcher && index > 0 {
        1.
    } else {
        stance(kit)
    }
}

impl Loadout {
    // The regular files shoulder their rifles after the halt. Scouts keep
    // a near-horizontal ready hold while irregulars sling them lower.
    fn looseness(self) -> f32 {
        if self.kit == Kit::Storm {
            return match self.harness {
                Harness::Airborne => 0.29,
                Harness::Mechanized => 0.57,
                _ => 0.43,
            };
        }
        if self.kit == Kit::Militia && self.harness == Harness::Mechanized {
            return 1.19;
        }
        if self.kit == Kit::Militia || self.harness == Harness::Reserve {
            1.62
        } else if matches!(
            self.harness,
            Harness::Recon | Harness::Airborne | Harness::Assault
        ) || matches!(self.kit, Kit::Command | Kit::Sniper)
        {
            0.43
        } else if self.harness == Harness::Mechanized {
            0.77
        } else {
            1.
        }
    }
    fn observer_sweep(self, cycle: f32) -> f32 {
        if self.vanguard {
            0.314 * cycle
        } else {
            0.17 * cycle
        }
    }
    fn carry(self) -> f32 {
        match self.kit {
            Kit::Seeker if self.vanguard => 0.377,
            Kit::Seeker => 0.224,
            Kit::Storm if self.harness == Harness::Airborne => 0.039,
            Kit::Storm if self.harness == Harness::Mechanized => -0.179,
            Kit::Launcher => 0.082,
            Kit::Auto | Kit::Laser | Kit::Mortar | Kit::Plasma => 0.,
            Kit::Jump | Kit::Charge => -0.095,
            Kit::Pistol => -0.424,
            Kit::Sniper => -0.061,
            Kit::Flame | Kit::Fusion | Kit::Ion => -0.161,
            _ => -0.219 * self.looseness(),
        }
    }
}

fn head_pose(kit: Kit, anchor: Transform, look: f32, pitch: f32, lower: f32) -> Transform {
    let neck = anchor.transform_point(vec3(0.041, 0.239, 0.));
    let (yaw, elevation) = match kit {
        Kit::Observer => (look, pitch),
        Kit::Tablet => (0.25 * look, -0.651 + pitch),
        Kit::Mortar | Kit::Plasma => (-0.143 * lower, -0.281 + 0.373 * lower),
        _ if kit.loader() => (look * 0.4, -0.224 - 0.267 * lower),
        _ => (look, pitch - 0.4 * lower),
    };
    Transform::from_translation(neck)
        .with_rotation(Quat::from_rotation_y(yaw) * Quat::from_rotation_z(elevation))
}

fn shoulders(rig: &Rig, frame: usize, jump: bool) -> Transform {
    let stride = rig
        .strides
        .and_then(|first| frame.checked_sub(first))
        .filter(|i| *i < STEPS)
        .map(|i| TAU * i as f32 / STEPS as f32);
    let crouch = rig
        .crouches
        .and_then(|first| frame.checked_sub(first))
        .map_or(0., |i| (i + 1) as f32 / CROUCH_STEPS as f32);
    assault::shoulders(stride, crouch, jump)
}

fn arms_pose(
    loadout: Loadout,
    anchor: Transform,
    action: models::Action,
    aim: f32,
    cycle: f32,
    lower: f32,
) -> Transform {
    let kit = loadout.kit;
    let shoulder = anchor.translation;
    if kit.mortar() {
        // Full knee puts the footplate exactly on the soil. The tube and
        // folded bipod travel in the same hand on the march.
        let raised = (shoulder.y - 0.84).max(0.);
        let mut at = shoulder;
        at.y = 0.822 + raised + 0.015 * action.kick;
        return Transform::from_translation(at)
            .with_rotation(Quat::from_rotation_z((-0.49 + 0.08 * cycle) * raised));
    }
    if kit == Kit::Observer {
        return Transform::from_translation(shoulder)
            .with_rotation(Quat::from_rotation_y(loadout.observer_sweep(cycle)));
    }
    if kit == Kit::Tablet {
        let tilt = if loadout.vanguard { 0.226 } else { 0.107 };
        return Transform::from_translation(shoulder).with_rotation(
            Quat::from_rotation_z(tilt * cycle) * Quat::from_rotation_x(0.113 * cycle),
        );
    }
    if kit.loader() {
        let handoff = if kit == Kit::MissileCarrier && loadout.vanguard {
            0.593
        } else if kit == Kit::MissileCarrier {
            0.38
        } else {
            0.61
        };
        return Transform::from_translation(shoulder).with_rotation(
            Quat::from_rotation_y(-0.236 * lower)
                * Quat::from_rotation_z(handoff * lower + 0.059 * cycle),
        );
    }
    // Mass, slide travel and climb are independent. Recoil acts along
    // the barrel, including when tracking an aircraft at high elevation.
    let (travel, climb, cant) = match kit {
        Kit::Auto => (0.077, 0.057, 0.194),
        Kit::Laser => (0.038, 0.028, 0.162),
        Kit::Seeker if loadout.vanguard => (0.074, 0.153, 0.211),
        Kit::Seeker | Kit::Launcher => (0.057, 0.117, 0.133),
        Kit::Command | Kit::Kinetic if loadout.vanguard => (0.078, 0.138, 0.26),
        Kit::Storm if loadout.harness == Harness::Mechanized => (0.021, 0.024, 0.255),
        Kit::Militia if loadout.harness == Harness::Mechanized => (0.048, 0.132, 0.413),
        Kit::Pistol | Kit::Jump | Kit::Charge => (0.055, 0.288, 0.624),
        Kit::Flame => (0.023, 0.033, 0.187),
        Kit::Sniper => (0.081, 0.071, 0.263),
        Kit::Storm | Kit::Ion => (0.034, 0.046, 0.36),
        Kit::Fusion => (0.076, 0.103, 0.223),
        Kit::Militia => (0.059, 0.171, 0.54),
        _ => (0.042, 0.081, 0.39),
    };
    let loose = if kit.heavy() {
        0.
    } else {
        (1. - aim) * loadout.looseness()
    };
    // SDF stocks pivot up against a heavy shoulder stop. Vanguard slides
    // travel straight back along the bore. Both respect the same shot clock.
    let (travel, climb, swing) = if loadout.vanguard {
        (travel * 1.31, climb * 0.49, 0.034)
    } else {
        (travel, climb * 1.13, 0.083)
    };
    let shoulder_tube = kit.shoulder_tube();
    let pitch = loadout.carry() * (1. - aim)
        + action.pitch.clamp(-0.46, 1.18) * aim
        + climb * action.kick
        + cycle * swing * loose
        + lower * if shoulder_tube { -0.353 } else { 0.251 };
    let yaw = if shoulder_tube {
        0.
    } else {
        (if loadout.vanguard {
            0.126 + cycle * 0.025
        } else {
            0.219 + cycle * 0.088
        }) * loose
    };
    let turn = Quat::from_rotation_y(yaw)
        * Quat::from_rotation_z(pitch)
        * Quat::from_rotation_x(-cant * lower);
    let pivot = if kit.heavy() {
        vec3(0.472, -0.048, 0.118)
    } else if shoulder_tube {
        assault::TUBE_SADDLE
    } else {
        Vec3::ZERO
    };
    let sight = if kit.two_handed() && !kit.heavy() {
        0.057 * aim
    } else {
        0.
    };
    Transform::from_translation(
        shoulder + Vec3::Y * sight + pivot - turn * (pivot + Vec3::X * action.kick * travel),
    )
    .with_rotation(turn)
}

fn kit_pose(kit: Kit, anchor: Transform, slash: f32, cycle: f32) -> Transform {
    if kit.jump() || kit.mortar() {
        let pivot = Vec3::Z * 0.222;
        let strike = if kit.mortar() {
            Quat::from_rotation_y(0.133 * slash)
                * Quat::from_rotation_z(0.832 * slash + 0.06 * cycle * (1. - slash))
        } else {
            Quat::from_rotation_z(0.13 * cycle + slash)
        };
        return Transform::from_translation(anchor.translation + pivot - strike * pivot)
            .with_rotation(strike);
    }
    anchor
}

fn pack_fins(anchor: Transform, flight: f32) -> Transform {
    anchor
        * Transform::from_xyz(-0.321, 0.088, 0.)
            .with_rotation(Quat::from_rotation_z(-0.64 * flight))
}

fn feed_hose(anchor: Transform, gun: Transform) -> [Transform; 3] {
    let tank = anchor.transform_point(vec3(-0.334, -0.281, 0.161));
    let grip = gun.transform_point(vec3(0.406, -0.093, 0.157));
    let low = tank + vec3(0.077, -0.161, 0.187);
    let turn = grip.lerp(low, 0.46) + vec3(0.154, -0.139, 0.081);
    [(tank, low), (low, turn), (turn, grip)].map(|(a, b)| {
        Transform::from_translation(a)
            .with_rotation(Quat::from_rotation_arc(Vec3::Y, (b - a).normalize()))
            .with_scale(vec3(1., a.distance(b), 1.))
    })
}

// The static preview merges a formation once. Arriving squads use the same
// pieces and attachment points individually, sharing legs between loadouts
// and keeping weapons, packs and helmets independent of the gait sample.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(super) enum ParadePart {
    Body {
        leader: bool,
        jump: bool,
        step: Option<usize>,
        crouch: usize,
    },
    Plates(Harness, bool, bool),
    Head(Kit, Harness, bool, bool),
    Arms(Kit, Harness, bool),
    Stand(bool, usize),
    Pack(Kit, Harness),
    Round(Kit),
    Hose,
    Fins,
}

impl ParadePart {
    pub(super) fn mesh(self, faction: usize) -> Option<Mesh> {
        use ParadePart::*;
        let paint = [(0x369882, 0x9effdc), (0xd79139, 0xffda90)][faction];
        Some(match self {
            Body {
                leader,
                jump,
                step,
                crouch,
            } => assault::body_mesh(
                paint,
                leader,
                jump,
                step.map(stride_angle),
                crouch as f32 / CROUCH_STEPS as f32,
            ),
            Plates(harness, vanguard, tube) => assault::plates(harness, vanguard, tube, paint.0),
            Head(kit, harness, vanguard, leader) => {
                assault::head(kit, harness, vanguard, leader, paint)
            }
            Arms(kit, harness, vanguard) => {
                let (mut arms, _) = assault::arms(kit, harness, vanguard, paint);
                if kit.two_handed() {
                    arms.merge(&assault::offhand(paint.0, 0.)).unwrap();
                }
                arms
            }
            Stand(mortar, open) => {
                assault::stand(mortar, open as f32 / CROUCH_STEPS as f32, paint.0)
            }
            Pack(kit, harness) => assault::equipment(kit, harness, paint)?,
            Round(kit) => assault::mortar_round(kit, paint.1),
            Hose => assault::hose(),
            Fins => assault::fins(paint),
        })
    }
}

fn stride_angle(step: usize) -> f32 {
    TAU * step as f32 / STEPS as f32
}

pub(super) const PARADE_FILES: usize = 3;

pub(super) fn parade_slot(i: usize, count: usize) -> Vec3 {
    let row = i / PARADE_FILES;
    let width = (count - row * PARADE_FILES).min(PARADE_FILES);
    let z = (width - 1) as f32 * 0.5 - (i % PARADE_FILES) as f32;
    vec3(
        -1.45 * row as f32 + 0.086 * (i as f32 * 2.4).sin(),
        0.,
        z * 1.32 + (row % 2) as f32 * 0.34,
    )
}

pub(super) fn parade_member(
    data: &UnitType,
    i: usize,
    step: Option<usize>,
    settled: f32,
    mut place: impl FnMut(ParadePart, Transform),
) {
    use ParadePart::*;
    let count = data.troop_count() as usize;
    let loadout = loadout(data, i);
    let Loadout {
        kit,
        harness,
        vanguard,
        ..
    } = loadout;
    let jump = kit.jump();
    let crouch = (brace(kit, i) * settled * CROUCH_STEPS as f32).round() as usize;
    let angle = step.map(stride_angle);
    let anchor = assault::shoulders(angle, crouch as f32 / CROUCH_STEPS as f32, jump);
    let phase = (i as f32 * 2.4).sin();
    let cycle = angle.map_or(phase, f32::sin);
    let body = Transform::from_translation(parade_slot(i, count))
        .with_rotation(Quat::from_rotation_y(phase * 0.17 * settled));
    place(
        Body {
            leader: i == 0,
            jump,
            step,
            crouch,
        },
        body,
    );
    place(
        Plates(harness, vanguard, kit.shoulder_tube()),
        body * anchor,
    );
    place(
        Head(kit, harness, vanguard, i == 0),
        body * head_pose(kit, anchor, 0.17 * phase, 0., 0.),
    );
    let gun = arms_pose(loadout, anchor, models::Action::default(), 0., cycle, 0.);
    place(Arms(kit, harness, vanguard), body * gun);
    if kit.heavy() || kit.mortar() {
        let stand = if kit.mortar() {
            gun
        } else {
            Transform::from_translation(anchor.translation)
        };
        place(Stand(kit.mortar(), crouch), body * stand);
    }
    let equipment = body * kit_pose(kit, anchor, 0., cycle);
    place(Pack(kit, harness), equipment);
    if kit.mortar() {
        place(Round(kit), equipment);
    }
    if kit == Kit::Flame {
        for section in feed_hose(anchor, gun) {
            place(Hose, body * section);
        }
    }
    if harness == Harness::Assault {
        place(Fins, body * pack_fins(anchor, 0.));
    }
}

pub(super) fn preview(faction: usize, data: &UnitType) -> Mesh {
    let mut result: Option<Mesh> = None;
    for i in 0..data.troop_count() as usize {
        parade_member(data, i, None, 1., |part, at| {
            let Some(mut mesh) = part.mesh(faction) else {
                return;
            };
            mesh.transform_by(at);
            if let Some(model) = &mut result {
                model.merge(&mesh).unwrap();
            } else {
                result = Some(mesh);
            }
        });
    }
    result.unwrap()
}

pub(super) type Figure = (usize, Transform, Option<(usize, Vec3)>, bool);

pub(super) struct Performance {
    fire: [models::Action; 3],
    shooter: [Option<usize>; 3],
    flight: f32,
    swing: f32,
}

// The rules fire by weapon slot. Route one visible shot to one surviving
// bearer of that weapon, cycling through each gun on successive launches.
// The crew, observers and soldiers still inside a transport never fire.
fn shooters(
    roster: &[Loadout],
    fire: &[models::Action; 3],
    visible: impl Fn(usize) -> bool,
) -> [Option<usize>; 3] {
    std::array::from_fn(|slot| {
        let mut eligible = roster.iter().enumerate().filter_map(|(i, entry)| {
            (entry.slot == slot && entry.kit.fires() && visible(i)).then_some(i)
        });
        let count = eligible.clone().count();
        eligible.nth(fire[slot].index % count.max(1))
    })
}

impl Infantry {
    pub(super) fn performance(
        &self,
        g: &Game,
        u: &Unit,
        visible: impl Fn(usize) -> bool,
    ) -> Performance {
        let fire = std::array::from_fn(|slot| {
            if slot < catalog().units[u.kind].weapons.len() {
                motion::action(g, u, slot, u.heading)
            } else {
                models::Action::default()
            }
        });
        let swing = if fire[1].age < 0.53 {
            let t = fire[1].age / 0.53;
            -1.43 * (t * PI * 1.65).sin() * (1. - t)
        } else if u.close.engaged {
            0.53 * (fire[1].time * 8.3).sin()
        } else {
            0.
        };
        Performance {
            shooter: shooters(&self.teams[u.kind], &fire, |i| {
                visible(i) && u.shelter.get(i).is_none_or(|man| !man.low)
            }),
            fire,
            flight: u.close.flight_ticks as f32 / isle_rules::JUMP_TICKS as f32,
            swing,
        }
    }
}

pub(super) struct Member<'a> {
    pub pose: &'a motion::Pose,
    pub phase: f32,
    pub body: Transform,
    pub rig: &'a Rig,
    pub index: usize,
    pub settled: f32,
    pub duck: f32,
    pub landing: f32,
}

fn handling(phase: isle_rules::WeaponPhase, shot: models::Action, looseness: f32) -> (f32, f32) {
    use isle_rules::WeaponPhase::*;
    let (focus, service) = match phase {
        Aiming(t) => ((t * (3.45 - 0.95 * looseness)).min(1.), 0.),
        Ready | Firing { .. } => (1., 0.),
        Reloading(t) => {
            let hand = ((t - 0.056) / 0.867).clamp(0., 1.);
            (0., (PI * hand).sin().max(0.))
        }
        _ => (0., 0.),
    };
    let hold = ((0.46 - shot.age) * 4.).clamp(0., 1.);
    // A fresh launch always starts on the bore, even when the rules have
    // already advanced into the next reload on that same frame.
    (focus.max(hold), service * (1. - hold))
}

fn energy(kit: Kit, tip: Vec3, shot: models::Action, aim: f32) -> Option<Transform> {
    let radius = match kit {
        Kit::Storm => 0.054,
        Kit::Laser => 0.083,
        Kit::Fusion => 0.098,
        Kit::Ion => 0.063,
        Kit::Flame => 0.035,
        Kit::Plasma => 0.076,
        _ => return None,
    };
    let flare = (1. - shot.age * 4.2).max(0.);
    let intensity = 0.38 + 0.46 * aim + 0.79 * flare + 0.069 * (shot.time * 17.).sin();
    let r = intensity * radius;
    let offset = if kit == Kit::Flame {
        vec3(-0.008, -0.089, 0.)
    } else {
        Vec3::ZERO
    };
    let tilt = if kit == Kit::Plasma {
        FRAC_PI_2 - assault::MORTAR_TILT
    } else {
        0.
    };
    Some(
        Transform::from_translation(tip + offset)
            .with_rotation(Quat::from_rotation_z(tilt))
            .with_scale(vec3(r * (0.47 + 1.61 * flare), r, r)),
    )
}

impl Infantry {
    pub(super) fn figures(
        &self,
        u: &Unit,
        action: &Performance,
        m: Member<'_>,
    ) -> impl Iterator<Item = Figure> + use<> {
        let loadout = self.teams[u.kind][m.index];
        let Loadout { kit, slot, .. } = loadout;
        let gear = &self.kits[u.team][&loadout];
        let jump = kit.jump();
        let mut shot = action.fire[slot];
        let selected = action.shooter[slot] == Some(m.index);
        let loose = loadout.looseness();
        if !selected {
            shot.kick = 0.;
            if kit.fires() {
                shot.age = 1000.;
            }
        }
        let phase = u.weapon_phase(slot);
        let (aim, lower) = handling(phase, shot, loose);
        let aim = aim * (1. - m.duck);
        let t = shot.time;
        let rate = if loadout.vanguard && (kit == Kit::Observer || kit == Kit::Seeker) {
            1.91
        } else {
            1.01 + loose * 0.29
        };
        let scan = (t * rate + m.phase).sin();
        let watch = (1. - aim) * 0.18 * (loose * scan + m.phase.cos());
        let shift = ((t * 0.72 + m.phase).sin() * 3. - 2.).clamp(0., 1.) * 0.58 * (1. - aim);
        let brace = brace(kit, m.index) * m.settled;
        let landing = m.landing;
        let crouch = brace
            .max(shift)
            .max(m.duck)
            .max(landing)
            .max(f32::from(u.close.planting > 0));
        let (mut part, mut body) = m.pose.infantry(u, m.body, m.rig, m.phase, watch, crouch);
        // Turn the body to the actual bearing before raising the weapon.
        // Arms, head, weapon stand and the launch point now agree on yaw.
        if shot.aimed && kit.fires() {
            let target = m.body.rotation * Quat::from_rotation_y(-shot.yaw);
            body.rotation = body.rotation.slerp(target, aim);
        }
        let flight = if jump {
            (action.flight * PI).sin().max(0.)
        } else {
            0.
        };
        if jump && action.flight > 0. {
            part = m.rig.crouches.unwrap() + ((flight * 3.).round() as usize).min(CROUCH_STEPS - 1);
            body.rotation *= Quat::from_rotation_z(-0.47 * flight)
                * Quat::from_rotation_x(0.147 * flight * m.phase.cos());
        } else if landing > 0.18 && part > m.rig.body && part <= m.rig.body + STEPS {
            // Horizontal speed still includes the approach. Plant the boots
            // for the compression before returning to the running cycle.
            let step = (landing * CROUCH_STEPS as f32).round() as usize;
            part = m.rig.crouches.unwrap() + step - 1;
        }
        let walking = part > m.rig.body && part <= m.rig.body + STEPS;
        if !walking
            && kit.fires()
            && !kit.heavy()
            && !kit.mortar()
            && aim > 0.
            && let Some(man) = u.shelter.get(m.index)
            && !man.low
            && matches!(
                man.cover,
                Some(CoverKind::Wall | CoverKind::Tree | CoverKind::Wreck)
            )
        {
            // Shift onto the outside boot while leaning around hard cover.
            // The head, weapon and actual muzzle all follow the same pose.
            let side = if m.index.is_multiple_of(2) { -1. } else { 1. };
            let boot = Vec3::Z * (0.126 * side);
            let lean = Quat::from_rotation_x(side * 0.16 * aim * m.settled);
            body.translation += body.rotation * (body.scale * (boot - lean * boot));
            body.rotation *= lean;
        }
        let anchor = shoulders(m.rig, part, jump);
        let breath = (t * 2.6 + m.phase).sin();
        let cycle = if walking {
            let stride = TAU * (part - m.rig.body - 1) as f32 / STEPS as f32;
            let sway = stride.sin();
            // Keep the loaded foot still as the shoulders roll over it.
            // Scouts travel level while militia lean into each stride.
            let pivot = Vec3::Z * 0.126 * sway.signum();
            let transfer = if loadout.vanguard {
                0.022 * sway
            } else {
                0.053 * sway * (1.42 - 0.42 * sway * sway)
            };
            let roll = Quat::from_rotation_x(transfer * loose * (1. - aim));
            body.translation += body.rotation * (body.scale * (pivot - roll * pivot));
            body.rotation *= roll;
            sway
        } else if kit == Kit::Observer {
            scan
        } else {
            0.28 * breath
        };
        let look = if kit == Kit::Observer {
            loadout.observer_sweep(cycle)
        } else {
            let sweep = if loadout.vanguard {
                (2.17 * scan).tanh() * 0.27
            } else {
                0.243 * scan
            };
            (1. - aim) * (sweep + 0.094 * (t * 3.2 + m.phase).sin())
        };
        let pitch = if kit == Kit::Observer {
            0.
        } else {
            aim * shot.pitch.clamp(-0.46, 0.85) + 0.036 * cycle * loose + 0.31 * flight
        };
        let head = body * head_pose(kit, anchor, look, pitch, lower);
        let local = arms_pose(loadout, anchor, shot, aim, cycle, lower);
        let gun = body * local;
        let tip = gun.transform_point(gear.tip);
        let hand = kit.two_handed().then(|| {
            let reach = (lower * (REACH - 1) as f32).round() as usize;
            (self.offhand[u.team][reach], gun, None, false)
        });
        let support = (kit.heavy() || kit.mortar()).then(|| {
            let step = (m.settled * (DEPLOY - 1) as f32).round() as usize;
            let mesh = self.stands[u.team][usize::from(kit.mortar())][step];
            let at = if kit.mortar() {
                gun
            } else {
                body * Transform::from_translation(anchor.translation)
            };
            (mesh, at, None, false)
        });
        let extra = gear.extra.map(|mesh| {
            let arc = if kit == Kit::Charge {
                let progress = u.close.planting as f32 / isle_rules::PLANT_TICKS as f32;
                0.89 * (progress * PI).sin() - 0.52 * flight
            } else if kit.mortar() {
                lower
            } else {
                action.swing + 0.73 * flight - 0.43 * landing
            };
            let pose = body * kit_pose(kit, anchor, arc, cycle);
            (mesh, pose, None, false)
        });
        let round = gear.round.and_then(|mesh| {
            let mut pose = kit_pose(kit, anchor, lower, cycle);
            if let isle_rules::WeaponPhase::Reloading(progress) = phase {
                // Hold over the bore, release tail-first, and return empty.
                if (0.49..0.62).contains(&progress) {
                    pose = kit_pose(kit, anchor, 1., 0.);
                    let fall = ((progress - 0.49) / 0.13).powi(2);
                    pose.translation -=
                        Quat::from_rotation_z(-assault::MORTAR_TILT) * Vec3::Y * 0.306 * fall;
                } else if (0.62..0.936).contains(&progress) {
                    return None;
                }
            }
            Some((mesh, body * pose, None, false))
        });
        let hose = (kit == Kit::Flame).then(|| feed_hose(anchor, local));
        let fins = (loadout.harness == Harness::Assault).then(|| {
            (
                self.fins[u.team],
                body * pack_fins(anchor, flight),
                None,
                false,
            )
        });
        let exhaust = (jump && action.flight > 0.).then(|| {
            let pulse = 0.8 + 0.143 * (t * 41. + m.phase).cos() + 0.08 * (t * 17.).sin();
            let origin = anchor * Transform::from_xyz(-0.321, -0.307, 0.);
            let jets = origin.with_scale(vec3(1., pulse, 1.));
            (self.exhaust[u.team], body * jets, None, false)
        });
        let glow = energy(kit, gear.tip, shot, aim)
            .map(|light| (self.pulse[u.team], gun * light, None, false));
        [
            Some((part, body, None, true)),
            Some((gear.plates, body * anchor, None, false)),
            Some((gear.heads[usize::from(m.index == 0)], head, None, false)),
            Some((gear.arms, gun, selected.then_some((slot, tip)), false)),
            hand,
            support,
            round,
            extra,
            exhaust,
            glow,
            fins,
        ]
        .into_iter()
        .flatten()
        .chain(hose.into_iter().flatten().map({
            let mesh = self.hose;
            move |at| (mesh, body * at, None, false)
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unit(id: &str) -> &'static UnitType {
        catalog().units.iter().find(|u| u.id == id).unwrap()
    }

    #[test]
    fn the_shot_comes_from_the_rifleman_who_has_risen_from_cover() {
        use isle_rules::SoldierPose;
        let mut u = Unit {
            kind: catalog()
                .units
                .iter()
                .position(|d| d.id == "sdf_trooper")
                .unwrap(),
            morale: 100.,
            ..default()
        };
        let mut count = 0;
        let mut store = |_: Mesh| {
            count += 1;
            count - 1
        };
        let rig = Rig::infantry(0, false, false, &mut store);
        let gear = Infantry::new(&mut store);
        let team = &gear.teams[u.kind];
        let last = team
            .iter()
            .rposition(|entry| entry.kit == Kit::Rifle)
            .unwrap();
        u.shelter = vec![
            SoldierPose {
                pos: u.pos,
                cover: Some(CoverKind::Tree),
                low: true,
            };
            team.len()
        ];
        u.shelter[last].low = false;
        let mut action = gear.performance(&Game::default(), &u, |_| true);
        let slot = team[last].slot;
        assert_eq!(action.shooter[slot], Some(last));
        action.fire[slot].age = 0.;
        action.fire[slot].aimed = true;
        let pose = motion::Pose::at(&u, Vec2::ZERO);
        let render = |index, duck| {
            let member = Member {
                index,
                duck,
                settled: 1.,
                landing: 0.,
                pose: &pose,
                phase: 0.,
                rig: &rig,
                body: Transform::IDENTITY,
            };
            gear.figures(&u, &action, member).collect::<Vec<_>>()
        };
        let low = render(last - 1, 1.);
        let high = render(last, 0.);
        assert_eq!(low[0].0, rig.crouches.unwrap() + CROUCH_STEPS - 1);
        assert_eq!(high[0].0, rig.body);
        assert!(high[2].1.translation.y > low[2].1.translation.y + 0.28);
        assert!(high[0].1.rotation.x.abs() > 0.05);
        assert!(low.iter().all(|x| x.2.is_none()));
        assert!(high.iter().any(|x| x.2.is_some()));
    }

    #[test]
    fn jump_touchdown_bends_the_knees_even_after_a_fast_descent() {
        let mut count = 0;
        let mut store = |_: Mesh| {
            count += 1;
            count - 1
        };
        let rig = Rig::infantry(0, true, true, &mut store);
        let gear = Infantry::new(&mut store);
        let u = Unit {
            kind: catalog().units.iter().position(|d| d.jump_pack()).unwrap(),
            morale: 100.,
            ..default()
        };
        let mut pose = motion::Pose::at(&u, Vec2::ZERO);
        pose.advance(&u, Vec2::X * 2., 0.05);
        assert!(pose.travel().0 > 0.08);
        let action = gear.performance(&Game::default(), &u, |_| true);
        let body = |landing| {
            let member = Member {
                index: 0,
                settled: 0.,
                duck: 0.,
                pose: &pose,
                phase: 0.,
                rig: &rig,
                body: Transform::IDENTITY,
                landing,
            };
            gear.figures(&u, &action, member).next().unwrap().0
        };
        assert_eq!(body(1.), rig.crouches.unwrap() + CROUCH_STEPS - 1);
        assert!(body(0.) < rig.crouches.unwrap());
    }

    #[test]
    fn braced_operators_plant_the_front_boot_and_trail_a_knee() {
        for kit in [Kit::Laser, Kit::Mortar, Kit::Sniper, Kit::Loader] {
            let mesh = body(0, false, false, None, stance(kit));
            let feet = mesh
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
                .unwrap();
            let ground = |x: f32| feet.iter().any(|p| p[1] < 0.01 && (p[0] - x).abs() < 0.13);
            assert!(
                ground(-0.39) && ground(0.39),
                "{kit:?} needs a wide base of support"
            );
        }
    }

    #[test]
    fn only_a_visible_operator_takes_each_shot_and_a_new_shot_overrides_reload() {
        let team = unit("vanguard_heavy_support_auto");
        let roles: Vec<_> = (0..5).map(|i| loadout(team, i)).collect();
        let mut fire = [models::Action::default(); 3];
        for i in 0..8 {
            fire[0].index = i;
            assert_eq!(
                shooters(&roles, &fire, |_| true),
                [Some(i % 4), Some(4), None]
            );
            assert_eq!(
                shooters(&roles, &fire, |j| j == 2 || j == 3),
                [Some(2 + i % 2), None, None]
            );
        }
        let reload = isle_rules::WeaponPhase::Reloading(0.5);
        assert!(handling(reload, fire[0], 1.).1 > 0.98);
        fire[0].age = 0.;
        assert_eq!(handling(reload, fire[0], 1.), (1., 0.));
    }

    #[test]
    fn armour_and_doctrine_change_handling_even_for_the_same_role() {
        let action = models::Action {
            speed: 0.73,
            time: 1.2,
            kick: 0.641,
            ..default()
        };
        let handling = |id: &str| {
            let role = loadout(unit(id), 0);
            arms_pose(role, Transform::IDENTITY, action, 0.25, 0.5, 0.19)
        };
        for (a, b) in [
            ("sdf_militia", "sdf_militia_motorised"),
            ("sdf_stormtrooper", "sdf_stormtrooper_mech"),
            ("sdf_stormtrooper", "sdf_stormtrooper_airborne"),
            ("sdf_stormtrooper_airborne", "sdf_stormtrooper_mech"),
            ("sdf_command_squad", "vanguard_command_squad"),
            ("sdf_manpads", "vanguard_manpads"),
            ("sdf_manpads_sf", "vanguard_manpads_sf"),
            ("sdf_manpads_reserve", "vanguard_manpads_reserve"),
        ] {
            assert_ne!(handling(a), handling(b), "{a} and {b} move identically");
        }
    }

    #[test]
    fn training_changes_the_carry_and_the_time_to_acquire_a_sight_picture() {
        let elite = loadout(unit("sdf_trooper_airborne"), 1);
        let line = loadout(unit("sdf_trooper"), 1);
        let militia = loadout(unit("sdf_militia"), 1);
        let focus = |kit: Loadout| {
            handling(
                isle_rules::WeaponPhase::Aiming(0.2),
                default(),
                kit.looseness(),
            )
            .0
        };
        assert!(elite.carry() > line.carry() && line.carry() > militia.carry());
        assert!(focus(elite) > focus(line) && focus(line) > focus(militia));
    }

    #[test]
    fn crew_served_weapons_fold_for_transport_and_open_to_ground_level() {
        let paint = assault::paint(0);
        for id in [
            "sdf_hwt_lascannon",
            "sdf_mortar_team",
            "vanguard_plasma_mortar",
        ] {
            let role = loadout(unit(id), 0);
            let mortar = role.kit.mortar();
            let anchor = assault::shoulders(None, 1., false);
            let gun = arms_pose(role, anchor, default(), 0., 0., 0.);
            let mount = if mortar {
                gun
            } else {
                Transform::from_translation(anchor.translation)
            };
            let minimum = |stage: f32| {
                assault::stand(mortar, stage, paint.0)
                    .attribute(Mesh::ATTRIBUTE_POSITION)
                    .unwrap()
                    .as_float3()
                    .unwrap()
                    .iter()
                    .map(|p| mount.transform_point(Vec3::from(*p)).y)
                    .fold(f32::INFINITY, f32::min)
            };
            assert!(minimum(1.).abs() < 0.003, "{id} deployed");
            assert!(
                minimum(0.) > if mortar { 0.01 } else { 0.43 },
                "{id} carried"
            );
            if mortar {
                let hand = kit_pose(role.kit, anchor, 1., 0.);
                let (_, tip) = assault::arms(role.kit, role.harness, role.vanguard, paint);
                let bore = gun.transform_point(tip);
                let round = assault::mortar_round(role.kit, paint.1);
                let points = round
                    .attribute(Mesh::ATTRIBUTE_POSITION)
                    .unwrap()
                    .as_float3()
                    .unwrap();
                assert!(
                    points
                        .iter()
                        .any(|p| hand.transform_point((*p).into()).distance(bore) < 0.048)
                );
            }
        }
    }

    #[test]
    fn each_specialist_carries_the_weapon_on_the_card() {
        for (id, expected) in [
            ("sdf_manpads", Kit::Seeker),
            ("sdf_hwt_lascannon", Kit::Laser),
            ("sdf_hwt_heavy_bolter", Kit::Auto),
            ("sdf_mortar_team", Kit::Mortar),
            ("vanguard_plasma_mortar", Kit::Plasma),
            ("vanguard_recon_sniper", Kit::Sniper),
            ("vanguard_infantry_ion", Kit::Ion),
            ("vanguard_infantry_fusion", Kit::Fusion),
            ("vanguard_jetpack_squad", Kit::Jump),
            ("sdf_command_squad", Kit::Command),
        ] {
            assert_eq!(loadout(unit(id), 0).kit, expected, "{id}");
        }
        for id in ["vanguard_command_squad", "sdf_command_squad"] {
            let data = unit(id);
            assert_eq!((0..8).filter(|&i| loadout(data, i).kit.fires()).count(), 4);
        }
        for (id, kit, n) in [
            ("sdf_engineer", Kit::Flame, 2),
            ("sdf_trooper", Kit::Launcher, 1),
        ] {
            let data = unit(id);
            assert_eq!((0..8).filter(|i| loadout(data, *i).kit == kit).count(), n);
        }
    }

    #[test]
    fn support_weapons_keep_their_own_operator_and_ammunition_carrier() {
        let support = unit("vanguard_heavy_support_laser");
        let slots: Vec<_> = (0..support.troop_count())
            .map(|i| loadout(support, i as usize).slot)
            .collect();
        assert_eq!(slots, [0, 0, 0, 0, 1]);
        for id in [
            "sdf_manpads_sf",
            "vanguard_manpads",
            "sdf_hwt_heavy_bolter",
            "sdf_hwt_lascannon",
        ] {
            assert!(loadout(unit(id), 1).kit.loader());
        }
        assert_eq!(loadout(unit("sdf_hwt_missile"), 1).kit, Kit::Launcher);
    }

    #[test]
    fn preview_kits_have_ground_contact_and_finite_geometry() {
        for unit in &catalog().units {
            if !models::classify(unit).squad() {
                continue;
            }
            let mesh = preview(0, unit);
            let positions = mesh
                .attribute(Mesh::ATTRIBUTE_POSITION)
                .unwrap()
                .as_float3()
                .unwrap();
            assert!(
                positions
                    .iter()
                    .all(|p| p[1] >= -0.001 && Vec3::from(*p).is_finite()),
                "{}",
                unit.id
            );
            assert!(positions.iter().any(|p| p[1].abs() < 0.001), "{}", unit.id);
        }
    }

    #[test]
    fn gunner_raises_the_bore_and_recoil_travels_back_from_the_target() {
        let anchor = assault::shoulders(None, 0., false);
        for kit in [Kit::Rifle, Kit::Launcher, Kit::Sniper, Kit::Auto] {
            let loadout = Loadout {
                kit,
                harness: Harness::Regular,
                slot: 0,
                vanguard: false,
            };
            let (_, tip) = assault::arms(kit, Harness::Regular, false, assault::paint(0));
            let aim = models::Action {
                pitch: 0.36,
                ..default()
            };
            let fired = models::Action { kick: 0.8, ..aim };
            let point = |action, focus| {
                arms_pose(loadout, anchor, action, focus, 0., 0.).transform_point(tip)
            };
            let ready = point(aim, 1.);
            assert!(ready.y > point(aim, 0.).y);
            assert!(point(fired, 1.).x < ready.x - 0.02);
        }
    }

    #[test]
    fn a_whole_section_keeps_one_shadow_per_figure_and_a_tip_for_each_gun() {
        let mut count = 0;
        let mut store = |_: Mesh| {
            count += 1;
            count - 1
        };
        let rigs = [false, true].map(|jump| Rig::infantry(0, true, jump, &mut store));
        let gear = Infantry::new(&mut store);
        let mut pose = Performance {
            shooter: [None; 3],
            fire: [models::Action::default(); 3],
            flight: 0.,
            swing: 0.,
        };
        for (kind, data) in catalog()
            .units
            .iter()
            .enumerate()
            .filter(|(_, data)| models::classify(data).squad())
        {
            let u = Unit {
                kind,
                morale: 100.,
                ..default()
            };
            let body = motion::Pose::at(&u, Vec2::ZERO);
            let rig = &rigs[usize::from(data.jump_pack())];
            pose.shooter = shooters(&gear.teams[kind], &pose.fire, |_| true);
            let mut slots = [false; 3];
            for index in 0..data.troop_count() as usize {
                let member = Member {
                    index,
                    settled: 1.,
                    duck: 0.,
                    landing: 0.,
                    pose: &body,
                    phase: 0.,
                    rig,
                    body: Transform::IDENTITY,
                };
                let mut contacts = 0;
                for (_, transform, tip, shadow) in gear.figures(&u, &pose, member) {
                    assert!(transform.translation.is_finite() && transform.rotation.is_finite());
                    contacts += usize::from(shadow);
                    if let Some((slot, point)) = tip {
                        slots[slot] = true;
                        assert!(point.is_finite() && point.y > 0., "{}", data.id);
                    }
                }
                assert_eq!(contacts, 1, "{}", data.id);
            }
            for (slot, weapon) in data.weapons.iter().enumerate() {
                if !weapon.tags.iter().any(|tag| tag == "melee") && Some(slot) != data.sticky_slot()
                {
                    assert!(slots[slot], "{} lacks {}", data.id, weapon.id);
                }
            }
        }
    }
}

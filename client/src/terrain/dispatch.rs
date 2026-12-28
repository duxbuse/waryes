//! Regional silhouettes at reinforcement yards. Keep every loading bay on
//! its registered shed and retire all the fixtures when the shed falls.
use super::*;

pub(super) struct Shed {
    pub base: Vec3,
    pub width: f32,
    pub metal: u32,
    pub front: f32,
    pub seed: u32,
}

impl Board {
    pub(super) fn dispatch_shed(&self, geo: &mut Geometry, shed: Shed) {
        let Shed {
            base,
            width: w,
            metal,
            front,
            seed,
        } = shed;
        let mesh = &mut geo.land;
        let u = self.scale.recip();
        let at = |x, y, z| base + vec3(x, y, z * front) * u;
        let light = mix(metal, 0xeee1bd, 0.36);
        let shadow = tint(metal, 0.65);
        let count = (w / 22.).floor() as i32;
        let colour = [0xbe8941, 0x85a7af, 0xe4933b, 0x96362b, 0xceaa74][self.id];
        let dark = 0x373942;
        for i in 0..count {
            let x = w * ((i as f32 + 0.5) / count as f32 - 0.5);
            mesh.block(at(x, 5., 27.3), vec3(13., 13., 1.5) * u, dark);
            let height = if (seed >> i) & 1 == 0 { 6. } else { 10. };
            mesh.block(
                at(x, 11. - height * 0.5, 28.2),
                vec3(11.4, height, 0.8) * u,
                light,
            );
            mesh.block(at(x, 13., 30.), vec3(15., 1.4, 8.) * u, colour);
            if (seed >> i) & 3 == 0 {
                geo.fire
                    .block(at(x, 12., 29.), vec3(4., 0.56, 0.7) * u, 0xfbc381);
            }
        }
        let roof = |mesh: &mut Batch, x: f32, span: f32, h: f32| {
            for sign in [-1., 1.] {
                let a = at(x - span * 0.51, 18.8, sign * 29.);
                let b = at(x + span * 0.51, 18.8, sign * 29.);
                let p = at(x - span * 0.51, h, 0.);
                let q = at(x + span * 0.51, h, 0.);
                if sign * front > 0. {
                    mesh.quad(a, b, q, p, metal)
                } else {
                    mesh.quad(b, a, p, q, light)
                }
            }
            for sign in [-1., 1.] {
                let x = x + sign * span * 0.51;
                let [a, b] = [front * sign * 29., -front * sign * 29.].map(|z| at(x, 18., z));
                mesh.tri(a, b, at(x, h, 0.), shadow);
            }
            mesh.block(at(x, h, 0.), vec3(span + 1., 1.1, 1.8) * u, light);
        };
        match self.id {
            0 => {
                // Barrel storage and a raised granary ventilator.
                roof(mesh, 0., w, 29.);
                if w > 76. {
                    mesh.block(at(0., 29., 0.), vec3(w * 0.66, 5., 9.) * u, 0x554539);
                    mesh.block(at(0., 32., 0.), vec3(w * 0.7, 1.9, 13.) * u, 0x9d4a2d);
                }
                for i in 0..3 {
                    let p = at(w * 0.27 - i as f32 * 9., -3., -34.);
                    mesh.taper(p, 4. * u, 4. * u, 12. * u, 7, 0xab956e);
                    mesh.taper(p + Vec3::Y * 12. * u, 4.2 * u, 0., 2. * u, 7, 0x624636);
                }
            }
            1 => {
                // Segmented blue hangar shells on the air freight side.
                for j in 0..8 {
                    let profile = |k: i32, x| {
                        let a = k as f32 * std::f32::consts::PI / 8.;
                        at(x, 18. + 14. * a.sin(), 28. * a.cos())
                    };
                    let x = w * 0.508;
                    let [a, b, c, d] = [
                        profile(j, -x),
                        profile(j, x),
                        profile(j + 1, x),
                        profile(j + 1, -x),
                    ];
                    if front > 0. {
                        mesh.quad(a, b, c, d, metal)
                    } else {
                        mesh.quad(d, c, b, a, metal)
                    }
                    mesh.tri(a, d, at(-x, 18., 0.), shadow);
                    mesh.tri(c, b, at(x, 18., 0.), shadow);
                }
                mesh.block(at(0., 32., 0.), vec3(w * 0.92, 1.3, 6.) * u, 0x8da8b4);
            }
            2 => {
                // Dry stores have pitched roofs and a daylight monitor.
                // A single scrubber leaves one bay for the extraction plant.
                let bay = ((seed ^ (seed >> 16)) % 7 + (w / 17.) as u32) % 7;
                if bay >= 5 {
                    roof(mesh, 0., w * 0.98, 27.);
                    let span = w * if bay == 5 { 0.68 } else { 0.42 };
                    mesh.block(at(0., 27.1, 0.), vec3(span, 5., 12.) * u, 0x38464c);
                    mesh.block(
                        at(0., 29.9, 0.),
                        vec3(span + 3., 1.4, 15.) * u,
                        if bay == 5 { light } else { 0x9a5033 },
                    );
                    return;
                }
                let twin = bay < 2;
                let hand = if bay == 3 { -1. } else { 1. };
                if !twin {
                    let x = -hand * w * 0.27;
                    mesh.block(at(x, 21.4, 0.), vec3(w * 0.3, 6.2, 29.) * u, shadow);
                    mesh.block(at(x, 24.7, 0.), vec3(w * 0.32, 1.2, 30.) * u, light);
                    for z in [-9., 0., 9.] {
                        mesh.block(at(x, 25.4, z), vec3(w * 0.23, 0.6, 5.2) * u, dark);
                    }
                    // Feed and return ducts disappear into both housings.
                    for z in [-5., 5.] {
                        let paint = if bay == 4 { 0xc77642 } else { light };
                        mesh.block(at(0., 21., z), vec3(w * 0.46, 4., 3.5) * u, paint);
                    }
                }
                for side in [-1., 1.] {
                    if !twin && side != hand {
                        continue;
                    }
                    let colour = if side > 0. { 0xb8643f } else { 0x828082 };
                    let p = at(w * 0.23 * side, 18., 0.);
                    let r = if twin {
                        (w * 0.2).min(20.)
                    } else {
                        (w * 0.24).min(22.)
                    } * u;
                    mesh.taper(p, r, r, 12. * u, 12, colour);
                    mesh.taper(p + Vec3::Y * 12. * u, r, r * 0.86, 2. * u, 12, light);
                    if side == hand && seed & 1 == 1 {
                        for i in 0..4 {
                            mesh.taper(
                                p + Vec3::Y * (14. + i as f32 * 6.) * u,
                                3.8 * u,
                                3.8 * u,
                                6. * u,
                                7,
                                if i % 2 == 0 { 0x863c2d } else { 0xc4b89e },
                            );
                        }
                    }
                }
            }
            3 => {
                roof(mesh, 0., w, 34.);
                for i in 0..count {
                    let x = w * ((i as f32 + 0.5) / count as f32 - 0.5);
                    mesh.block(at(x, 29., -15.), vec3(10., 3., 10.) * u, 0x4d5964);
                    mesh.block(at(x, 31., -15.), vec3(7.8, 1.2, 7.8) * u, 0x992f27);
                }
            }
            _ => {
                roof(mesh, 0., w, 29.);
                for side in [-1., 1.] {
                    let p = at((w * 0.5 - 8.) * side, 13., -15.);
                    mesh.taper(p, 10. * u, 10. * u, 18. * u, 8, 0x918168);
                    mesh.taper(p + Vec3::Y * 18. * u, 12. * u, 1. * u, 16. * u, 8, 0x484d5b);
                    mesh.taper(p + Vec3::Y * 34. * u, 1.4 * u, 0., 5. * u, 5, 0xdb9943);
                }
            }
        }
    }
}

impl Board {
    // Break the outline of the depot with an irregular belt of windbreaks
    // and the waiting vehicles on the two dispatch ramps.
    pub(super) fn marshalling(&self, geo: &mut Geometry, origin: Vec2, side: f32) {
        let u = self.scale.recip();
        let front = if origin.y < 0. { 1. } else { -1. };
        let seed = woods::pattern((origin * 12.).as_ivec2());
        let regional = [0x647537, 0x486248, 0x614a36, 0x475a5a, 0x586138][self.id];
        let mesh = &mut geo.land;
        for wing in [1., -1.] {
            let at = |x, z| origin + vec2(x * side, z * wing) * u;
            let x_start = if wing == front { 85. } else { 310. };
            for i in 0..44 {
                let key = woods::pattern(ivec2(seed as i32, i * wing as i32));
                let x = x_start + 9.2 * i as f32;
                let z = 525. + woods::byte(key, 0) * 46. + 28. * (x * 0.018).sin();
                let p = at(x, z);
                if self.shore(p) < 0.12
                    || self.rail_intersects(
                        Rect::from_center_size(p * self.scale, Vec2::splat(14.)),
                        0.,
                    )
                    || near_lane(self.map, p * self.scale, true, 12.)
                    || near_lane(self.map, p * self.scale, false, 12.)
                    || key % 6 < 2
                {
                    continue;
                }
                self.thicket(mesh, p, (6. + woods::byte(key, 1) * 8.) * u, key);
                if key & 1 == 0 {
                    self.plant_tree(
                        mesh,
                        p,
                        (21. + woods::byte(key, 2) * 12.) * u,
                        10. * u,
                        regional,
                        if self.id == 3 {
                            Species::Spruce
                        } else {
                            Species::Poplar
                        },
                    );
                }
            }
            let wing_key = woods::pattern(ivec2(seed as i32, wing as i32));
            let x = if woods::byte(wing_key, 1) > 0.5 {
                210.
            } else {
                354.
            };
            for i in 0..8 {
                let s = woods::pattern(ivec2(wing_key as i32, i));
                if s % 5 < 2 {
                    continue;
                }
                let p = at(x + 46. + 34. * i as f32, 72.);
                let base = point(p, self.surface(p));
                let colour = [0xb45d36, 0xc18d40, 0x517574, 0x747f80][(s & 3) as usize];
                mesh.block(base + Vec3::Y * 1.4 * u, vec3(8., 4.2, 21.) * u, 0x353237);
                mesh.block(
                    base + vec3(0., 4.8, -7. * wing) * u,
                    vec3(7.8, 5., 6.6) * u,
                    colour,
                );
                mesh.block(
                    base + vec3(0., 5.7, -10.4 * wing) * u,
                    vec3(6.8, 2., 0.6) * u,
                    0x38474a,
                );
                mesh.block(
                    base + vec3(0., 4.8, 4. * wing) * u,
                    vec3(8., 6., 14.) * u,
                    mix(0xc9c8b4, colour, 0.48),
                );
            }
        }
    }
}

#[test]
fn basin_dispatch_roofs_mix_warehouses_and_single_and_twin_scrubbers() {
    let board = Board::new(2);
    for width in [36., 44., 72., 144., 195.] {
        let mut types = std::collections::BTreeSet::new();
        for seed in 0..16 {
            let mut g = Geometry::default();
            board.dispatch_shed(
                &mut g,
                Shed {
                    base: Vec3::ZERO,
                    width,
                    metal: 0x515d64,
                    front: if seed & 1 == 0 { 1. } else { -1. },
                    seed,
                },
            );
            let mut drums = std::collections::BTreeSet::new();
            for tri in g.land.points.as_chunks::<3>().0 {
                let points = tri.map(|p| Vec3::from(p) * board.scale);
                for p in points {
                    if p.y > 18. {
                        assert!(
                            p.x.abs() <= width * 0.51 + 0.1 && p.z.abs() <= 29.01,
                            "roof overhang {p}"
                        );
                    }
                }
                // Horizontal fan caps each share a central hub.
                if points.iter().all(|p| (p.y - 32.).abs() < 0.01) {
                    drums.insert(points[0].x.round() as i32);
                }
            }
            types.insert(drums.len());
        }
        assert_eq!(types.into_iter().collect::<Vec<_>>(), [0, 1, 2]);
    }
}

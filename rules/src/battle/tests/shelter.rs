use super::*;

fn wreck_lane() -> State {
    let mut s = tactical_fixture(&["sdf_trooper", "sdf_bastion_mbt"]);
    s.units[0].pos = [-2107., 0.];
    s.units[0].hp = s.units[0].data().hp;
    s.units[1].pos = [-2000., 0.];
    s.units[1].team = 1;
    s.units[1].owner = 1;
    for u in &mut s.units {
        u.ammo.fill(0);
    }
    s.wrecks.push(Wreck {
        id: 3,
        kind: s.units[1].kind,
        pos: [-2100., 0.],
        seen: [true; 2],
        ..Default::default()
    });
    s.next_id = 4;
    s
}

#[test]
fn shelter_forms_on_the_safe_side_of_a_wreck() {
    let mut s = wreck_lane();
    advance(&mut s, 4 * HZ);
    let squad = &s.units[0];
    for seat in [0, 1] {
        let view = s.for_seat(seat);
        let unit = view.units.iter().find(|u| u.id == squad.id).unwrap();
        assert_eq!(unit.shelter, squad.shelter);
        assert!(unit.cover_plan.is_none());
    }
    assert!(squad.soldier_count() > 1);
    assert_eq!(squad.shelter.len(), squad.soldier_count());
    for man in &squad.shelter {
        assert_eq!(man.cover, Some(CoverKind::Wreck));
        assert!(man.low && man.pos[0] < -2105.);
    }
}

#[test]
fn shelter_is_directional_and_repositions_around_the_hull_on_a_flank() {
    let mut s = wreck_lane();
    advance(&mut s, 2 * HZ);
    let u = &s.units[0];
    let east = s.units[1].pos;
    let west = [-2200., 0.];
    assert!((u.cover_from(&s, east) - 0.4).abs() < 0.001);
    assert_eq!(u.cover_from(&s, west), 0.);
    s.units[1].pos = west;
    let mut exposed = false;
    for _ in 0..7 * HZ {
        let before = s.units[0].shelter.clone();
        s.step();
        for (i, (a, b)) in before.iter().zip(&s.units[0].shelter).enumerate() {
            assert!(
                s.units[0].shelter[..i]
                    .iter()
                    .all(|m| distance(m.pos, b.pos) > 0.75)
            );
            assert!(distance(a.pos, b.pos) < 0.09);
            assert!(distance(b.pos, s.wrecks[0].pos) >= s.wrecks[0].foot_clearance() - 0.001);
            exposed |= b.cover.is_none();
        }
    }
    assert!(exposed);
    let u = &s.units[0];
    assert_eq!(u.pos, [-2107., 0.]);
    assert!(u.shelter.iter().all(|m| m.pos[0] > -2095. && m.low));
    assert!((u.cover_from(&s, west) - 0.4).abs() < 0.001);
    assert_eq!(u.cover_from(&s, east), 0.);
    s.wrecks.clear();
    assert_eq!(s.units[0].cover_from(&s, west), 0.);
    s.step();
    assert!(s.units[0].shelter.is_empty());
}

#[test]
fn shelter_peek_and_reload_follow_the_individual_weapons() {
    let mut s = wreck_lane();
    advance(&mut s, 2 * HZ);
    let data = s.units[0].data();
    s.units[0].ammo = data.weapons.iter().map(|w| w.ammo).collect();
    s.units[0].timers = vec![0.; 2];
    // The rifles would hold fire against the tank armour.
    s.units[1].kind = s.units[0].kind;
    s.units[1].hp = 1000.;
    let mut mixed = false;
    let mut reloaded = false;
    let mut fired = false;
    for _ in 0..8 * HZ {
        let ammo = s.units[0].ammo[1];
        s.step();
        let u = &s.units[0];
        if u.ammo[1] < ammo {
            assert!(!u.shelter[0].low, "the launcher must be up at discharge");
            fired = true;
        }
        if matches!(u.weapon_phase(1), WeaponPhase::Reloading(progress) if progress > 0.1)
            && matches!(u.weapon_phase(0), WeaponPhase::Firing { .. })
        {
            assert!(u.shelter[0].low);
            assert!(u.shelter[1..].iter().all(|m| !m.low));
            let cover = u.cover_from(&s, s.units[1].pos);
            assert!(cover > 0.2 && cover < 0.4, "{cover}");
            mixed = true;
        }
        if mixed
            && matches!(u.weapon_phase(0), WeaponPhase::Reloading(p) if p > 0.1)
            && matches!(u.weapon_phase(1), WeaponPhase::Reloading(_))
        {
            assert!(u.shelter.iter().all(|m| m.low));
            assert!((u.cover_from(&s, s.units[1].pos) - 0.4).abs() < 0.001);
            reloaded = true;
        }
    }
    assert!(fired && mixed && reloaded);
}

#[test]
fn shelter_follows_a_player_move_onto_the_hull_and_leaves_on_a_new_order() {
    let mut s = wreck_lane();
    s.units[0].pos = [-2130., 0.];
    assert!(order(&mut s, 1, Action::Fast([-2100., 0.])));
    advance(&mut s, 12 * HZ);
    let u = &s.units[0];
    assert_eq!(u.pos, s.wrecks[0].pos);
    assert_eq!(u.shelter.len(), 8);
    assert!(u.shelter.iter().all(|man| man.low && man.pos[0] < -2105.));
    assert!(order(&mut s, 1, Action::Fast([-2300., 0.])));
    s.step();
    assert!(s.units[0].shelter.is_empty());
}

#[test]
fn shelter_spreads_among_actual_trunks_and_releases_felled_trees() {
    let mut s = tactical_fixture(&["sdf_trooper"]);
    let p = [-8837.721, -508.378];
    s.units[0].pos = p;
    s.units[0].hp = s.units[0].data().hp;
    let trunks = s.map().nearby_trunks(p, 12.);
    advance(&mut s, 6 * HZ);
    let u = &s.units[0];
    let protected: Vec<_> = u
        .shelter
        .iter()
        .filter(|m| m.cover == Some(CoverKind::Tree))
        .collect();
    assert!(
        protected.len() >= 2 && protected.len() < u.soldier_count(),
        "{trunks:?} {:?}",
        u.shelter
    );
    assert!(protected.iter().all(|m| {
        m.low
            && s.map().walkable(m.pos)
            && trunks
                .iter()
                .any(|(c, half)| c[0] - m.pos[0] > *half && (c[1] - m.pos[1]).abs() < *half)
    }));
    for (pos, _) in trunks {
        s.terrain.dig(pos, 5., [true; 2]);
    }
    s.step();
    assert!(
        s.units[0]
            .shelter
            .iter()
            .all(|m| m.cover != Some(CoverKind::Tree))
    );
}

#[test]
fn shelter_uses_an_intact_wall_without_entering_the_garrison() {
    let mut s = tactical_fixture(&["sdf_trooper"]);
    let p = [-7717.307, -83.733];
    let wall = s
        .map()
        .structures_near(p, 6.)
        .into_iter()
        .find_map(|id| {
            s.building(id)
                .filter(|b| b.distance_to(p) < 3.)
                .map(|b| (id, b))
        })
        .unwrap();
    s.units[0].pos = p;
    s.units[0].hp = s.units[0].data().hp;
    s.units[0].heading = (wall.1.pos[1] - p[1]).atan2(wall.1.pos[0] - p[0]);
    advance(&mut s, 6 * HZ);
    let u = &s.units[0];
    assert!(u.building.is_none());
    assert_eq!(u.shelter.len(), 8);
    assert!(
        u.shelter
            .iter()
            .all(|m| m.cover == Some(CoverKind::Wall) && m.low)
    );
    assert!(u.shelter.iter().all(|m| s.map().walkable(m.pos)));
    s.buildings[wall.0] = 0.;
    s.step();
    assert!(
        s.units[0]
            .shelter
            .iter()
            .all(|m| m.cover != Some(CoverKind::Wall))
    );
}

#[test]
fn shelter_in_crater_uses_the_inner_slope_and_adapts_to_casualties() {
    let mut s = tactical_fixture(&["sdf_trooper"]);
    let p = [-8600., -200.];
    s.terrain.dig(p, 8., [true; 2]);
    s.units[0].pos = p;
    s.units[0].hp = s.units[0].data().hp;
    advance(&mut s, 4 * HZ);
    let u = &s.units[0];
    assert_eq!(u.shelter.len(), 8);
    for m in &u.shelter {
        assert_eq!(m.cover, Some(CoverKind::Crater));
        assert!(m.low && s.map().infantry_cover(m.pos) && m.pos[0] > p[0]);
    }
    s.units[0].hp *= 0.5;
    s.step();
    assert_eq!(s.units[0].shelter.len(), 4);
    s.units[0].mounted = Some(2);
    s.advance_shelter();
    assert!(s.units[0].shelter.is_empty() && s.units[0].cover_plan.is_none());
}

#[test]
fn shelter_responds_to_observed_flanking_fire_without_changing_the_attack_order() {
    let mut s = wreck_lane();
    let mut flank = s.units[1].clone();
    flank.id = 4;
    flank.pos = [-2250., 0.];
    s.units.push(flank);
    advance(&mut s, 2 * HZ);
    assert!(s.units[0].shelter.iter().all(|m| m.pos[0] < -2105.));
    s.units[2].shot = Some((s.tick, s.units[0].pos));
    s.units[0].target = Some(2);
    for _ in 0..HZ {
        s.tick += 1;
        s.advance_shelter();
    }
    assert_eq!(s.units[0].target, Some(2));
    assert!(s.units[0].shelter.iter().any(|m| m.cover.is_none()));
}

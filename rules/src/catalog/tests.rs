use super::*;
use serde_json::json;

#[test]
fn moving_accuracy_depends_on_the_mount_and_fixed_wing_weapons_always_work_in_flight() {
    for u in &catalog().units {
        for w in &u.weapons {
            if let Some(moving) = w.moving_accuracy {
                assert!(moving > 0. && moving < w.accuracy, "{}", w.id);
            } else {
                assert_ne!(u.category, "AIR", "{} on {}", w.id, u.id);
            }
        }
    }
    for (id, slot) in [
        ("sdf_manpads_sf", 0),
        ("vanguard_manpads", 0),
        ("sdf_sniper_team", 0),
        ("vanguard_recon_sniper", 0),
        ("sdf_trooper", 1),
        ("vanguard_infantry", 1),
        ("vanguard_missile_tank", 0),
        ("sdf_falcon_gunship_at", 1),
        ("sdf_tremor_cannon", 0),
        ("vanguard_plasma_mortar", 0),
    ] {
        let u = catalog().units.iter().find(|u| u.id == id).unwrap();
        assert!(u.weapons[slot].moving_accuracy.is_none(), "{id}");
    }
}

#[test]
fn weapon_cadence_distinguishes_burst_spacing_from_reload() {
    let weapon = |id: &str| {
        catalog()
            .units
            .iter()
            .flat_map(|u| &u.weapons)
            .find(|w| w.id == id)
            .unwrap()
    };
    for (id, burst, spacing, reload) in [
        ("sdf_heavy_auto_cannon_hull", 10, 0.15, 4.),
        ("sdf_auto_cannon_30mm_air", 6, 0.25, 4.),
        ("sdf_rotary_cannon_tank", 40, 0.05, 4.),
        ("sdf_cannon_120mm", 1, 7.5, 7.5),
        ("sdf_aa_rocket", 1, 6., 6.),
        ("vanguard_heavy_bolter_pintle", 1, 10., 10.),
        ("vanguard_kinetic_pistol", 1, 1.5, 1.5),
    ] {
        let w = weapon(id);
        assert_eq!(w.burst_size(), burst, "{id}");
        assert_eq!(w.shot_interval(), spacing, "{id}");
        assert_eq!(w.reload_interval(), reload, "{id}");
    }
    assert_eq!(weapon("vanguard_heavy_bolter_pintle").salvo_length, 10);
    for w in catalog().units.iter().flat_map(|u| &u.weapons) {
        assert!(w.salvo_length > 0 && w.shot_interval() > 0.);
        assert_eq!(w.burst_size() > 1, w.shot_interval() < w.reload_interval());
    }
}

#[test]
fn ground_vehicles_have_one_steering_profile_and_only_wheels_need_a_radius() {
    let units = &catalog().units;
    let unit = |id: &str| units.iter().find(|u| u.id == id).unwrap();
    for u in units {
        let rolling = u.speed > 0.
            && !u.can_fly()
            && !u.hovers()
            && !u.towed()
            && (!u.can_be_transported || u.capacity > 0)
            && !u.id.contains("_walker")
            && !u.id.starts_with("vanguard_exo_armor");
        assert_eq!(u.tracked() || u.wheeled(), rolling, "{}", u.id);
        assert!(!(u.tracked() && u.wheeled()), "{}", u.id);
        assert_eq!(u.min_turn_radius_m() > 0., u.wheeled(), "{}", u.id);
    }
    assert!(unit("sdf_behemoth").tracked());
    assert!(unit("sdf_centurion_apc").tracked());
    assert!(unit("vanguard_heavy_ifv_mk1").tracked());
    assert!(unit("vanguard_outrider").hovers());
    assert!(unit("vanguard_scout_skimmer").hovers());
    assert!(unit("sdf_grav_lander").hovers());
    let bike = unit("vanguard_recon_bike").min_turn_radius_m();
    let apc = unit("sdf_wheeled_apc_mk1").min_turn_radius_m();
    let truck = unit("support_truck_heavy").min_turn_radius_m();
    assert!(0. < bike && bike < apc && apc < truck);
}

#[test]
fn motor_vehicles_and_helicopters_have_positive_acceleration_and_braking() {
    for u in &catalog().units {
        let powered = u.tracked()
            || u.wheeled()
            || u.hovers()
            || u.id.contains("_walker")
            || u.id.starts_with("vanguard_exo_armor");
        for rate in [u.acceleration_mps2, u.braking_mps2] {
            if powered {
                assert!(rate.is_finite() && rate > 0., "{}", u.id);
            } else {
                assert_eq!(rate, 0., "{}", u.id);
            }
        }
    }
}

#[test]
fn heavier_vehicles_take_longer_to_reach_top_speed_and_stop() {
    let unit = |id: &str| catalog().units.iter().find(|u| u.id == id).unwrap();
    for (heavy, light) in [
        ("sdf_behemoth", "sdf_bastion_mbt"),
        ("sdf_bastion_mbt", "vanguard_hunter_tank"),
        ("support_truck_heavy", "support_truck_small"),
        ("vanguard_raven_hunter", "sdf_falcon_gunship_at"),
    ] {
        let (a, b) = (unit(heavy), unit(light));
        for speed in [UnitType::road_mps, UnitType::field_mps] {
            assert!(
                speed(a) / a.acceleration_mps2 > speed(b) / b.acceleration_mps2
                    && speed(a) / a.braking_mps2 > speed(b) / b.braking_mps2,
                "{heavy} vs {light}"
            );
        }
    }
}

#[test]
fn aircraft_cruise_speeds_span_their_class_ranges() {
    for (helicopter, min, max) in [(true, 150., 350.), (false, 600., 1800.)] {
        let mut speeds = Vec::new();
        for unit in catalog()
            .units
            .iter()
            .filter(|u| u.can_fly() && u.helicopter == helicopter)
        {
            assert_eq!(unit.speed, unit.road, "{}", unit.id);
            assert!(
                (min..=max).contains(&unit.road),
                "{} at {} km/h",
                unit.id,
                unit.road
            );
            speeds.push(unit.road);
        }
        assert!(speeds.contains(&min) && speeds.contains(&max));
    }
}

#[test]
fn catalogue_is_complete_and_starter_costs_and_saved_decks_are_stable() {
    let c = catalog();
    assert_eq!(
        (c.starters.len(), c.units.len(), c.divisions.len()),
        (8, 136, 8)
    );
    let costs = [465, 795, 755, 410, 545, 450, 555, 400];
    for (i, d) in c.starters.iter().enumerate() {
        assert_eq!(d.points(), Ok([50, 50, 50, 49, 49, 50, 49, 50][i]));
        assert_eq!(
            d.opening_cards()
                .iter()
                .map(|&n| d.cards[n].cost())
                .sum::<u32>(),
            costs[i]
        );
        assert_eq!(&Deck::from_saved(d.to_saved()).unwrap(), d);
        assert_ne!(
            c.divisions[d.division].faction,
            c.divisions[c.starters[d.opponent()].division].faction
        );
    }
}

#[test]
fn validation_rejects_corrupt_cards_and_unapproved_transports() {
    let source = &catalog().starters[0];
    for change in [
        |d: &mut Deck| d.division = usize::MAX,
        |d: &mut Deck| d.cards[0].unit = usize::MAX,
        |d: &mut Deck| d.cards[0].transport = Some(usize::MAX),
        |d: &mut Deck| d.cards[0].transport = None,
        |d: &mut Deck| d.cards[0].veterancy = u32::MAX,
        |d: &mut Deck| d.cards[0].quantity = u32::MAX,
        |d: &mut Deck| d.name.clear(),
        |d: &mut Deck| d.cards.clear(),
    ] {
        let mut deck = source.clone();
        change(&mut deck);
        assert!(deck.validate().is_err());
    }
}

#[test]
fn matched_legacy_rows_preserve_squad_identity() {
    let mut saved = json!({"id":"night","name":"Night watch","divisionId":"sdf_101st_airborne",
        "units":[{"unitId":"sdf_transport_truck","veterancy":0,"quantity":6},
                 {"unitId":"sdf_stormtrooper","transportId":"sdf_transport_truck","veterancy":1,"quantity":6}],
        "groups":[{"name":"Watch","cards":[1]}],"activationPoints":999});
    let deck = Deck::from_saved(saved.clone()).unwrap();
    assert_eq!(deck.cards.len(), 1);
    assert_eq!(catalog().units[deck.cards[0].unit].id, "sdf_stormtrooper");
    assert_eq!(deck.points(), Ok(1));
    saved["units"][0]["quantity"] = json!(7);
    assert!(Deck::from_saved(saved).is_err());
}

#[test]
fn rank_stock_and_category_limits_apply_per_division() {
    let card = json!({"unitId":"sdf_stormtrooper","transportId":"sdf_transport_truck","veterancy":1,"quantity":6});
    let extra = json!({"unitId":"sdf_hwt_heavy_bolter","transportId":"sdf_transport_truck","veterancy":0,"quantity":1});
    let mut cards = vec![card; 4];
    cards.extend(vec![extra.clone(); 3]);
    let save = |units: &Vec<serde_json::Value>| json!({"id":"test","name":"Test","divisionId":"sdf_101st_airborne", "units":units});
    assert_eq!(Deck::from_saved(save(&cards)).unwrap().points(), Ok(9));
    cards.push(extra);
    assert!(Deck::from_saved(save(&cards)).unwrap_err().contains("INF"));
}

#[test]
fn starters_supply_eight_medium_trucks_and_ground_divisions_also_get_a_fob() {
    let c = catalog();
    for deck in &c.starters {
        let division = &c.divisions[deck.division];
        let airborne = matches!(
            division.id.as_str(),
            "sdf_101st_airborne" | "vanguard_8th_assault"
        );
        let stock = |id: &str| {
            deck.cards
                .iter()
                .filter(|card| c.units[card.unit].id == id)
                .map(|card| card.quantity)
                .sum::<u32>()
        };
        assert_eq!(stock("support_truck"), 8, "{}", deck.name);
        assert_eq!(stock("support_fob"), u32::from(!airborne), "{}", deck.name);
    }
}

#[test]
fn starters_have_infantry_and_armoured_command_reserves_and_layered_aa() {
    let c = catalog();
    for deck in &c.starters {
        let profiles: Vec<_> = deck.cards.iter().map(|card| &c.units[card.unit]).collect();
        let commanders: Vec<_> = profiles.iter().filter(|u| u.commander).collect();
        assert!((4..=6).contains(&commanders.len()), "{}", deck.name);
        for category in ["INF", "TNK", "LOG"] {
            assert!(commanders.iter().any(|u| u.category == category));
        }
        let aa: Vec<_> = profiles.iter().filter(|u| u.category == "AA").collect();
        assert!(aa.len() >= 4, "{}", deck.name);
        assert!(aa.iter().any(|u| u.can_be_transported));
        assert!(
            aa.iter()
                .any(|u| u.weapons.iter().any(|w| w.air && w.ground))
        );
        assert!(
            aa.iter()
                .any(|u| u.weapons.iter().any(|w| w.air && !w.ground))
        );
    }
}

#[test]
fn divisions_offer_light_command_vehicles_and_the_full_aa_roster() {
    let c = catalog();
    for division in &c.divisions {
        let profiles = || division.roster.iter().map(|entry| &c.units[entry.unit]);
        let command = |category| {
            profiles()
                .find(|u| u.commander && u.category == category)
                .unwrap()
        };
        let vehicle = command("LOG");
        let tank = command("TNK");
        assert!(vehicle.armor[0] < tank.armor[0] && vehicle.hp < tank.hp);
        assert_eq!(vehicle.weapons.len(), 1);
        assert!(vehicle.weapons[0].damage < tank.weapons[0].damage);

        let aa = |class, carried| {
            profiles()
                .find(|u| u.air_defence == Some(class) && u.can_be_transported == carried)
                .unwrap()
        };
        let team = aa(AirDefence::Manpads, true);
        let towed = aa(AirDefence::Gun, true);
        let tracked = aa(AirDefence::Gun, false);
        let guided = aa(AirDefence::Guided, false);
        let radar = profiles().find(|u| u.plane_sight > 0.).unwrap();
        assert_eq!(radar.air_defence, Some(AirDefence::Heat));
        assert!(radar.plane_sight >= radar.weapons[0].range);
        assert!(
            towed.cost < tracked.cost && tracked.cost < guided.cost && guided.cost < radar.cost
        );
        assert!(
            tracked.weapons[0].range < guided.weapons[0].range
                && guided.weapons[0].range < radar.weapons[0].range
        );
        for u in profiles().filter(|u| u.category == "AA") {
            assert!(u.air_defence.is_some());
            let w = &u.weapons[0];
            assert!(w.air);
            assert_eq!(w.ground, u.air_defence == Some(AirDefence::Gun));
            if u.air_defence != Some(AirDefence::Manpads) {
                assert!(
                    team.cost < u.cost
                        && team.weapons[0].range < w.range
                        && (w.ground || team.weapons[0].damage_at(2) < w.damage)
                );
            }
        }
    }
}

#[test]
fn specialist_aircraft_and_heavy_tanks_are_limited_to_their_divisions() {
    let c = catalog();
    for d in &c.divisions {
        let rows = || d.roster.iter().map(|r| (&c.units[r.unit], r));
        let specialist = matches!(d.id.as_str(), "sdf_101st_airborne" | "vanguard_8th_assault");
        let fighter_access = specialist
            || matches!(
                d.id.as_str(),
                "sdf_7th_mechanized" | "vanguard_2nd_battle" | "vanguard_10th_scout"
            );
        assert!(
            !rows().any(|(u, _)| u.id == "vanguard_fortress_tank"),
            "{}",
            d.name
        );
        assert_eq!(
            rows().any(|(u, _)| u.id == "sdf_behemoth"),
            d.id == "sdf_212th_heavy_armor"
        );
        let fighter = |u: &UnitType| u.category == "AIR" && u.air_defence.is_some();
        let heli = |u: &UnitType| u.category == "HEL" && u.air_defence.is_some();
        let fighters = rows().filter(|(u, _)| fighter(u)).collect::<Vec<_>>();
        assert_eq!(
            fighters.len(),
            usize::from(fighter_access) + usize::from(specialist),
            "{}",
            d.name
        );
        assert_eq!(rows().any(|(u, _)| heli(u)), specialist);
        for (u, _) in rows().filter(|(u, _)| fighter(u) || heli(u)) {
            assert!(u.limited_ammo() && !u.weapons.is_empty());
            assert!(u.weapons.iter().all(|w| w.air && !w.ground && w.ammo > 0));
            if fighter(u) {
                assert!(u.air_sight > u.weapons[0].range && u.weapons[0].range > u.sight);
            } else {
                let ground = rows()
                    .find(|(g, _)| g.category == "AA" && g.air_defence == Some(AirDefence::Guided))
                    .unwrap()
                    .0;
                assert_eq!(u.weapons[0].id, ground.weapons[0].id);
                assert_eq!(u.air_defence, Some(AirDefence::Guided));
            }
        }
        let deck = c
            .starters
            .iter()
            .find(|s| c.divisions[s.division].id == d.id)
            .unwrap();
        let cards = || deck.cards.iter().map(|a| (&c.units[a.unit], a.quantity));
        assert_eq!(cards().any(|(u, _)| heli(u)), specialist);
        let stock: u32 = cards().filter(|(u, _)| fighter(u)).map(|(_, n)| n).sum();
        if specialist {
            let (base, row) = fighters.iter().min_by_key(|(u, _)| u.cost).unwrap();
            let (elite, _) = fighters.iter().max_by_key(|(u, _)| u.cost).unwrap();
            assert!(
                elite.air_sight > base.air_sight && elite.weapons[0].ammo > base.weapons[0].ammo
            );
            assert!(row.max_cards > 1 && row.availability[0] > 2);
            assert!(stock > 2);
        } else {
            assert_eq!(stock, if fighter_access { 2 } else { 0 });
        }
    }
}

#[test]
fn every_fixed_wing_profile_has_fuel_and_finite_ammunition() {
    for unit in &catalog().units {
        if unit.category == "AIR" {
            assert!(unit.fuel_ticks() > 0 && unit.road > 0., "{}", unit.id);
            assert!(unit.limited_ammo() && !unit.weapons.is_empty());
            assert!(unit.weapons.iter().all(|w| w.ammo > 0));
        } else {
            assert_eq!(unit.fuel_ticks(), 0);
        }
    }
}

#[test]
fn helicopters_use_light_medium_and_heavy_health_pools() {
    let helis = catalog().units.iter().filter(|u| u.helicopter);
    for u in helis {
        let hp = match u.id.as_str() {
            "sdf_grav_lander"
            | "sdf_command_lift"
            | "vanguard_command_lift"
            | "vanguard_kestrel" => 4.,
            "support_heli_small" => 4.,
            "support_heli_heavy" => 8.,
            "support_heli"
            | "sdf_falcon_aa"
            | "sdf_falcon_gunship_at"
            | "sdf_falcon_gunship_rotary" => 6.,
            "vanguard_raven_aa" | "vanguard_raven_dropship" | "vanguard_raven_hunter" => 8.,
            _ => panic!("Assign a helicopter class to {}", u.id),
        };
        assert_eq!(u.hp, hp, "{}", u.id);
    }
}

#[test]
fn manpads_rank_limits_are_validated_in_every_division_and_saved_deck() {
    let c = catalog();
    for starter in &c.starters {
        let division = &c.divisions[starter.division];
        let teams: Vec<_> = division
            .roster
            .iter()
            .filter(|row| c.units[row.unit].air_defence == Some(AirDefence::Manpads))
            .collect();
        assert_eq!(teams.len(), 3);
        for row in teams {
            let u = &c.units[row.unit];
            let w = &u.weapons[0];
            assert_eq!((w.range, w.helicopter_range), (750., Some(2100.)));
            let allowed = if u.id.ends_with("_reserve") {
                assert_eq!(u.max_veterancy, Some(0));
                [true, false, false]
            } else if u.id.ends_with("_sf") {
                [false, false, true]
            } else {
                [true; 3]
            };
            for (rank, valid) in allowed.into_iter().enumerate() {
                let mut deck = starter.clone();
                let team = deck
                    .cards
                    .iter_mut()
                    .find(|card| c.units[card.unit].air_defence == Some(AirDefence::Manpads))
                    .unwrap();
                team.unit = row.unit;
                team.quantity = 1;
                team.veterancy = rank as u32;
                assert_eq!(deck.validate().is_ok(), valid, "{} {rank}", u.id);
                assert_eq!(Deck::from_saved(deck.to_saved()).is_ok(), valid);
            }
        }
    }
}

#[test]
fn spotting_profiles_distinguish_tanks_and_recon() {
    for u in &catalog().units {
        let sniper = u.tags.iter().any(|t| t == "sniper");
        if sniper {
            assert_eq!(
                (u.optics.as_str(), u.stealth_rating.as_str()),
                ("Exceptional", "Exceptional"),
                "{}",
                u.id
            );
        }
        match u.category.as_str() {
            "TNK" => assert!(
                matches!(u.stealth_rating.as_str(), "None" | "Poor"),
                "{}",
                u.id
            ),
            "REC" => assert!(
                matches!(u.optics.as_str(), "Very Good" | "Exceptional"),
                "{}",
                u.id
            ),
            _ => {}
        }
    }
}

#[test]
fn command_cards_have_fixed_stock_per_role_in_every_starter_and_division() {
    let c = catalog();
    for deck in &c.starters {
        for row in &c.divisions[deck.division].roster {
            let unit = &c.units[row.unit];
            if !unit.commander {
                continue;
            }
            let expected = match unit.category.as_str() {
                "INF" => 3,
                "LOG" => 2,
                "TNK" => 1,
                _ => panic!("{}", unit.id),
            };
            assert!(
                row.availability.iter().all(|n| *n == 0 || *n == expected),
                "{}",
                unit.id
            );
            for card in deck.cards.iter().filter(|a| a.unit == row.unit) {
                assert_eq!(card.quantity, expected, "{} in {}", unit.id, deck.name);
            }
        }
    }
}

#[test]
fn foot_squads_have_good_stealth_and_support_teams_have_medium() {
    for u in &catalog().units {
        if u.category != "INF" || !u.can_be_transported || u.capacity > 0 {
            continue;
        }
        let crew = u.id.contains("_hwt_")
            || u.id.contains("_heavy_support_")
            || matches!(u.id.as_str(), "sdf_mortar_team" | "sdf_rocket_team");
        assert_eq!(
            u.stealth_rating,
            if crew || u.model_count > 8 {
                "Medium"
            } else {
                "Good"
            },
            "{}",
            u.id
        );
    }
}

#[test]
fn ground_support_ranges_follow_the_mount_and_keep_aircraft_ranges() {
    for u in &catalog().units {
        for w in &u.weapons {
            let ground = !matches!(u.category.as_str(), "HEL" | "AIR");
            let range = match w.id.as_str() {
                "sdf_at_launcher" | "vanguard_at_launcher" | "vanguard_fusion_gun" => 750.0..=750.0,
                "sdf_heavy_auto_cannon_hull" if !ground => 800.0..=800.0,
                "vanguard_heavy_bolter_pintle" if !ground => 600.0..=600.0,
                _ if !ground => continue,
                "sdf_laser_rifle_pintle"
                | "sdf_heavy_auto_cannon_hull"
                | "sdf_heavy_auto_cannon_tripod"
                | "sdf_rapid_laser_cannon"
                | "vanguard_heavy_bolter_pintle"
                | "vanguard_twin_kinetic_rifle"
                | "vanguard_twin_heavy_auto_cannon"
                | "vanguard_heavy_auto_cannon" => 1000.0..=1500.0,
                "sdf_cannon_120mm"
                | "sdf_long_barrel_cannon"
                | "sdf_behemoth_cannon"
                | "sdf_rotary_cannon_tank"
                | "vanguard_hunter_kinetic_cannon"
                | "vanguard_hunter_laser_cannon"
                | "vanguard_twin_heavy_laser_cannon"
                | "vanguard_heavy_laser_cannon"
                | "sdf_heavy_laser_cannon_tripod"
                | "vanguard_rotary_assault_cannon"
                | "vanguard_heavy_fusion_cannon" => 1500.0..=2000.0,
                _ => continue,
            };
            assert!(range.contains(&w.range), "{} {} {}", u.id, w.id, w.range);
        }
    }
}

#[test]
fn old_decks_refresh_commander_stock_without_changing_ranks_or_groups() {
    let c = catalog();
    for d in &c.starters {
        let mut legacy = d.to_saved();
        legacy.as_object_mut().unwrap().remove("fixedCommandStock");
        for (i, card) in d.cards.iter().enumerate() {
            if c.units[card.unit].commander {
                legacy["units"][i]["quantity"] = json!(1);
            }
        }
        assert_eq!(&Deck::from_saved(legacy).unwrap(), d);
        let mut incorrect = d.clone();
        let commander = incorrect
            .cards
            .iter_mut()
            .find(|card| c.units[card.unit].commander && card.quantity > 1)
            .unwrap();
        commander.quantity = 1;
        assert!(incorrect.validate().is_err());
        assert!(Deck::from_saved(incorrect.to_saved()).is_err());
    }
}

#[test]
fn command_squads_have_helicopter_transports_only_in_air_divisions() {
    let c = catalog();
    for deck in &c.starters {
        let d = &c.divisions[deck.division];
        let air = matches!(d.id.as_str(), "sdf_101st_airborne" | "vanguard_8th_assault");
        let command = |id: usize| c.units[id].commander && c.units[id].category == "INF";
        let heli = |id: usize| c.units[id].category == "HEL" && c.units[id].capacity > 0;
        let row = d.roster.iter().find(|r| command(r.unit)).unwrap();
        assert_eq!(row.transports.iter().copied().any(heli), air, "{}", d.id);
        assert_eq!(
            deck.cards
                .iter()
                .any(|a| command(a.unit) && a.transport.is_some_and(heli)),
            air,
            "{}",
            d.id
        );
    }
}

#[test]
fn only_selected_divisions_offer_light_log_command_helicopters() {
    let c = catalog();
    for deck in &c.starters {
        let d = &c.divisions[deck.division];
        let available = matches!(
            d.id.as_str(),
            "sdf_101st_airborne"
                | "vanguard_8th_assault"
                | "vanguard_10th_scout"
                | "vanguard_2nd_battle"
        );
        let command_heli = |i: usize| {
            let u = &c.units[i];
            u.commander && u.category == "LOG" && u.tags.iter().any(|t| t == "helicopter")
        };
        let count = d.roster.iter().filter(|r| command_heli(r.unit)).count();
        assert_eq!(count, usize::from(available), "{}", d.id);
        let cards: Vec<_> = deck.cards.iter().filter(|a| command_heli(a.unit)).collect();
        assert_eq!(cards.len(), count);
        for card in cards {
            let u = &c.units[card.unit];
            assert_eq!((u.hp, card.quantity, u.slot_category()), (4., 2, "CMD"));
            assert!(u.armor.iter().all(|&v| v <= 3.));
        }
    }
}

#[test]
fn saved_decks_ignore_retired_group_indices_and_export_only_cards() {
    let mut data = catalog().starters[0].to_saved();
    data["groups"] = json!([{"name":"Legacy","cards":[999]}]);
    let loaded = Deck::from_saved(data).unwrap();
    assert_eq!(loaded.cards, catalog().starters[0].cards);
    assert!(loaded.to_saved().get("groups").is_none());
}

#[test]
fn artillery_ranges_match_their_weapon_classes() {
    for (id, metres) in [
        ("vanguard_howitzer_100mm", 10_000.),
        ("sdf_howitzer_105mm", 10_000.),
        ("sdf_bombast_cannon", 10_000.),
        ("vanguard_howitzer_152mm", 20_000.),
        ("sdf_howitzer_155mm", 20_000.),
        ("sdf_vortex_missile_launcher", 40_000.),
        ("sdf_infantry_mortar", 5_000.),
        ("vanguard_plasma_mortar_weapon", 5_000.),
        ("sdf_siege_mortar", 5_000.),
    ] {
        let weapon = catalog()
            .units
            .iter()
            .flat_map(|u| &u.weapons)
            .find(|w| w.id == id)
            .unwrap();
        assert_eq!(weapon.range, metres, "{id}");
    }
}

#[test]
fn all_artillery_weapons_have_blast_and_dispersion_profiles() {
    let mut radii = std::collections::BTreeMap::new();
    for w in catalog().units.iter().flat_map(|u| &u.weapons) {
        assert_eq!(
            w.artillery.is_some(),
            crate::ShellKind::from_weapon(&w.id).is_some(),
            "{}",
            w.id
        );
        if let Some(a) = w.artillery {
            assert!(a.blast_radius > 0 && a.min_spread > 0. && a.max_spread > a.min_spread);
            assert_eq!(a.spread(0., false), a.min_spread);
            assert_eq!(a.spread(0.5, false), (a.min_spread + a.max_spread) / 2.);
            assert_eq!(a.spread(1., false), a.max_spread);
            assert_eq!(a.spread(1., true), a.min_spread);
            radii.insert(w.id.as_str(), a.blast_radius);
        }
    }
    for mortar in [
        "sdf_infantry_mortar",
        "sdf_siege_mortar",
        "vanguard_plasma_mortar_weapon",
    ] {
        assert!(radii[mortar] < radii["sdf_howitzer_155mm"]);
    }
}

#[test]
fn every_starter_has_mortar_smoke_and_most_have_a_light_howitzer() {
    let c = catalog();
    let mut howitzers = 0;
    for deck in &c.starters {
        let has = |names: &[&str]| {
            deck.cards.iter().any(|card| {
                let gun = &c.units[card.unit];
                names.contains(&gun.id.as_str())
                    && gun.weapons[0].smoke.is_some()
                    && card.transport.is_some()
            })
        };
        assert!(
            has(&["sdf_mortar_team", "vanguard_plasma_mortar"]),
            "{}",
            deck.name
        );
        howitzers += usize::from(has(&["sdf_light_howitzer", "vanguard_light_howitzer"]));
    }
    assert!(howitzers >= 6);
}

#[test]
fn tracked_guns_buy_protection_and_a_faster_escape_than_light_tubes() {
    let c = catalog();
    let unit = |id: &str| c.units.iter().find(|u| u.id == id).unwrap();
    for (mortar, light, tracked) in [
        ("sdf_mortar_team", "sdf_light_howitzer", "sdf_tremor_cannon"),
        (
            "vanguard_plasma_mortar",
            "vanguard_light_howitzer",
            "vanguard_thunderhead",
        ),
    ] {
        let (mortar, light, tracked) = (unit(mortar), unit(light), unit(tracked));
        let (foot, tow, sp) = (
            mortar.deployment.unwrap(),
            light.deployment.unwrap(),
            tracked.deployment.unwrap(),
        );
        assert!(foot.setup < tow.setup && tow.setup < sp.setup);
        assert!(foot.pack < sp.pack && sp.pack < tow.pack);
        assert!(light.towed() && tow.hitch > 0.);
        assert!(!tracked.towed() && sp.hitch == 0.);
        assert!(tracked.cost >= 3 * light.cost);
        assert!(tracked.armor.iter().zip(light.armor).all(|(a, b)| *a > b));
    }
    for u in &c.units {
        if let Some(t) = u.deployment {
            assert!(t.setup > 0. && t.pack > 0.);
            assert_eq!(t.hitch > 0., u.towed(), "{}", u.id);
            let gun = &u.weapons[0];
            if gun.artillery.is_some() {
                assert!(gun.needs_supply(u));
                assert!(gun.burst_size() >= 3 && gun.ammo >= gun.burst_size());
            }
        }
    }
}

#[test]
fn a_tracked_howitzer_budget_buys_three_light_guns_with_their_trucks() {
    let c = catalog();
    let tracked = c
        .units
        .iter()
        .filter(|u| matches!(u.id.as_str(), "vanguard_thunderhead" | "sdf_tremor_cannon"))
        .map(|u| u.cost)
        .min()
        .unwrap();
    for card in c.starters.iter().flat_map(|d| &d.cards) {
        let gun = &c.units[card.unit];
        if matches!(
            gun.id.as_str(),
            "sdf_light_howitzer" | "vanguard_light_howitzer"
        ) {
            assert!(card.quantity >= 3 && card.transport.is_some());
            assert!(
                card.cost() * 3 <= tracked,
                "{} with transport costs {}",
                gun.name,
                card.cost()
            );
        }
    }
}

#[test]
fn every_division_offers_three_sizes_of_ground_and_air_supply() {
    let c = catalog();
    for d in &c.divisions {
        for kind in ["truck", "heli"] {
            for (suffix, count) in [("_small", 12), ("", 8), ("_heavy", 4)] {
                let id = format!("support_{kind}{suffix}");
                let row = d
                    .roster
                    .iter()
                    .find(|r| c.units[r.unit].id == id)
                    .unwrap_or_else(|| panic!("Missing {id}"));
                assert_eq!(count * c.units[row.unit].supply_capacity, 6000);
                assert_eq!(row.availability, [count, 0, 0], "{} {id}", d.name);
            }
        }
    }
}

#[test]
fn legacy_supply_cards_upgrade_to_full_medium_stock() {
    for (id, count) in [("support_truck", 3), ("support_heli", 2)] {
        let saved = json!({"id":"supply","name":"Supply","divisionId":"sdf_7th_mechanized",
            "units":[{"unitId":id,"quantity":count,"veterancy":0}]});
        let mut deck = Deck::from_saved(saved).unwrap();
        assert_eq!(deck.cards[0].quantity, 8);
        deck.cards[0].quantity = 7;
        assert!(deck.validate().is_err());
    }
}

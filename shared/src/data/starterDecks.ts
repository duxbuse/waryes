import type { DeckData, DeckUnit } from './types';

export const FRIEND_TEST_DEFAULT_DECK_ID = 'default_deck';

/** Only the first group on a built-in deck has a special role. Custom groups stay manual. */
export function getStarterOpening(deck: DeckData): readonly number[] | undefined {
  if (deck.id === FRIEND_TEST_DEFAULT_DECK_ID || getStarterDeckById(deck.id)) return deck.groups?.[0]?.cards;
}

function card(unitId: string, quantity: number, veterancy = 0): DeckUnit {
  return { unitId, quantity, veterancy };
}

function squad(unitId: string, quantity: number, transportId: string, veterancy = 0): DeckUnit {
  return { unitId, quantity, transportId, veterancy };
}

export const STARTER_DECKS: DeckData[] = [
  {
    id: 'starter_sdf_7th_mechanized',
    name: '7th Mechanized Starter',
    divisionId: 'sdf_7th_mechanized',
    description: 'Bring Centurions in pairs. Dismount into cover, keep the vehicles behind the squads and rotate fresh infantry into contested zones.',
    groups: [
      { name: 'Iron column', cards: [0, 1, 2, 3, 4, 5, 6] },
      { name: 'Fresh platoon', cards: [0, 1, 2] },
      { name: 'Rapid relief', cards: [7, 11, 12] },
    ],
    units: [
      squad('sdf_trooper_mech', 12, 'sdf_centurion_apc'),
      squad('sdf_trooper', 12, 'sdf_centurion_apc'),
      squad('sdf_engineer_mech', 4, 'sdf_centurion_apc', 1),
      card('sdf_scout_walker', 3, 1),
      card('sdf_bastion_mbt_rotary', 3),
      card('sdf_skysweeper', 4),
      squad('sdf_hwt_heavy_bolter_mech', 4, 'sdf_centurion_apc'),
      squad('sdf_trooper_mech', 12, 'sdf_wheeled_apc_mk3'),
      card('sdf_bastion_mbt', 4),
      squad('sdf_stormtrooper_mech', 4, 'sdf_centurion_apc', 1),
      squad('sdf_trooper_mech', 12, 'sdf_centurion_apc'),
      squad('sdf_hwt_missile_mech', 4, 'sdf_wheeled_apc_mk2'),
      squad('sdf_militia_motorised', 8, 'sdf_wheeled_apc_mk1'),
      squad('sdf_trooper_mech', 12, 'sdf_centurion_apc'),
      card('sdf_scout_walker', 3, 1),
      card('sdf_bastion_mbt_hunter', 1),
      card('sdf_bastion_mbt', 4),
      card('sdf_skysweeper', 4),
      card('sdf_skysweeper', 3, 1),
      card('sdf_tremor_cannon', 3, 1),
      card('sdf_tremor_cannon', 3, 1),
      card('sdf_field_gun_bombast', 4),
      card('sdf_field_gun_bombast', 3, 1),
      card('sdf_falcon_gunship_rotary', 2, 1),
      card('sdf_falcon_gunship_rotary', 2, 1),
      card('sdf_nova_fighter_asf', 2, 1),
      card('sdf_nova_fighter_asf', 2, 1),
    ],
    activationPoints: 46,
  },

  {
    id: 'starter_sdf_212th_heavy_armor',
    name: '212th Heavy Armor Starter',
    divisionId: 'sdf_212th_heavy_armor',
    description: 'Send the Behemoth down one lane with a scout and an escort. Leave cheaper squads on captured ground while the armour moves on.',
    groups: [
      { name: 'Behemoth column', cards: [0, 1, 2, 3, 4, 5] },
      { name: 'Hold the flank', cards: [1, 6] },
      { name: 'Escort change', cards: [3, 4, 7] },
    ],
    units: [
      squad('sdf_stormtrooper_mech', 3, 'sdf_centurion_mk3', 1),
      squad('sdf_trooper', 12, 'sdf_armored_transport'),
      card('sdf_behemoth', 3),
      card('sdf_scout_walker', 3, 1),
      card('sdf_skysweeper', 4),
      card('sdf_bastion_mbt_hunter', 3),
      card('sdf_bastion_mbt_hunter', 2, 1),
      squad('sdf_engineer_mech', 6, 'sdf_centurion_mk3'),
      squad('sdf_trooper_mech', 6, 'sdf_centurion_mk3', 1),
      card('sdf_bastion_commander', 1),
      card('sdf_bastion_mbt_rotary', 3, 1),
      card('sdf_bastion_mbt_siege', 3, 1),
      card('sdf_bastion_mbt', 6),
      card('sdf_bastion_mbt', 6),
      card('sdf_bastion_mbt', 4, 1),
      card('sdf_bastion_mbt_siege', 4),
      card('sdf_bastion_mbt_rotary', 4),
      card('sdf_scout_walker', 4),
      card('sdf_skysweeper', 3, 1),
      card('sdf_skysweeper', 4),
      card('sdf_tremor_cannon', 3),
      card('sdf_barrage_launcher', 4),
      card('sdf_falcon_gunship_at', 2),
      card('sdf_falcon_gunship_rotary', 2),
      card('sdf_nova_fighter_asf', 2),
      card('sdf_nova_fighter_strike', 2),
    ],
    activationPoints: 47,
  },

  {
    id: 'starter_sdf_45th_siege',
    name: '45th Siege Starter',
    divisionId: 'sdf_45th_siege',
    description: 'Put observers in cover and anchor a crossing with truck infantry. Bring up the batteries, then send engineers to take the cleared ground.',
    groups: [
      { name: 'Siege train', cards: [0, 1, 2, 3, 4, 5, 6] },
      { name: 'Observer and battery', cards: [1, 2] },
      { name: 'Street patrol', cards: [6, 7] },
    ],
    units: [
      squad('sdf_stormtrooper', 4, 'sdf_centurion_apc', 1),
      squad('sdf_sniper_team', 3, 'sdf_transport_truck', 1),
      card('sdf_tremor_cannon', 3),
      card('sdf_barrage_launcher', 2, 1),
      squad('sdf_hwt_missile', 6, 'sdf_transport_truck'),
      card('sdf_scout_walker', 4),
      card('sdf_bastion_mbt_siege', 6),
      squad('sdf_hwt_heavy_bolter', 8, 'sdf_transport_truck'),
      squad('sdf_engineer_mech', 4, 'sdf_centurion_apc', 1),
      squad('sdf_mortar_team', 3, 'sdf_transport_truck'),
      squad('sdf_trooper', 12, 'sdf_centurion_mk1'),
      squad('sdf_command_squad', 2, 'sdf_armored_transport', 1),
      squad('sdf_sniper_team', 3, 'sdf_transport_truck', 1),
      squad('sdf_sniper_team', 2, 'sdf_transport_truck', 2),
      card('sdf_skysweeper', 6),
      card('sdf_skysweeper', 4, 1),
      card('sdf_bastion_mbt_hunter', 3, 1),
      card('sdf_bastion_mbt_hunter', 4),
      card('sdf_tremor_cannon', 3),
      card('sdf_tremor_cannon', 2, 1),
      card('sdf_barrage_launcher', 3),
      card('sdf_vortex_missile', 4),
      card('sdf_barrage_launcher', 2, 1),
      card('sdf_tremor_cannon', 3),
      card('sdf_tremor_cannon', 2, 1),
    ],
    activationPoints: 45,
  },

  {
    id: 'starter_sdf_101st_airborne',
    name: '101st Airborne Starter',
    divisionId: 'sdf_101st_airborne',
    description: 'Use forward landers to claim a distant zone. Keep a Falcon in reserve to help the first squad that comes under pressure.',
    groups: [
      { name: 'First landing', cards: [0, 1, 2, 3, 4, 5] },
      { name: 'Second lift', cards: [0, 1, 3] },
      { name: 'Ground rescue', cards: [2, 6] },
    ],
    units: [
      squad('sdf_stormtrooper_airborne', 4, 'sdf_grav_lander', 1),
      squad('sdf_trooper_airborne', 12, 'sdf_grav_lander'),
      card('sdf_falcon_gunship_rotary', 2),
      card('sdf_scout_walker', 3, 1),
      squad('sdf_rocket_team', 8, 'sdf_scout_carrier', 1),
      squad('sdf_sniper_team', 2, 'sdf_scout_carrier'),
      squad('sdf_engineer', 4, 'sdf_scout_carrier', 1),
      squad('sdf_stormtrooper_airborne', 6, 'sdf_grav_lander'),
      squad('sdf_trooper_airborne', 8, 'sdf_scout_carrier', 1),
      squad('sdf_stormtrooper', 8, 'sdf_grav_lander'),
      squad('sdf_command_squad', 3, 'sdf_scout_carrier', 1),
      card('sdf_bastion_mbt', 2, 1),
      card('sdf_scout_walker', 4),
      card('sdf_skysweeper', 6),
      card('sdf_vortex_missile', 2),
      card('sdf_barrage_launcher', 2),
      card('sdf_falcon_gunship_at', 2),
      card('sdf_falcon_gunship_rotary', 2),
      card('sdf_falcon_gunship_at', 2),
      card('sdf_falcon_gunship_rotary', 2),
      card('sdf_nova_fighter_interceptor', 2),
      card('sdf_nova_fighter_bomber', 2),
      card('sdf_nova_fighter_strike', 2),
      card('sdf_nova_fighter_asf', 2),
      card('sdf_skyfortress_bomber', 2),
      card('sdf_nova_fighter_interceptor', 2),
      card('sdf_nova_fighter_strike', 2),
      card('sdf_nova_fighter_bomber', 2),
      card('sdf_skyfortress_destroyer', 2),
    ],
    activationPoints: 45,
  },

  {
    id: 'starter_vanguard_1st_veteran',
    name: '1st Veteran Starter',
    divisionId: 'vanguard_1st_veteran',
    description: 'Establish a strongpoint around the Fortress. Put elite squads in nearby cover and keep a walker free to rescue a threatened flank.',
    groups: [
      { name: 'Fortress guard', cards: [0, 1, 2, 3, 4, 5] },
      { name: 'Veteran relief', cards: [0, 6] },
      { name: 'Watch rotation', cards: [1, 3, 7] },
    ],
    units: [
      squad('vanguard_infantry_mech', 4, 'vanguard_heavy_ifv_mk3', 2),
      squad('vanguard_recon', 3, 'vanguard_apc', 1),
      card('vanguard_fortress_tank', 2, 1),
      card('vanguard_skyguard', 4, 1),
      squad('vanguard_infantry_fusion', 4, 'vanguard_heavy_ifv_mk1', 2),
      card('vanguard_iron_walker_assault', 3, 2),
      card('vanguard_iron_walker_fusion', 3, 2),
      squad('vanguard_plasma_mortar', 4, 'vanguard_supply_transport', 1),
      squad('vanguard_infantry_ion_mech', 4, 'vanguard_heavy_ifv_mk2', 2),
      squad('vanguard_heavy_support_auto', 6, 'vanguard_heavy_ifv_mk1', 2),
      squad('vanguard_infantry_fusion_mech', 4, 'vanguard_heavy_ifv_mk3', 2),
      squad('vanguard_heavy_support_laser', 3, 'vanguard_apc', 2),
      card('vanguard_command_skimmer', 1, 2),
      squad('vanguard_recon_sniper', 1, 'vanguard_apc', 2),
      card('vanguard_hunter_tank', 3, 2),
      card('vanguard_exo_armor_shock', 4, 2),
      card('vanguard_swift_skimmer_missile', 8, 1),
      card('vanguard_raven_hunter', 1, 1),
      card('vanguard_raven_dropship', 1, 1),
      card('vanguard_talon_strike', 1, 2),
      card('vanguard_titan_dropship', 1, 1),
    ],
    activationPoints: 43,
  },

  {
    id: 'starter_vanguard_2nd_battle',
    name: '2nd Battle Motorised Starter',
    divisionId: 'vanguard_2nd_battle',
    description: 'Split the wheeled column across two roads. Use bikes to find an opening, then shift the reserve to whichever zone needs it.',
    groups: [
      { name: 'Flying column', cards: [0, 1, 2, 3, 4, 5, 6] },
      { name: 'Road patrol', cards: [0, 1, 2, 3] },
      { name: 'Fast escort', cards: [4, 5, 7] },
    ],
    units: [
      squad('vanguard_infantry', 8, 'vanguard_apc_mk1', 1),
      card('vanguard_recon_bike', 3, 1),
      squad('vanguard_infantry_ion', 8, 'vanguard_storm_transport', 1),
      squad('vanguard_infantry_fusion', 8, 'vanguard_storm_transport', 1),
      card('vanguard_hunter_tank', 6),
      card('vanguard_swift_skimmer_missile', 4, 1),
      squad('vanguard_heavy_support_auto', 6, 'vanguard_storm_transport', 1),
      card('vanguard_recon_bike', 3, 1),
      squad('vanguard_infantry_mech', 4, 'vanguard_apc_mk3', 1),
      squad('vanguard_heavy_support_laser_mech', 3, 'vanguard_apc_mk3', 1),
      card('vanguard_swift_skimmer_auto', 8, 1),
      squad('vanguard_recon', 3, 'vanguard_apc', 1),
      card('vanguard_hunter_tank_laser', 4, 1),
      card('vanguard_missile_tank', 4, 1),
      card('vanguard_iron_walker_fusion', 4, 1),
      card('vanguard_exo_armor_kinetic', 6, 1),
      card('vanguard_command_skimmer', 4, 1),
      card('vanguard_ion_battery', 3),
      squad('vanguard_plasma_mortar', 4, 'vanguard_supply_transport', 1),
      squad('vanguard_plasma_mortar', 4, 'vanguard_apc', 1),
      card('vanguard_raven_hunter', 2),
      card('vanguard_talon_interceptor', 2),
      card('vanguard_star_fighter', 2),
      card('vanguard_talon_interceptor', 2),
    ],
    activationPoints: 43,
  },

  {
    id: 'starter_vanguard_8th_assault',
    name: '8th Assault Starter',
    divisionId: 'vanguard_8th_assault',
    description: 'Send jump squads after contested zones. Dismount early, move between pockets of cover and use a second team to keep up the pressure.',
    groups: [
      { name: 'Jump assault', cards: [0, 1, 2, 3, 4, 5] },
      { name: 'Fresh jump team', cards: [0, 1, 3] },
      { name: 'Overwatch', cards: [2, 4, 6] },
    ],
    units: [
      squad('vanguard_jetpack_squad', 8, 'vanguard_storm_transport', 1),
      squad('vanguard_jetpack_assault', 4, 'vanguard_storm_transport', 1),
      card('vanguard_exo_armor_shock', 6, 1),
      card('vanguard_swift_skimmer_fusion', 4, 1),
      card('vanguard_outrider', 3, 1),
      card('vanguard_raven_hunter', 2),
      squad('vanguard_plasma_mortar', 4, 'vanguard_storm_transport', 1),
      squad('vanguard_heavy_support_auto', 8, 'vanguard_apc', 1),
      squad('vanguard_infantry_ion', 8, 'vanguard_storm_transport', 1),
      squad('vanguard_infantry_fusion', 8, 'vanguard_apc', 1),
      card('vanguard_hunter_tank_laser', 4, 1),
      card('vanguard_missile_tank', 8, 1),
      card('vanguard_hunter_tank', 4, 1),
      card('vanguard_recon_bike', 3, 1),
      card('vanguard_outrider', 4),
      card('vanguard_swift_skimmer_missile', 4, 1),
      card('vanguard_swift_skimmer_missile', 4, 1),
      card('vanguard_command_skimmer', 2, 1),
      card('vanguard_raven_dropship', 2),
      card('vanguard_raven_hunter', 2),
      card('vanguard_raven_dropship', 2),
      card('vanguard_raven_dropship', 2),
      card('vanguard_talon_strike', 2),
      card('vanguard_talon_interceptor', 2),
      card('vanguard_star_fighter', 2),
      card('vanguard_talon_strike', 2),
      card('vanguard_talon_interceptor', 2),
    ],
    activationPoints: 49,
  },

  {
    id: 'starter_vanguard_10th_scout',
    name: '10th Scout Starter',
    divisionId: 'vanguard_10th_scout',
    description: 'Claim isolated zones with concealed scouts and skimmers. Break contact when heavier forces arrive and take an unguarded flag instead.',
    groups: [
      { name: 'Forward patrol', cards: [0, 1, 2, 3, 4, 5, 6] },
      { name: 'Hidden observers', cards: [0, 1, 2, 3] },
      { name: 'Mobile screen', cards: [5, 6, 7] },
    ],
    units: [
      squad('vanguard_infantry_recon', 3, 'vanguard_scout_skimmer', 1),
      squad('vanguard_recon', 3, 'vanguard_scout_skimmer', 1),
      squad('vanguard_recon_sniper', 2, 'vanguard_scout_skimmer', 2),
      card('vanguard_recon_bike', 3, 1),
      card('vanguard_outrider', 3, 1),
      card('vanguard_swift_skimmer_auto', 4, 1),
      card('vanguard_swift_skimmer_missile', 3, 1),
      squad('vanguard_plasma_mortar', 4, 'vanguard_scout_skimmer'),
      squad('vanguard_jetpack_squad', 2, 'vanguard_scout_skimmer', 2),
      squad('vanguard_infantry_fusion', 2, 'vanguard_apc_mk1', 2),
      squad('vanguard_infantry_ion', 2, 'vanguard_apc_mk1', 2),
      squad('vanguard_infantry', 6, 'vanguard_apc_mk1', 1),
      card('vanguard_swift_skimmer_fusion', 4, 1),
      card('vanguard_hunter_tank', 2, 1),
      card('vanguard_hunter_tank_laser', 2, 1),
      card('vanguard_exo_armor_kinetic', 2, 2),
      squad('vanguard_recon_sniper', 3, 'vanguard_apc', 1),
      squad('vanguard_recon_sniper', 3, 'vanguard_scout_skimmer', 1),
      squad('vanguard_recon_sniper', 2, 'vanguard_apc', 2),
      card('vanguard_swift_skimmer_missile', 4),
      card('vanguard_command_skimmer', 2, 1),
      card('vanguard_raven_hunter', 2),
      card('vanguard_raven_hunter', 2),
      card('vanguard_raven_dropship', 2),
      card('vanguard_talon_interceptor', 2),
      card('vanguard_talon_strike', 2),
      card('vanguard_star_fighter', 2),
    ],
    activationPoints: 46,
  },
];

/**
 * Get starter decks for a specific faction
 */
export function getStarterDecksByFaction(factionId: string): DeckData[] {
  const factionPrefix = factionId === 'sdf' ? 'starter_sdf' : 'starter_vanguard';
  return STARTER_DECKS.filter(deck => deck.id.startsWith(factionPrefix));
}

/**
 * Get a specific starter deck by ID
 */
export function getStarterDeckById(deckId: string): DeckData | undefined {
  return STARTER_DECKS.find(deck => deck.id === deckId);
}

export function createQuickStartDeck(): DeckData {
  return { ...STARTER_DECKS[0]!, id: FRIEND_TEST_DEFAULT_DECK_ID, name: 'Quick Start Deck' };
}

export function getBuiltInFriendTestDeckById(deckId: string): DeckData | undefined {
  return deckId === FRIEND_TEST_DEFAULT_DECK_ID
    ? createQuickStartDeck()
    : getStarterDeckById(deckId);
}

/**
 * Get starter decks for a specific division
 */
export function getStarterDeckByDivision(divisionId: string): DeckData | undefined {
  return STARTER_DECKS.find(deck => deck.divisionId === divisionId);
}

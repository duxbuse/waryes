export interface UnitModelProfile {
  readonly shape: string;
  readonly textureCategory: string;
  readonly faction: 'sdf' | 'vanguard';
}

// The deployable unit's chassis and equipment can differ from its deck category.
// Squad cards that field the same kit share a silhouette.
const groundUnitsByTextureAndShape = {
  INF: {
    rifleSquad: ['sdf_trooper', 'sdf_trooper_airborne', 'sdf_trooper_mech'],
    militiaSquad: ['sdf_militia', 'sdf_militia_motorised'],
    shockSquad: ['sdf_stormtrooper', 'sdf_stormtrooper_airborne', 'sdf_stormtrooper_mech'],
    engineerSquad: ['sdf_engineer', 'sdf_engineer_mech'],
    commandSquad: ['sdf_command_squad'],
    sniperTeam: ['sdf_sniper_team', 'vanguard_recon_sniper'],
    scoutSquad: ['vanguard_infantry_recon', 'vanguard_recon'],
    cannonTeam: ['sdf_hwt_heavy_bolter', 'sdf_hwt_heavy_bolter_mech'],
    laserTeam: ['sdf_hwt_lascannon'],
    missileTeam: ['sdf_hwt_missile', 'sdf_hwt_missile_mech'],
    rocketTeam: ['sdf_rocket_team'],
    mortarTeam: ['sdf_mortar_team'],
    plasmaMortarTeam: ['vanguard_plasma_mortar'],
    vanguardSquad: ['vanguard_infantry', 'vanguard_infantry_mech'],
    fusionSquad: ['vanguard_infantry_fusion', 'vanguard_infantry_fusion_mech'],
    ionSquad: ['vanguard_infantry_ion', 'vanguard_infantry_ion_mech'],
    jetpackSquad: ['vanguard_jetpack_squad', 'vanguard_jetpack_assault'],
    vanguardCannonTeam: ['vanguard_heavy_support_auto', 'vanguard_heavy_support_auto_mech'],
    vanguardLaserTeam: ['vanguard_heavy_support_laser', 'vanguard_heavy_support_laser_mech'],
  },
  TNK: {
    tank: ['sdf_bastion_mbt'],
    'tank-hunter': ['sdf_bastion_mbt_hunter'],
    'tank-rotary': ['sdf_bastion_mbt_rotary'],
    'tank-siege': ['sdf_bastion_mbt_siege'],
    'tank-command': ['sdf_bastion_commander'],
    'tank-heavy': ['sdf_behemoth'],
    'tank-laser': ['vanguard_hunter_tank_laser'],
    'tank-kinetic': ['vanguard_hunter_tank', 'vanguard_tank'],
    'tank-twin': ['vanguard_fortress_tank'],
    'tank-missile': ['vanguard_missile_tank'],
    'walker-assault': ['vanguard_iron_walker_assault'],
    'walker-fusion': ['vanguard_iron_walker_fusion'],
    'exo-kinetic': ['vanguard_exo_armor_kinetic'],
    'exo-shock': ['vanguard_exo_armor_shock'],
  },
  APC: {
    'apc-tracked': ['sdf_centurion_mk1'],
    'apc-tracked-cannon': ['sdf_centurion_apc'],
    'apc-tracked-missile': ['sdf_centurion_mk3'],
    'apc-wheeled': ['sdf_wheeled_apc_mk1'],
    'apc-wheeled-cannon': ['sdf_wheeled_apc_mk2'],
    'apc-wheeled-missile': ['sdf_wheeled_apc_mk3'],
    'apc-vanguard': ['vanguard_apc_mk1'],
    'apc-vanguard-cannon': ['vanguard_apc'],
    'apc-vanguard-missile': ['vanguard_apc_mk3'],
    ifv: ['vanguard_heavy_ifv_mk1'],
    'ifv-cannon': ['vanguard_heavy_ifv_mk2'],
    'ifv-missile': ['vanguard_heavy_ifv_mk3'],
    'storm-transport': ['vanguard_storm_transport'],
    'armored-transport': ['sdf_armored_transport'],
  },
  LOG: {
    'cargo-truck': ['sdf_transport_truck'],
    'skimmer-cargo': ['vanguard_supply_transport'],
  },
  REC: {
    'recon-carrier': ['sdf_scout_carrier'],
    'skimmer-scout': ['vanguard_scout_skimmer'],
    'skimmer-command': ['vanguard_command_skimmer'],
    'skimmer-auto': ['vanguard_swift_skimmer_auto'],
    'skimmer-fusion': ['vanguard_swift_skimmer_fusion'],
    'walker-scout': ['sdf_scout_walker'],
    'recon-bike': ['vanguard_recon_bike'],
    'recon-outrider': ['vanguard_outrider'],
  },
  AA: {
    'aa-gun': ['sdf_skysweeper'],
    'aa-missile': ['vanguard_skyguard'],
    'skimmer-missile': ['vanguard_swift_skimmer_missile'],
  },
  ART: {
    'artillery-howitzer': ['sdf_tremor_cannon'],
    'artillery-rocket': ['sdf_barrage_launcher'],
    'artillery-field': ['sdf_field_gun_bombast'],
    'artillery-laser': ['sdf_field_gun_heavy_lascannon'],
    'artillery-missile': ['sdf_vortex_missile'],
    'artillery-ion': ['vanguard_ion_battery'],
    'artillery-orbital': ['sdf_orbital_lance_strike'],
  },
};

const airUnitsByCategory = {
  AIR: [
    'sdf_nova_fighter_asf',
    'sdf_nova_fighter_bomber',
    'sdf_nova_fighter_interceptor',
    'sdf_nova_fighter_strike',
    'sdf_skyfortress_bomber',
    'sdf_skyfortress_destroyer',
    'vanguard_star_fighter',
    'vanguard_talon_interceptor',
    'vanguard_talon_strike',
    'vanguard_titan_bomber',
    'vanguard_titan_dropship',
  ],
  HEL: [
    'sdf_falcon_gunship_at',
    'sdf_falcon_gunship_rotary',
    'sdf_grav_lander',
    'vanguard_raven_dropship',
    'vanguard_raven_hunter',
  ],
};

const categoryProfiles = new Map<string, [shape: string, textureCategory: string]>([
  ['REC', ['scoutSquad', 'INF']],
  ['TNK', ['tank', 'TNK']],
  ['APC', ['apc-tracked', 'APC']],
  ['VHC', ['apc-tracked', 'APC']],
  ['ART', ['artillery-howitzer', 'ART']],
  ['SUP', ['artillery-howitzer', 'ART']],
  ['AA', ['aa-gun', 'AA']],
  ['HEL', ['helicopter', 'HEL']],
  ['AIR', ['aircraft', 'AIR']],
  ['PLN', ['aircraft', 'AIR']],
  ['LOG', ['cargo-truck', 'LOG']],
  ['TRN', ['cargo-truck', 'LOG']],
]);

function getModelFaction(unitDataId?: string): UnitModelProfile['faction'] {
  return unitDataId?.startsWith('vanguard_') ? 'vanguard' : 'sdf';
}

const exactProfiles = new Map<string, UnitModelProfile>();

for (const [textureCategory, shapes] of Object.entries(groundUnitsByTextureAndShape)) {
  for (const [shape, unitIds] of Object.entries(shapes)) {
    for (const id of unitIds) {
      exactProfiles.set(id, { shape, textureCategory, faction: getModelFaction(id) });
    }
  }
}
for (const [textureCategory, unitIds] of Object.entries(airUnitsByCategory)) {
  for (const id of unitIds) {
    exactProfiles.set(id, { shape: id, textureCategory, faction: getModelFaction(id) });
  }
}

export function resolveUnitModelProfile(unit: {
  category: string;
  unitDataId?: string;
}): UnitModelProfile {
  const exact = unit.unitDataId ? exactProfiles.get(unit.unitDataId) : undefined;
  if (exact) return exact;

  const [shape, textureCategory] = categoryProfiles.get(unit.category) ?? ['rifleSquad', 'INF'];
  return { shape, textureCategory, faction: getModelFaction(unit.unitDataId) };
}

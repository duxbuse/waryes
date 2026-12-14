import type { CaptureZone, UnitData } from '../data/types';
import { CommandType, type GameCommand } from '../multiplayer/CommandProtocol';

export type Difficulty = 'Easy' | 'Medium' | 'Hard';
export type Personality = 'collector' | 'guardian' | 'challenger';
interface PlayerView {
  id: string;
  team: 'player' | 'enemy';
  difficulty: Difficulty;
  personality?: Personality;
  score?: { player: number; enemy: number };
  units: readonly { id: string; ownerId: string; x: number; z: number; speed?: number }[];
  zones: readonly CaptureZone[];
}

// Use the same priorities for opening selection and replacing losses. These
// entries only rank cards already in the player's own deck.
const priorities: Record<string, string[]> = {
  sdf_7th_mechanized: ['sdf_centurion_apc', 'sdf_bastion_mbt_hunter', 'sdf_wheeled_apc_mk3', 'sdf_bastion_mbt_rotary'],
  sdf_212th_heavy_armor: ['sdf_bastion_mbt_hunter', 'sdf_centurion_apc', 'sdf_bastion_mbt'],
  sdf_45th_siege: ['sdf_bastion_mbt_siege', 'sdf_tremor_cannon'],
  sdf_101st_airborne: ['sdf_stormtrooper_airborne', 'sdf_falcon_gunship_rotary'],
  vanguard_1st_veteran: ['vanguard_heavy_ifv_mk2', 'vanguard_iron_walker_assault', 'vanguard_infantry_fusion'],
  vanguard_2nd_battle: ['vanguard_hunter_tank', 'vanguard_ion_battery', 'vanguard_iron_walker_assault'],
  vanguard_8th_assault: ['vanguard_swift_skimmer_fusion', 'vanguard_infantry_fusion', 'vanguard_raven_hunter'],
  vanguard_10th_scout: ['vanguard_recon_bike', 'vanguard_outrider'],
};

export function divisionPriority(divisionId: string | undefined, unit: string) {
  const list = divisionId ? priorities[divisionId] : undefined;
  const index = list ? list.indexOf(unit) : -1;
  return index < 0 ? (list?.length ?? 0) : index;
}

export function chooseReinforcement(
  affordable: readonly UnitData[],
  active: readonly { unitType: string }[],
  divisionId?: string,
) {
  const counts = new Map<string, number>();
  for (const { unitType } of active) counts.set(unitType, (counts.get(unitType) ?? 0) + 1);
  return affordable.filter(unit => unit.weapons.length > 0)
    .sort((a, b) => (counts.get(a.id) ?? 0) - (counts.get(b.id) ?? 0)
      || divisionPriority(divisionId, a.id) - divisionPriority(divisionId, b.id))[0];
}

const intervals = { Easy: 720, Medium: 420, Hard: 240 };

/** Only public objectives and the player's own units inform strategic orders. */
export function planOrders(view: PlayerView) {
  const orders: GameCommand[] = [];
  const own = view.units.filter((u) => u.ownerId === view.id);
  const zones = [...view.zones];
  const behind = view.score && view.score[view.team] < view.score[view.team === 'player' ? 'enemy' : 'player'];
  const affinity = (z: CaptureZone) => {
    const controlled = z.owner === view.team;
    const rival = !controlled && z.owner !== 'neutral';
    const bonus =
      view.personality === 'guardian' && controlled
        ? 4
        : view.personality === 'collector' && z.owner === 'neutral'
          ? 4
          : view.personality === 'challenger' && rival
            ? 4
            : 0;
    return (
      z.pointsPerTick + bonus + (controlled ? -3 : 0) + (rival && behind && view.difficulty === 'Hard' ? 5 : 0)
    );
  };
  zones.sort((a, b) => affinity(b) - affinity(a));
  const groups = Math.min(zones.length, Math.ceil(own.length / 3));
  const available = new Set(own);
  for (let i = 0; i < groups; i++) {
    const zone = zones[i]!;
    const distance = (u: PlayerView['units'][number]) => (u.x - zone.x) ** 2 + (u.z - zone.z) ** 2;
    const group = [...available]
      .sort((a, b) => distance(a) - distance(b))
      .slice(0, Math.ceil(available.size / (groups - i)));
    for (const u of group) available.delete(u);
    const outside = group.filter((u) =>
      Math.abs(u.x - zone.x) > zone.width / 2 || Math.abs(u.z - zone.z) > zone.height / 2);
    const destination = {
      tick: 0,
      playerId: view.id,
      targetX: zone.objectiveX ?? zone.x,
      targetZ: zone.objectiveZ ?? zone.z,
    };
    // Keep a runner moving even when the rest of the group stops outside the scoring area.
    if (outside.length && group.length === outside.length) {
      const travelTime = (u: typeof outside[number]) =>
        Math.hypot(u.x - destination.targetX, u.z - destination.targetZ) / Math.max(0.1, u.speed ?? 1);
      outside.sort((a, b) => travelTime(a) - travelTime(b));
      orders.push({ ...destination, type: CommandType.Move, unitIds: [outside.shift()!.id] });
    }
    if (outside.length) orders.push({ ...destination, type: CommandType.AttackMove, unitIds: outside.map(u => u.id) });
  }
  return { orders, nextDecisionTicks: intervals[view.difficulty], objective: zones[0] };
}

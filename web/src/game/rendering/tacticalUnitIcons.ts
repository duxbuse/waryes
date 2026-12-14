import type { UnitData } from '../../data/types';
import { resolveUnitModelProfile } from '../units/unitModelProfiles';
import type { TacticalPictogram, TacticalRoleBadge } from './drawTacticalIcon';

interface TacticalUnitIconInput {
  category: string;
  unitDataId?: string;
  data?: Pick<UnitData, 'isCommander' | 'tags'> | null;
}

const chassisByTextureCategory = new Map<string, TacticalPictogram>([
  ['INF', 'person'],
  ['TNK', 'tank'],
  ['APC', 'armoredVehicle'],
  ['LOG', 'truck'],
  ['AA', 'armoredVehicle'],
  ['ART', 'artillery'],
  ['HEL', 'helicopter'],
  ['AIR', 'plane'],
]);

// These models have a different silhouette from the other users of their texture.
const chassisByShape = new Map<string, TacticalPictogram>([
  ['exo-kinetic', 'person'],
  ['exo-shock', 'person'],
  ['walker-scout', 'walker'],
  ['walker-assault', 'walker'],
  ['walker-fusion', 'walker'],
  ['skimmer-auto', 'skimmer'],
  ['skimmer-fusion', 'skimmer'],
  ['skimmer-missile', 'skimmer'],
  ['skimmer-scout', 'skimmer'],
  ['skimmer-command', 'skimmer'],
  ['skimmer-cargo', 'skimmer'],
  ['recon-bike', 'bike'],
  ['recon-outrider', 'bike'],
  ['recon-carrier', 'armoredVehicle'],
  ['aa-missile', 'launcher'],
  ['artillery-rocket', 'launcher'],
  ['artillery-missile', 'launcher'],
]);

const commandShapes = new Set(['commandSquad', 'tank-command', 'skimmer-command']);
const reconShapes = new Set(['scoutSquad', 'sniperTeam', 'walker-scout', 'recon-carrier', 'skimmer-scout']);
const antiAirShapes = new Set(['rocketTeam', 'aa-gun', 'aa-missile', 'skimmer-missile']);
const indirectFireShapes = new Set([
  'mortarTeam', 'plasmaMortarTeam', 'tank-siege', 'artillery-howitzer',
  'artillery-rocket', 'artillery-field', 'artillery-missile',
]);

function resolveRoleBadge(unit: TacticalUnitIconInput, shape: string): TacticalRoleBadge | undefined {
  if (unit.data?.isCommander || commandShapes.has(shape)) return 'command';
  if (unit.category === 'REC' || reconShapes.has(shape)) return 'recon';
  if (unit.category === 'AA' || antiAirShapes.has(shape)) return 'antiAir';
  if (unit.data?.tags.includes('indirect_fire') || indirectFireShapes.has(shape)) return 'indirectFire';
  return undefined;
}

export function resolveTacticalUnitIcon(unit: TacticalUnitIconInput): {
  pictogram: TacticalPictogram;
  badge?: TacticalRoleBadge;
} {
  const { shape, textureCategory } = resolveUnitModelProfile(unit);
  // The model resolver renders an unknown unit as a rifle squad as a last resort.
  const fallback = shape === 'rifleSquad' && unit.category !== 'INF'
    ? 'unknown'
    : chassisByTextureCategory.get(textureCategory);
  const pictogram = chassisByShape.get(shape) ?? fallback ?? 'unknown';
  const badge = resolveRoleBadge(unit, shape);
  return badge ? { pictogram, badge } : { pictogram };
}

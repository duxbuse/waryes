import { describe, expect, it } from 'vitest';
import type { UnitData } from '../../src/data/types';
import { resolveTacticalUnitIcon } from '../../src/game/rendering/tacticalUnitIcons';

const roster = new Map(Object.values(import.meta.glob<UnitData>(
  '../../../shared/src/data/units/**/*.json',
  { eager: true, import: 'default' },
)).map(data => [data.id, data]));

function iconFor(id: string) {
  const data = roster.get(id);
  if (!data) throw new Error(`Unknown canonical unit ${id}`);
  return resolveTacticalUnitIcon({ category: data.category, unitDataId: id, data });
}

describe('tactical unit pictograms', () => {
  it.each([
    ['sdf_trooper', 'person'],
    ['sdf_centurion_apc', 'armoredVehicle'],
    ['vanguard_exo_armor_shock', 'person'],
    ['vanguard_iron_walker_fusion', 'walker'],
    ['vanguard_swift_skimmer_auto', 'skimmer'],
    ['sdf_transport_truck', 'truck'],
    ['sdf_falcon_gunship_at', 'helicopter'],
    ['sdf_nova_fighter_bomber', 'plane'],
  ])('shows the chassis for %s', (id, pictogram) => {
    expect(iconFor(id)).toEqual({ pictogram });
  });

  it.each([
    ['sdf_sniper_team', 'person', 'recon'],
    ['vanguard_infantry_recon', 'person', 'recon'],
    ['sdf_scout_walker', 'walker', 'recon'],
    ['sdf_scout_carrier', 'armoredVehicle', 'recon'],
    ['vanguard_scout_skimmer', 'skimmer', 'recon'],
    ['vanguard_recon_bike', 'bike', 'recon'],
    ['sdf_bastion_commander', 'tank', 'command'],
    ['sdf_command_squad', 'person', 'command'],
    ['vanguard_command_skimmer', 'skimmer', 'command'],
    ['sdf_skysweeper', 'armoredVehicle', 'antiAir'],
    ['sdf_rocket_team', 'person', 'antiAir'],
    ['vanguard_swift_skimmer_missile', 'skimmer', 'antiAir'],
    ['sdf_mortar_team', 'person', 'indirectFire'],
    ['vanguard_plasma_mortar', 'person', 'indirectFire'],
    ['sdf_barrage_launcher', 'launcher', 'indirectFire'],
    ['sdf_field_gun_heavy_lascannon', 'artillery', undefined],
  ])('shows the tactical role independently for %s', (id, pictogram, badge) => {
    expect(iconFor(id)).toEqual(badge ? { pictogram, badge } : { pictogram });
  });

  it('prioritizes a command marker for multi-role units', () => {
    expect(resolveTacticalUnitIcon({
      category: 'REC',
      data: { isCommander: true, tags: ['indirect_fire'] },
    })).toEqual({ pictogram: 'person', badge: 'command' });
    expect(resolveTacticalUnitIcon({
      category: 'AA',
      data: { isCommander: false, tags: ['indirect_fire'] },
    })).toEqual({ pictogram: 'armoredVehicle', badge: 'antiAir' });
  });

  it('retains shared squad pictograms across deck cards', () => {
    expect(iconFor('sdf_trooper_mech')).toEqual(iconFor('sdf_trooper'));
    expect(iconFor('sdf_trooper_airborne')).toEqual(iconFor('sdf_trooper'));
  });

  it('has a physical pictogram for every deployable model and a fallback for unknown categories', () => {
    for (const id of roster.keys()) expect(iconFor(id).pictogram, id).not.toBe('unknown');
    expect(resolveTacticalUnitIcon({ category: 'UNK', unitDataId: 'unknown_unit' })).toEqual({ pictogram: 'unknown' });
  });
});

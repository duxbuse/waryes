import { expect, test } from 'bun:test';
import {
  FACTIONS,
  getDivisionById,
  getDivisions,
  getFactionById,
  getUnitById,
  getUnits,
  getWeaponById,
  getWeapons,
  loadGameData,
} from '../game/ServerDataLoader';

test('loads representative faction, unit, weapon, and division records for server consumers', async () => {
  await loadGameData();

  expect(FACTIONS.length).toBeGreaterThan(0);
  expect(getUnits().length).toBeGreaterThan(0);
  expect(getWeapons().length).toBeGreaterThan(0);
  expect(getDivisions().length).toBeGreaterThan(0);

  expect(getFactionById('sdf')?.name).toBe('System Defense Force');
  expect(getFactionById('vanguard')?.flag).toContain('vanguard_flag.png');
  expect(getUnitById('sdf_trooper')?.name).toBe('Trooper');
  expect(getUnitById('sdf_trooper')?.weapons[0]?.weaponId).toBe('sdf_laser_rifle');
  expect(getWeaponById('sdf_laser_rifle')?.name).toBe('Laser Rifle (Guard Pattern)');
  expect(getDivisionById('sdf_7th_mechanized')?.factionId).toBe('sdf');
});

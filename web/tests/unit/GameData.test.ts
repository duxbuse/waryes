import * as fs from 'fs';
import * as path from 'path';
import { fileURLToPath } from 'url';
import { describe, expect, it } from 'vitest';
import {
  DIVISIONS as sharedDivisions,
  FACTIONS as sharedFactions,
  UNITS as sharedUnits,
  WEAPONS as sharedWeapons,
  getDivisionById,
  getDivisionsByFaction,
  getFactionById,
  getUnitById,
  getUnitsByCategory,
  getUnitsByFaction,
  getWeaponById,
} from '@shared/data/gameData';
import {
  DIVISIONS as webDivisions,
  FACTIONS as webFactions,
  UNITS as webUnits,
  WEAPONS as webWeapons,
  getDivisionById as getWebDivisionById,
  getDivisionsByFaction as getWebDivisionsByFaction,
  getFactionById as getWebFactionById,
  getUnitById as getWebUnitById,
  getUnitsByCategory as getWebUnitsByCategory,
  getUnitsByFaction as getWebUnitsByFaction,
  getWeaponById as getWebWeaponById,
} from '../../src/data/factions';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const webDataDir = path.resolve(__dirname, '../../src/data');

function findJsonFiles(rootDir: string): string[] {
  if (!fs.existsSync(rootDir)) {
    return [];
  }

  const files: string[] = [];
  const stack = [rootDir];

  while (stack.length > 0) {
    const currentDir = stack.pop()!;
    for (const entry of fs.readdirSync(currentDir, { withFileTypes: true })) {
      const fullPath = path.join(currentDir, entry.name);
      if (entry.isDirectory()) {
        stack.push(fullPath);
      } else if (entry.name.endsWith('.json')) {
        files.push(fullPath);
      }
    }
  }

  return files;
}

describe('shared game data', () => {
  it('exposes the canonical data through the web facade without duplication', () => {
    expect(webFactions).toBe(sharedFactions);
    expect(webUnits).toBe(sharedUnits);
    expect(webWeapons).toBe(sharedWeapons);
    expect(webDivisions).toBe(sharedDivisions);
    expect(getWebFactionById).toBe(getFactionById);
    expect(getWebUnitById).toBe(getUnitById);
    expect(getWebWeaponById).toBe(getWeaponById);
    expect(getWebDivisionById).toBe(getDivisionById);
    expect(getWebUnitsByCategory).toBe(getUnitsByCategory);
    expect(getWebDivisionsByFaction).toBe(getDivisionsByFaction);
    expect(getWebUnitsByFaction).toBe(getUnitsByFaction);
  });

  it('keeps duplicate core JSON data out of the web data tree', () => {
    const duplicateRoots = ['units', 'weapons', 'divisions'].map((subdir) => path.join(webDataDir, subdir));
    const duplicateFiles = duplicateRoots.flatMap((rootDir) => findJsonFiles(rootDir));

    expect(duplicateFiles).toEqual([]);
  });

  it('loads representative faction, unit, weapon, and division records from shared JSON data', () => {
    expect(getFactionById('sdf')?.name).toBe('System Defense Force');
    expect(getFactionById('vanguard')?.flag).toContain('vanguard_flag.png');

    expect(getUnitById('sdf_trooper')?.name).toBe('Trooper');
    expect(getUnitById('sdf_trooper')?.weapons[0]?.weaponId).toBe('sdf_laser_rifle');
    expect(getWeaponById('sdf_laser_rifle')?.name).toBe('Laser Rifle (Guard Pattern)');
    expect(getDivisionById('sdf_7th_mechanized')?.factionId).toBe('sdf');
    expect(getDivisionById('vanguard_1st_veteran')?.name).toContain('Veteran');

    expect(getUnitsByCategory('INF').some((unit) => unit.id === 'sdf_trooper')).toBe(true);
    expect(getUnitsByFaction('vanguard').some((unit) => unit.id === 'vanguard_infantry')).toBe(true);
    expect(getDivisionsByFaction('vanguard').map((division) => division.id)).toContain('vanguard_1st_veteran');
  });
});

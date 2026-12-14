import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import type { DivisionData, OpticsRating, StealthRating, UnitCategory, UnitData, WeaponData } from '../../shared/src/data/types';

const categories: UnitCategory[] = ['LOG', 'INF', 'TNK', 'REC', 'AA', 'ART', 'HEL', 'AIR'];
const optics: OpticsRating[] = ['Poor', 'Normal', 'Good', 'Very Good', 'Exceptional'];
const stealth: StealthRating[] = ['None', 'Poor', 'Medium', 'Good', 'Exceptional'];
const factions = ['sdf', 'vanguard'];

// Read the canonical files directly so duplicate IDs cannot be hidden by a lookup table.
function load<T>(group: string): T[] {
  const dir = join(dirname(fileURLToPath(import.meta.url)), '../../shared/src/data', group);
  return readdirSync(dir, { recursive: true, encoding: 'utf8' })
    .filter(file => file.endsWith('.json'))
    .map(file => JSON.parse(readFileSync(join(dir, file), 'utf8')) as T);
}

// Only the assertion methods shared by Bun and Vitest are needed here.
type Test = (name: string, check: () => void) => void;
type Expect = (value: unknown, context: string) => {
  toBe(expected: unknown): void;
  toContain(expected: unknown): void;
  toBeGreaterThan(min: number): void;
  toBeGreaterThanOrEqual(min: number): void;
  toBeLessThanOrEqual(max: number): void;
};

export function registerJsonChecks(it: Test, expect: Expect) {
  const units = load<UnitData>('units');
  const weapons = load<WeaponData>('weapons');
  const divisions = load<DivisionData>('divisions');
  const weaponIds = new Set(weapons.map(w => w.id));
  const unitIds = new Set(units.map(u => u.id));

  function nonempty(value: string, field: string) {
    expect(typeof value, field).toBe('string');
    expect(value.length, field).toBeGreaterThan(0);
  }

  function positive(value: number, field: string) {
    expect(typeof value, field).toBe('number');
    expect(value, field).toBeGreaterThan(0);
  }

  function nonnegative(value: number, field: string) {
    expect(typeof value, field).toBe('number');
    expect(value, field).toBeGreaterThanOrEqual(0);
  }

  for (const [group, rows] of Object.entries({ units, weapons, divisions })) {
    it(`${group} have names and unique IDs`, () => {
      const ids = new Set<string>();
      for (const row of rows) {
        nonempty(row.id, `${group} id`);
        nonempty(row.name, `${row.id}.name`);
        expect(ids.has(row.id), `Duplicate ${group} ID ${row.id}`).toBe(false);
        ids.add(row.id);
      }
    });
  }

  for (const [group, rows] of Object.entries({ units, weapons })) {
    it(`loads at least ten ${group} and covers both factions`, () => {
      expect(rows.length, group).toBeGreaterThanOrEqual(10);
      for (const faction of factions) {
        expect(rows.some(row => row.id.startsWith(faction + '_')), `${group} for ${faction}`).toBe(true);
      }
    });
  }

  for (const key of ['cost', 'commanderAuraRadius', 'transportCapacity', 'transportSize', 'veterancyBonus'] as const) {
    it(`unit ${key} is nonnegative`, () => {
      for (const u of units) nonnegative(u[key], `${u.id}.${key}`);
    });
  }
  it('unit health is positive', () => {
    for (const u of units) positive(u.health, `${u.id}.health`);
  });
  const ratings = { category: categories, optics, stealth };
  for (const key of ['category', 'optics', 'stealth'] as const) {
    it(`unit ${key} is recognized`, () => {
      for (const u of units) expect(ratings[key], `${u.id}.${key}`).toContain(u[key]);
    });
  }
  for (const key of ['road', 'offRoad', 'rotation'] as const) {
    it(`unit speed.${key} is nonnegative`, () => {
      for (const u of units) nonnegative(u.speed?.[key], `${u.id}.speed.${key}`);
    });
  }
  for (const key of ['front', 'side', 'rear', 'top'] as const) {
    it(`unit armor.${key} is nonnegative`, () => {
      for (const u of units) nonnegative(u.armor?.[key], `${u.id}.armor.${key}`);
    });
  }
  it('units have boolean flags and string tags', () => {
    for (const u of units) {
      expect(typeof u.isCommander, `${u.id}.isCommander`).toBe('boolean');
      expect(typeof u.canBeTransported, `${u.id}.canBeTransported`).toBe('boolean');
      expect(Array.isArray(u.tags), `${u.id}.tags`).toBe(true);
      for (const tag of u.tags) expect(typeof tag, `${u.id}.tags`).toBe('string');
    }
  });
  it('unit weapon slots reference known weapons and specify quantity, ammunition and mounting', () => {
    for (const u of units) {
      expect(Array.isArray(u.weapons), `${u.id}.weapons`).toBe(true);
      for (const slot of u.weapons) {
        nonempty(slot.weaponId, `${u.id}.weaponId`);
        const field = `${u.id}.${slot.weaponId}`;
        expect(weaponIds.has(slot.weaponId), field).toBe(true);
        positive(slot.count, `${field}.count`);
        nonnegative(slot.maxAmmo, `${field}.maxAmmo`);
        expect(typeof slot.turretMounted, `${field}.turretMounted`).toBe('boolean');
      }
    }
  });

  for (const key of ['damage', 'rateOfFire', 'range', 'accuracy', 'penetration', 'suppression'] as const) {
    it(`weapon ${key} is within range`, () => {
      for (const w of weapons) {
        nonnegative(w[key], `${w.id}.${key}`);
        if (key === 'accuracy') expect(w.accuracy, `${w.id}.accuracy`).toBeLessThanOrEqual(1);
      }
    });
  }
  it('weapon target flags are boolean', () => {
    for (const w of weapons) {
      expect(typeof w.isAntiAir, `${w.id}.isAntiAir`).toBe('boolean');
      expect(typeof w.canTargetGround, `${w.id}.canTargetGround`).toBe('boolean');
    }
  });
  it('smoke effects specify positive radius, duration and a fractional opacity reduction', () => {
    for (const { id, smokeEffect } of weapons) {
      if (!smokeEffect) continue;
      positive(smokeEffect.radius, `${id}.smokeEffect.radius`);
      positive(smokeEffect.duration, `${id}.smokeEffect.duration`);
      nonnegative(smokeEffect.opacityReduction, `${id}.smokeEffect.opacityReduction`);
      expect(smokeEffect.opacityReduction, `${id}.smokeEffect.opacityReduction`).toBeLessThanOrEqual(1);
    }
  });

  it('each faction has four divisions', () => {
    expect(divisions.length, 'divisions').toBe(8);
    for (const faction of factions) {
      expect(divisions.filter(d => d.factionId === faction).length, faction).toBe(4);
    }
  });
  it('divisions describe their faction and playstyle', () => {
    for (const d of divisions) {
      expect(factions, `${d.id}.factionId`).toContain(d.factionId);
      expect(typeof d.description, `${d.id}.description`).toBe('string');
      expect(typeof d.playstyle, `${d.id}.playstyle`).toBe('string');
    }
  });
  it('every division has positive slot costs in every category', () => {
    for (const d of divisions) {
      for (const category of categories) {
        const field = `${d.id}.slotCosts.${category}`;
        const costs = d.slotCosts?.[category];
        expect(Array.isArray(costs), field).toBe(true);
        expect(costs.length, field).toBeGreaterThan(0);
        for (const cost of costs) positive(cost, field);
      }
    }
  });
  it('division rosters specify card limits and availability at every tier', () => {
    for (const d of divisions) {
      expect(Array.isArray(d.roster), `${d.id}.roster`).toBe(true);
      expect(d.roster.length, `${d.id}.roster`).toBeGreaterThan(0);
      for (const entry of d.roster) {
        nonempty(entry.unitId, `${d.id}.unitId`);
        const field = `${d.id}.${entry.unitId}`;
        positive(entry.maxCards, `${field}.maxCards`);
        for (const tier of ['rookie', 'trained', 'veteran', 'elite', 'legend'] as const) {
          expect(typeof entry.availability?.[tier], `${field}.${tier}`).toBe('number');
        }
      }
    }
  });
  it('more than half of roster entries reference available units', () => {
    const missing: string[] = [];
    let total = 0;
    for (const d of divisions) {
      for (const { unitId } of d.roster) {
        total++;
        if (!unitIds.has(unitId)) missing.push(`${d.id}.${unitId}`);
      }
    }
    if (missing.length) console.warn('Missing roster units', missing);
    expect(total - missing.length, 'available roster entries').toBeGreaterThan(total / 2);
  });
  it('all roster transports reference available units', () => {
    for (const d of divisions) {
      for (const entry of d.roster) {
        for (const id of entry.transportOptions ?? []) {
          expect(unitIds.has(id), `${d.id}.${entry.unitId} transport ${id}`).toBe(true);
        }
      }
    }
  });
}

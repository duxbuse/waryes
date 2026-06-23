/**
 * Canonical shared gameplay data for Stellar Siege.
 *
 * Units, weapons, and divisions live beside the shared faction data so both
 * the web client and authoritative runtime can consume the same source.
 */

import type { DivisionData, UnitData, WeaponData } from './types';
export { FACTIONS, getFactionById } from './factions';

type GlobModule<T> = Record<string, { default: T }>;

// Vite replaces these literal globs during bundling; tests fall back to the
// empty object when the runtime does not provide import.meta.glob.
// eslint-disable-next-line @typescript-eslint/no-explicit-any
const unitModules: GlobModule<UnitData> = (() => {
  try {
    return (import.meta as any).glob('./units/**/*.json', { eager: true });
  } catch {
    return {};
  }
})();

// eslint-disable-next-line @typescript-eslint/no-explicit-any
const weaponModules: GlobModule<WeaponData> = (() => {
  try {
    return (import.meta as any).glob('./weapons/**/*.json', { eager: true });
  } catch {
    return {};
  }
})();

// eslint-disable-next-line @typescript-eslint/no-explicit-any
const divisionModules: GlobModule<DivisionData> = (() => {
  try {
    return (import.meta as any).glob('./divisions/**/*.json', { eager: true });
  } catch {
    return {};
  }
})();

export const UNITS: UnitData[] = Object.values(unitModules).map((module) => module.default);
export const WEAPONS: WeaponData[] = Object.values(weaponModules).map((module) => module.default);
export const DIVISIONS: DivisionData[] = Object.values(divisionModules).map((module) => module.default);

export function getUnitById(id: string): UnitData | undefined {
  return UNITS.find((unit) => unit.id === id);
}

export function getWeaponById(id: string): WeaponData | undefined {
  return WEAPONS.find((weapon) => weapon.id === id);
}

export function getUnitsByCategory(category: string): UnitData[] {
  return UNITS.filter((unit) => unit.category === category);
}

export function getUnitsByFaction(factionPrefix: string): UnitData[] {
  return UNITS.filter((unit) => unit.id.startsWith(factionPrefix));
}

export function getDivisionById(id: string): DivisionData | undefined {
  return DIVISIONS.find((division) => division.id === id);
}

export function getDivisionsByFaction(factionId: string): DivisionData[] {
  return DIVISIONS.filter((division) => division.factionId === factionId);
}

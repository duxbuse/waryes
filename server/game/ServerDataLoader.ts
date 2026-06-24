/**
 * ServerDataLoader - Loads canonical shared game data for the server.
 *
 * Bun scans the shared JSON tree so the server resolves the same unit,
 * weapon, and division records as the client-side shared data facade.
 */

import { Glob } from 'bun';
import { resolve } from 'path';
import { FACTIONS, getFactionById } from '@shared/data/factions';
import type { DivisionData, UnitData, WeaponData } from '@shared/data/types';

const DATA_DIR = resolve(import.meta.dir, '../../shared/src/data');

let units: UnitData[] = [];
let weapons: WeaponData[] = [];
let divisions: DivisionData[] = [];
let loaded = false;

async function loadJsonFiles<T>(pattern: string): Promise<T[]> {
  const results: T[] = [];
  const glob = new Glob(pattern);

  for await (const file of glob.scan({ cwd: DATA_DIR, absolute: true })) {
    try {
      const content = await Bun.file(file).json();
      results.push(content as T);
    } catch (e) {
      console.warn(`[ServerDataLoader] Failed to load ${file}:`, e);
    }
  }

  return results;
}

/** Load all game data. Must be called once at server startup. */
export async function loadGameData(): Promise<void> {
  if (loaded) return;

  const [u, w, d] = await Promise.all([
    loadJsonFiles<UnitData>('units/**/*.json'),
    loadJsonFiles<WeaponData>('weapons/**/*.json'),
    loadJsonFiles<DivisionData>('divisions/**/*.json'),
  ]);

  units = u;
  weapons = w;
  divisions = d;
  loaded = true;

  console.log(`[ServerDataLoader] Loaded ${units.length} units, ${weapons.length} weapons, ${divisions.length} divisions`);
}

export function getUnits(): readonly UnitData[] {
  return units;
}

export function getWeapons(): readonly WeaponData[] {
  return weapons;
}

export function getDivisions(): readonly DivisionData[] {
  return divisions;
}

export function getUnitById(id: string): UnitData | undefined {
  return units.find(u => u.id === id);
}

export function getWeaponById(id: string): WeaponData | undefined {
  return weapons.find(w => w.id === id);
}

export function getDivisionById(id: string): DivisionData | undefined {
  return divisions.find(d => d.id === id);
}

export { FACTIONS, getFactionById };

/**
 * AIGroupAnalysis - Shared deterministic force composition analysis.
 *
 * This keeps the AI's unit-group evaluation in the shared layer while the
 * manager continues to own orchestration and state tracking.
 */

import type { WeaponSlot, WeaponData } from '../data/types';

export interface AIUnitView {
  health: number;
  maxHealth: number;
  category: string;
  getWeapons(): readonly WeaponSlot[];
}

export interface GroupComposition {
  totalUnits: number;
  categoryCounts: Record<string, number>;
  totalStrength: number;
  averageHealth: number;
  hasLogistics: boolean;
  hasInfantry: boolean;
  hasArmor: boolean;
  hasRecon: boolean;
  hasAA: boolean;
  hasArtillery: boolean;
  hasAir: boolean;
  maxWeaponRange: number;
  canCapture: boolean;
  isBalanced: boolean;
  antiArmorCapability: number;
  antiInfantryCapability: number;
}

export function analyzeGroupComposition(
  units: readonly AIUnitView[],
  getWeaponById: (id: string) => WeaponData | undefined
): GroupComposition {
  const composition: GroupComposition = {
    totalUnits: 0,
    categoryCounts: {},
    totalStrength: 0,
    averageHealth: 0,
    hasLogistics: false,
    hasInfantry: false,
    hasArmor: false,
    hasRecon: false,
    hasAA: false,
    hasArtillery: false,
    hasAir: false,
    maxWeaponRange: 0,
    canCapture: false,
    isBalanced: false,
    antiArmorCapability: 0,
    antiInfantryCapability: 0,
  };

  if (units.length === 0) {
    return composition;
  }

  let totalHealthPercent = 0;

  for (const unit of units) {
    if (!unit || unit.health <= 0) continue;

    composition.totalUnits++;
    totalHealthPercent += unit.health / unit.maxHealth;
    composition.totalStrength += unit.health;

    const category = unit.category;
    composition.categoryCounts[category] = (composition.categoryCounts[category] ?? 0) + 1;

    if (category === 'LOG') {
      composition.hasLogistics = true;
      composition.canCapture = true;
    }
    if (category === 'INF') composition.hasInfantry = true;
    if (category === 'TNK') composition.hasArmor = true;
    if (category === 'REC') composition.hasRecon = true;
    if (category === 'AA') composition.hasAA = true;
    if (category === 'ART') composition.hasArtillery = true;
    if (category === 'HEL' || category === 'AIR') composition.hasAir = true;

    for (const weaponSlot of unit.getWeapons()) {
      const weaponData = getWeaponById(weaponSlot.weaponId);
      if (!weaponData) continue;

      if (weaponData.range > composition.maxWeaponRange) {
        composition.maxWeaponRange = weaponData.range;
      }

      if (weaponData.penetration >= 5) {
        composition.antiArmorCapability += weaponData.penetration * weaponSlot.count;
      }

      if (weaponData.damage >= 20 && weaponData.penetration < 5) {
        composition.antiInfantryCapability += weaponData.damage * weaponSlot.count;
      }
    }
  }

  if (composition.totalUnits > 0) {
    composition.averageHealth = totalHealthPercent / composition.totalUnits;
  }

  composition.isBalanced = Object.keys(composition.categoryCounts).length >= 3;

  return composition;
}

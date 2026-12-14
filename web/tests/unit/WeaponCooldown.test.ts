import { describe, expect, it } from 'vitest';
import type { WeaponData } from '@shared/data/types';
import { simContext, simUnit, unitData } from './simContext';

const primary: WeaponData = {
  id: 'primary', name: 'Primary', rateOfFire: 60, damage: 50, range: 100,
  accuracy: 0.8, penetration: 5, suppression: 10, isAntiAir: false, canTargetGround: true,
};
const secondary: WeaponData = { ...primary, id: 'secondary', name: 'Secondary', rateOfFire: 120 };
const auxiliary: WeaponData = { ...primary, id: 'auxiliary', name: 'Auxiliary', rateOfFire: 30 };
const weapons = [primary, secondary, auxiliary];

function createUnit(weaponCount = weapons.length) {
  const context = simContext({ getWeaponData: id => weapons.find(weapon => weapon.id === id) });
  const slots = weapons.slice(0, weaponCount).map(({ id }, index) => ({
    weaponId: id, count: 1, turretMounted: false, maxAmmo: 20 + index,
  }));
  return simUnit(context, { unitData: unitData({ category: 'TNK', weapons: slots }) });
}

describe('Weapon Cooldown System', () => {
  it('starts every weapon ready with no recorded damage', () => {
    const unit = createUnit();
    expect(weapons.map((_, index) => unit.getWeaponCooldown(index))).toEqual([0, 0, 0]);
    expect(weapons.map((_, index) => unit.canWeaponFire(index))).toEqual([true, true, true]);
    expect(weapons.map((_, index) => unit.getWeaponDamageDealt(index))).toEqual([0, 0, 0]);
  });

  it('converts each weapon’s fire rate to its own reload time', () => {
    const unit = createUnit();
    unit.resetWeaponCooldown(0, primary.id);
    expect(weapons.map((_, index) => unit.getWeaponCooldown(index))).toEqual([1, 0, 0]);
    expect(unit.canWeaponFire(0)).toBe(false);
    expect(unit.canFire()).toBe(true);

    unit.resetWeaponCooldown(1, secondary.id);
    unit.resetWeaponCooldown(2, auxiliary.id);
    expect(weapons.map((_, index) => unit.getWeaponCooldown(index))).toEqual([1, 0.5, 2]);
    expect(unit.canFire()).toBe(false);
  });

  it('becomes ready at the exact end of the cooldown and can reload again', () => {
    const unit = createUnit(1);
    unit.setFrozen(false);
    unit.resetWeaponCooldown(0, primary.id);
    unit.addWeaponDamage(0, 50);

    unit.fixedUpdate(0.5);
    expect(unit.getWeaponCooldown(0)).toBe(0.5);
    expect(unit.canWeaponFire(0)).toBe(false);
    unit.fixedUpdate(0.5);
    expect(unit.getWeaponCooldown(0)).toBe(0);
    expect(unit.canWeaponFire(0)).toBe(true);
    expect(unit.getWeaponDamageDealt(0)).toBe(50);

    unit.resetWeaponCooldown(0, primary.id);
    expect(unit.getWeaponCooldown(0)).toBe(1);
    expect(unit.canWeaponFire(0)).toBe(false);
  });

  it('advances concurrent reloads independently', () => {
    const unit = createUnit();
    unit.setFrozen(false);
    weapons.forEach(({ id }, index) => unit.resetWeaponCooldown(index, id));

    unit.fixedUpdate(0.5);
    expect(weapons.map((_, index) => unit.getWeaponCooldown(index))).toEqual([0.5, 0, 1.5]);
    expect(weapons.map((_, index) => unit.canWeaponFire(index))).toEqual([false, true, false]);
    expect(unit.canFire()).toBe(true);
    unit.fixedUpdate(0.5);
    expect(weapons.map((_, index) => unit.canWeaponFire(index))).toEqual([true, true, false]);
  });

  it('becomes ready when a tick exceeds the remaining cooldown', () => {
    const unit = createUnit(1);
    unit.setFrozen(false);
    unit.resetWeaponCooldown(0, primary.id);

    unit.fixedUpdate(2);
    expect(unit.getWeaponCooldown(0)).toBeLessThanOrEqual(0);
    expect(unit.canWeaponFire(0)).toBe(true);
  });

  it('pauses reloads while frozen and resumes when unfrozen', () => {
    const unit = createUnit(1);
    unit.setFrozen(true);
    unit.resetWeaponCooldown(0, primary.id);

    unit.fixedUpdate(1);
    expect(unit.getWeaponCooldown(0)).toBe(1);
    unit.setFrozen(false);
    unit.fixedUpdate(0.5);
    expect(unit.getWeaponCooldown(0)).toBe(0.5);
  });

  it('accumulates damage independently for each weapon', () => {
    const unit = createUnit();
    unit.addWeaponDamage(0, 30);
    unit.addWeaponDamage(1, 50);
    unit.addWeaponDamage(0, 20);
    unit.addWeaponDamage(0, 15);

    expect(weapons.map((_, index) => unit.getWeaponDamageDealt(index))).toEqual([65, 50, 0]);
  });

  it('ignores invalid slot indices and leaves valid slot state intact', () => {
    const unit = createUnit(1);
    unit.resetWeaponCooldown(0, primary.id);
    unit.addWeaponDamage(0, 10);

    for (const index of [-1, 5]) {
      unit.addWeaponDamage(index, 50);
      expect(unit.getWeaponCooldown(index)).toBe(0);
      expect(unit.getWeaponDamageDealt(index)).toBe(0);
    }
    expect(unit.getWeaponCooldown(0)).toBe(1);
    expect(unit.getWeaponDamageDealt(0)).toBe(10);
  });

  it('rearms every weapon and preserves recorded damage', () => {
    const unit = createUnit();
    weapons.forEach(({ id }, index) => {
      unit.resetWeaponCooldown(index, id);
      expect(unit.useWeaponAmmo(index, 2)).toBe(true);
      expect(unit.getWeaponAmmo(index)).toBe(18 + index);
      unit.addWeaponDamage(index, 10 + index);
    });
    unit.resupplyAllWeapons();

    expect(weapons.map((_, index) => unit.getWeaponCooldown(index))).toEqual([0, 0, 0]);
    expect(weapons.map((_, index) => unit.canWeaponFire(index))).toEqual([true, true, true]);
    expect(weapons.map((_, index) => unit.getWeaponAmmo(index))).toEqual([20, 21, 22]);
    expect(weapons.map((_, index) => unit.getWeaponDamageDealt(index))).toEqual([10, 11, 12]);
  });
});

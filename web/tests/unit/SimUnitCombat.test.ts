import * as THREE from 'three';
import { describe, expect, it, vi } from 'vitest';
import { DeterministicRNG } from '@shared/utils/DeterministicRNG';
import type { SimGameContext } from '@shared/core/SimGameContext';
import type { GameMap, WeaponData } from '@shared/data/types';
import { survivingModels } from '@shared/simulation/CombatMath';
import { serializeUnitState } from '@shared/simulation/AuthoritativeGame';
import { simContext, simUnit, unitData } from './simContext';

const rifle: WeaponData = {
  id: 'test_rifle',
  name: 'Test Rifle',
  damage: 20,
  rateOfFire: 60,
  range: 100,
  accuracy: 0.8,
  penetration: 10,
  suppression: 4,
  isAntiAir: false,
  canTargetGround: true,
};

function createContext(rng: SimGameContext['rng'] = { next: () => 0.5 }) {
  return simContext({ rng, getWeaponData: id => id === rifle.id ? rifle : undefined });
}

function createCombatant(team: 'player' | 'enemy', x: number, context = createContext(), armored = false) {
  return simUnit(context, {
    id: team, name: team, team, ownerId: team, position: new THREE.Vector3(x, 0, 0),
    unitData: unitData({
      weapons: [{ weaponId: rifle.id, count: 1, turretMounted: false, maxAmmo: 99 }],
      ...(armored && { armor: { front: 12, side: 5, rear: 3, top: 0 } }),
    }),
  });
}

describe('SimUnit defaults', () => {
  it('seeds the first target scan independently of rendering and keeps deployed veterancy', () => {
    const rng = new DeterministicRNG(8675309);
    const unit = simUnit(simContext({ rng }), { veterancy: 1 });
    expect(unit.targetScanTimer).toBeCloseTo(new DeterministicRNG(8675309).next(), 12);
    expect(unit.veterancy).toBe(1);
  });

  it('uses fallback armor and cannot fire without catalog data', () => {
    const unit = simUnit(simContext());
    for (const side of ['front', 'side', 'rear'] as const) expect(unit.getArmor(side)).toBe(1);
    expect(unit.getArmor('top')).toBe(0);
    expect(unit.getWeapons()).toEqual([]);
    expect(unit.getMaxWeaponRange()).toBe(20);
    expect(unit.canFire()).toBe(false);
  });

  it.each([
    ['player', 'player', true, false, 0x4a9eff],
    ['player', 'ally1', false, true, 0x4aff4a],
    ['enemy', 'enemy', false, false, 0xff4a4a],
  ] as const)('distinguishes %s owner %s', (team, ownerId, player, allied, color) => {
    const unit = simUnit(simContext(), { team, ownerId });
    expect(unit.isPlayerOwned()).toBe(player);
    expect(unit.isAllied()).toBe(allied);
    expect(unit.getUnitColor()).toBe(color);
  });

  it('clamps healing and damage and destroys the unit at zero health', () => {
    const destroyUnit = vi.fn();
    const unit = simUnit(simContext({ destroyUnit }));
    expect(unit.health).toBe(100);
    expect(unit.morale).toBe(100);
    unit.takeDamage(30);
    expect(unit.health).toBe(70);
    unit.heal(20);
    expect(unit.health).toBe(90);
    unit.heal(50);
    expect(unit.health).toBe(100);
    expect(destroyUnit).not.toHaveBeenCalled();
    unit.takeDamage(150);
    expect(unit.health).toBe(0);
    expect(destroyUnit).toHaveBeenCalledWith(unit);
  });
});

describe('SimUnit combat resolution', () => {
  it('uses independent data-driven aim times and keeps missed volleys in the visible shot history', () => {
    const data = [{ ...rifle, aimTime: 0.4, rateOfFire: 1200 }, { ...rifle, id: 'slow', aimTime: 0.65, rateOfFire: 60 }];
    const context = simContext({ getWeaponData: id => data.find(w => w.id === id), rng: { next: () => 0.99 } });
    const shooter = simUnit(context, { unitData: unitData({ weapons: data.map(w =>
      ({ weaponId: w.id, count: 1, turretMounted: true, maxAmmo: 40 })) }) });
    shooter.setFrozen(false);
    const target = createCombatant('enemy', 10, context);
    shooter.setAttackCommand(target);
    const advance = (ticks: number) => {
      for (let i = 0; i < ticks; i++) shooter.fixedUpdate(1 / 60);
      return serializeUnitState(shooter);
    };
    const start = advance(23);
    expect(start.aim?.elapsed).toBeCloseTo(23 / 60);
    expect(start.aim?.yaw).toBeCloseTo(Math.PI / 2);
    expect(start.rotationY).toBe(0);
    expect(start.shots).toBeUndefined();
    expect(advance(4).shots?.map(s => [s.slot, s.tick])).toEqual([[0, 24], [0, 27]]);
    expect(advance(12).shots?.at(-1)).toMatchObject({ slot: 1, tick: 39 });
    expect(target.health).toBe(100);
    data[0]!.aimTime = 0.25;
    data[0]!.rateOfFire = 120;
    shooter.setAttackCommand(createCombatant('enemy', -10, context));
    expect(advance(14).shots).toBeUndefined();
    expect(advance(1).shots?.[0]).toMatchObject({ tick: 54, slot: 0 });
    expect(advance(29).shots).toBeUndefined();
    expect(advance(1).shots?.[0]).toMatchObject({ tick: 84, slot: 0 });
  });

  it('delays damage on idle and building attacks, and restarts aiming after loss of sight', () => {
    const context = createContext({ next: () => 0.1 });
    context.getWeaponData = () => ({ ...rifle, aimTime: 0.3 });
    const shooter = createCombatant('player', 0, context);
    const target = createCombatant('enemy', 10, context);
    shooter.setFrozen(false);
    shooter.targetScanTimer = 0;
    context.getAllUnits = () => [target];
    let visible = true;
    context.canAutoEngage = () => visible;
    const tick = () => { shooter.fixedUpdate(0.1); shooter.updateIdleActions(0.1); };
    tick(); tick();
    expect(target.health).toBe(100);
    visible = false;
    tick();
    expect(serializeUnitState(shooter).aim).toBeUndefined();
    visible = true;
    shooter.targetScanTimer = 0;
    tick(); tick();
    expect(target.health).toBe(100);
    tick();
    expect(target.health).toBeLessThan(100);
    const damage = context.damageBuilding = vi.fn();
    const second = createCombatant('player', 0, context);
    second.setFrozen(false);
    second.setAttackBuildingCommand({ type: 'shop', x: 8, z: 0, width: 3, depth: 3, height: 2, garrisonCapacity: 0 });
    second.fixedUpdate(0.2);
    expect(damage).not.toHaveBeenCalled();
    second.fixedUpdate(0.1);
    expect(damage).toHaveBeenCalledOnce();
    for (let i = 0; i < 10; i++) second.fixedUpdate(0.1);
    expect(damage).toHaveBeenCalledTimes(2);
  });

  it('preserves fractional tick intervals when the roster rate changes', () => {
    const context = createContext({ next: () => 0.99 });
    context.getWeaponData = () => ({ ...rifle, aimTime: 0, rateOfFire: 480 });
    const shooter = createCombatant('player', 0, context);
    shooter.setFrozen(false);
    shooter.setAttackCommand(createCombatant('enemy', 10, context));
    const fired = [];
    for (let i = 0; i < 61; i++) {
      shooter.fixedUpdate(1 / 60);
      if (shooter.shots.at(-1)?.tick === shooter.fireTick) fired.push(shooter.fireTick);
    }
    expect(fired).toEqual([1, 9, 16, 24, 31, 39, 46, 54, 61]);
  });

  it('loses members at whole health shares and never removes the last living one', () => {
    expect([16, 15, 14, 8, 0.01, 0].map(hp => survivingModels(hp, 16, 8))).toEqual([8, 8, 7, 4, 1, 0]);
    expect(survivingModels(5, 10, 2)).toBe(1);
    expect(survivingModels(5.000000000000001, 10, 2)).toBe(1);
    expect(survivingModels(5.001, 10, 2)).toBe(2);
    expect(survivingModels(1, 10, 1)).toBe(1);
  });

  it('scales damage after armour, including buildings, and recovers it with healing', () => {
    const context = createContext();
    const damageBuilding = vi.fn();
    context.damageBuilding = damageBuilding;
    const attacker = simUnit(context, { unitData: unitData({
      modelCount: 8, weapons: [{ weaponId: rifle.id, count: 1, turretMounted: false, maxAmmo: 5 }],
    }) });
    attacker.setFrozen(false);
    const shoot = () => {
      const target = createCombatant('enemy', 10, context, true);
      attacker.setAttackCommand(target);
      attacker.fixedUpdate(1);
      return target.maxHealth - target.health;
    };
    const full = shoot();
    expect(full).toBeGreaterThan(0);
    attacker.applyAuthoritativeVitals(50, 100);
    expect(shoot()).toBeCloseTo(full / 2);
    attacker.setAttackBuildingCommand({ type: 'shop', x: 8, z: 0, width: 3, depth: 3, height: 2, garrisonCapacity: 0 });
    attacker.fixedUpdate(1);
    expect(damageBuilding.mock.calls[0]?.[1]).toBe(14.5);
    attacker.heal(50);
    expect(shoot()).toBeCloseTo(full);
    expect(attacker.getWeaponDamageDealt(0)).toBeCloseTo(full * 2.5);
  });

  it('replenishes survivors and ammunition only after a pause at an active friendly supply point', () => {
    const point = { team: 'enemy', isActive: true, radius: 10, x: 0, z: 0 };
    const context = simContext({ currentMap: { resupplyPoints: [point] } as GameMap });
    const unit = simUnit(context, { unitData: unitData({
      modelCount: 8, weapons: [{ weaponId: rifle.id, count: 1, turretMounted: false, maxAmmo: 5 }],
    }) });
    unit.setFrozen(false);
    unit.useWeaponAmmo(0);
    unit.takeDamage(50);
    const wait = (seconds: number) => { for (let i = 0; i < seconds * 10; i++) unit.fixedUpdate(0.1); };
    wait(6);
    point.team = 'player';
    point.isActive = false;
    wait(6);
    point.isActive = true;
    point.x = 11;
    wait(6);
    point.x = 0;
    wait(3);
    expect(unit.health).toBe(50);
    unit.takeDamage(1);
    wait(3);
    expect(unit.health).toBe(49);
    expect(unit.getWeaponAmmo(0)).toBe(4);
    wait(1);
    expect(unit.health).toBeCloseTo(59);
    expect(unit.getWeaponAmmo(0)).toBe(5);
    wait(6);
    expect(unit.health).toBe(100);
    unit.takeDamage(100);
    unit.heal(100);
    wait(6);
    expect(unit.health).toBe(0);
  });

  it('uses the shared combat path for a deterministic attack', () => {
    const rngValues = [0.25, 0.25, 0.1, 0.9, 0.05];
    const context = createContext({ next: () => rngValues.shift() ?? 0.5 });

    const attacker = createCombatant('player', 0, context, true);
    const target = createCombatant('enemy', 10, context, true);

    attacker.setFrozen(false);
    attacker.setAttackCommand(target);

    attacker.fixedUpdate(1);

    expect(target.health).toBe(42);
    expect(attacker.getWeaponDamageDealt(0)).toBe(58);
  });

  it('engages on attack-move only while a target is visible and then keeps following the route', () => {
    const context = createContext({ next: () => 0.2 });
    const canAutoEngage = vi.fn().mockReturnValue(false);
    context.canAutoEngage = canAutoEngage;
    const attacker = createCombatant('player', 0, context);
    const target = createCombatant('enemy', 10, context);
    context.getAllUnits = () => [target];

    attacker.setFrozen(false);
    attacker.setAttackMoveCommand(new THREE.Vector3(30, 0, 0));
    attacker.fixedUpdate(0.1);
    const approachX = attacker.simPosition.x;
    expect(approachX).toBeGreaterThan(0);
    expect(target.health).toBe(100);

    canAutoEngage.mockReturnValue(true);
    attacker.fixedUpdate(0.1);
    expect(target.health).toBeLessThan(100);
    expect(attacker.getCurrentCommand().type).toBe('attackMove');

    canAutoEngage.mockReturnValue(false);
    attacker.fixedUpdate(0.1);
    expect(attacker.simPosition.x).toBeGreaterThan(approachX);
  });

  it('returns fire at the visible attacker without dropping an active move order', () => {
    const context = createContext({ next: () => 0.2 });
    context.canAutoEngage = () => true;
    const attacker = createCombatant('enemy', 10, context);
    const defender = createCombatant('player', 0, context);
    attacker.setFrozen(false);
    defender.setFrozen(false);
    defender.setReturnFireOnly(true);
    defender.setMoveCommand(new THREE.Vector3(-30, 0, 0));
    defender.fixedUpdate(0.1);
    expect(attacker.health).toBe(100);

    attacker.setAttackCommand(defender);
    attacker.fixedUpdate(0.1);
    expect(defender.health).toBeLessThan(100);
    defender.fixedUpdate(0.1);
    expect(attacker.health).toBeLessThan(100);
    expect(defender.getCurrentCommand().type).toBe('move');
  });

  it('ignores damage until spawn protection expires', () => {
    const unit = createCombatant('player', 0);
    unit.setSpawnProtection(5);
    unit.decrementSpawnProtection(4);
    unit.takeDamage(50);
    expect(unit.hasSpawnProtection).toBe(true);
    expect(unit.health).toBe(100);

    unit.decrementSpawnProtection(1);
    unit.takeDamage(50);
    expect(unit.hasSpawnProtection).toBe(false);
    expect(unit.health).toBe(50);
  });

  it('routes the unit and clears its move when accumulated morale loss reaches zero', () => {
    const unit = createCombatant('player', 0);
    unit.setMoveCommand(new THREE.Vector3(30, 0, 0));

    unit.suppressMorale(60);
    expect(unit.morale).toBe(40);
    expect(unit.isRouting).toBe(false);
    expect(unit.getCurrentCommand().type).toBe('move');

    unit.suppressMorale(50);
    expect(unit.morale).toBe(0);
    expect(unit.isRouting).toBe(true);
    expect(unit.getCurrentCommand().type).toBe('none');
  });

  it('caps suppression, then restores firing as suppression falls', () => {
    const unit = createCombatant('player', 0);
    expect(unit.suppression).toBe(0);
    unit.addSuppression(30);
    expect(unit.suppression).toBe(30);

    unit.addSuppression(100);
    expect(unit.suppression).toBe(100);
    expect(unit.canFire()).toBe(false);

    unit.recoverSuppression(30);
    expect(unit.suppression).toBe(70);
    expect(unit.canFire()).toBe(true);

    unit.recoverSuppression(100);
    expect(unit.suppression).toBe(0);
  });

  it('tracks kills and promotes the unit at each veterancy threshold', () => {
    const unit = createCombatant('player', 0);
    expect(unit.kills).toBe(0);
    expect(unit.veterancy).toBe(0);

    unit.addKill();
    unit.addKill();
    expect(unit.kills).toBe(2);
    expect(unit.veterancy).toBe(0);

    unit.addKill();
    expect(unit.kills).toBe(3);
    expect(unit.veterancy).toBe(1);

    for (let kills = 3; kills < 6; kills++) unit.addKill();
    expect(unit.kills).toBe(6);
    expect(unit.veterancy).toBe(1);

    unit.addKill();
    expect(unit.kills).toBe(7);
    expect(unit.veterancy).toBe(2);
  });
});

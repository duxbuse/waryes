import { describe, expect, it } from 'bun:test';
import type { CaptureZone } from '@shared/data/types';
import { MatchClock, getMatchRules } from '@shared/simulation/MatchRules';
import { SimEconomyManager, countUnitsInZone } from '@shared/simulation/SimEconomyManager';

function fixture(objectiveType: CaptureZone['objectiveType'] = 'radio_tower') {
  const zone: CaptureZone = {
    id: 'alpha', name: 'Alpha', owner: 'neutral', captureProgress: 0,
    x: 0, z: 0, width: 30, height: 30, pointsPerTick: 3, objectiveType,
  };
  const teams = new Set<string>();
  const sim = new SimEconomyManager();
  sim.initialize([zone], (_, team) => teams.has(team) ? 1 : 0);
  sim.registerPlayer('host', 'player');
  sim.registerPlayer('guest', 'enemy');
  return { sim, teams, zone };
}

describe('headless capture rules', () => {
  it('requires three continuous seconds without opposition and retains a claimed zone when vacated', () => {
    const { sim, teams, zone } = fixture();
    teams.add('player');
    for (let i = 0; i < 179; i++) sim.update(1 / 60);
    expect(zone.owner).toBe('neutral');
    expect(zone.captureProgress).toBeCloseTo(100 * 179 / 180);
    sim.update(1 / 60);
    expect(zone.owner).toBe('player');
    expect(sim.getCaptureEvents()).toEqual([{ zoneId: 'alpha', capturedBy: 'player' }]);
    teams.clear();
    sim.update(1);
    expect(zone.owner).toBe('player');
    expect(sim.getCaptureEvents()).toHaveLength(0);
    expect(sim.getScore()).toEqual({ player: 3, enemy: 0 });
  });

  it('freezes progress and stops points for contested zones, cancels abandoned attempts', () => {
    const { sim, teams, zone } = fixture();
    teams.add('player');
    sim.update(3);
    teams.add('enemy');
    sim.update(1);
    expect(sim.getScore().player).toBe(0);
    teams.delete('player');
    sim.update(1);
    expect(zone.capturingTeam).toBe('enemy');
    teams.add('player');
    sim.update(2);
    expect(zone.captureProgress).toBeCloseTo(100 / 3);
    teams.clear();
    sim.update(1);
    expect(zone.capturingTeam).toBeUndefined();
    expect(zone.captureProgress).toBe(100);
    expect(zone.owner).toBe('player');
  });

  it('discounts one accepted reinforcement per player on the first depot capture only', () => {
    const { sim, teams } = fixture('supply_depot');
    sim.registerPlayer('ally', 'player');
    teams.add('player');
    sim.update(3);
    expect(sim.getReinforcementDiscount('host')).toBe(10);
    expect(sim.getReinforcementDiscount('guest')).toBe(0);
    expect(sim.spendReinforcement('host', 1520)).toBe(false);
    expect(sim.spendReinforcement('host', 20)).toBe(true);
    expect(sim.getCredits('host')).toBe(1490);
    expect(sim.getReinforcementDiscount('ally')).toBe(10);
    expect(sim.spendReinforcement('ally', 5)).toBe(true);
    expect(sim.getCredits('ally')).toBe(1500);
    teams.delete('player');
    teams.add('enemy');
    sim.update(3);
    teams.delete('enemy');
    teams.add('player');
    sim.update(3);
    expect(sim.getReinforcementDiscount('host')).toBe(0);
    expect(sim.getReinforcementDiscount('ally')).toBe(0);
    expect(sim.getReinforcementDiscount('guest')).toBe(10);
  });

  it('awards a supply cache once per team and depot income on each uncontested tick', () => {
    const { sim, teams } = fixture('supply_cache');
    teams.add('player');
    sim.update(3);
    expect(sim.getCredits('host')).toBe(1520);
    teams.delete('player');
    teams.add('enemy');
    sim.update(3);
    expect(sim.getCredits('guest')).toBe(1530);
    teams.delete('enemy');
    teams.add('player');
    sim.update(3);
    expect(sim.getCredits('host')).toBe(1540);
    const depot = fixture('supply_depot');
    depot.teams.add('player');
    depot.sim.update(4);
    expect(depot.sim.getCredits('host')).toBe(1515);
    expect(depot.sim.getScore().player).toBe(3);
  });
});

it('counts only live dismounted units, including positions on the edge of the capture area', () => {
  const { zone } = fixture();
  const unit = { health: 1, isMounted: false, position: { x: -15, z: 15 } };
  const units = [
    unit, { ...unit, health: 0 }, { ...unit, isMounted: true },
    { ...unit, position: { x: 0, z: 15.1 } },
  ];
  expect(countUnitsInZone(zone, units)).toBe(1);
  unit.position.x = -15.1;
  expect(countUnitsInZone(zone, units)).toBe(0);
});

describe('match settings', () => {
  it('rejects invalid clock periods before starting a simulation', () => {
    expect(() => getMatchRules('small', { tickSeconds: 0 })).toThrow(RangeError);
    expect(() => getMatchRules('medium', { captureSeconds: -1 })).toThrow(RangeError);
    expect(() => getMatchRules('large', { overtimeSeconds: Infinity })).toThrow(RangeError);
  });

  it('uses a timed small map and configurable victory conditions on larger maps', () => {
    expect(getMatchRules('small').victoryPoints).toBeNull();
    expect(getMatchRules('medium').victoryPoints).toBe(2000);
    expect(getMatchRules('large', { victoryPoints: null, durationSeconds: 240 })).toMatchObject({
      victoryPoints: null, durationSeconds: 240,
    });
  });

  it('rejects overtime for an insurmountable lead or if only the leading side is capturing', () => {
    const clock = new MatchClock(getMatchRules('small'));
    const { zone } = fixture();
    zone.capturingTeam = 'player';
    clock.checkOvertime(600, { player: 1, enemy: 0 }, [zone]);
    expect(clock.overtime).toBe(false);
    zone.capturingTeam = 'enemy';
    clock.checkOvertime(600, { player: 22, enemy: 0 }, [zone]);
    expect(clock.overtime).toBe(false);
    clock.checkOvertime(600, { player: 21, enemy: 0 }, [zone]);
    expect(clock.overtime).toBe(true);
    expect(clock.secondsRemaining(630)).toBe(0);
  });
});

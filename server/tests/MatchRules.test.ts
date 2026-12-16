import { describe, expect, it } from 'bun:test';
import { MAP_SIZES, PLAYABLE_MAP_SIZES } from '@shared/data/mapSizes';
import type { CaptureZone } from '@shared/data/types';
import { MatchClock, getMatchRules, matchTickLimit } from '@shared/simulation/MatchRules';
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
  it('awards the number printed on each flag and keeps the same time to win with six or twelve', () => {
    for (const payouts of [[2, 2, 2, 2, 4, 4], [1, 2, 3, 1, 2, 3, 1, 2, 3, 1, 2, 3]]) {
      const { zone } = fixture();
      const zones = payouts.map((pointsPerTick, i) => ({ ...zone, id: String(i), pointsPerTick }));
      const sim = new SimEconomyManager(getMatchRules('xl', {}, zones));
      sim.initialize(zones, (_, side) => Number(side === 'player'));
      sim.update(4);
      expect(sim.getScore().player).toBe(payouts.reduce((a,b) => a+b));
      sim.update(498 * 4);
      expect(sim.getVictoryWinner()).toBeNull();
      sim.update(4);
      expect(sim.getVictoryWinner()).toBe('player');
    }
  });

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

  it('banks nine equal income waves independently of scores, territory and overtime', () => {
    const { sim, teams } = fixture('supply_depot');
    sim.registerPlayer('ally', 'player');
    teams.add('player');
    for (let i = 0; i < 3599; i++) sim.update(1/60);
    expect(sim.getScore()).toEqual({player:42, enemy:0});
    expect(sim.getCredits('host')).toBe(1500);
    sim.update(1/60);
    expect(sim.getCredits('host')).toBe(1700);
    expect(sim.getCredits('guest')).toBe(1700);
    expect(sim.spendCredits('guest', 55)).toBe(true);
    sim.update(570);
    expect(sim.getCredits('host')).toBe(3300);
    expect(sim.getCredits('ally')).toBe(3300);
    expect(sim.getCredits('guest')).toBe(3245);
  });

  it('scores a supply cache without awarding cash on capture, recapture or scoring ticks', () => {
    const { sim, teams } = fixture('supply_cache');
    for (const side of ['player','enemy','player']) {
      teams.clear();
      teams.add(side);
      sim.update(4);
    }
    expect(sim.getScore()).toEqual({player:6, enemy:3});
    expect(sim.getCredits('host')).toBe(1500);
    expect(sim.getCredits('guest')).toBe(1500);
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
  it('allows one minute per kilometre, with a win at one third of all available points', () => {
    for (const size of PLAYABLE_MAP_SIZES) {
      const km = MAP_SIZES[size].width / 1000;
      expect(getMatchRules(size)).toMatchObject({
        durationSeconds: km * 60, victoryPoints: km * 90, overtimeSeconds: 30, waveSeconds: 60, waveCredits: 200,
      });
      expect(matchTickLimit(size)).toBe((km * 60 + 30) * 60);
    }
    expect(getMatchRules('xl', { durationSeconds: 300, victoryPoints: null })).toMatchObject({
      durationSeconds: 300, victoryPoints: null,
    });
  });

  it('rejects invalid clock periods before starting a simulation', () => {
    expect(() => getMatchRules('small', { tickSeconds: 0 })).toThrow(RangeError);
    expect(() => getMatchRules('medium', { captureSeconds: -1 })).toThrow(RangeError);
    expect(() => getMatchRules('large', { overtimeSeconds: Infinity })).toThrow(RangeError);
  });

  it('uses a timed small map and configurable victory conditions on larger maps', () => {
    expect(getMatchRules('small').victoryPoints).toBeNull();
    expect(matchTickLimit('small')).toBe(37800);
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

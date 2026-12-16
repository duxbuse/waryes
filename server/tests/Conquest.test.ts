import { expect, it } from 'bun:test';
import { Vector3 } from 'three';
import { generateCountrysideMap } from '@shared/maps/countryside/generateCountrysideMap';
import { MapGenerator } from '@shared/maps/generation/MapGenerator';
import { getGroundNavigation } from '@shared/simulation/GroundNavigation';
import { getMatchRules, MatchClock } from '@shared/simulation/MatchRules';
import { LostTransmission } from '@shared/simulation/LostTransmission';

const map = new MapGenerator(42, 'small').generate();
it('allows exact ties, overtime and a remaining transmission before calling a game', () => {
  const clock = new MatchClock(getMatchRules('small'));
  const score = { player: 90, enemy: 20 };
  // Ten possible payouts from 588s through 628s, including overtime.
  expect(clock.lockedWinner(588, score, map.captureZones, 0)).toBeNull();
  score.player++;
  expect(clock.lockedWinner(588, score, map.captureZones, 0)).toBe('player');
  expect(clock.lockedWinner(588, score, map.captureZones, 30)).toBeNull();
});

it('announces one independent relay, pauses under contest and caps recovery at the deficit', () => {
  for (const gap of [18, 100, -60]) {
    const score = {player:120, enemy:120+gap};
    const relay = new LostTransmission(map);
    const update = (t:number, contested=false) => relay.update(t, score, (_,side) => side==='player'?5:Number(contested));
    update(179);
    expect(relay.state).toBeUndefined();
    update(180);
    expect(relay.state?.phase).toBe('warning');
    const site = relay.state!;
    expect(site.z * gap).toBeLessThan(0);
    for (const z of map.captureZones)
      expect(Math.abs(z.x-site.x)>(z.width+site.width)/2 || Math.abs(z.z-site.z)>(z.height+site.height)/2).toBeTrue();
    for (let second=210;second<=219;second++) update(second);
    for (let second=220;second<=229;second++) update(second,true);
    expect(score.player).toBe(120);
    for (let second=230;second<=236;second++) update(second);
    expect(relay.state?.phase).toBe('resolved');
    expect(score.player).toBe(120+Math.min(30, Math.max(0,gap)));
    update(420);
    expect(relay.state).toBeUndefined();
  }
});

it('skips the side objective in close games', () => {
  const relay = new LostTransmission(map);
  relay.update(180,{player:40,enemy:40},()=>0);
  relay.update(210,{player:80,enemy:40},()=>0);
  expect(relay.state).toBeUndefined();
});

const wide = {
  ...map, size: 'xl' as const, width: 100000, height: 100000, cellSize: 400, buildings: [],
  resupplyPoints: map.resupplyPoints.map(p => ({ ...p, x: -3400, z: p.team === 'player' ? -50000 : 50000 })),
  deploymentZones: map.deploymentZones.map(d => ({ ...d, minZ: d.team === 'player' ? -47000 : 39000, maxZ: d.team === 'player' ? -39000 : 47000 })),
};

it.each([-1250, 19000])('schedules one recovery at 30% of regulation within reach of a unit at z=%i', z => {
  const runner = {
    health: 100, speed: 10, position: new Vector3(2000, 0, z),
    isMounted: false, isGarrisoned: false, isExiting: false, isRouting: false,
  };
  const relay = new LostTransmission(wide, 6000, () => [runner]);
  const update = (t: number) => relay.update(t, { player: 0, enemy: 50 }, () => 0);
  update(1799);
  expect(relay.state).toBeUndefined();
  update(1800);
  expect(relay.state?.phase).toBe('warning');
  const site = relay.state!;
  const distance = runner.position.distanceTo(new Vector3(site.x, 0, site.z));
  expect(distance).toBeGreaterThan(100);
  expect(distance / runner.speed).toBeLessThanOrEqual(70);
  update(1830);
  expect(relay.state?.phase).toBe('active');
  update(1890);
  update(3600);
  expect(relay.state).toBeUndefined();
  expect(relay.availablePoints).toBe(0);
});

it('keeps a wide-map relay within one mobile reinforcement trip for either trailing side', () => {
  for (const field of [wide, generateCountrysideMap(46)]) {
    const nav = getGroundNavigation(field);
    for (const team of ['player', 'enemy'] as const) {
      const relay = new LostTransmission(field, 600);
      relay.update(180, { player: 20, enemy: 20, [team]: 0 }, () => 0);
      expect(relay.state?.phase).toBe('warning');
      const site = relay.state!;
      const entry = field.resupplyPoints.find(p => p.team === team && p.isActive)!;
      const axis = field.countryside ? 'x' : 'z';
      expect(site[axis] * entry[axis]).toBeGreaterThan(0);
      const start = new Vector3(entry.x, 0, entry.z);
      const path = nav.findPath(start, new Vector3(site.x, 0, site.z))!;
      const distance = path.reduce((sum, p, i) => sum + p.distanceTo(path[i-1] ?? start), 0);
      expect(distance).toBeLessThanOrEqual(70 * 60);
      for (const c of field.captureZones)
        expect(Math.abs(c.x-site.x) > (c.width+site.width)/2 || Math.abs(c.z-site.z) > (c.height+site.height)/2).toBeTrue();
    }
  }
});

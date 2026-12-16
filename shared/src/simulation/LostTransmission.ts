import { MathUtils, Vector3 } from 'three';
import { isWideMap } from '../data/mapSizes';
import type { CaptureZone, GameMap } from '../data/types';
import { getGroundNavigation } from './GroundNavigation';
import { getMatchRules } from './MatchRules';
import type { CountUnitsInZoneFn, TeamScore } from './SimEconomyManager';
import type { SimUnit } from './SimUnit';

export interface RelayState {
  x: number;
  z: number;
  width: number;
  height: number;
  phase: 'warning' | 'active' | 'resolved';
  seconds: number;
  side?: 'player' | 'enemy';
  contested: boolean;
  held: number;
  recovered: number;
}

const NOTICE = 30, ACTIVE = 60, HOLD = 15;
export function relayTravelTime(relay: Partial<Pick<RelayState, 'seconds' | 'phase'>>) {
  return (relay.seconds ?? Infinity) + (relay.phase === 'warning' ? ACTIVE : 0) - HOLD;
}

const TRAVEL_SECONDS = NOTICE + ACTIVE - HOLD - 5;
type Runner = Pick<SimUnit, 'position' | 'speed' | 'health' | 'isMounted' | 'isRouting' | 'isExiting' | 'isGarrisoned'>;
type GetUnits = (team: 'player' | 'enemy') => readonly Runner[];

function findSite(map: GameMap, trailing: 'player' | 'enemy', units: readonly Runner[]): CaptureZone | undefined {
  const nav = getGroundNavigation(map);
  const size = map.size === 'small' ? 22 : 44;
  const sign = map.seed % 2 ? -1 : 1;
  const direction = trailing === 'player' ? -1 : 1;
  function candidate(x: number, z: number, start?: Vector3, range = 0): CaptureZone | undefined {
    if (map.captureZones.some(c => Math.abs(x-c.x) < (c.width+size)/2+8 && Math.abs(z-c.z) < (c.height+size)/2+8)) return;
    if (map.deploymentZones.some(d => x+size/2 > d.minX && x-size/2 < d.maxX && z+size/2 > d.minZ && z-size/2 < d.maxZ)) return;
    const target = new Vector3(x, 0, z);
    if (!nav.contains(target)) return;
    if (start) {
      const path = nav.findPath(start, target);
      if (!path || path.reduce((sum, p, i) => sum + p.distanceTo(path[i-1] ?? start), 0) > range) return;
    }
    if (!map.deploymentZones.every(d => nav.findPath(new Vector3((d.minX+d.maxX)/2, 0, (d.minZ+d.maxZ)/2), target))) return;
    return {id:'relay', name:'Relay', x,z,width:size,height:size,owner:'neutral',pointsPerTick:0,captureProgress:0};
  }

  if (!isWideMap(map.size)) {
    for (const offset of [0.15, 0.12, 0.09, 0.06, 0.03, 0]) {
      for (const flank of [.42, -.42, .35, -.35, .23, -.23, .12, -.12, 0]) {
        const site = candidate(map.width * flank * sign, map.height * offset * direction);
        if (site) return site;
      }
    }
    return;
  }

  // Prefer a diversion near the fighting. If cut off, try the relief wave's entrance.
  const depth = map.countryside ? 'x' : 'z';
  const lateral = map.countryside ? 'z' : 'x';
  const runner = units.filter(u => u.health > 0 && u.speed > 0 && !u.isRouting && !u.isExiting && !u.isMounted && !u.isGarrisoned)
    .sort((a, b) => Math.abs(a.position[depth]) - Math.abs(b.position[depth]))[0];
  const entry = map.resupplyPoints.find(p => p.team === trailing && p.isActive);
  for (const origin of [runner, entry && { position: entry, speed: 60 }]) {
    if (!origin) continue;
    const start = new Vector3(origin.position.x, 0, origin.position.z);
    const range = TRAVEL_SECONDS * Math.min(60, origin.speed);
    for (const advance of [.75, .55, .35]) {
      // Aim just inside friendly ground, even when a unit has crossed the centre.
      const reach = range * advance;
      const front = MathUtils.clamp(100 * direction, start[depth] - reach, start[depth] + reach);
      for (const flank of [.35, -.35, .15, -.15, 0]) {
        const side = start[lateral] + flank * range * sign;
        const site = map.countryside ? candidate(front, side, start, range) : candidate(side, front, start, range);
        if (site) return site;
      }
    }
  }
}

/** Optional recovery, never a fourth scoring zone. Uses battle time, including in replays. */
export class LostTransmission {
  private site: CaptureZone | undefined;
  private previous = 0;
  private resolvedUntil = 0;
  state: RelayState | undefined;
  private readonly warning: number;
  constructor(private readonly map: GameMap, duration = getMatchRules(map.size).durationSeconds,
    private readonly getUnits: GetUnits = () => []) {
    this.warning = isWideMap(map.size) ? duration * 0.3 : 180;
  }

  get availablePoints() {
    return this.previous < this.warning || (this.state && this.state.phase !== 'resolved') ? 30 : 0;
  }

  update(now: number, score: TeamScore, count: CountUnitsInZoneFn): void {
    const last = this.previous;
    this.previous = now;
    if (now < this.warning) return;
    const open = this.warning + NOTICE, close = open + ACTIVE;
    if (last < this.warning && Math.abs(score.player - score.enemy) >= 10) {
      const trailing = score.player < score.enemy ? 'player' : 'enemy';
      this.site = findSite(this.map, trailing, this.getUnits(trailing));
      if (this.site) {
        const {x,z,width} = this.site;
        this.state = {x,z,width,height:width,phase:'warning',seconds:NOTICE,contested:false,held:0,recovered:0};
      }
    }
    const s = this.state;
    if (!s || !this.site) return;
    if (s.phase === 'resolved') {
      if (now >= this.resolvedUntil) this.state = undefined;
      return;
    }
    if (now < open) {
      s.seconds = Math.ceil(open-now);
      return;
    }
    s.phase = 'active';
    s.seconds = Math.ceil(close-now);
    const blue = count(this.site,'player') > 0, red = count(this.site,'enemy') > 0;
    s.contested = blue && red;
    if (!s.contested) {
      const side = blue ? 'player' : red ? 'enemy' : undefined;
      if (s.side !== side) s.held = 0;
      if (!side) delete s.side;
      else {
        s.side = side;
        s.held += Math.max(0, Math.min(now,close)-Math.max(last,open));
        if (s.held >= HOLD - 1e-8) {
          s.recovered = Math.min(30, Math.max(0, score[side==='player'?'enemy':'player'] - score[side]));
          score[side] += s.recovered;
          s.phase = 'resolved';
          this.resolvedUntil = now+5;
          return;
        }
      }
    }
    if (now >= close) this.state = undefined;
  }
}

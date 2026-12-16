import { requiresTransport } from '../data/deckRules';
import { GAME_CONSTANTS, type DeckData, type GameMap } from '../data/types';
import { GamePhase } from '../core/GamePhase';
import { ConquestPlan } from '../ai/ConquestPlan';
import { TICKS_PER_SECOND, travelMetresPerSecond } from './MatchRules';
import { relayTravelTime } from './LostTransmission';
import { planWave, planOrders, waveETA, type Difficulty, type Personality } from '../ai/PlayerAI';
import type { AuthoritativeMatchResult, AuthoritativeStateSnapshot } from '../multiplayer/AuthoritativeState';
import { CommandType, type GameCommand } from '../multiplayer/CommandProtocol';
import {
  AuthoritativeGame,
  type SimulationData,
  type SimulationImpact,
  type SimulationEvent,
} from './AuthoritativeGame';
import { playerSnapshot } from './playerSnapshot';

export interface Commander {
  id: string;
  team: 'player' | 'enemy';
  difficulty?: Difficulty;
  divisionId?: string;
  deck?: DeckData;
  personality?: Personality;
  credits: number;
  remaining: Record<string, number>;
}
export interface SkirmishSetup {
  map: GameMap;
  players: Commander[];
  units: {
    id: string;
    team: Commander['team'];
    ownerId: string;
    unitType: string;
    cardIndex?: number;
    x: number;
    z: number;
    returnFireOnly?: boolean;
  }[];
}
export type BattleEvent =
  | { type: 'loss'; team: Commander['team']; ownerId: string; id: string; x: number; y: number; z: number }
  | { type: 'plan'; playerId: string; objective: string }
  | ({ type: 'impact' } & SimulationImpact)
  | { type: 'purchase'; cost: number }
  | { type: 'arrival'; id: string }
  | { type: 'rejected'; command: CommandType };

export interface BattleFrame {
  snapshot: AuthoritativeStateSnapshot;
  events: BattleEvent[];
}

/** Manual, fixed-step driver shared by the browser worker and headless balance runs. */
export class SkirmishSimulation {
  readonly game: AuthoritativeGame;
  private readonly strategies = new Map<string, ConquestPlan>();
  private readonly schedules = new Map<string, number>();
  private readonly owners = new Map<string, string>();
  private result?: AuthoritativeMatchResult;
  private events: BattleEvent[] = [];

  constructor(
    private readonly setup: SkirmishSetup,
    data: SimulationData,
    private readonly presentation = false,
  ) {
    const { map, players, units } = setup;
    this.game = new AuthoritativeGame({
      mapSeed: map.seed,
      mapSize: map.size,
      data,
      emitImpacts: presentation,
      onEvent: (message) => this.observe(message),
      onPurchase: (id, cost) => {
        if (presentation && id === 'player') this.events.push({ type: 'purchase', cost });
      },
    });
    this.game.initialize(map);
    for (const p of players) {
      if (p.difficulty) this.strategies.set(p.id, new ConquestPlan());
      this.game.setPlayerTeam(p.id, p.team);
      this.game.registerPlayerEconomy(p.id, p.team);
      this.game.restoreDeployment(p.id, p.credits, p.remaining, p.deck);
    }
    for (const u of units) {
      const unit = this.game.restoreUnit(u.ownerId, u.unitType, u.cardIndex, u.id, u.x, u.z);
      if (u.returnFireOnly) unit.setReturnFireOnly(true);
    }
    if (presentation) {
      for (const u of this.game.getAllUnits()) this.owners.set(u.id, u.ownerId);
    }
    this.game.finishDeployment();
    this.game.advanceTicks(1);
  }

  submit(command: GameCommand): boolean {
    const accepted = this.game.receiveCommand({ ...command, playerId: 'player' });
    if (!accepted) this.events.push({ type: 'rejected', command: command.type });
    return accepted;
  }

  step(ticks: number): void {
    for (let i = 0; i < ticks && this.game.phase === GamePhase.Battle; i++) {
      for (const player of this.setup.players) {
        if (player.difficulty && (this.schedules.get(player.id) ?? 0) <= this.game.getTick())
          this.decide(player, player.difficulty);
      }
      this.game.advanceTicks(1);
    }
  }

  getStrategy(id: string) {
    const plan = this.strategies.get(id);
    return { strategy: plan?.mode, strategyReviews: plan?.reviews ?? 0 };
  }

  private decide(p: Commander, difficulty: Difficulty): void {
    const tick = this.game.getTick();
    const force = this.game.getAllUnits(p.team).filter(u => u.ownerId === p.id && !this.game.isReturning(u));
    const units = force.filter(u => !u.isMounted && !u.isRouting && !u.isExiting);
    const passengers = new Map<string, string[]>();
    const mountedSupport = new Map<string, number>();
    for (const squad of force) {
      const ride = squad.mountedIn;
      if (!ride) continue;
      if (!passengers.has(ride.id)) passengers.set(ride.id, []);
      passengers.get(ride.id)!.push(squad.id);
      if (squad.indirect) mountedSupport.set(ride.id, squad.getMaxWeaponRange());
    }
    const strength = units.filter(u => u.data?.weapons.length || this.game.getPassengerCount(u)).length;
    const points = this.setup.map.resupplyPoints.filter(r => r.team === p.team && r.isActive);
    const zones = this.game.getCaptureZones();
    const base = this.setup.map.deploymentZones.find(d => d.team === p.team);
    const home = base ? zones.filter(z => Math.hypot(
      Math.max(base.minX - z.x, z.x - base.maxX, 0), Math.max(base.minZ - z.z, z.z - base.maxZ, 0),
    ) <= this.setup.map.width * .18) : [];
    const time = this.game.getBattleSecondsElapsed();
    const pending = this.game.getPendingReinforcements(p.id);
    const regroup = time >= 60 && strength < 9 && zones.every(z => z.owner !== p.team);
    const rally = regroup && pending.length && strength < 5 ? points[0] : undefined;
    const relay = this.game.getSideObjective();
    const score = this.game.getScore();
    const behind = score[p.team] < score[p.team === 'player' ? 'enemy' : 'player'];
    const enemies = this.game.getVisibleEnemyUnits(p.team);
    const enemyGarrisons = enemies.flatMap(u => u.garrisonedBuilding ? [u.garrisonedBuilding] : []);
    const intoWave = time % GAME_CONSTANTS.WAVE_SECONDS;
    const strategy = this.strategies.get(p.id)!;
    const inventory = points.length && intoWave === 0 ? this.game.getPlayerInventory(p.id) : undefined;
    const deck = inventory && p.deck && { ...p.deck, units: p.deck.units.map((card, i) => ({
      ...card, quantity: inventory.remainingByCard?.[i] ?? card.quantity,
    })) };
    const getUnit = (id: string) => this.game.getUnitData(id);
    const travel = { size: this.setup.map.size, getRange: (id: string) => this.game.getWeaponData(id)?.range };
    const plan = planOrders({
      ...p,
      difficulty, time, secondsLeft: this.game.getBattleSecondsRemaining()!, rules: this.game.rules,
      zones, home, rally, regroup, enemyGarrisons, buildings: this.setup.map.buildings, map: this.setup.map,
      entries: inventory ? points : [], entryETA: inventory && deck && waveETA(deck, inventory.credits, getUnit, travel),
      sideObjective: relay, score, enemies: enemies.map(u => u.simPosition),
      units: units.map(u => ({
        id: u.id, ownerId: u.ownerId, speed: u.speed, x: u.simPosition.x, z: u.simPosition.z,
        category: u.data?.category, garrison: u.garrisonedBuilding, entering: u.garrisonTarget,
        canBreach: enemyGarrisons.length > 0 && u.canAttackBuildings(),
        carrier: u.transportCapacity > 0, loaded: passengers.has(u.id), passengerIds: passengers.get(u.id),
        range: u.getMaxWeaponRange(), indirect: u.indirect, passengerSupportRange: mountedSupport.get(u.id) ?? 0,
        returnFireOnly: u.returnFireOnly,
        armed: !!u.data?.weapons.length, canRide: requiresTransport(u.data), destination: u.getCurrentCommand().target,
      })),
    }, strategy);
    const untilWave = Math.round((GAME_CONSTANTS.WAVE_SECONDS - intoWave) * TICKS_PER_SECOND);
    this.schedules.set(p.id, tick + Math.min(plan.nextDecisionTicks, untilWave));
    for (const order of plan.orders) this.game.receiveCommand({ ...order, tick });
    const objective = plan.objective;
    if (!objective) return;
    if (this.presentation && p.team === 'player' && plan.orders.length)
      this.events.push({ type: 'plan', playerId: p.id, objective: objective.name });
    if (!inventory || !plan.waveLimit) return;
    const { credits, remainingByUnitType } = inventory;
    const canSave = strength >= 5 && zones.some(z => z.owner === p.team) && strategy.mode !== 'urgent' && strategy.horizon > 120;
    const x = objective.objectiveX ?? objective.x;
    const z = objective.objectiveZ ?? objective.z;
    const closest = (x: number, z: number) => {
      const travel = (point: typeof points[number]) => Math.hypot(point.x - x, point.z - z);
      return points.reduce((best, point) => travel(point) < travel(best) ? point : best);
    };
    const baseEntry = closest(x, z);
    const wave = planWave(credits, remainingByUnitType, getUnit, [...force, ...pending],
      p.divisionId, canSave, deck, {
        distance: Math.hypot(baseEntry.x - x, baseEntry.z - z), secondsLeft: strategy.horizon,
        ...travel, needs: plan.needs, limit: plan.waveLimit,
      });
    for (const [index, next] of wave.entries()) {
      const mount = next.cardIndex === undefined ? undefined : deck?.units[next.cardIndex]?.transportId;
      let entry = baseEntry, targetX = x, targetZ = z;
      if (behind && relay && index === 0) {
        const point = closest(relay.x, relay.z);
        const speed = travelMetresPerSecond(this.game.getUnitData(mount ?? next.id)!.speed.road, this.setup.map.size);
        const eta = Math.hypot(point.x - relay.x, point.z - relay.z) / speed + GAME_CONSTANTS.REINFORCEMENT_DELAY_SECONDS;
        if (eta < Math.min(strategy.horizon, relayTravelTime(relay))) {
          entry = point;
          targetX = relay.x;
          targetZ = relay.z;
        }
      }
      const fightingCarrier = p.divisionId === 'sdf_7th_mechanized' && mount && this.game.getUnitData(mount)?.weapons.length;
      this.game.receiveCommand({
        type: CommandType.QueueReinforcement,
        playerId: p.id,
        tick,
        unitIds: [entry.id],
        unitType: next.id, targetX, targetZ,
        ...(next.cardIndex !== undefined && { cardIndex: next.cardIndex }),
        moveType: !fightingCarrier && requiresTransport(this.game.getUnitData(next.id)) ? 'normal' : 'attack',
      });
    }
  }

  private observe(message: SimulationEvent): void {
    if (message.type === 'game_event') {
      this.result = {
        winner: message.winner,
        score: message.score,
        reason: message.eventType === 'victory' ? 'score' : 'time_limit',
        duration: this.game.getBattleSecondsElapsed(),
      };
    }
    if (!this.presentation || message.type !== 'tick_update') return;
    for (const impact of message.impacts ?? []) this.events.push({ type: 'impact', ...impact });
    if (message.reinforcementArrived) {
      for (const team of ['player', 'enemy'] as const) {
        for (const unit of this.game.getAllUnits(team)) {
          if (unit.ownerId === 'player' && !unit.isMounted && !this.owners.has(unit.id))
            this.events.push({ type: 'arrival', id: unit.id });
          this.owners.set(unit.id, unit.ownerId);
        }
      }
    }
    for (const loss of message.destroyedUnits ?? []) {
      if (loss.team === 'player' || loss.visibleToOpponent) {
        this.events.push({
          type: 'loss',
          id: loss.unitId,
          team: loss.team,
          ownerId: this.owners.get(loss.unitId) ?? '',
          x: loss.x,
          y: loss.y,
          z: loss.z,
        });
      }
      this.owners.delete(loss.unitId);
    }
  }

  snapshot(playerId = 'player'): AuthoritativeStateSnapshot {
    const team = this.setup.players.find(p => p.id === playerId)?.team;
    if (!team) throw new Error('Unknown commander ' + playerId);
    const view = playerSnapshot(this.game, 'local', playerId, team);
    if (this.result) view.result = this.result;
    return view;
  }

  frame(): BattleFrame {
    const events = this.events;
    this.events = [];
    const snapshot = this.snapshot();
    if (!events.length) return { snapshot, events };
    const visible = new Set(snapshot.visibleUnits.map((unit) => unit.id));
    for (const event of events) if (event.type === 'loss') visible.add(event.id);
    return {
      snapshot,
      events: events.filter(
        (event) => event.type !== 'impact' || (visible.has(event.targetId) && visible.has(event.sourceId)),
      ),
    };
  }
}

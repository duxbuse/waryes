import { Vector3 } from 'three';
import type { GameMap } from '../data/types';
import { GamePhase } from '../core/GamePhase';
import { chooseReinforcement, planOrders, type Difficulty, type Personality } from '../ai/PlayerAI';
import type { AuthoritativeMatchResult, AuthoritativeStateSnapshot } from '../multiplayer/AuthoritativeState';
import { CommandType, type GameCommand } from '../multiplayer/CommandProtocol';
import {
  AuthoritativeGame,
  type SimulationData,
  type SimulationImpact,
  type SimulationEvent,
} from './AuthoritativeGame';
import { reinforcementCost } from './MatchRules';
import { playerSnapshot } from './playerSnapshot';

export interface Commander {
  id: string;
  team: 'player' | 'enemy';
  difficulty?: Difficulty;
  divisionId?: string;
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
  private readonly schedules = new Map<string, number>();
  private readonly owners = new Map<string, string>();
  private pendingDiscount = 0;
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
    });
    this.game.initialize(map);
    for (const p of players) {
      this.game.setPlayerTeam(p.id, p.team);
      this.game.registerPlayerEconomy(p.id, p.team);
      this.game.restoreDeployment(p.id, p.credits, p.remaining);
    }
    for (const u of units) {
      const unitData = data.getUnitById(u.unitType);
      if (!unitData) throw new Error('Unknown deployed unit ' + u.unitType);
      const unit = this.game.spawnUnit({
        ...u,
        name: unitData.name,
        unitData,
        position: new Vector3(u.x, this.game.getElevationAt(u.x, u.z), u.z),
        maxHealth: unitData.health,
        speed: unitData.speed.offRoad,
        rotationSpeed: unitData.speed.rotation,
      });
      if (u.returnFireOnly) unit.setReturnFireOnly(true);
      this.owners.set(u.id, u.ownerId);
    }
    this.game.finishDeployment();
    this.game.advanceTicks(1);
  }

  submit(command: GameCommand): boolean {
    const accepted = this.game.receiveCommand({ ...command, playerId: 'player' });
    if (accepted && command.type === CommandType.QueueReinforcement) {
      this.pendingDiscount = this.game.getPlayerInventory('player').reinforcementDiscount ?? 0;
    }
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

  private decide(p: Commander, difficulty: Difficulty): void {
    const tick = this.game.getTick();
    const units = this.game
      .getAllUnits(p.team)
      .filter((u) => u.ownerId === p.id && !u.isMounted && !u.isGarrisoned);
    const plan = planOrders({
      ...p,
      difficulty,
      zones: this.game.getCaptureZones(),
      score: this.game.getScore(),
      units: units
        .filter((u) => !u.isRouting)
        .map((u) => ({ id: u.id, ownerId: u.ownerId, speed: u.speed, x: u.simPosition.x, z: u.simPosition.z })),
    });
    this.schedules.set(p.id, tick + plan.nextDecisionTicks);
    for (const order of plan.orders) this.game.receiveCommand({ ...order, tick });
    const objective = plan.objective;
    if (!objective) return;
    if (this.presentation && p.team === 'player' && plan.orders.length)
      this.events.push({ type: 'plan', playerId: p.id, objective: objective.name });
    const inventory = this.game.getPlayerInventory(p.id);
    const point = this.setup.map.resupplyPoints.find((r) => r.team === p.team && r.isActive);
    if (!point || units.length >= 16) return;
    const options = Object.keys(inventory.remainingByUnitType)
      .filter((id) => inventory.remainingByUnitType[id]! > 0)
      .map((id) => this.game.getUnitData(id))
      .filter((u): u is NonNullable<typeof u> => !!u && reinforcementCost(u.cost, inventory.reinforcementDiscount) <= inventory.credits);
    const next = chooseReinforcement(options, units, p.divisionId);
    if (next)
      this.game.receiveCommand({
        type: CommandType.QueueReinforcement,
        playerId: p.id,
        tick,
        unitIds: [point.id],
        unitType: next.id,
        targetX: objective.objectiveX ?? objective.x,
        targetZ: objective.objectiveZ ?? objective.z,
        moveType: 'attack',
      });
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
    for (const order of message.commands) {
      if (order.type !== CommandType.QueueReinforcement || order.playerId !== 'player' || !order.unitType)
        continue;
      const unit = this.game.getUnitData(order.unitType);
      if (unit) this.events.push({ type: 'purchase', cost: reinforcementCost(unit.cost, this.pendingDiscount) });
      this.pendingDiscount = 0;
    }
    for (const impact of message.impacts ?? []) this.events.push({ type: 'impact', ...impact });
    if (message.reinforcementArrived) {
      for (const team of ['player', 'enemy'] as const) {
        for (const unit of this.game.getAllUnits(team)) {
          if (unit.ownerId === 'player' && !this.owners.has(unit.id))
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

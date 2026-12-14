import { describe, expect, it } from 'bun:test';
import { Vector3 } from 'three';
import { AuthoritativeGame, type SimulationEvent } from '@shared/simulation/AuthoritativeGame';
import { getUnitById, getWeaponById, loadGameData } from '../game/ServerDataLoader';
import { SkirmishSimulation } from '@shared/simulation/SkirmishSimulation';
import { MapGenerator } from '@shared/maps/generation/MapGenerator';
import { createMoveCommand } from '@shared/multiplayer/CommandProtocol';

const map = new MapGenerator(42, 'small').generate();
function createMatch() {
  const events: SimulationEvent[] = [];
  const game = new AuthoritativeGame({
    mapSeed: map.seed, mapSize: map.size, onEvent: event => events.push(event),
    data: { getUnitById: () => undefined, getWeaponById: () => undefined },
  });
  game.initialize(structuredClone(map));
  game.registerPlayerEconomy('player', 'player');
  game.setPlayerTeam('player', 'player');
  const ally = game.spawnUnit({
    id: 'unit_23', name: 'Ally', ownerId: 'ally1', team: 'player', unitType: 'sdf_trooper',
    position: new Vector3(0, 0, 0), speed: 1, rotationSpeed: 1, maxHealth: 10,
  });
  return { game, events, ally };
}

describe('local deployment transfer', () => {
  it('restores exactly the credits and cards left after deployment', () => {
    const { game } = createMatch();
    game.restoreDeployment('player', 25, { sdf_trooper: 1 });
    expect(game.getPlayerInventory('player')).toEqual({ credits: 25, remainingByUnitType: { sdf_trooper: 1 } });
  });

  it('reserves predeployed unit IDs and rejects commands to allied units', () => {
    const { game, ally } = createMatch();
    expect(game.receiveCommand(createMoveCommand(0, 'player', [ally.id], 5, 5))).toBe(false);
    expect(game['nextUnitId']).toBe(24);
  });

  it('expires spawn protection with active battle time', () => {
    const { game, ally } = createMatch();
    ally.setSpawnProtection(0.1);
    game.finishDeployment();
    game.advanceTicks(9);
    expect(ally.hasSpawnProtection).toBe(false);
  });
});

describe('local simulation event stream', () => {
  it('carries a unit’s deployment stance into the first worker snapshot', async () => {
    await loadGameData();
    const local = new SkirmishSimulation({
      map: structuredClone(map),
      players: [{ id: 'player', team: 'player', credits: 100, remaining: {} }],
      units: [{ id: 'u1', ownerId: 'player', team: 'player', unitType: 'sdf_trooper', x: 0, z: 0, returnFireOnly: true }],
    }, { getUnitById, getWeaponById });
    expect(local.snapshot().visibleUnits[0]?.returnFireOnly).toBe(true);
    local.game.dispose();
  });

  it('reports accepted orders without computing full tick snapshots or checksums', () => {
    const { game: local, events, ally } = createMatch();
    local.finishDeployment();
    local.advanceTicks(1);
    const command = createMoveCommand(1, ally.ownerId, [ally.id], 8, 8);
    expect(local.receiveCommand(command)).toBe(true);
    local.advanceTicks(1);
    expect(events.at(-1)).toEqual({ type: 'tick_update', tick: 2, commands: [command] });
    expect(local.getPublicMatchState().tick).toBe(2);
    local.dispose();
  });

  it('reports routing on snapshots and clears the flag on recovery', () => {
    const { game, ally } = createMatch();
    ally.suppressMorale(100);
    const state = game.serializeUnitState(ally);
    expect(state.isRouting).toBe(true);
    ally.applyAuthoritativeVitals(10, 80);
    expect(ally.isRouting).toBe(false);
    expect(game.serializeUnitState(ally).isRouting).toBeUndefined();
    ally.applyAuthoritativeVitals(state.health, state.morale, state.isRouting);
    expect(ally.isRouting).toBe(true);
  });
});

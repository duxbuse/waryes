import { describe, expect, it } from 'bun:test';
import { Vector3 } from 'three';
import { AuthoritativeGame, type SimulationEvent } from '@shared/simulation/AuthoritativeGame';
import { getUnitById, getWeaponById, loadGameData } from '../game/ServerDataLoader';
import { SkirmishSimulation } from '@shared/simulation/SkirmishSimulation';
import { MapGenerator } from '@shared/maps/generation/MapGenerator';
import { CommandType, createMoveCommand } from '@shared/multiplayer/CommandProtocol';
import { getStarterDeckByDivision } from '@shared/data/starterDecks';
import { deploymentBounds } from '@shared/simulation/DeploymentZone';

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
  it('measures forward deployment from each friendly edge for independent scouts and elite teams', async () => {
    await loadGameData();
    const zone = { team: 'player' as const, minZ: -47000, maxZ: -39000, minX: -5000, maxX: 5000 };
    const sniper = getUnitById('vanguard_recon_sniper')!;
    for (const id of ['sdf_scout_walker', 'vanguard_hunter_tank', 'vanguard_raven_hunter'])
      expect(deploymentBounds(zone, getUnitById(id)).maxZ, id).toBe(-38000);
    for (const id of ['vanguard_scout_skimmer', 'sdf_bastion_mbt', 'vanguard_raven_dropship'])
      expect(deploymentBounds(zone, getUnitById(id)).maxZ, id).toBe(-39000);
    expect(deploymentBounds(zone, getUnitById('vanguard_recon')).maxZ).toBe(-37000);
    expect(deploymentBounds(zone, sniper).maxZ).toBe(-36000);
    const enemy = { ...zone, team: 'enemy' as const, minZ: 39000, maxZ: 47000 };
    expect(deploymentBounds(enemy, sniper).minZ).toBe(36000);
    expect(deploymentBounds({ ...enemy, minZ: 1500 }, sniper).minZ).toBe(0);
  });

  it('uses the squad’s exact deployment limit for passengers riding the same Scout Skimmer', async () => {
    await loadGameData();
    const field = new MapGenerator(42, 'xl').generate();
    const game = new AuthoritativeGame({ mapSeed: field.seed, mapSize: field.size, onEvent: () => {}, data: { getUnitById, getWeaponById } });
    game.initialize(field);
    game.setPlayerTeam('player', 'player');
    game.registerPlayerEconomy('player', 'player');
    game.registerPlayerDeck('player', getStarterDeckByDivision('vanguard_10th_scout')!);
    const zone = field.deploymentZones.find(z => z.team === 'player')!;
    const deploy = (unitType: string, extra: number) => game.receiveCommand({
      type: CommandType.SpawnUnit, tick: game.getTick(), unitIds: [], playerId: 'player', unitType,
      targetX: (zone.minX + zone.maxX) / 2, targetZ: zone.maxZ + extra,
    });
    try {
      expect(deploy('vanguard_jetpack_squad', 1)).toBe(false);
      expect(deploy('vanguard_recon', 2001)).toBe(false);
      expect(deploy('vanguard_recon', 2000)).toBe(true);
      game.advanceTicks(1);
      const carrier = game.getAllUnits('player').find(u => !u.isMounted)!;
      expect(carrier.unitType).toBe('vanguard_scout_skimmer');
      expect(game.getPassengerCount(carrier)).toBe(1);
      game.finishDeployment();
      game.advanceTicks(1);
      expect(deploy('vanguard_recon', 2000)).toBe(false);
    } finally {
      game.dispose();
    }
  });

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
      players: [{ id: 'player', team: 'player', credits: 100, remaining: { sdf_trooper: 0 },
        deck: { id:'mech', name:'Mech', divisionId:'sdf_7th_mechanized', activationPoints:1, units:[
          {unitId:'sdf_trooper',quantity:1,veterancy:2,transportId:'sdf_centurion_apc'},
        ] } }],
      units: [{ id: 'u1', ownerId: 'player', team: 'player', unitType: 'sdf_trooper', x: 0, z: 0, returnFireOnly: true }],
    }, { getUnitById, getWeaponById });
    expect(local.snapshot().visibleUnits).toMatchObject([{
      id: 'u1', unitType: 'sdf_centurion_apc', passengerTypes: ['sdf_trooper'], returnFireOnly: true,
    }]);
    expect(local.snapshot().reinforcement?.remainingByCard).toEqual([0]);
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

import { describe, expect, it } from 'bun:test';
import { Vector3 } from 'three';
import type { GameMap } from '@shared/data/types';
import { createAttackCommand, createMoveCommand } from '@shared/multiplayer/CommandProtocol';
import { UnitCommand } from '@shared/simulation/SimUnit';
import { AuthoritativeGame } from '../game/AuthoritativeGame';
import { getUnitById, loadGameData } from '../game/ServerDataLoader';

function flatMap(): GameMap {
  return {
    seed: 7, size: 'small', biome: 'plains', width: 64, height: 64, cellSize: 4,
    terrain: Array.from({ length: 16 }, () => Array.from({ length: 16 }, () => ({
      type: 'field', elevation: 0, cover: 'none',
    }))),
    roads: [], intersections: [], buildings: [], settlements: [], captureZones: [],
    deploymentZones: [], entryPoints: [], resupplyPoints: [], waterBodies: [], bridges: [],
    terrainFeatures: [], baseElevation: 0, maxElevation: 8,
  };
}

function setup(map: GameMap) {
  const game = new AuthoritativeGame({ mapSeed: map.seed, mapSize: map.size, broadcast: () => {} });
  game.initialize(map);
  game.setPlayerTeam('host', 'player');
  game.setPlayerTeam('guest', 'enemy');
  return game;
}

function startBattle(game: AuthoritativeGame): void {
  game.finishDeployment();
  game.advanceTicks(1);
}

function spawn(game: AuthoritativeGame, id: string, team: 'player' | 'enemy', x: number, z: number, unitType = 'sdf_trooper') {
  const data = getUnitById(unitType)!;
  return game.spawnUnit({
    id, name: data.name, unitType: data.id, team, ownerId: team === 'player' ? 'host' : 'guest',
    position: new Vector3(x, game.getElevationAt(x, z), z),
    maxHealth: data.health, speed: data.speed.offRoad, rotationSpeed: data.speed.rotation, unitData: data,
  });
}

describe('live line of sight', () => {
  it('gives each support tier its full range without extending the vehicles that share the old mortar', async () => {
    await loadGameData();
    const game = setup({ ...flatMap(), size: 'xl', width: 100000, height: 100000, cellSize: 6250 });
    try {
      const ranges = {
        sdf_mortar_team: 5000, vanguard_plasma_mortar: 5000, sdf_field_gun_bombast: 10000,
        vanguard_ion_battery: 15000, sdf_tremor_cannon: 20000, sdf_barrage_launcher: 25000,
        sdf_vortex_missile: 35000, sdf_orbital_lance_strike: 40000,
        sdf_bastion_mbt_siege: 800, sdf_field_gun_heavy_lascannon: 2000,
      };
      for (const [id, range] of Object.entries(ranges))
        expect(spawn(game, id, 'player', 0, 0, id).getMaxWeaponRange(), id).toBe(range);
      expect(spawn(game, 'heavy', 'player', 0, 0, 'sdf_behemoth').getMaxWeaponRange()).toBeLessThan(5000);
    } finally {
      game.dispose();
    }
  });

  it('uses a friendly sighting to engage at 20 km but cannot fire past the range or keep tracking a lost contact', async () => {
    await loadGameData();
    const map: GameMap = { ...flatMap(), size: 'xl', width: 100000, height: 100000, cellSize: 6250 };
    map.buildings.push({ x: -10000, z: 0, width: 80, depth: 100, height: 12, type: 'house', garrisonCapacity: 1 });
    const game = setup(map);
    try {
      const support = spawn(game, 'battery', 'player', -20000, 0, 'sdf_tremor_cannon');
      const outside = spawn(game, 'outside', 'player', -20001, 0, 'sdf_tremor_cannon');
      const target = spawn(game, 'target', 'enemy', 0, 0, 'sdf_transport_truck');
      startBattle(game);
      expect(game.canAutoEngage(support, target)).toBe(false);
      const observer = spawn(game, 'observer', 'player', -500, 0);
      observer.setReturnFireOnly(true);
      target.setSpawnProtection(15);
      game.advanceTicks(600);
      expect(support.getWeaponCooldown(0)).toBeGreaterThan(0);
      expect(outside.aim).toBeNull();
      game.destroyUnit(observer);
      game.advanceTicks(1);
      expect(support.aim).toBeNull();
    } finally {
      game.dispose();
    }
  });

  it('paces long-range searches on the move but checks an acquired contact every tick', async () => {
    await loadGameData();
    const game = setup({ ...flatMap(), size: 'xl', width: 100000, height: 100000, cellSize: 6250 });
    try {
      const support = spawn(game, 'battery', 'player', -15000, 0, 'sdf_tremor_cannon');
      spawn(game, 'target', 'enemy', 0, 0, 'sdf_transport_truck');
      startBattle(game);
      let checks = 0;
      const canEngage = game.canAutoEngage.bind(game);
      game.canAutoEngage = (unit, target) => {
        if (unit === support) checks++;
        return canEngage(unit, target);
      };
      support.setAttackMoveCommand(new Vector3(-5000, 0, 0));
      game.advanceTicks(60);
      expect(checks).toBeGreaterThan(0);
      expect(checks).toBeLessThanOrEqual(5);
      const observer = spawn(game, 'observer', 'player', -500, 0);
      observer.setReturnFireOnly(true);
      game.advanceTicks(20);
      expect(support.aim).not.toBeNull();
      game.destroyUnit(observer);
      game.advanceTicks(1);
      expect(support.aim).toBeNull();
    } finally {
      game.dispose();
    }
  });

  it('keeps the indirect slot aimed at an obstructed building when the AI repeats its order', async () => {
    await loadGameData();
    const map: GameMap = { ...flatMap(), size: 'large', width: 1600, height: 1600, cellSize: 100 };
    const building = { x: 400, z: 0, width: 40, depth: 40, height: 10, type: 'house', garrisonCapacity: 1 } as const;
    map.buildings.push({ ...building, x: 200, height: 20 }, building);
    const game = setup(map);
    try {
      const team = spawn(game, 'team', 'player', 0, 0, 'sdf_mortar_team');
      startBattle(game);
      team.setAttackBuildingCommand(building);
      game.advanceTicks(120);
      team.setAttackBuildingCommand(building);
      game.advanceTicks(80);
      expect(team.simPosition.x).toBe(0);
      expect(team.getWeaponCooldown(0)).toBeGreaterThan(0);
      expect(team.getWeaponCooldown(1)).toBe(0);
    } finally {
      game.dispose();
    }
  });

  it('spots an exposed truck at 2 km while the same truck only sees a garrisoned sniper at 150 m', async () => {
    await loadGameData();
    for (const size of ['large', 'xl', 'xxl'] as const) {
      const map = { ...flatMap(), size, width:6400, height:6400, cellSize:400 };
      const house = { x:0, z:0, width:10, depth:10, height:5, type:'house', garrisonCapacity:1, stealthBonus:0.5 } as const;
      map.buildings.push(house);
      const game = setup(map);
      try {
        const sniper = spawn(game, 'sniper', 'enemy', 0, 0, 'vanguard_recon_sniper');
        const truck = spawn(game, 'truck', 'player', 2001, 0, 'sdf_transport_truck');
        expect(game.tryGarrison(sniper, house)).toBe(true);
        startBattle(game);
        const sees = (team: 'enemy' | 'player') => game.getVisibleEnemyUnits(team).map(u => u.id);
        expect(sees('enemy')).toEqual([]);
        truck.simPosition.x = 2000;
        expect(sees('enemy')).toEqual(['truck']);
        expect(sees('player')).toEqual([]);
        truck.simPosition.x = 151;
        expect(sees('player')).toEqual([]);
        truck.simPosition.x = 150;
        expect(sees('player')).toEqual(['sniper']);
      } finally {
        game.dispose();
      }
    }
  });

  it('shares a single allied contact with every in-range unit and loses it when the spotter remounts', async () => {
    await loadGameData();
    const map: GameMap = { ...flatMap(), size:'xl', width:6400, height:6400, cellSize:400 };
    map.terrain[8]![8] = { type:'forest', cover:'heavy', elevation:0 };
    const game = setup(map);
    try {
      const target = spawn(game, 'hidden', 'enemy', 0, 0, 'vanguard_recon_sniper');
      target.setReturnFireOnly(true);
      const pair = [-1050, -1150].map(x => spawn(game, String(x), 'player', x, 0, 'sdf_centurion_apc'));
      const distant = spawn(game, 'distant', 'player', -1350, 0, 'sdf_centurion_apc');
      const truck = spawn(game, 'truck', 'player', -200, 0, 'sdf_transport_truck');
      const spotter = game.spawnUnit({ id:'ally', name:'ally', unitType:'sdf_trooper', team:'player', ownerId:'other-player',
        position:new Vector3(-200,0,0), maxHealth:10, speed:10, rotationSpeed:10 });
      startBattle(game);
      expect(pair.every(u => game.canAutoEngage(u, target))).toBe(true);
      // Give both vehicles a chance to fire before the first hit can eliminate the contact.
      target.setSpawnProtection(3);
      spotter.setReturnFireOnly(true);
      game.advanceTicks(121);
      expect(pair.every(u => u.getWeaponCooldown(0) > 0)).toBe(true);
      expect(distant.aim).toBeNull();
      expect(game.tryMount(spotter, truck)).toBe(true);
      expect(game.getVisibleEnemyUnits('player')).toHaveLength(0);
      expect(pair.every(u => !game.canAutoEngage(u, target))).toBe(true);
    } finally {
      game.dispose();
    }
  });

  it('keeps a concealed scout hidden from a loaded vehicle until its squad dismounts and spots for support', async () => {
    await loadGameData();
    const map: GameMap = { ...flatMap(), size: 'xl', width: 6400, height: 6400, cellSize: 400 };
    map.terrain[8]![8] = { type:'forest', cover:'heavy', elevation:0 };
    const game = setup(map);
    try {
      const scout = spawn(game, 'scout', 'enemy', 0, 0, 'vanguard_recon');
      const carrier = spawn(game, 'ifv', 'player', -425, 0, 'sdf_centurion_apc');
      const squad = spawn(game, 'passenger', 'player', -425, 0);
      const support = spawn(game, 'support', 'player', -1050, 0, 'sdf_centurion_apc');
      scout.setReturnFireOnly(true);
      expect(game.tryMount(squad, carrier)).toBe(true);
      startBattle(game);
      expect(game.getVisibleEnemyUnits('enemy')).toContain(carrier);
      expect(game.getVisibleEnemyUnits('player')).not.toContain(scout);
      expect(game.canAutoEngage(support, scout)).toBe(false);
      game.unloadAll(carrier);
      expect(game.getVisibleEnemyUnits('player')).toContain(scout);
      expect(game.receiveCommand(createAttackCommand(game.getTick(), 'host', [support.id], scout.id))).toBe(true);
      game.advanceTicks(65);
      expect(support.simPosition.x).toBe(-1050);
      expect(support.getWeaponCooldown(0)).toBeGreaterThan(0);
      expect(support.getWeaponCooldown(1)).toBe(0);
    } finally {
      game.dispose();
    }
  });

  it('reveals a scout temporarily when it breaks concealment, and respects optics and terrain', async () => {
    await loadGameData();
    const map: GameMap = { ...flatMap(), size: 'large', width: 6400, height: 6400, cellSize: 400 };
    map.terrain[8]![8] = { type:'forest', cover:'heavy', elevation:0 };
    const game = setup(map);
    try {
      const scout = spawn(game, 'scout', 'enemy', 0, 0, 'vanguard_recon');
      const carrier = spawn(game, 'ifv', 'player', -425, 0, 'sdf_centurion_apc');
      const observer = spawn(game, 'spotter', 'player', -425, 0, 'sdf_scout_walker');
      startBattle(game);
      expect(game.canAutoEngage(carrier, scout)).toBe(true);
      observer.simPosition.x = -2600;
      expect(game.canAutoEngage(carrier, scout)).toBe(false);
      expect(game.receiveCommand(createAttackCommand(game.getTick(), 'guest', [scout.id], carrier.id))).toBe(true);
      carrier.setReturnFireOnly(true);
      game.advanceTicks(55);
      expect(game.canAutoEngage(carrier, scout)).toBe(true);
      scout.clearCommands();
      scout.setReturnFireOnly(true);
      carrier.simPosition.x = -2000;
      game.advanceTicks(300);
      carrier.simPosition.x = -425;
      expect(game.canAutoEngage(carrier, scout)).toBe(false);
    } finally {
      game.dispose();
    }
  });

  it('requires a live spotter for artillery support beyond an obstruction', async () => {
    await loadGameData();
    const map: GameMap = { ...flatMap(), size:'large', width:6400, height:6400, cellSize:400 };
    map.buildings.push({ x:-800, z:0, width:80, depth:100, height:12, type:'house', garrisonCapacity:1 });
    const game = setup(map);
    try {
      const support = spawn(game, 'artillery', 'player', -1600, 0, 'sdf_tremor_cannon');
      const vehicle = spawn(game, 'ifv', 'player', -1100, 0, 'sdf_centurion_apc');
      const target = spawn(game, 'target', 'enemy', 0, 0);
      startBattle(game);
      expect(game.canAutoEngage(support, target)).toBe(false);
      const spotter = spawn(game, 'spotter', 'player', -100, 0);
      expect(game.canAutoEngage(support, target)).toBe(true);
      expect(game.canAutoEngage(vehicle, target)).toBe(false);
      game.destroyUnit(spotter);
      expect(game.canAutoEngage(support, target)).toBe(false);
    } finally {
      game.dispose();
    }
  });

  it('lets an IFV support its squad across open ground on playable maps without extending shorter attacks', async () => {
    await loadGameData();
    const game = setup({...flatMap(), size:'xl', width:100000, height:100000, cellSize:6250});
    try {
      const ifv = spawn(game, 'ifv', 'player', 0, 0, 'sdf_centurion_apc');
      const squad = spawn(game, 'squad', 'player', 0, 0);
      const truck = spawn(game, 'truck', 'player', 0, 0, 'sdf_transport_truck');
      const target = spawn(game, 'target', 'enemy', 700, 0, 'sdf_bastion_mbt_siege');
      target.setReturnFireOnly(true);
      startBattle(game);
      const attack = (id: string) => game.receiveCommand(createAttackCommand(game.getTick(), 'host', [id], target.id));
      expect(attack(ifv.id)).toBe(true);
      expect(attack(squad.id)).toBe(true);
      expect(attack(truck.id)).toBe(false);
      game.advanceTicks(95);
      expect(ifv.getWeaponCooldown(0)).toBeGreaterThan(0);
      expect(squad.getWeaponCooldown(0)).toBe(0);
      expect(squad.getWeaponCooldown(1)).toBeGreaterThan(0);
    } finally {
      game.dispose();
    }
  });

  it('hides infantry behind a ridge until a spotter moves into view and stops tracking when it leaves', async () => {
    await loadGameData();
    const map = flatMap();
    for (let row = 7; row <= 9; row++) map.terrain[row]![8]!.elevation = 8;
    const game = setup(map);
    try {
      const attacker = spawn(game, 'attacker', 'player', -12, 0, 'sdf_hwt_heavy_bolter');
      const target = spawn(game, 'target', 'enemy', 12, 0);
      const attack = () => createAttackCommand(game.getTick(), 'host', [attacker.id], target.id);
      const move = (z: number) => createMoveCommand(game.getTick(), 'host', [attacker.id], -3, z);
      const visibleEnemyIds = () => game.getVisibleEnemyUnits('player').map(unit => unit.id);
      startBattle(game);

      expect(visibleEnemyIds()).not.toContain(target.id);
      expect(game.canAutoEngage(attacker, target)).toBe(false);
      expect(game.receiveCommand(attack())).toBe(false);

      expect(game.receiveCommand(move(20))).toBe(true);
      // Advance to first sight so the check is independent of the board travel speed.
      for (let i = 0; i < 900 && !visibleEnemyIds().includes(target.id); i++) game.advanceTicks(1);
      expect(visibleEnemyIds()).toContain(target.id);
      expect(game.canAutoEngage(attacker, target)).toBe(true);
      expect(game.receiveCommand(attack())).toBe(true);
      game.advanceTicks(1);
      expect(attacker.getCurrentCommand().type).toBe(UnitCommand.Attack);
      const previousHealth = target.health;
      attacker.simPosition.set(-12, 0, 0);
      game.advanceTicks(1);

      expect(visibleEnemyIds()).not.toContain(target.id);
      expect(attacker.getCurrentCommand().type).toBe(UnitCommand.None);
      expect(target.health).toBe(previousHealth);
    } finally {
      game.dispose();
    }
  });

  it('shows a target seen by a spotter but prevents shots through a building', async () => {
    await loadGameData();
    const map = flatMap();
    map.buildings.push({ x: 0, z: 0, width: 2, depth: 6, height: 5, type: 'house', garrisonCapacity: 1 });
    const game = setup(map);
    try {
      const attacker = spawn(game, 'attacker', 'player', -12, 0);
      // Isolate the sight check from automatic actions by the observer.
      spawn(game, 'spotter', 'player', -12, 18).setReturnFireOnly(true);
      const target = spawn(game, 'target', 'enemy', 12, 0);
      target.setReturnFireOnly(true);
      startBattle(game);

      expect(game.getVisibleEnemyUnits('player').map(unit => unit.id)).toContain(target.id);
      expect(game.canAutoEngage(attacker, target)).toBe(false);
      expect(game.receiveCommand(createAttackCommand(game.getTick(), 'host', [attacker.id], target.id))).toBe(true);
      game.advanceTicks(120);
      expect(target.health).toBe(target.maxHealth);
      expect(attacker.getCurrentCommand().type).toBe(UnitCommand.Attack);

      // The same pending attack can fire once the infantry steps out from the building.
      target.simPosition.set(12, 0, 14);
      expect(game.canAutoEngage(attacker, target)).toBe(true);
      game.advanceTicks(120);
      expect(target.health).toBeLessThan(target.maxHealth);
    } finally {
      game.dispose();
    }
  });
});

describe('local match feedback', () => {
  it('emits health actually lost once, including the last point, for an idle unit in a local match', async () => {
    await loadGameData();
    const map = flatMap();
    const impacts: import('@shared/simulation/AuthoritativeGame').SimulationImpact[] = [];
    const game = new AuthoritativeGame({
      mapSeed: map.seed,
      mapSize: map.size,
      emitImpacts: true,
      broadcast: message => {
        if (message.type === 'tick_update' && message.impacts) impacts.push(...message.impacts);
      },
    });
    game.initialize(map);
    try {
      const source = spawn(game, 'a', 'player', -6, 0);
      const target = spawn(game, 'b', 'enemy', 6, 0);
      target.applyAuthoritativeVitals(1, 100);
      source.setReturnFireOnly(true);
      target.setReturnFireOnly(true);
      startBattle(game);
      game.advanceTicks(120);
      expect(impacts).toHaveLength(0);
      source.setReturnFireOnly(false);
      game.rng.next = () => 0.01;
      game.advanceTicks(300);
      expect(impacts).toEqual([{ sourceId: 'a', targetId: 'b', x: 6, y: 0, z: 0, damage: 1, destroyed: true }]);
      expect(source.kills).toBe(1);
    } finally {
      game.dispose();
    }
  });
});

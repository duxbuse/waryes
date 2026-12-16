import { Scene, Vector3 } from 'three';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { Game, GamePhase } from '../../src/core/Game';
import { getUnitById } from '@shared/data/gameData';
import { GAME_CONSTANTS, type DeckData, type DeploymentZone } from '../../src/data/types';
import { UnitManager } from '../../src/game/managers/UnitManager';
import { DeploymentManager } from '../../src/game/managers/DeploymentManager';
import { EconomyManager } from '../../src/game/managers/EconomyManager';

const trooper = 'sdf_trooper';
const truck = 'sdf_transport_truck';
const trooperCost = getUnitById(trooper)!.cost + getUnitById(truck)!.cost;
const deck: DeckData = {
  id: 'test-deck',
  name: 'Infantry',
  divisionId: 'test-division',
  activationPoints: 1,
  units: [
    { unitId: trooper, veterancy: 0, quantity: 3, transportId: truck },
  ],
};
const deploymentZone: DeploymentZone = { team: 'player', minX: 0, maxX: 10, minZ: 0, maxZ: 10 };
const scoutDeck: DeckData = {
  ...deck, divisionId: 'vanguard_10th_scout',
  units: [
    { unitId: 'vanguard_recon', veterancy: 0, quantity: 2, transportId: 'vanguard_scout_skimmer' },
    { unitId: 'vanguard_jetpack_squad', veterancy: 0, quantity: 2, transportId: 'vanguard_scout_skimmer' },
    { unitId: 'vanguard_recon_sniper', veterancy: 2, quantity: 2, transportId: 'vanguard_scout_skimmer' },
  ],
};
const forwardZone: DeploymentZone = { team: 'enemy', minX: -6000, maxX: 6000, minZ: 32000, maxZ: 39000 };
const openMap = {
  size: 'xl', width: 100000, height: 100000, cellSize: 1000, captureZones: [], buildings: [],
  terrain: Array.from({length:100}, () => Array(100).fill({type:'field'})),
};

function createMatch(authoritative = false) {
  document.body.innerHTML = `
    <div id="ui-overlay">
      <span id="credits-value"></span><span id="objective-status"></span>
      <div id="battle-info-panel"><span id="bar-credits-value"></span><span id="bar-income-value"></span></div>
      <div id="battle-unit-bar"><div id="battle-unit-tabs"></div><div id="battle-unit-cards"></div></div>
    </div>
  `;
  const canvas = document.createElement('canvas');
  const sendQueueReinforcementCommand = vi.fn().mockReturnValue(true);
  const sendCommandToAuthServer = vi.fn();
  const host = {
    phase: 'setup',
    getLocalPlayerId: () => 'player',
    scene: new Scene(),
    renderer: { domElement: canvas },
    screenToWorld: () => new Vector3(5, 0, 5),
    unitManager: { spawnUnit: vi.fn().mockReturnValue({ id: 'unit-1' }) },
    audioManager: { playSound: vi.fn() },
    inputManager: { modifiers: {}, movementModifiers: {} },
    multiplayerBattleSync: {
      sendQueueReinforcementCommand,
      isUsingAuthoritativeSync: () => authoritative,
      getServerTick: () => 0,
      sendCommandToAuthServer,
    },
    reinforcementManager: {
      findClosestResupplyPoint: () => ({ id: 'entry' }),
      clearPreviewPath: vi.fn(),
    },
    economyManager: undefined as EconomyManager | undefined,
    deploymentManager: undefined as DeploymentManager | undefined,
  };
  const game = host as unknown as Game;
  const economy = host.economyManager = new EconomyManager(game);
  const deployment = host.deploymentManager = new DeploymentManager(game);
  economy.initialize([]);
  deployment.initialize(deck, [deploymentZone]);
  deployment.showBattleUnitBar();
  return { host, economy, deployment, canvas, sendQueueReinforcementCommand, sendCommandToAuthServer };
}

function unitCard(): HTMLElement {
  return document.querySelector<HTMLElement>(`#battle-unit-cards [data-unit-type="${trooper}"]`)!;
}

function shownCredits(): number {
  return Number(document.getElementById('bar-credits-value')!.textContent);
}

afterEach(() => {
  document.body.replaceChildren();
});

describe('Skirmish deployment economy', () => {
  it('passes one card to the worker and counts both deployed units in the opening force', () => {
    const { host, deployment, canvas } = createMatch();
    const unitManager = new UnitManager(host as unknown as Game);
    Object.assign(host, { unitManager });
    unitCard().click();
    canvas.click();
    const postMessage = vi.fn();
    vi.stubGlobal('Worker', vi.fn(() => ({ postMessage })));
    try {
      const game = Object.assign(Object.create(Game.prototype), {
        _phase: GamePhase.Setup, currentMap: openMap, lastDeck: deck, unitManager, deploymentManager: deployment,
        clientVisualLifecycle: { setDeploymentZonesVisible: vi.fn(), initializeFogOfWar: vi.fn() },
        multiplayerBattleSync: { ...host.multiplayerBattleSync, enableLocalAuthority: vi.fn() },
        unitsDeployed: 0, commanders: new Map(), setPhase: vi.fn(), executePreOrders: vi.fn(),
      });
      game.startBattle();
      const setup = postMessage.mock.calls[0]![0].setup;
      expect(setup.players[0].remaining).toEqual({ [trooper]: 2 });
      expect(setup.units).toMatchObject([{ unitType: trooper, cardIndex: 0 }]);
      expect(game.unitsDeployed).toBe(2);
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it('counts passenger and carrier in the after-action report for a single reinforcement', () => {
    const game = Object.assign(Object.create(Game.prototype), {
      localBattle:{}, _phase:GamePhase.Battle, unitsDeployed:0,
      replay:{record:vi.fn()}, multiplayerBattleSync:{applyStateSnapshot:vi.fn()},
    });
    game.presentLocalFrame({
      snapshot:{visibleUnits:[{id:'carrier',passengerCount:1}]},
      events:[{type:'arrival',id:'carrier'}],
    });
    expect(game.unitsDeployed).toBe(2);
  });

  it('deploys and refunds a mounted squad using one stock entry and the combined price', () => {
    const {host, deployment, canvas} = createMatch();
    const units = new UnitManager(host as unknown as Game);
    Object.assign(host, { unitManager: units, selectionManager: {
      getSelectedUnits: () => units.getAllUnits(), removeFromSelection: vi.fn(),
    } });
    expect(unitCard().getAttribute('aria-label')).toContain('Transport Truck, ' + trooperCost + ' credits');
    expect(document.querySelector('[data-category="LOG"]')).toBeNull();
    unitCard().click();
    canvas.click();
    expect(units.getAllUnits()).toMatchObject([{ unitType: truck, cardIndex: 0, passengerCount: 1, passengerTypes: [trooper] }]);
    expect(shownCredits()).toBe(GAME_CONSTANTS.STARTING_CREDITS - trooperCost);
    expect(unitCard().textContent).toContain('x2');
    expect(deployment.remainingByCard).toEqual([2]);
    units.sellSelected();
    expect(shownCredits()).toBe(GAME_CONSTANTS.STARTING_CREDITS);
    expect(unitCard().textContent).toContain('x3');
    expect(deployment.remainingByCard).toEqual([3]);
  });

  it('pays for a local starter group with one refresh of the deployment bar', () => {
    const { host, deployment } = createMatch();
    Object.assign(host, { getTerrainAt: () => ({type: 'grass'}), getElevationAt: () => 0 });
    Object.assign(host.unitManager, { getAllUnits: () => [] });
    const refresh = vi.spyOn(deployment, 'refreshAffordability');
    expect(deployment.deployStarterGroup()).toBe(3);
    expect(shownCredits()).toBe(GAME_CONSTANTS.STARTING_CREDITS - 3 * trooperCost);
    expect(refresh).toHaveBeenCalledOnce();
  });

  it('opens with the first group only for built-in decks and Quick Start, keeping named orders exact', () => {
    const { host, deployment } = createMatch();
    Object.assign(host, { getTerrainAt: () => ({ type: 'grass' }), getElevationAt: () => 0 });
    Object.assign(host.unitManager, { getAllUnits: () => [] });
    const groups = [{ name: 'First', cards: [2, 0] }, { name: 'Second', cards: [1] }];
    const picks = (id: string, group?: number[]) => {
      host.unitManager.spawnUnit.mockClear();
      deployment.initialize({ ...scoutDeck, id, groups }, [deploymentZone]);
      deployment.deployStarterGroup(group);
      return host.unitManager.spawnUnit.mock.calls.map(([unit]) => unit.cardIndex);
    };
    expect(picks('starter_vanguard_10th_scout').slice(0, 3)).toEqual([2, 0, 1]);
    expect(picks('default_deck').slice(0, 3)).toEqual([2, 0, 1]);
    expect(picks('default_deck', groups[1]!.cards)).toEqual([1]);
    expect(picks('my-scouts').slice(0, 2)).toEqual([1, 0]);
  });

  it('keeps different mounts on separate squad cards and the vehicle at trained rank', () => {
    const { host, deployment, canvas } = createMatch();
    const squad = { ...deck.units[0]!, veterancy: 2 };
    const ifv = 'sdf_centurion_apc';
    deployment.initialize({ ...deck, units: [squad, { ...squad, transportId: ifv }] }, [deploymentZone]);
    deployment.showBattleUnitBar();
    expect(document.querySelectorAll('[data-unit-type="sdf_trooper"]')).toHaveLength(2);
    document.querySelector<HTMLButtonElement>('[data-card-index="1"]')!.click();
    canvas.click();
    expect(host.unitManager.spawnUnit).toHaveBeenCalledWith(expect.objectContaining({
      cardIndex: 1, unitType: trooper, transportId: ifv, veterancy: 0,
    }));
    expect(deployment.remainingByCard).toEqual([3, 2]);
    expect(shownCredits()).toBe(GAME_CONSTANTS.STARTING_CREDITS - getUnitById(trooper)!.cost - getUnitById(ifv)!.cost);
  });

  it('caps the deployment preview at midfield on both maps and rejects that strip for ordinary units', () => {
    const { host, deployment, canvas } = createMatch();
    const minimapRenderer = { placementZones: [] as DeploymentZone[] };
    const shader = { setDeploymentZones: vi.fn() };
    Object.assign(host, { minimapRenderer, mapRenderer: { getTerrainZoneShader: () => shader } });
    const zone: DeploymentZone = { team: 'enemy', minX: -60, maxX: 60, minZ: 80, maxZ: 120 };
    deployment.initialize({ ...deck, units: [...deck.units, {
      unitId: 'sdf_stormtrooper_airborne', quantity: 1, veterancy: 0, transportId: 'sdf_grav_lander',
    }] }, [zone]);
    deployment.showBattleUnitBar();
    host.screenToWorld = () => new Vector3(0, 0, 60);
    unitCard().click();
    canvas.click();
    expect(host.unitManager.spawnUnit).not.toHaveBeenCalled();
    const forward = document.querySelector<HTMLElement>('[data-unit-type="sdf_stormtrooper_airborne"]')!;
    expect(forward.getAttribute('aria-label')).toContain('forward deployment');
    forward.click();
    expect(minimapRenderer.placementZones[0]!.minZ).toBe(0);
    expect(shader.setDeploymentZones).toHaveBeenLastCalledWith(minimapRenderer.placementZones);
    canvas.click();
    expect(host.unitManager.spawnUnit).toHaveBeenCalledOnce();
    expect(minimapRenderer.placementZones[0]!.minZ).toBe(80);
    expect(zone.minZ).toBe(80);
  });

  it('uses the squad range for labels, preview and placement even when every squad rides a Scout Skimmer', () => {
    const { host, deployment, canvas } = createMatch();
    const minimapRenderer = { placementZones: [] as DeploymentZone[] };
    Object.assign(host, { minimapRenderer, currentMap: openMap });
    deployment.initialize(scoutDeck, [forwardZone]);
    deployment.showBattleUnitBar();
    const card = (index: number) => document.querySelector<HTMLButtonElement>('[data-card-index="' + index + '"]')!;
    expect(card(1).querySelector('.forward-tag')).toBeNull();
    card(1).click();
    expect(minimapRenderer.placementZones[0]!.minZ).toBe(forwardZone.minZ);
    document.querySelector<HTMLButtonElement>('[data-category="REC"]')!.click();
    expect(card(0).querySelector('.forward-tag')?.textContent).toBe('+2 km');
    expect(card(0).title).toContain('+2 km');
    card(0).click();
    expect(minimapRenderer.placementZones[0]!.minZ).toBe(30000);
    host.screenToWorld = () => new Vector3(0, 0, 29999);
    canvas.click();
    expect(host.unitManager.spawnUnit).not.toHaveBeenCalled();
    host.screenToWorld = () => new Vector3(0, 0, 30000);
    canvas.click();
    expect(host.unitManager.spawnUnit).toHaveBeenCalledOnce();
    expect(card(2).getAttribute('aria-label')).toContain('+3 km');
    card(2).click();
    expect(minimapRenderer.placementZones[0]!.minZ).toBe(29000);
    deployment.cancelPlacement();
    host.phase = 'battle';
    deployment.showBattleUnitBar();
    expect(card(2).querySelector('.forward-tag')).toBeNull();
    expect(card(2).title).not.toContain('Forward deployment');
  });

  it('advances mounted scouts in a saved group without advancing ordinary squads or entering water', () => {
    const { host, deployment, sendCommandToAuthServer } = createMatch(true);
    Object.assign(host, {
      currentMap: openMap, getElevationAt: () => 0,
      getTerrainAt: (_x: number, z: number) => ({ type: z < 30000 ? 'water' : 'field' }),
    });
    Object.assign(host.unitManager, { getAllUnits: () => [] });
    deployment.initialize(scoutDeck, [forwardZone]);
    expect(deployment.deployStarterGroup([0, 1, 2])).toBe(3);
    const [mounted, regular, elite] = sendCommandToAuthServer.mock.calls.map(([cmd]) => cmd.targetZ);
    expect(mounted).toBeLessThan(forwardZone.minZ);
    expect(mounted).toBeGreaterThanOrEqual(30000);
    expect(regular).toBeGreaterThanOrEqual(forwardZone.minZ);
    expect(elite).toBeGreaterThanOrEqual(30000);
    expect(elite).toBeLessThan(forwardZone.minZ);
  });

  it('shows keyboard-operable deployment cards with the active category and selected unit marked', () => {
    createMatch();
    expect(document.querySelector('#deployment-panel')).toBeNull();
    expect(document.querySelector('#battle-unit-tabs [aria-pressed="true"]')?.getAttribute('data-category')).toBe('INF');
    expect(unitCard()).toBeInstanceOf(HTMLButtonElement);
    expect(unitCard().getAttribute('aria-label')).toContain('3 available');
    unitCard().click();
    expect(unitCard().getAttribute('aria-pressed')).toBe('true');
  });

  it('spends deployment credits, then lets the player buy reinforcements with earned income', () => {
    const { host, economy, deployment, canvas, sendQueueReinforcementCommand } = createMatch();
    const initialBalance = 2 * trooperCost - 10;
    economy.spendCredits(GAME_CONSTANTS.STARTING_CREDITS - initialBalance);

    unitCard().click();
    canvas.click();
    expect(shownCredits()).toBe(initialBalance - trooperCost);
    expect(deployment.getCredits()).toBe(initialBalance - trooperCost);
    expect(unitCard().classList.contains('too-expensive')).toBe(true);

    host.phase = 'battle';
    host.multiplayerBattleSync.isUsingAuthoritativeSync = () => true;
    const inventory = (credits: number, count: number) => {
      economy.applyAuthoritativeState({ score: { player: 0, enemy: 0 }, captureZones: [] }, 'player', credits);
      deployment.applyAuthoritativeInventory(credits, { [trooper]: count });
    };
    inventory(trooperCost, 2);
    expect(shownCredits()).toBe(trooperCost);
    expect(unitCard().classList.contains('too-expensive')).toBe(false);

    unitCard().click();
    deployment.handleReinforcementDestinationClick(new Vector3(8, 0, 8));
    expect(sendQueueReinforcementCommand).toHaveBeenCalledWith('entry', trooper, 8, 8, 'normal', 0);
    // Inventory changes only after the worker accepts the order.
    expect(shownCredits()).toBe(trooperCost);
    inventory(0, 1);
    expect(shownCredits()).toBe(0);
    expect(deployment.getCredits()).toBe(0);
    expect(unitCard().classList.contains('too-expensive')).toBe(true);
  });

  it('credits refunds and starts a fresh wallet in a new match', () => {
    const { host, economy, deployment, canvas } = createMatch();
    const units = new UnitManager(host as unknown as Game);
    Object.assign(host, { unitManager: units, selectionManager: {
      getSelectedUnits: () => units.getAllUnits(), removeFromSelection: vi.fn(),
    } });
    unitCard().click();
    canvas.click();
    expect(units.getAllUnits()).toHaveLength(1);
    expect(shownCredits()).toBe(GAME_CONSTANTS.STARTING_CREDITS - trooperCost);
    units.sellSelected();
    expect(units.getAllUnits()).toHaveLength(0);
    expect(shownCredits()).toBe(GAME_CONSTANTS.STARTING_CREDITS);
    expect(unitCard().textContent).toContain('x3');

    economy.spendCredits(10);
    economy.initialize([]);
    deployment.initialize(deck, [deploymentZone]);
    expect(deployment.getCredits()).toBe(GAME_CONSTANTS.STARTING_CREDITS);
    expect(shownCredits()).toBe(GAME_CONSTANTS.STARTING_CREDITS);
    expect(document.querySelectorAll('.tick-timer-container')).toHaveLength(1);
  });

  it('counts down to waves and stops promising income in the final minute', () => {
    const { economy } = createMatch(true);
    const state = {score:{player:0,enemy:0}, captureZones:[], incomeProgress:0.75};
    economy.applyAuthoritativeState({...state,battleSecondsRemaining:75}, 'player', 10);
    expect(document.querySelector('#bar-income-value')?.textContent).toBe('+200 in 15s');
    economy.applyAuthoritativeState({...state,battleSecondsRemaining:15}, 'player', 210);
    expect(document.querySelector('#bar-income-value')?.textContent).toBe('Final wave paid');
    for (let i=0; i<5; i++) economy.applyAuthoritativeState({...state,incomeProgress:1}, 'player', 210);
    expect(document.querySelectorAll('.tick-timer-burst-particle')).toHaveLength(0);
  });

  it('waits for online server credits after requesting a deployment', () => {
    const { host, economy, deployment, canvas, sendCommandToAuthServer } = createMatch(true);
    unitCard().click();
    canvas.click();

    expect(sendCommandToAuthServer).toHaveBeenCalledOnce();
    expect(host.unitManager.spawnUnit).not.toHaveBeenCalled();
    expect(deployment.getCredits()).toBe(GAME_CONSTANTS.STARTING_CREDITS);

    const credits = GAME_CONSTANTS.STARTING_CREDITS - trooperCost;
    economy.applyAuthoritativeState({ score: { player: 0, enemy: 0 }, captureZones: [] }, 'player', credits);
    deployment.applyAuthoritativeInventory(credits, { [trooper]: 2 });
    expect(shownCredits()).toBe(credits);
    expect(deployment.getCredits()).toBe(credits);
    expect(unitCard().textContent).toContain('x2');
  });
});

describe('planned reinforcements', () => {
  it('prices and reserves a mounted squad as a single wave order', () => {
    const {host, deployment, sendQueueReinforcementCommand: send} = createMatch(true);
    host.phase = 'battle';
    const wallet = (credits:number) => deployment.applyAuthoritativeInventory(credits, {[trooper]:3}, [3]);
    wallet(25);
    document.getElementById('plan-wave')!.click();
    unitCard().click();
    deployment.handleReinforcementDestinationClick(new Vector3(5,0,7));
    expect(document.getElementById('wave-orders')?.textContent).toContain(trooperCost + ' cr');
    expect(document.getElementById('wave-orders')?.textContent).toContain('Transport Truck');
    expect(document.querySelector('[data-category="LOG"]')).toBeNull();
    document.getElementById('confirm-wave')!.click();
    expect(send).not.toHaveBeenCalled();
    wallet(225);
    expect(send.mock.calls).toEqual([['entry',trooper,5,7,'normal',0]]);
  });

  it('lets players edit and confirm orders, then releases the whole plan once it is affordable', () => {
    const {host, deployment, sendQueueReinforcementCommand: send} = createMatch(true);
    host.phase = 'battle';
    const wallet = (credits:number) => deployment.applyAuthoritativeInventory(credits, {[trooper]:3});
    wallet(10);
    const click = (id:string) => document.getElementById(id)!.click();
    click('plan-wave');
    for (const x of [1,2,3]) {
      unitCard().click();
      deployment.handleReinforcementDestinationClick(new Vector3(x,0,7));
    }
    expect(document.getElementById('wave-orders')?.textContent).toContain(3 * trooperCost + ' cr');
    document.querySelector<HTMLButtonElement>('[data-remove-order="1"]')!.click();
    click('confirm-wave');
    wallet(20);
    expect(unitCard().textContent).toContain('x1');
    expect(send).not.toHaveBeenCalled();
    wallet(210);
    expect(send).toHaveBeenCalledTimes(2);
    expect(send.mock.calls.map(args => args[2])).toEqual([1,3]);
    wallet(170);
    expect(send).toHaveBeenCalledTimes(2);
  });

  it('cannot confirm a plan that needs another payout after the last wave', () => {
    const {host,deployment,economy} = createMatch(true);
    host.phase = 'battle';
    economy.applyAuthoritativeState({incomeProgress:1,score:{player:0,enemy:0},captureZones:[]});
    deployment.applyAuthoritativeInventory(0,{[trooper]:2});
    document.getElementById('plan-wave')!.click();
    unitCard().click();
    deployment.handleReinforcementDestinationClick(new Vector3(9,0,7));
    expect(document.querySelector<HTMLButtonElement>('#confirm-wave')!.disabled).toBe(true);
  });

  it('holds a reopened plan while the player is editing across a payout', () => {
    const { host, deployment, sendQueueReinforcementCommand: send } = createMatch(true);
    host.phase = 'battle';
    deployment.applyAuthoritativeInventory(0, { [trooper]: 3 });
    document.getElementById('plan-wave')!.click();
    unitCard().click();
    deployment.handleReinforcementDestinationClick(new Vector3(5, 0, 5));
    document.getElementById('confirm-wave')!.click();
    document.getElementById('plan-wave')!.click();
    deployment.applyAuthoritativeInventory(200, { [trooper]: 3 });
    expect(send).not.toHaveBeenCalled();
    document.getElementById('confirm-wave')!.click();
    expect(send).toHaveBeenCalledOnce();
  });

  it('keeps a confirmed order when a direct purchase uses a duplicate card from the same stack', () => {
    const { host, deployment, sendQueueReinforcementCommand: send } = createMatch(true);
    host.phase = 'battle';
    deployment.initialize({ ...deck, units: [...deck.units, ...deck.units] }, [deploymentZone]);
    deployment.applyAuthoritativeInventory(trooperCost, { [trooper]: 4 });
    document.getElementById('plan-wave')!.click();
    for (const x of [1, 2]) {
      unitCard().click();
      deployment.handleReinforcementDestinationClick(new Vector3(x, 0, 7));
    }
    document.getElementById('confirm-wave')!.click();
    unitCard().click();
    deployment.handleReinforcementDestinationClick(new Vector3(3, 0, 7));
    deployment.applyAuthoritativeInventory(0, { [trooper]: 3 });
    expect(unitCard().textContent).toContain('x1');
    deployment.applyAuthoritativeInventory(200, { [trooper]: 3 });
    expect(send.mock.calls.map(args => args[2])).toEqual([3, 1, 2]);
  });

  it('retains a selected elite card across wave payouts and Shift orders', () => {
    const {host,deployment,sendQueueReinforcementCommand:send} = createMatch(true);
    host.phase = 'battle';
    host.inputManager.modifiers = {shift:true};
    deployment.initialize({...deck,units:[deck.units[0]!,{...deck.units[0]!,veterancy:2,quantity:2}]},[deploymentZone]);
    deployment.showBattleUnitBar();
    document.querySelector<HTMLButtonElement>('[data-card-index="1"]')!.click();
    deployment.applyAuthoritativeInventory(1700,{[trooper]:5},[3,2]);
    deployment.handleReinforcementDestinationClick(new Vector3(9,0,7));
    deployment.handleReinforcementDestinationClick(new Vector3(8,0,6));
    expect(send.mock.calls.map(args=>args[5])).toEqual([1,1]);
  });

  it('keeps distinct ranks selectable and sends only the named group’s logical orders', () => {
    const {host, deployment, sendQueueReinforcementCommand: send} = createMatch(true);
    host.phase = 'battle';
    deployment.initialize({...deck, groups:[{ name:'Pilgrims',cards:[0,1] }],units:[
      deck.units[0]!,{ unitId:trooper, veterancy:2,quantity:1, transportId: truck },
    ]}, [deploymentZone]);
    deployment.showBattleUnitBar();
    expect(document.querySelectorAll('[data-unit-type="sdf_trooper"]')).toHaveLength(2);
    expect(document.getElementById('battle-unit-cards')?.textContent).toContain('Elite');
    const select = document.querySelector<HTMLSelectElement>('#deployment-groups')!;
    expect(select.options[1]!.text).toContain('Pilgrims');
    expect(select.options[1]!.text).toContain(String(2 * trooperCost));
    expect(select.options).toHaveLength(2);
    select.selectedIndex = 1;
    select.dispatchEvent(new Event('change'));
    deployment.handleReinforcementDestinationClick(new Vector3(9,0,7));
    expect(send.mock.calls.map(args=>args[5])).toEqual([0,1]);
  });
});

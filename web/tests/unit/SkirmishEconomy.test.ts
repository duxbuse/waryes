import { Scene, Vector3 } from 'three';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { Game } from '../../src/core/Game';
import { GAME_CONSTANTS, type DeckData, type DeploymentZone } from '../../src/data/types';
import { UnitManager } from '../../src/game/managers/UnitManager';
import { DeploymentManager } from '../../src/game/managers/DeploymentManager';
import { EconomyManager } from '../../src/game/managers/EconomyManager';

const trooper = 'sdf_trooper';
const trooperCost = 20;
const deck: DeckData = {
  id: 'test-deck',
  name: 'Infantry',
  divisionId: 'test-division',
  activationPoints: 1,
  units: [{ unitId: trooper, veterancy: 0, quantity: 3 }],
};
const deploymentZone: DeploymentZone = { team: 'player', minX: 0, maxX: 10, minZ: 0, maxZ: 10 };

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
    const initialBalance = 2 * trooperCost - GAME_CONSTANTS.INCOME_PER_TICK;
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
    expect(sendQueueReinforcementCommand).toHaveBeenCalledWith('entry', trooper, 8, 8, 'normal');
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

  it('shows a one-order depot discount on the HUD and refreshes prices even when credits stay unchanged', () => {
    const { host, economy, deployment } = createMatch(true);
    host.phase = 'battle';
    const state = { score: { player: 0, enemy: 0 }, captureZones: [] };
    const applyInventory = (discount?: number) => {
      economy.applyAuthoritativeState(state, 'player', 10, discount);
      deployment.applyAuthoritativeInventory(10, { [trooper]: 2 });
    };
    applyInventory();
    expect(unitCard().classList.contains('too-expensive')).toBe(true);
    applyInventory(10);
    expect(unitCard().querySelector('.unit-cost')?.textContent).toBe('10');
    expect(unitCard().classList.contains('too-expensive')).toBe(false);
    expect(document.querySelector('#objective-status')?.textContent).toContain('Next reinforcement −10');
    unitCard().click();
    expect(deployment.isWaitingForReinforcementDestination()).toBe(true);
    applyInventory();
    expect(deployment.isWaitingForReinforcementDestination()).toBe(false);
    expect(unitCard().querySelector('.unit-cost')?.textContent).toBe('20');
    expect(document.querySelector('#objective-status')?.textContent).not.toContain('Next reinforcement');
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

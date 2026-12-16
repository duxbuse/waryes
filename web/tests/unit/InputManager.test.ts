import * as THREE from 'three';
import { describe, expect, it, vi } from 'vitest';
import { GamePhase } from '@shared/core/GamePhase';
import type { Building } from '@shared/data/types';
import { getUnitById } from '@shared/data/gameData';
import { CommandType } from '@shared/multiplayer/CommandProtocol';
import type { Game } from '../../src/core/Game';
import { InputManager } from '../../src/game/managers/InputManager';

function createBattleInput(online: boolean, building?: Building) {
  const canvas = document.createElement('canvas');
  const scene = new THREE.Scene();
  const selected = [
    { id: 'unit-1', data: getUnitById('sdf_trooper') },
    { id: 'unit-2', data: getUnitById('sdf_centurion_apc') },
  ];
  const sendMoveCommand = vi.fn();
  const sendAttackCommand = vi.fn();
  const sendBuildingCommand = vi.fn();
  const enemy = { id: 'enemy-1', team: 'enemy', mesh: new THREE.Object3D() };
  enemy.mesh.userData.unitId = enemy.id;
  const occupants: (typeof enemy)[] = [];
  const getUnitsAtScreen = vi.fn<() => THREE.Object3D[]>(() => []);

  const input = new InputManager({
    phase: GamePhase.Battle,
    renderer: { domElement: canvas },
    scene,
    deploymentManager: { isWaitingForReinforcementDestination: () => false },
    selectionManager: { getSelectedUnits: () => selected },
    unitManager: { getUnitById: () => enemy },
    buildingManager: {
      getBuildingAt: () => building ?? null, hasCapacity: () => true,
      getOccupants: () => occupants,
      sim: { getBuildingId: () => '7' },
    },
    multiplayerBattleSync: { isActive: () => online, isUsingAuthoritativeSync: () => true, sendAttackCommand, sendMoveCommand, sendBuildingCommand },
    screenToWorld: (x: number, y: number) => new THREE.Vector3(x, 0, y),
    getUnitsAtScreen,
  } as unknown as Game);
  input.initialize();

  function sendMouse(type: string, x: number, shiftKey = false): void {
    canvas.dispatchEvent(new MouseEvent(type, {
      button: type === 'mousemove' ? 0 : 2,
      buttons: type === 'mouseup' ? 0 : 2,
      clientX: x,
      clientY: 20,
      shiftKey,
      cancelable: true,
    }));
  }

  return { sendMouse, getUnitsAtScreen, enemy, occupants, sendAttackCommand, sendMoveCommand, sendBuildingCommand, scene };
}

describe('InputManager right-click orders', () => {
  it('targets a spotted enemy inside a building even when its own mesh is hidden', () => {
    const building: Building = { x: 15, z: 20, width: 8, depth: 12, height: 7, type: 'shop', garrisonCapacity: 4 };
    const { sendMouse, enemy, occupants, sendMoveCommand, sendAttackCommand, sendBuildingCommand } = createBattleInput(true, building);
    enemy.mesh.visible = false;
    occupants.push(enemy);

    sendMouse('mousedown', 15, true);
    sendMouse('mouseup', 15, true);

    expect(sendAttackCommand.mock.calls).toEqual([[['unit-1', 'unit-2'], enemy.id, true]]);
    expect(sendBuildingCommand).not.toHaveBeenCalled();
    expect(sendMoveCommand).not.toHaveBeenCalled();
  });

  it('orders only infantry to garrison a clicked building online', () => {
    const building: Building = { x: 15, z: 20, width: 8, depth: 12, height: 7, type: 'shop', garrisonCapacity: 4 };
    const { sendMouse, sendMoveCommand, sendBuildingCommand } = createBattleInput(true, building);

    sendMouse('mousedown', 15);
    sendMouse('mouseup', 15);

    expect(sendBuildingCommand).toHaveBeenCalledWith(CommandType.Garrison, ['unit-1'], '7');
    expect(sendMoveCommand).not.toHaveBeenCalled();
  });

  it('sends exactly one online move at the release point after mouse drift', () => {
    const { sendMouse, sendMoveCommand } = createBattleInput(true);

    sendMouse('mousedown', 10);
    sendMouse('mousemove', 17);
    expect(sendMoveCommand).not.toHaveBeenCalled();
    sendMouse('mouseup', 17);

    expect(sendMoveCommand.mock.calls).toEqual([[['unit-1', 'unit-2'], 17, 20, false, CommandType.Move]]);
  });

  it('queues an online attack on the enemy under the release point with Shift held', () => {
    const { sendMouse, getUnitsAtScreen, enemy, sendAttackCommand, sendMoveCommand } = createBattleInput(true);
    getUnitsAtScreen.mockReturnValue([enemy.mesh]);

    sendMouse('mousedown', 10, true);
    sendMouse('mousemove', 17, true);
    sendMouse('mouseup', 17, true);

    expect(getUnitsAtScreen).toHaveBeenCalledWith(17, 20);
    expect(sendAttackCommand.mock.calls).toEqual([[['unit-1', 'unit-2'], 'enemy-1', true]]);
    expect(sendMoveCommand).not.toHaveBeenCalled();
  });

  it('keeps skirmish formation previews and distinct formation orders', () => {
    const { sendMouse, sendMoveCommand, scene } = createBattleInput(false);

    sendMouse('mousedown', 10);
    sendMouse('mousemove', 17);
    expect(scene.children).toHaveLength(2);
    sendMouse('mouseup', 17);

    expect(sendMoveCommand.mock.calls).toEqual([
      [['unit-1'], 10, 20, false, CommandType.Move],
      [['unit-2'], 17, 20, false, CommandType.Move],
    ]);
    expect(scene.children).toHaveLength(0);
  });
});

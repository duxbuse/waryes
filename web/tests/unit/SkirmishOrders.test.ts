import { Object3D, Vector3 } from 'three';
import { describe, expect, it, vi } from 'vitest';
import { Game, GamePhase } from '../../src/core/Game';
import { InputManager } from '../../src/game/managers/InputManager';
import { UnitManager } from '../../src/game/managers/UnitManager';
import { CommandType } from '@shared/multiplayer/CommandProtocol';
import type { Unit } from '../../src/game/units/Unit';

function fixture() {
  const units = ['alpha', 'bravo'].map(id => ({
    id, name: id, ownerId: 'player', team: 'player', position: new Vector3(), category: 'INF',
    data: { canBeTransported: true }, transportCapacity: 0,
  })) as unknown as Unit[];
  const transport = { id: 'ride', mesh: new Object3D(), team: 'player', position: new Vector3(4,0,6), transportCapacity: 4 };
  transport.mesh.userData.unitId = transport.id;
  const game = Object.create(Game.prototype) as Game;
  const manager = new UnitManager(game);
  const sync = {
    isActive: () => false, isUsingAuthoritativeSync: () => game.phase === GamePhase.Battle,
    sendMoveCommand: vi.fn(), sendMountCommand: vi.fn(), sendBuildingCommand: vi.fn(),
  };
  const hits = vi.fn(() => [] as Object3D[]);
  const buildingAt = vi.fn(() => null as object | null);
  Object.assign(game, {
    _phase: GamePhase.Setup, preOrders: new Map(), unitManager: manager, multiplayerBattleSync: sync,
    currentMap: { width: 100, height: 100 }, selectionManager: { getSelectedUnits: () => units },
    buildingManager: { getBuildingAt: buildingAt, hasCapacity: () => true, sim: { getBuildingId: () => '5' } },
    getUnitsAtScreen: hits, screenToWorld: () => new Vector3(6, 0, 12),
  });
  vi.spyOn(manager, 'getUnitById').mockImplementation(id =>
    id === transport.id ? transport as unknown as Unit : units.find(u => u.id === id) ?? null);
  const input = new InputManager(game);
  const click = (shiftKey = false) => input['handleRightClick'](new MouseEvent('mouseup', { button: 2, shiftKey }));
  const start = () => {
    Object.assign(game, { _phase: GamePhase.Battle });
    game['executePreOrders']();
  };
  return { units, transport, hits, buildingAt, manager, sync, click, start, input };
}

describe('skirmish orders', () => {
  it('keeps hidden enemy meshes out of setup and handover hit tests', () => {
    const { manager } = fixture();
    const visible = new Object3D();
    const hidden = new Object3D();
    hidden.visible = false;
    manager['units'].set('visible', { mesh: visible } as unknown as Unit);
    manager['units'].set('hidden', { mesh: hidden } as unknown as Unit);
    expect(manager.getAllUnitMeshes()).toEqual([visible]);
  });

  it('hands boarding orders to the worker at battle start', () => {
    const { hits, transport, click, start, sync } = fixture();
    hits.mockReturnValue([transport.mesh]);
    click();
    expect(sync.sendMountCommand).not.toHaveBeenCalled();
    start();
    expect(sync.sendMountCommand).toHaveBeenCalledWith(['alpha'], 'ride');
    expect(sync.sendMountCommand).toHaveBeenCalledWith(['bravo'], 'ride');
  });

  it('hands the stable building ID to the worker after a setup garrison order', () => {
    const { buildingAt, click, start, sync } = fixture();
    buildingAt.mockReturnValue({ x: 6, z: 12 });
    click();
    start();
    expect(sync.sendBuildingCommand).toHaveBeenCalledWith(CommandType.Garrison, ['alpha'], '5');
  });

  it('retains minimap orders and distinct destinations on a crowded map edge', () => {
    const { units, manager, start, sync } = fixture();
    manager.issueMoveCommand(units, new Vector3(50, 0, 40), false);
    start();
    expect(sync.sendMoveCommand.mock.calls).toEqual([
      [['alpha'], 46, 40, false, CommandType.Move], [['bravo'], 50, 40, false, CommandType.Move],
    ]);
  });

  it('keeps spacing and Shift for worker orders, including fast movement', () => {
    const { input, click, start, sync } = fixture();
    start();
    input['onKeyDown'](new KeyboardEvent('keydown', { code: 'KeyF' }));
    click(true);
    expect(sync.sendMoveCommand.mock.calls).toEqual([
      [['alpha'], 4, 12, true, CommandType.FastMove], [['bravo'], 8, 12, true, CommandType.FastMove],
    ]);
  });
});

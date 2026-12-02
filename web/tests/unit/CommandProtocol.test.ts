import { describe, expect, it } from 'vitest';
import {
  CommandType,
  createAttackCommand,
  createMoveCommand,
  createQueueReinforcementCommand,
  deserializeCommand,
  deserializeCommands,
  isValidCommand,
  serializeCommand,
  serializeCommands,
} from '../../src/game/multiplayer/CommandProtocol';

const move = createMoveCommand(100, 'player-1', ['unit-1'], 0, -75);

describe('CommandProtocol', () => {
  it('keeps the existing numeric codes on the wire', () => {
    expect(CommandType).toMatchObject({
      Move: 1,
      FastMove: 2,
      Reverse: 3,
      Attack: 4,
      AttackMove: 5,
      Stop: 6,
      Garrison: 7,
      Ungarrison: 8,
      SpawnUnit: 9,
      Mount: 10,
      Unload: 11,
      DigIn: 12,
      SetReturnFireOnly: 13,
      QueueReinforcement: 14,
    });
  });

  it('creates a move that replaces the current order by default', () => {
    expect(move).toStrictEqual({
      type: CommandType.Move,
      tick: 100,
      playerId: 'player-1',
      unitIds: ['unit-1'],
      targetX: 0,
      targetZ: -75,
      queue: false,
    });
  });

  it('preserves queued movement and unit order for a group', () => {
    const command = createMoveCommand(100, 'player-1', ['unit-2', 'unit-1'], -25, 0, true);
    expect(deserializeCommand(serializeCommand(command))).toStrictEqual({
      type: 1,
      tick: 100,
      playerId: 'player-1',
      unitIds: ['unit-2', 'unit-1'],
      targetX: -25,
      targetZ: 0,
      queue: true,
    });
  });

  it('identifies an attack target and preserves both queue options', () => {
    const attackers = ['unit-2', 'unit-3'];
    const command = createAttackCommand(101, 'player-1', attackers, 'opponent-1');
    expect(command).toStrictEqual({
      type: CommandType.Attack,
      tick: 101,
      playerId: 'player-1',
      unitIds: attackers,
      targetUnitId: 'opponent-1',
      queue: false,
    });

    const queued = createAttackCommand(101, 'player-1', attackers, 'opponent-1', true);
    expect(deserializeCommand(serializeCommand(queued))).toStrictEqual({ ...command, queue: true });
  });

  it('preserves reinforcement destinations and all movement modes', () => {
    for (const mode of ['normal', 'attack', 'reverse', 'fast'] as const) {
      const command = createQueueReinforcementCommand(102, 'player-1', 'entry-1', 'infantry', 0, -50, mode);
      expect(deserializeCommand(serializeCommand(command)), mode).toStrictEqual({
        type: 14,
        tick: 102,
        playerId: 'player-1',
        unitIds: ['entry-1'],
        unitType: 'infantry',
        targetX: 0,
        targetZ: -50,
        moveType: mode,
      });
    }
  });

  it('omits reinforcement destination and movement fields when unset', () => {
    const order = {
      type: CommandType.QueueReinforcement,
      tick: 102,
      playerId: 'player-1',
      unitIds: ['entry-1'],
      unitType: 'infantry',
    };
    expect(createQueueReinforcementCommand(102, 'player-1', 'entry-1', 'infantry')).toStrictEqual(order);
    expect(createQueueReinforcementCommand(102, 'player-1', 'entry-1', 'infantry', 10, 20, null))
      .toStrictEqual({ ...order, targetX: 10, targetZ: 20 });
  });

  it('round-trips a command with no target fields', () => {
    const stop = { type: CommandType.Stop, tick: 103, playerId: 'player-1', unitIds: ['unit-1'] };
    expect(deserializeCommand(serializeCommand(stop))).toStrictEqual(stop);
  });

  it('preserves batch order across players while rejecting invalid entries', () => {
    const commands = [
      move,
      createAttackCommand(100, 'player-2', ['unit-2'], 'unit-1', true),
      createQueueReinforcementCommand(100, 'player-1', 'entry-2', 'tank'),
    ];
    expect(deserializeCommands(serializeCommands(commands))).toStrictEqual(commands);
    expect(deserializeCommands(JSON.stringify([null, ...commands, { tick: 100 }]))).toStrictEqual(commands);
  });

  it('rejects non-command values', () => {
    for (const value of [null, undefined, 'move', 1, true, []]) {
      expect(isValidCommand(value), String(value)).toBe(false);
    }
  });

  it('requires every command envelope field', () => {
    for (const field of ['type', 'tick', 'playerId', 'unitIds'] as const) {
      const { [field]: _, ...missingField } = move;
      expect(isValidCommand(missingField), field).toBe(false);
    }
  });

  it('rejects command envelope fields of the wrong type', () => {
    const invalidFields = { type: '1', tick: '100', playerId: 1, unitIds: 'unit-1' };
    for (const [field, value] of Object.entries(invalidFields)) {
      const command = { ...move, [field]: value };
      expect(deserializeCommand(JSON.stringify(command)), field).toBeNull();
    }
  });

  it('accepts deployment orders with no existing unit IDs', () => {
    const deploy = {
      type: CommandType.SpawnUnit,
      tick: 1,
      playerId: 'player-1',
      unitIds: [],
      targetX: -25,
      targetZ: 0,
      unitType: 'infantry',
    };
    expect(isValidCommand(deploy)).toBe(true);
    expect(deserializeCommand(serializeCommand(deploy))).toStrictEqual(deploy);
  });
});

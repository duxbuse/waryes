import * as THREE from 'three';
import { CommandType, type GameCommand } from '@shared/multiplayer/CommandProtocol';
import { selectBestTarget, type AITargetView } from '@shared/simulation/AITacticalDecision';
import { getUnitById, getWeaponById } from './ServerDataLoader';
import type { GameSession } from './GameSession';

const deterministicRng = { next: () => 0.5 };

function toTargetView(unit: {
  id: string;
  unitType: string;
  health: number;
  maxHealth: number;
  simPosition: { x: number; y: number; z: number };
}): AITargetView {
  const unitData = getUnitById(unit.unitType);

  return {
    id: unit.id,
    position: new THREE.Vector3(unit.simPosition.x, unit.simPosition.y, unit.simPosition.z),
    health: unit.health,
    maxHealth: unit.maxHealth,
    category: unitData?.category ?? 'INF',
  };
}

function getMaxWeaponRange(unit: {
  getWeapons(): Array<{ weaponId: string; count: number }>;
}): number {
  let maxRange = 0;

  for (const weaponSlot of unit.getWeapons()) {
    const weaponData = getWeaponById(weaponSlot.weaponId);
    if (!weaponData) continue;

    if (weaponData.range > maxRange) {
      maxRange = weaponData.range;
    }
  }

  return maxRange > 0 ? maxRange : 30;
}

export function buildOpponentCommands(session: GameSession, enemyPlayerId: string): GameCommand[] {
  const playerUnits = session.game.getAllUnits('player').filter((unit) => unit.health > 0);
  const enemyUnits = session.game.getAllUnits('enemy').filter((unit) => unit.health > 0);

  if (playerUnits.length === 0 || enemyUnits.length === 0) {
    return [];
  }

  const playerViews = playerUnits.map((unit) => toTargetView(unit));
  const enemyViews = enemyUnits.map((unit) => toTargetView(unit));
  const commands: GameCommand[] = [];

  for (const enemyUnit of enemyUnits) {
    const attacker = toTargetView(enemyUnit);
    const target = selectBestTarget({
      attacker,
      candidates: playerViews,
      alliedUnits: enemyViews,
      difficulty: 'medium',
      range: Number.POSITIVE_INFINITY,
      rng: deterministicRng,
    });

    if (!target) {
      continue;
    }

    const distance = attacker.position.distanceTo(target.position);
    const weaponRange = getMaxWeaponRange(enemyUnit);
    const effectiveRange = Math.max(weaponRange, 30);

    if (distance <= effectiveRange) {
      commands.push({
        type: CommandType.Attack,
        tick: session.game.getTick(),
        playerId: enemyPlayerId,
        unitIds: [enemyUnit.id],
        targetUnitId: target.id,
      });
      continue;
    }

    commands.push({
      type: CommandType.AttackMove,
      tick: session.game.getTick(),
      playerId: enemyPlayerId,
      unitIds: [enemyUnit.id],
      targetX: target.position.x,
      targetZ: target.position.z,
    });
  }

  return commands;
}

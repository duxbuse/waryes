import type { Unit } from '../units/Unit';

export interface CombatAttackRecordedEvent {
  attacker: Unit;
  target: Unit;
  weaponId: string;
  weaponIndex: number;
}

export interface CombatDamageResolvedEvent {
  attacker: Unit;
  target: Unit;
  damage: number;
  criticalHit: boolean;
  penetrated: boolean;
}

export interface CombatEventMap {
  attackRecorded: CombatAttackRecordedEvent;
  damageResolved: CombatDamageResolvedEvent;
}

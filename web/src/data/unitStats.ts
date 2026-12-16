import type { MapSize } from '@shared/data/mapSizes';
import { getVisionRadiusForOptics, type DeckUnit, type UnitData } from './types';
import { getUnitById } from './factions';

export const dismountHint = 'With equal optics, dismounted infantry can spot scouts in cover from farther away than vehicles can. Firing briefly makes units easier to spot.';
export const sightHint = 'Stealth and cover reduce spotting distance. Allies can engage spotted targets within weapon range.';

export function sightLine(unit: UnitData, size: MapSize | undefined) {
  return `Optics ${unit.optics} · up to ${getVisionRadiusForOptics(unit.optics, size)} m · Stealth ${unit.stealth}`;
}

/** A carrier contributes to vehicle strength, never to infantry headcount. */
export function infantryStrength(cards: readonly DeckUnit[]) {
  let squads = 0, personnel = 0, armed = 0;
  for (const card of cards) {
    if (!card.transportId) continue;
    squads += card.quantity;
    personnel += card.quantity * (getUnitById(card.unitId)?.modelCount ?? 1);
    if (getUnitById(card.transportId)?.weapons.length) armed += card.quantity;
  }
  return { squads, personnel, armed };
}

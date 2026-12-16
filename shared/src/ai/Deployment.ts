import { GAME_CONSTANTS, type DeckData, type GameMap, type UnitCategory, type UnitData } from '../data/types';
import { getStarterOpening } from '../data/starterDecks';
import { forwardDeploymentPosition, orientDeployment } from '../simulation/DeploymentZone';
import type { Commander } from '../simulation/SkirmishSimulation';
import { divisionPriority, purchasePool, type Difficulty } from './PlayerAI';

export function deploymentSeed(mapSeed: number) {
  return mapSeed ^ 0x6bdf41;
}

const credits = GAME_CONSTANTS.STARTING_CREDITS;
export const deploymentBudget = { Easy: credits, Medium: credits, Hard: credits };

interface Deployment {
  deck: DeckData;
  map?: GameMap | null;
  budget: number;
  zone: { minX: number; maxX: number; minZ: number; maxZ: number };
  team: Commander['team'];
  ownerId: string;
  slotIndex: number;
  totalSlots: number;
  difficulty: Difficulty;
  rng: { next(): number };
  getUnitById: (id: string) => UnitData | undefined;
}

export function planDeployment({
  deck, map = null, budget, zone: bounds, team, ownerId, slotIndex, totalSlots, difficulty, rng, getUnitById,
}: Deployment) {
  let remaining = budget;
  const area = { ...bounds, team };
  const zone = orientDeployment(area, map);
  const world = (x: number, z: number) => map?.countryside ? { x: z, z: x } : { x, z };

  // Calculate this AI's area within the deployment zone
  const zoneWidth = zone.maxX - zone.minX;
  const zoneDepth = zone.maxZ - zone.minZ;
  const slotWidth = zoneWidth / totalSlots;
  const slotStartX = zone.minX + slotIndex * slotWidth;
  const slotEndX = slotStartX + slotWidth;
  const slotCenterX = (slotStartX + slotEndX) / 2;

  // Determine front/back based on team (player at low Z, enemy at high Z)
  const frontZ = team === 'player' ? zone.maxZ : zone.minZ;
  const backZ = team === 'player' ? zone.minZ : zone.maxZ;

  const pool = purchasePool(deck.units, getUnitById);
  type Pick = typeof pool.choices[number];
  const cards: Record<UnitCategory, Pick[]> = {
    INF: [], TNK: [], REC: [], ART: [], AA: [], HEL: [], AIR: [], LOG: [],
  };
  for (const pick of pool.choices) if (pool.available(pick)) cards[pick.category].push(pick);
  const opening = new Set(getStarterOpening(deck));
  for (const group of Object.values(cards))
    group.sort((a, b) => Number(opening.has(b.cardIndex)) - Number(opening.has(a.cardIndex))
      || divisionPriority(deck.divisionId, a.id) - divisionPriority(deck.divisionId, b.id));

  const deployed: { cardIndex: number; unitId: string; x: number; z: number }[] = [];
  const jitter = (base: number, range: number) => base + (rng.next() - 0.5) * range;
  const side = () => deployed.length % 2 === 0 ? 1 : -1;
  const middleZ = (frontZ + backZ) / 2;
  const depth = team === 'player' ? zoneDepth : -zoneDepth;

  function place(unit: Pick, x: number, z: number, spreadX = 3, spreadZ = 5) {
    if (remaining < unit.cost || !pool.available(unit)) return;
    remaining -= unit.cost;
    pool.spend(unit);
    deployed.push({ cardIndex: unit.cardIndex, unitId: unit.id, x: jitter(x, spreadX), z: jitter(z, spreadZ) });
  }

  // Spread the first purchases across roles before adding reserves.
  cards.INF.slice(0, 3).forEach((unit, i) =>
    place(unit, slotCenterX + (i - 1) * ((slotWidth * 0.7) / 3), frontZ - depth * 0.2));
  for (const unit of cards.REC.slice(0, 2))
    place(unit, slotCenterX + side() * (slotWidth * 0.35), frontZ - depth * 0.1);
  for (const unit of cards.TNK.slice(0, 2))
    place(unit, slotCenterX - side() * (slotWidth * 0.15), middleZ, 5, 8);
  for (const unit of cards.ART.slice(0, 2))
    place(unit, slotCenterX - side() * (slotWidth * 0.25), backZ + depth * 0.15, 5);
  const escort = deck.divisionId === 'sdf_7th_mechanized' || deck.divisionId === 'sdf_45th_siege';
  for (const unit of cards.AA.slice(0, escort ? 2 : 1)) place(unit, slotCenterX, backZ + depth * 0.25, 8);
  const airborne = deck.divisionId === 'sdf_101st_airborne';
  for (const unit of cards.HEL.slice(0, airborne ? 3 : 1))
    place(unit, slotCenterX, backZ + depth * 0.1, 15, 10);

  if (deck.divisionId === 'sdf_45th_siege') {
    const support = cards.INF.find(u => u.transportId && getUnitById(u.transportId)?.weapons.length);
    if (support) for (const flank of [-1, 1])
      place(support, slotCenterX + flank * slotWidth * .25, frontZ - depth * .1);
  }
  const reserves = [...cards.INF.slice(3), ...cards.TNK.slice(2), ...cards.REC.slice(2), ...cards.LOG];
  for (const unit of reserves) place(unit, slotCenterX, middleZ, slotWidth * 0.4, zoneDepth * 0.3);

  const commander: Commander = {
    id: ownerId, team, difficulty, divisionId: deck.divisionId, deck, remaining: pool.stock, credits: remaining,
    personality: difficulty === 'Hard' ? 'challenger' : slotIndex % 2 ? 'guardian' : 'collector',
  };
  const units = deployed.map(({ cardIndex, unitId, x, z }) => {
    x = Math.max(zone.minX + 5, Math.min(zone.maxX - 5, x));
    z = Math.max(zone.minZ + 5, Math.min(zone.maxZ - 5, z));
    const unit = getUnitById(unitId)!;
    const position = forwardDeploymentPosition(map, area, world(x, z), unit);
    return { cardIndex, unitType: unitId, team, ownerId, ...position };
  });
  return { commander, units };
}

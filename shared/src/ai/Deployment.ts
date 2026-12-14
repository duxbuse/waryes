import type { DeckData, UnitCategory, UnitData } from '../data/types';
import type { Commander } from '../simulation/SkirmishSimulation';
import { divisionPriority, type Difficulty } from './PlayerAI';

export function deploymentSeed(mapSeed: number) {
  return mapSeed ^ 0x6bdf41;
}

export const deploymentBudget = { Easy: 600, Medium: 800, Hard: 1000 };

interface Deployment {
  deck: DeckData;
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
  deck, budget, zone, team, ownerId, slotIndex, totalSlots, difficulty, rng, getUnitById,
}: Deployment) {
  let remaining = budget;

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

  const cards: Record<UnitCategory, UnitData[]> = {
    INF: [], TNK: [], REC: [], ART: [], AA: [], HEL: [], AIR: [], LOG: [],
  };
  const stock: Record<string, number> = {};
  for (const { unitId, quantity } of deck.units) {
    stock[unitId] = (stock[unitId] ?? 0) + quantity;
    const data = getUnitById(unitId);
    if (data?.weapons.length && quantity > 0) cards[data.category].push(data);
  }
  for (const group of Object.values(cards)) {
    group.sort((a, b) => divisionPriority(deck.divisionId, a.id) - divisionPriority(deck.divisionId, b.id));
  }

  const deployed: { unitId: string; x: number; z: number }[] = [];
  const jitter = (base: number, range: number) => base + (rng.next() - 0.5) * range;
  const side = () => deployed.length % 2 === 0 ? 1 : -1;
  const middleZ = (frontZ + backZ) / 2;
  const depth = team === 'player' ? zoneDepth : -zoneDepth;

  function place(unit: UnitData, x: number, z: number, spreadX = 3, spreadZ = 5) {
    if (remaining < unit.cost || !stock[unit.id]) return;
    remaining -= unit.cost;
    stock[unit.id] = stock[unit.id]! - 1;
    deployed.push({ unitId: unit.id, x: jitter(x, spreadX), z: jitter(z, spreadZ) });
  }

  // Allocate one unit per opening card. Keep unused stock for reinforcements.
  cards.INF.slice(0, 3).forEach((unit, i) =>
    place(unit, slotCenterX + (i - 1) * ((slotWidth * 0.7) / 3), frontZ - depth * 0.2));
  for (const unit of cards.REC.slice(0, 2))
    place(unit, slotCenterX + side() * (slotWidth * 0.35), frontZ - depth * 0.1);
  for (const unit of cards.TNK.slice(0, 2))
    place(unit, slotCenterX - side() * (slotWidth * 0.15), middleZ, 5, 8);
  for (const unit of cards.ART.slice(0, 2))
    place(unit, slotCenterX - side() * (slotWidth * 0.25), backZ + depth * 0.15, 5);
  if (cards.AA[0]) place(cards.AA[0], slotCenterX, backZ + depth * 0.25, 8);
  if (cards.HEL[0]) place(cards.HEL[0], slotCenterX, backZ + depth * 0.1, 15, 10);

  const reserves = [...cards.INF.slice(3), ...cards.TNK.slice(2), ...cards.REC.slice(2), ...cards.LOG];
  for (const unit of reserves) place(unit, slotCenterX, middleZ, slotWidth * 0.4, zoneDepth * 0.3);

  const commander: Commander = {
    id: ownerId, team, difficulty, divisionId: deck.divisionId, remaining: stock, credits: remaining,
    personality: difficulty === 'Hard' ? 'challenger' : slotIndex % 2 ? 'guardian' : 'collector',
  };
  const units = deployed.map(({ unitId, x, z }) => ({
    unitType: unitId, team, ownerId,
    x: Math.max(zone.minX + 5, Math.min(zone.maxX - 5, x)),
    z: Math.max(zone.minZ + 5, Math.min(zone.maxZ - 5, z)),
  }));
  return { commander, units };
}

export {
  DIVISIONS,
  FACTIONS,
  UNITS,
  WEAPONS,
  getDivisionById,
  getDivisionsByFaction,
  getFactionById,
  getUnitById,
  getUnitsByCategory,
  getUnitsByFaction,
  getWeaponById,
} from '@shared/data/gameData';

// Re-export starter decks for convenience
export { STARTER_DECKS, getStarterDecksByFaction, getStarterDeckById } from './starterDecks';

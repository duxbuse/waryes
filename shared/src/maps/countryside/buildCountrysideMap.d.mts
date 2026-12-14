import type { Bridge, CountrysideFeatures, GameMap } from '../../data/types';

type SurveyedMap = Omit<GameMap, 'bridges'> & {
  countryside: CountrysideFeatures;
  bridges: (Bridge & { deckElevations: [number, number] })[];
};

export function buildCountrysideMap(seed: number): SurveyedMap;

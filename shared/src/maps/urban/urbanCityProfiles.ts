import { urbanCityCharacters } from './urbanCityCharacters';
import { urbanStreetDetails, type UrbanShopSigns, type UrbanStreetscape, type UrbanStreetDetails } from './urbanStreetscapes';

export interface UrbanStreetPattern {
  readonly pattern: 'grid' | 'lanes' | 'radial' | 'diagonal' | 'superblocks';
  readonly blocks: readonly [number, number]; // East–west and north–south survey density multipliers
  readonly skew?: number; // District skew in degrees
  readonly center?: readonly [number, number]; // District focus as offsets from the map center
  readonly links?: number;
}

export interface UrbanBuildingForm {
  readonly roof: 'terrace' | 'gable' | 'hip' | 'eaves' | 'mansard' | 'setback';
  readonly frontage: 'arcade' | 'balcony' | 'screen' | 'timber' | 'brick' | 'glass' | 'bands' | 'stone' | 'stoop';
  readonly masonry: number;
  readonly roofing: number;
  readonly trim?: number;
  readonly roofPitch?: number;
  readonly floors?: readonly [number, number];
}

export interface UrbanCityCharacter {
  readonly streets: UrbanStreetPattern;
  readonly streetCue: string;
  readonly architecture: {
    readonly street: UrbanBuildingForm;
    readonly center: UrbanBuildingForm;
  };
  readonly architectureCue: string;
}

export interface UrbanCityProfile {
  readonly id: string;
  readonly name: string;
  readonly country: string;
  readonly sourceRank: number;
  readonly populationThousands: number;
  readonly terrain: 'river' | 'coast' | 'hills' | 'basin';
  readonly layout: 'grid' | 'organic' | 'avenues';
  readonly geography: string;
  readonly palette?: 'humid' | 'arid' | 'cool' | 'highland';
  readonly relief?: number;
  readonly waterWidth?: number;
  readonly bend?: number;
  readonly streets?: UrbanCityCharacter['streets'];
  readonly architecture?: UrbanCityCharacter['architecture'];
  readonly streetCue?: string;
  readonly architectureCue?: string;
  readonly shopSigns?: UrbanShopSigns;
  readonly streetscape?: UrbanStreetscape;
}

// UN DESA, World Urbanization Prospects 2025, Annex table 3. Mumbai and Beijing would each be a third city from their country.
const rankedCities = [
  { id: 'jakarta', name: 'Jakarta', country: 'Indonesia', sourceRank: 1, populationThousands: 41_914,
    terrain: 'coast', layout: 'organic', geography: 'Low-lying port neighborhoods on the Java Sea', palette: 'humid', relief: 0.55, waterWidth: 1.12, bend: 0.66 },
  { id: 'dhaka', name: 'Dhaka', country: 'Bangladesh', sourceRank: 2, populationThousands: 36_585,
    terrain: 'river', layout: 'organic', geography: 'Dense lanes along the Buriganga floodplain', palette: 'humid', relief: 0.58, waterWidth: 0.9, bend: 1.12 },
  { id: 'tokyo', name: 'Tokyo', country: 'Japan', sourceRank: 3, populationThousands: 33_413,
    terrain: 'coast', layout: 'grid', geography: 'Reclaimed shore and compact streets on Tokyo Bay', palette: 'cool', relief: 0.75, waterWidth: 1.06, bend: 0.43 },
  { id: 'new-delhi', name: 'New Delhi', country: 'India', sourceRank: 4, populationThousands: 30_222,
    terrain: 'river', layout: 'avenues', geography: 'Broad avenues between the Delhi Ridge and the Yamuna floodplain', relief: 1.20, waterWidth: 0.83, bend: 0.74 },
  { id: 'shanghai', name: 'Shanghai', country: 'China', sourceRank: 5, populationThousands: 29_559,
    terrain: 'river', layout: 'grid', geography: 'The Huangpu bend between the Bund and Pudong', relief: 0.57, waterWidth: 1.22, bend: 1.21 },
  { id: 'guangzhou', name: 'Guangzhou', country: 'China', sourceRank: 6, populationThousands: 27_563,
    terrain: 'river', layout: 'organic', geography: 'Long tidal banks and commercial quays on the Pearl River', relief: 0.89, waterWidth: 1.29, bend: 0.65 },
  { id: 'cairo', name: 'Cairo', country: 'Egypt', sourceRank: 7, populationThousands: 25_566,
    terrain: 'river', layout: 'organic', geography: 'The Nile corridor beside densely built, dry terraces', palette: 'arid', relief: 1.14, waterWidth: 1.28, bend: 0.46 },
  { id: 'manila', name: 'Manila', country: 'Philippines', sourceRank: 8, populationThousands: 24_735,
    terrain: 'coast', layout: 'organic', geography: 'Manila Bay seawalls and close-packed blocks near the Pasig mouth', palette: 'humid', relief: 0.63, waterWidth: 0.97, bend: 0.77 },
  { id: 'kolkata', name: 'Kolkata', country: 'India', sourceRank: 9, populationThousands: 22_550,
    terrain: 'river', layout: 'grid', geography: 'Flat wharf districts on the Hooghly', relief: 0.59, waterWidth: 1.17, bend: 0.79 },
  { id: 'seoul', name: 'Seoul', country: 'South Korea', sourceRank: 10, populationThousands: 22_490,
    terrain: 'river', layout: 'avenues', geography: 'Broad Han River banks backed by hills', relief: 1.48, waterWidth: 1.39, bend: 0.69 },
  { id: 'karachi', name: 'Karachi', country: 'Pakistan', sourceRank: 11, populationThousands: 21_423,
    terrain: 'coast', layout: 'organic', geography: 'Dry Arabian Sea port neighborhoods and inlets', palette: 'arid', relief: 1.04, waterWidth: 0.87, bend: 1.05 },
  { id: 'sao-paulo', name: 'São Paulo', country: 'Brazil', sourceRank: 13, populationThousands: 18_950,
    terrain: 'hills', layout: 'organic', geography: 'Rolling uplands with dense neighborhoods on ridges and in valleys', palette: 'humid', relief: 1.24 },
  { id: 'bangkok', name: 'Bangkok', country: 'Thailand', sourceRank: 14, populationThousands: 18_180,
    terrain: 'river', layout: 'organic', geography: 'A low Chao Phraya meander edged by narrow blocks', palette: 'humid', relief: 0.49, waterWidth: 1.13, bend: 1.22 },
  { id: 'mexico-city', name: 'Mexico City', country: 'Mexico', sourceRank: 15, populationThousands: 17_734,
    terrain: 'basin', layout: 'grid', geography: 'Formal streets on a former lakebed, with higher ground at the edge', palette: 'highland', relief: 1.18 },
  { id: 'lahore', name: 'Lahore', country: 'Pakistan', sourceRank: 17, populationThousands: 15_156,
    terrain: 'river', layout: 'avenues', geography: 'Ravi floodplain beside older lanes and straighter planned avenues', relief: 0.76, waterWidth: 0.81, bend: 0.82 },
  { id: 'istanbul', name: 'Istanbul', country: 'Türkiye', sourceRank: 18, populationThousands: 15_015,
    terrain: 'coast', layout: 'organic', geography: 'A steep urban shore on the Bosphorus', relief: 1.49, waterWidth: 1.21, bend: 1.17 },
  { id: 'moscow', name: 'Moscow', country: 'Russia', sourceRank: 19, populationThousands: 14_525,
    terrain: 'river', layout: 'avenues', geography: 'Wide avenues approaching a Moskva River bend', palette: 'cool', relief: 0.97, waterWidth: 0.92, bend: 1.17 },
  { id: 'ho-chi-minh-city', name: 'Ho Chi Minh City', country: 'Viet Nam', sourceRank: 20, populationThousands: 14_053,
    terrain: 'river', layout: 'organic', geography: 'Low-lying districts along the Saigon River', palette: 'humid', relief: 0.61, waterWidth: 1.10, bend: 1.18 },
  { id: 'buenos-aires', name: 'Buenos Aires', country: 'Argentina', sourceRank: 21, populationThousands: 14_018,
    terrain: 'coast', layout: 'avenues', geography: 'Straight blocks and diagonal avenues inland of the Río de la Plata docks', relief: 0.65, waterWidth: 1.26, bend: 0.45 },
  { id: 'new-york-city', name: 'New York City', country: 'United States', sourceRank: 22, populationThousands: 13_920,
    terrain: 'coast', layout: 'grid', geography: 'Long Manhattan blocks set against a hard-edged tidal waterfront', palette: 'cool', relief: 0.91, waterWidth: 1.17, bend: 0.46 },
] as const satisfies readonly UrbanCityProfile[];

export type UrbanCityId = (typeof rankedCities)[number]['id'];

export const WORLD_URBAN_CITIES: readonly ((typeof rankedCities)[number] & UrbanCityCharacter & UrbanStreetDetails)[] =
  rankedCities.map(city => ({ ...city, ...urbanCityCharacters[city.id], ...urbanStreetDetails[city.id] }));

export function getUrbanCityProfile(id: string): (UrbanCityProfile & { id: UrbanCityId }) | undefined {
  return WORLD_URBAN_CITIES.find(city => city.id === id);
}

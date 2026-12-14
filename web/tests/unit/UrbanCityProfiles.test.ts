import { describe, expect, it } from 'vitest';
import { WORLD_URBAN_CITIES, getUrbanCityProfile } from '@shared/maps/urban/urbanCityProfiles';
import { MapGenerator } from '@shared/maps/generation/MapGenerator';

describe('World Urban city presets', () => {
  it('assigns storefront language and street furniture to all 20 cities', () => {
    expect(WORLD_URBAN_CITIES.every(city => city.shopSigns?.labels.every(label => label.length > 0))).toBe(true);
    expect(WORLD_URBAN_CITIES.every(city => city.streetscape?.carColors.length === 3)).toBe(true);
    const tokyo = getUrbanCityProfile('tokyo');
    const cairo = getUrbanCityProfile('cairo');
    const newYork = getUrbanCityProfile('new-york-city');
    expect(tokyo?.shopSigns?.labels).toContain('喫茶');
    expect(tokyo?.streetscape?.driveSide).toBe('left');
    expect(cairo?.shopSigns?.labels).toContain('قهوة');
    expect(cairo?.streetscape?.trees).toBe('palm');
    expect(newYork?.shopSigns?.labels).toContain('DELI');
    expect(newYork?.streetscape?.carColors).toContain(0xe5a132);
  });

  it('gives all 20 cities their own block survey and mix of building forms', () => {
    const surveys = WORLD_URBAN_CITIES.map(city => city.streets);
    const architecture = WORLD_URBAN_CITIES.map(city => city.architecture);
    expect(surveys.every(Boolean)).toBe(true);
    expect(architecture.every(Boolean)).toBe(true);
    expect(new Set(surveys.map(survey => JSON.stringify([survey.pattern, survey.blocks, survey.skew]))).size).toBe(20);
    expect(new Set(architecture.map(({ street, center }) => [
      street.roof, street.frontage, center.roof, center.frontage,
    ].join('/'))).size).toBe(20);
    expect(getUrbanCityProfile('new-york-city')?.architecture?.street.frontage).toBe('stoop');
    expect(getUrbanCityProfile('shanghai')?.streets?.pattern).toBe('lanes');
    expect(getUrbanCityProfile('new-delhi')?.streets?.pattern).toBe('radial');
  });

  it('keeps the 20 largest eligible UN urban centres in source rank order', () => {
    expect(WORLD_URBAN_CITIES.map(city => [city.id, city.sourceRank])).toEqual([
      ['jakarta', 1], ['dhaka', 2], ['tokyo', 3], ['new-delhi', 4], ['shanghai', 5],
      ['guangzhou', 6], ['cairo', 7], ['manila', 8], ['kolkata', 9], ['seoul', 10],
      ['karachi', 11], ['sao-paulo', 13], ['bangkok', 14], ['mexico-city', 15],
      ['lahore', 17], ['istanbul', 18], ['moscow', 19], ['ho-chi-minh-city', 20],
      ['buenos-aires', 21], ['new-york-city', 22],
    ]);
    const counts = new Map<string, number>();
    for (const city of WORLD_URBAN_CITIES) counts.set(city.country, (counts.get(city.country) ?? 0) + 1);
    expect(Math.max(...counts.values())).toBe(2);
    expect(new Set(WORLD_URBAN_CITIES.map(city => city.terrain))).toEqual(new Set(['river', 'coast', 'hills', 'basin']));
    expect(getUrbanCityProfile('mumbai')).toBeUndefined();
    expect(getUrbanCityProfile('tokyo')?.populationThousands).toBe(33_413);
  });

  it('selects a named Urban preset ahead of the default Large countryside', () => {
    const map = new MapGenerator(46, 'large', undefined, 'tokyo').generate();
    expect(map.biome).toBe('cities');
    expect(map.urban?.cityId).toBe('tokyo');
    expect(map.urban?.river?.kind).toBe('coast');
  });
});

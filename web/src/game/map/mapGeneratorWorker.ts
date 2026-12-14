/**
 * Web Worker for map generation
 * Runs MapGenerator in a separate thread to avoid blocking the UI
 */
import { MapGenerator } from '@shared/maps/generation/MapGenerator';
import type { BiomeType, MapSize } from '../../data/types';
import type { UrbanCityId } from '@shared/maps/urban/urbanCityProfiles';

interface GenerateRequest {
  seed: number;
  size: MapSize;
  biome?: BiomeType;
  urbanCity?: UrbanCityId;
}

self.onmessage = (e: MessageEvent<GenerateRequest>) => {
  const { seed, size, biome, urbanCity } = e.data;
  const generator = new MapGenerator(seed, size, biome, urbanCity);
  const map = generator.generate();
  self.postMessage(map);
};

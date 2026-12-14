/**
 * Async wrapper for map generation using Web Workers
 * Spawns a worker, generates the map, then terminates the worker
 */
import workerUrl from './mapGeneratorWorker.ts?worker&url';
import type { GameMap, MapSize, BiomeType } from '../../data/types';
import type { UrbanCityId } from '@shared/maps/urban/urbanCityProfiles';

export function generateMapAsync(
  seed: number,
  size: MapSize,
  biome?: BiomeType,
  urbanCity?: UrbanCityId,
): Promise<GameMap> {
  return new Promise((resolve, reject) => {
    const worker = new Worker(workerUrl, { type: 'module' });

    worker.onmessage = (e: MessageEvent<GameMap>) => {
      resolve(e.data);
      worker.terminate();
    };

    worker.onerror = (e: ErrorEvent) => {
      reject(new Error(`Map generation failed: ${e.message}`));
      worker.terminate();
    };

    worker.postMessage({ seed, size, biome, ...(urbanCity && { urbanCity }) });
  });
}

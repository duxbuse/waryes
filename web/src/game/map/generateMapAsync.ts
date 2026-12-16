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
  signal?: AbortSignal,
): Promise<GameMap> {
  return new Promise((resolve, reject) => {
    signal?.throwIfAborted();
    const worker = new Worker(workerUrl, { type: 'module' });
    const stop = () => {
      signal?.removeEventListener('abort', cancel);
      worker.terminate();
    };
    const cancel = () => {
      stop();
      reject(signal?.reason);
    };
    signal?.addEventListener('abort', cancel);

    worker.onmessage = (e: MessageEvent<GameMap>) => {
      stop();
      resolve(e.data);
    };

    worker.onerror = (e: ErrorEvent) => {
      stop();
      reject(new Error(`Map generation failed: ${e.message}`));
    };

    worker.postMessage({ seed, size, biome, ...(urbanCity && { urbanCity }) });
  });
}

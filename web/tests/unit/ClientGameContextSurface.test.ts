import { readdirSync, readFileSync, statSync } from 'node:fs';
import { dirname, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

const TEST_DIR = dirname(fileURLToPath(import.meta.url));
const SRC_DIR = resolve(TEST_DIR, '../../src');

const CLIENT_GAME_CONTEXT_CONSUMERS = [
  {
    file: 'game/rendering/FogOfWarRenderer.ts',
    capabilities: ['camera', 'fogOfWarManager', 'currentMap', 'getElevationAt'],
  },
  {
    file: 'game/map/LOSPreviewRenderer.ts',
    capabilities: ['currentMap', 'smokeManager'],
  },
  {
    file: 'game/ui/MinimapRenderer.ts',
    capabilities: [
      'camera',
      'cameraController',
      'selectionManager',
      'unitManager',
      'fogOfWarManager',
      'phase',
    ],
  },
  {
    file: 'game/debug/TraversabilityDebugRenderer.ts',
    capabilities: ['navMeshManager', 'pathfindingManager', 'getElevationAt'],
  },
] as const;

function readSource(relativePath: string): string {
  return readFileSync(resolve(SRC_DIR, relativePath), 'utf8');
}

function listClientContextConsumers(): string[] {
  return listTypeScriptFiles(SRC_DIR)
    .map((file) => relative(SRC_DIR, file).replaceAll('\\', '/'))
    .filter((file) =>
      file !== 'core/ClientRenderContext.ts' &&
      file !== 'core/ClientGameContext.ts' &&
      readSource(file).includes('ClientRenderContext'),
    )
    .sort();
}

function listClientGameContextConsumers(): string[] {
  const files = [
    'core/ClientGameContext.ts',
    ...CLIENT_GAME_CONTEXT_CONSUMERS.map((entry) => entry.file),
  ];

  return files.filter((file) => readSource(file).includes('ClientGameContext'));
}

function listTypeScriptFiles(rootDir: string): string[] {
  const files: string[] = [];

  for (const entry of readdirSync(rootDir)) {
    const fullPath = resolve(rootDir, entry);
    const stats = statSync(fullPath);

    if (stats.isDirectory()) {
      files.push(...listTypeScriptFiles(fullPath));
      continue;
    }

    if (stats.isFile() && fullPath.endsWith('.ts')) {
      files.push(fullPath);
    }
  }

  return files;
}

describe('client game context surface characterization', () => {
  it('documents that the wide client render context has no public consumers left', () => {
    expect(listClientContextConsumers()).toEqual([]);
  });

  it('documents the narrow client game context boundary and its consumers', () => {
    expect(listClientGameContextConsumers()).toEqual([
      'core/ClientGameContext.ts',
      ...CLIENT_GAME_CONTEXT_CONSUMERS.map((entry) => entry.file),
    ]);

    for (const consumer of CLIENT_GAME_CONTEXT_CONSUMERS) {
      const source = readSource(consumer.file);

      expect(source).toContain('import type { ClientGameContext }');
      for (const capability of consumer.capabilities) {
        expect(source, `${consumer.file} should reference ${capability}`).toContain(capability);
      }
    }
  });

  it('keeps the characterization focused on public seams rather than private internals', () => {
    const directConsumers = listTypeScriptFiles(SRC_DIR)
      .filter((file) => {
        const sourcePath = relative(SRC_DIR, file).replaceAll('\\', '/');
        return sourcePath !== 'core/ClientRenderContext.ts' &&
          sourcePath !== 'core/ClientGameContext.ts' &&
          readFileSync(file, 'utf8').includes('ClientRenderContext');
      })
      .map((file) => relative(SRC_DIR, file).replaceAll('\\', '/'))
      .sort();

    expect(directConsumers).toEqual([]);
  });
});

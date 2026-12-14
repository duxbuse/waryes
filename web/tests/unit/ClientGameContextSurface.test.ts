import { readdirSync, readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { expect, it } from 'vitest';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '../../src');
const source = (file: string) => readFileSync(resolve(root, file), 'utf8');

it('keeps the retired render context out of the client', () => {
  const clients = readdirSync(root, { recursive: true, encoding: 'utf8' })
    .filter(file => file.endsWith('.ts') && source(file).includes('ClientRenderContext'));
  expect(clients).toEqual([]);
  expect(source('core/ClientGameContext.ts')).toContain('ClientGameContext');
});

it.each([
  ['rendering/FogOfWarRenderer', ['camera', 'fogOfWarManager', 'currentMap', 'getElevationAt']],
  ['map/LOSPreviewRenderer', ['currentMap', 'smokeManager']],
  ['ui/MinimapRenderer', ['camera', 'cameraController', 'selectionManager', 'unitManager', 'fogOfWarManager', 'phase']],
  ['debug/TraversabilityDebugRenderer', ['currentMap', 'getElevationAt']],
] as const)('%s uses the narrow client interface', (file, capabilities) => {
  const code = source(`game/${file}.ts`);
  expect(code).toContain('import type { ClientGameContext }');
  for (const key of capabilities) expect(code).toContain(key);
});

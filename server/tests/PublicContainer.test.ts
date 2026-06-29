import { afterEach, describe, expect, it } from 'bun:test';
import { mkdtempSync, mkdirSync, writeFileSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import { tmpdir } from 'node:os';
import {
  buildRuntimeConfigScript,
  derivePublicRuntimeConfig,
  servePublicAsset,
} from '../webHosting.ts';

function createTempDist(): string {
  const root = mkdtempSync(join(tmpdir(), 'waryes-public-container-'));
  writeFileSync(join(root, 'index.html'), '<!doctype html><html><body>shell</body></html>');
  mkdirSync(join(root, 'assets'), { recursive: true });
  writeFileSync(join(root, 'assets', 'app.js'), 'console.log("app")');
  return root;
}

describe('public container delivery', () => {
  const tempDirs: string[] = [];

  afterEach(() => {
    while (tempDirs.length > 0) {
      const tempDir = tempDirs.pop();
      if (tempDir) {
        rmSync(tempDir, { recursive: true, force: true });
      }
    }
  });

  it('derives runtime config from the request origin unless explicit env vars are provided', () => {
    expect(
      derivePublicRuntimeConfig({
        requestOrigin: 'https://play.example.com',
      }),
    ).toEqual({
      API_URL: 'https://play.example.com',
      WS_URL: 'wss://play.example.com',
    });

    expect(
      derivePublicRuntimeConfig({
        requestOrigin: 'https://play.example.com',
        apiUrl: 'https://api.example.com',
        wsUrl: 'wss://ws.example.com',
      }),
    ).toEqual({
      API_URL: 'https://api.example.com',
      WS_URL: 'wss://ws.example.com',
    });
  });

  it('serves the web app shell, config.js, and static assets from the same container origin', async () => {
    const distDir = createTempDist();
    tempDirs.push(distDir);

    const configResponse = await servePublicAsset({
      distDir,
      request: new Request('https://play.example.com/config.js'),
    });
    expect(configResponse?.status).toBe(200);
    expect(configResponse?.headers.get('content-type')).toContain('javascript');
    const configText = await configResponse?.text();
    expect(configText).toContain('API_URL');
    expect(configText).toContain('wss://play.example.com');

    const assetResponse = await servePublicAsset({
      distDir,
      request: new Request('https://play.example.com/assets/app.js'),
    });
    expect(assetResponse?.status).toBe(200);
    expect(assetResponse?.headers.get('content-type')).toContain('javascript');
    expect(await assetResponse?.text()).toBe('console.log("app")');

    const spaResponse = await servePublicAsset({
      distDir,
      request: new Request('https://play.example.com/skirmish'),
    });
    expect(spaResponse?.status).toBe(200);
    expect(spaResponse?.headers.get('content-type')).toContain('text/html');
    expect(await spaResponse?.text()).toContain('shell');
  });

  it('renders a runtime config script for the deployed origin', () => {
    expect(
      buildRuntimeConfigScript({
        API_URL: 'https://api.example.com',
        WS_URL: 'wss://api.example.com',
      }),
    ).toContain('window.APP_CONFIG');
  });
});

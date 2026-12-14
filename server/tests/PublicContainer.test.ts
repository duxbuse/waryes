import { afterEach, describe, expect, it } from 'bun:test';
import { mkdtempSync, mkdirSync, writeFileSync, rmSync, utimesSync } from 'node:fs';
import { brotliCompressSync, gzipSync } from 'node:zlib';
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

  it('streams the menu paintings as WebP and advertises their size on HEAD', async () => {
    const distDir = createTempDist();
    tempDirs.push(distDir);
    const folder = join(distDir, 'assets', 'presentation');
    mkdirSync(folder);
    writeFileSync(join(folder, 'citadel.webp'), 'painting');
    const url = 'http://localhost/assets/presentation/citadel.webp';
    for (const method of ['GET', 'HEAD']) {
      const response = await servePublicAsset({ distDir, request: new Request(url, { method }) });
      expect(response?.headers.get('content-type')).toBe('image/webp');
      expect(response?.headers.get('content-length')).toBe('8');
      expect(await response?.text()).toBe(method === 'GET' ? 'painting' : '');
    }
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

  it('streams a large versioned texture as an image and reports its size on HEAD', async () => {
    const distDir = createTempDist();
    tempDirs.push(distDir);
    const textureDir = join(distDir, 'assets', 'textures', 'high', 'terrain');
    mkdirSync(textureDir, { recursive: true });
    const fileSize = 2 * 1024 * 1024;
    writeFileSync(join(textureDir, 'grass-albedo.avif'), Buffer.alloc(fileSize, 42));
    const url = 'https://play.example.com/assets/textures/high/terrain/grass-albedo.avif?v=version';

    const response = await servePublicAsset({ distDir, request: new Request(url) });
    expect(response?.status).toBe(200);
    expect(response?.headers.get('content-type')).toBe('image/avif');
    expect(response?.headers.get('content-length')).toBe(String(fileSize));
    const reader = response?.body?.getReader();
    const firstChunk = await reader?.read();
    expect(firstChunk?.value?.[0]).toBe(42);
    expect(firstChunk?.value?.byteLength).toBeLessThan(fileSize);
    await reader?.cancel();

    const head = await servePublicAsset({ distDir, request: new Request(url, { method: 'HEAD' }) });
    expect(head?.status).toBe(200);
    expect(head?.headers.get('content-type')).toBe('image/avif');
    expect(head?.headers.get('content-length')).toBe(String(fileSize));
    expect(head?.body).toBeNull();
  });

  it('renders a runtime config script for the deployed origin', () => {
    expect(
      buildRuntimeConfigScript({
        API_URL: 'https://api.example.com',
        WS_URL: 'wss://api.example.com',
      }),
    ).toContain('window.APP_CONFIG');
  });

  it('omits the body on HEAD for the runtime and shell routes', async () => {
    const distDir = createTempDist();
    tempDirs.push(distDir);
    for (const path of ['/config.js', '/', '/skirmish']) {
      const url = 'https://play.example.com' + path;
      const get = await servePublicAsset({ distDir, request: new Request(url) });
      const head = await servePublicAsset({ distDir, request: new Request(url, { method: 'HEAD' }) });
      expect(head?.body).toBeNull();
      expect(head?.headers.get('content-length')).toBe(String((await get!.arrayBuffer()).byteLength));
    }
  });

  it('negotiates cached build variants, including HEAD and quality preferences', async () => {
    const distDir = createTempDist();
    tempDirs.push(distDir);
    const source = 'const value = 10;'.repeat(128);
    const variants = { br: brotliCompressSync(source), gzip: gzipSync(source), identity: Buffer.from(source) };
    const name = 'battleWorker-aB0_-123.js';
    const path = join(distDir, 'assets', name);
    writeFileSync(path, source);
    writeFileSync(path + '.br', variants.br);
    writeFileSync(path + '.gz', variants.gzip);
    const url = 'https://play.example.com/assets/' + name;
    for (const [accept, encoding] of [
      ['gzip, br', 'br'], ['gzip', 'gzip'], ['BR;q=0.4, gzip', 'gzip'],
      ['br;q=0, *', 'gzip'], ['*', 'br'], ['br;q=0, gzip;q=0', 'identity'],
      ['identity, br;q=0.5', 'identity'], ['', 'identity'],
    ] as const) {
      const headers = { 'Accept-Encoding': accept };
      for (const method of ['GET', 'HEAD']) {
        const request = new Request(url, { method, headers });
        const response = await servePublicAsset({ distDir, request });
        expect(response?.status).toBe(200);
        expect(response?.headers.get('vary')).toBe('Accept-Encoding');
        expect(response?.headers.get('cache-control')).toBe('public, max-age=31536000, immutable');
        expect(response?.headers.get('content-type')).toContain('javascript');
        expect(response?.headers.get('content-encoding')).toBe(encoding === 'identity' ? null : encoding);
        expect(response?.headers.get('content-length')).toBe(String(variants[encoding].length));
        if (method === 'HEAD') expect(response?.body).toBeNull();
        else expect(Buffer.from(await response!.arrayBuffer())).toEqual(variants[encoding]);
      }
    }
  });

  it('falls back past stale or missing encodings without caching unversioned files forever', async () => {
    const distDir = createTempDist();
    tempDirs.push(distDir);
    const path = join(distDir, 'assets', 'app.css');
    const source = 'body { color: white }'.repeat(100);
    writeFileSync(path, source);
    writeFileSync(path + '.br', 'outdated');
    utimesSync(path + '.br', 0, 0);
    const load = (url: string, accept: string) => servePublicAsset({
      distDir,
      request: new Request('https://play.example.com' + url, { headers: { 'Accept-Encoding': accept } }),
    });
    const plain = await load('/assets/app.css', 'br, gzip');
    expect(plain?.headers.get('content-encoding')).toBeNull();
    expect(plain?.headers.get('cache-control')).toBeNull();
    expect(plain?.headers.get('vary')).toBe('Accept-Encoding');
    expect(await plain?.text()).toBe(source);
    writeFileSync(path + '.gz', gzipSync(source));
    const gzip = await load('/assets/app.css', 'br, gzip');
    expect(gzip?.headers.get('content-type')).toContain('text/css');
    expect(gzip?.headers.get('content-encoding')).toBe('gzip');
    expect((await load('/assets/app.css', 'br, identity;q=0'))?.status).toBe(406);
    expect((await load('/assets/app.js', '*;q=0'))?.status).toBe(406);
    expect((await load('/assets/app.js', 'gzip'))?.headers.get('cache-control')).toBeNull();
    expect((await load('/config.js', 'br'))?.headers.get('cache-control')).toBe('no-store');
  });
});

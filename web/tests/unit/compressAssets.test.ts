import { expect, it } from 'vitest';
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { brotliDecompressSync, gunzipSync } from 'node:zlib';
import compressAssets from '../../scripts/compressAssets.mjs';

it('precompresses only emitted JS and CSS and replaces stale files on incremental builds', async () => {
  const dir = mkdtempSync(join(tmpdir(), 'siege-build-'));
  try {
    const plugin = compressAssets();
    expect(plugin.apply).toBe('build');
    const files = ['app.js', 'worker.js', 'style.css', 'index.html', 'app.js.map'];
    const bundle = Object.fromEntries(files.map(fileName => [fileName, { fileName }]));
    for (const file of [...files, 'config.js']) writeFileSync(join(dir, file), file.repeat(500));
    await plugin.writeBundle({ dir }, bundle);
    for (const file of ['app.js', 'worker.js', 'style.css']) {
      const path = join(dir, file);
      expect(brotliDecompressSync(readFileSync(path + '.br'))).toEqual(readFileSync(path));
      expect(gunzipSync(readFileSync(path + '.gz'))).toEqual(readFileSync(path));
    }
    writeFileSync(join(dir, 'app.js'), 'x');
    await plugin.writeBundle({ dir }, bundle);
    for (const file of ['app.js', 'config.js', 'index.html', 'app.js.map']) {
      expect(existsSync(join(dir, file + '.br'))).toBe(false);
      expect(existsSync(join(dir, file + '.gz'))).toBe(false);
    }
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
});

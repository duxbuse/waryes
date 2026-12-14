import { readFile, rm, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { promisify } from 'node:util';
import { brotliCompress, constants, gzip } from 'node:zlib';

const encodeBrotli = promisify(brotliCompress);
const encodeGzip = promisify(gzip);

async function compressFile(path) {
  const bytes = await readFile(path);
  async function save(suffix, encoded) {
    if (encoded.length < bytes.length) await writeFile(path + suffix, encoded);
    else await rm(path + suffix, { force: true });
  }
  await Promise.all([
    encodeBrotli(bytes, { params: { [constants.BROTLI_PARAM_QUALITY]: 11 } }).then(data => save('.br', data)),
    encodeGzip(bytes, { level: 9 }).then(data => save('.gz', data)),
  ]);
}

/** Compress the final output, including workers, without touching files copied from public/. */
export default function compressAssets() {
  return {
    name: 'compress-assets',
    apply: 'build',
    async writeBundle({ dir }, bundle) {
      await Promise.all(Object.values(bundle)
        .filter(({ fileName }) => /\.(js|css)$/.test(fileName))
        .map(({ fileName }) => compressFile(join(dir, fileName))));
    },
  };
}

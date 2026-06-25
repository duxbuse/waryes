import { readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

const TEST_DIR = dirname(fileURLToPath(import.meta.url));

const AMBIENT_RNG_SOURCE_FILES = [] as const;

function hasMathRandom(sourceFile: string): boolean {
  const source = readFileSync(resolve(TEST_DIR, sourceFile), 'utf8');
  return /\bMath\.random\b/.test(source);
}

describe('ambient RNG surface characterization', () => {
  it('documents the remaining ambient RNG call sites that still need injection work', () => {
    const activeSurface = AMBIENT_RNG_SOURCE_FILES.filter(hasMathRandom);

    expect(activeSurface).toEqual([]);
  });
});

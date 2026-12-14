import { readdirSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { expect, it } from 'vitest';

it('builds all menu screens and shared controls without raw markup assignment', () => {
  for (const folder of ['screens', 'ui']) {
    const dir = fileURLToPath(new URL('../../src/' + folder + '/', import.meta.url));
    for (const name of readdirSync(dir).filter(file => file.endsWith('.ts'))) {
      const source = readFileSync(dir + name, 'utf8');
      expect(source, name).not.toMatch(/\b(?:innerHTML|outerHTML|insertAdjacentHTML)\b/);
      if (name === 'SkirmishSetupScreen.ts') expect(source).not.toMatch(/\bgameRNG\b/);
    }
  }
});

import { expect, it } from 'vitest';
import { compactThreeShader } from '../../scripts/compactThreeShader.mjs';

it('keeps shader include hooks, line boundaries and token separators when stripping comments', () => {
  const source = `export default /* glsl */\`
    // Example shader
    #include <common>

    float/**/weight = 1.; // value
    #ifdef USE_MAP
    /* More
       comments */
    #endif
  \`;`;
  expect(compactThreeShader(source)).toBe(
    'export default /* glsl */`\n#include <common>\nfloat weight = 1.;\n#ifdef USE_MAP\n#endif\n`;');
  expect(compactThreeShader('export default shader;')).toBe('export default shader;');
});

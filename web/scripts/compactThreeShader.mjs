// Three's source modules include uncompressed GLSL. Keep newlines around
// preprocessor directives and the #include hooks used by material extensions.
export function compactThreeShader(code) {
  return code.replace(/(\/\* glsl \*\/\s*`)([^`]*)`/g, (original, prefix, shader) => {
    if (shader.includes('${')) return original;
    const body = shader.replace(/\/\*[\s\S]*?\*\/|\/\/[^\n]*/g, ' ')
      .split('\n').map(line => line.trim()).filter(Boolean).join('\n');
    return prefix + '\n' + body + '\n`';
  });
}

export default function compactShaders() {
  return {
    name: 'compact-three-shaders',
    apply: 'build',
    transform(code, id) {
      if (id.includes('/three/src/') && id.endsWith('.glsl.js')) {
        return { code: compactThreeShader(code), map: null };
      }
    },
  };
}

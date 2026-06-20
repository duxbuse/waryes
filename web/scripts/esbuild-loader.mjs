export async function resolve(specifier, context, nextResolve) {
  if (
    specifier === 'esbuild'
    || specifier.includes('/esbuild/')
    || specifier.includes('\\esbuild\\')
    || specifier.includes('esbuild/lib/main.js')
  ) {
    return {
      url: new URL('./esbuild-shim.mjs', import.meta.url).href,
      shortCircuit: true,
    };
  }

  return nextResolve(specifier, context);
}

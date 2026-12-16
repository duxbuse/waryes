import { defineConfig, type Plugin } from 'vite';
import { dirname, resolve } from 'path';
import { graphicsLaunch } from './scripts/graphicsLaunch.mjs';
import { generateTextureManifest } from './scripts/generate-texture-manifest.mjs';
import compactShaders from './scripts/compactThreeShader.mjs';
import compressAssets from './scripts/compressAssets.mjs';

// Build module workers in the app's Rollup graph. Vite's default separate worker
// builds each include another copy of the simulation, game data and Three math.
const moduleWorkers: Plugin = {
  name: 'shared-module-workers',
  apply: 'build',
  enforce: 'pre',
  resolveId(source, importer) {
    if (importer && source.endsWith('?worker&url')) {
      return resolve(dirname(importer), source.replace('?worker&url', '?moduleEntry'));
    }
  },
  load(id) {
    const query = '?moduleEntry';
    if (!id.endsWith(query)) return;
    const ref = this.emitFile({ type: 'chunk', id: id.slice(0, -query.length) });
    return `export default import.meta.ROLLUP_FILE_URL_${ref};`;
  },
};

function preferDedicatedGraphics() {
  Object.assign(process.env, graphicsLaunch());
}

export default defineConfig({
  plugins: [
    { name: 'graphics', configureServer: preferDedicatedGraphics, configurePreviewServer: preferDedicatedGraphics },
    { name: 'texture-manifest', buildStart: generateTextureManifest },
    moduleWorkers,
    compactShaders(),
    compressAssets(),
  ],
  resolve: {
    alias: [
      { find: /^three$/, replacement: resolve(__dirname, 'node_modules/three/src/Three.js') },
      { find: '@', replacement: resolve(__dirname, 'src') },
      { find: '@core', replacement: resolve(__dirname, 'src/core') },
      { find: '@game', replacement: resolve(__dirname, 'src/game') },
      { find: '@ui', replacement: resolve(__dirname, 'src/ui') },
      { find: '@data', replacement: resolve(__dirname, 'src/data') },
      { find: '@utils', replacement: resolve(__dirname, 'src/utils') },
      { find: '@shared', replacement: resolve(__dirname, '../shared/src') },
    ],
    dedupe: ['three'],
  },
  json: { stringify: true, namedExports: false },
  server: {
    port: 5173,
    open: true,
  },
  build: {
    target: 'ES2022',
    rollupOptions: {
      output: {
        onlyExplicitManualChunks: true,
        manualChunks(id) {
          if (id.endsWith('/BufferGeometryUtils.js')) return 'three';
          if (id.endsWith('.glsl.js')) return 'shaders';
          // Keep shared math independent of WebGL in the simulation and map workers.
          if (id.includes('/three/src/') && !/\/(Three|constants|MathUtils|Quaternion|Vector3)\.js$/.test(id)) return 'three';
          if (id.includes('/src/game/map/') && !/(Worker|MapRenderer|generateMapAsync|traceUrbanRiver)\.ts/.test(id)) return 'terrain';
        },
      },
    },
    sourcemap: process.env.NODE_ENV === 'production' ? false : true,
  },
});

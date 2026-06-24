import { resolve } from 'node:path';
import { startVitest } from 'vitest/node';

const root = process.cwd();

await startVitest(
  'test',
  [],
  {
    config: false,
    run: true,
    root,
    globals: true,
    environment: 'jsdom',
    include: ['tests/**/*.test.ts'],
    exclude: ['tests/jsonSchema.test.ts', 'node_modules/**'],
    pool: 'threads',
    poolOptions: {
      threads: {
        singleThread: true,
      },
    },
    fileParallelism: false,
    reporters: ['verbose'],
    setupFiles: ['tests/setup/canvas.ts'],
    testTimeout: 10000,
    coverage: {
      provider: 'v8',
      reporter: ['text', 'html'],
      include: ['src/**/*.ts'],
      exclude: ['src/main.ts'],
    },
  },
  {
    root,
    resolve: {
      preserveSymlinks: true,
      alias: {
        '@': resolve(root, './src'),
        '@core': resolve(root, './src/core'),
        '@game': resolve(root, './src/game'),
        '@ui': resolve(root, './src/ui'),
        '@data': resolve(root, './src/data'),
        '@utils': resolve(root, './src/utils'),
        '@shared': resolve(root, '../shared/src'),
      },
      dedupe: ['three'],
    },
  },
);

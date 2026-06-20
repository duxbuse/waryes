import ts from 'typescript';

function toTranspileOptions(options = {}) {
  const loader = options.loader || 'ts';
  const jsx = loader === 'jsx' || loader === 'tsx' ? ts.JsxEmit.Preserve : ts.JsxEmit.Preserve;

  return {
    compilerOptions: {
      target: ts.ScriptTarget.ES2022,
      module: ts.ModuleKind.ESNext,
      sourceMap: Boolean(options.sourcemap),
      inlineSourceMap: false,
      inlineSources: Boolean(options.sourcemap),
      jsx,
      esModuleInterop: true,
      allowSyntheticDefaultImports: true,
      verbatimModuleSyntax: false,
      importsNotUsedAsValues: ts.ImportsNotUsedAsValues.Preserve,
    },
    fileName: options.sourcefile || 'module.ts',
  };
}

function transpile(code, options) {
  const result = ts.transpileModule(code, toTranspileOptions(options));
  return {
    code: result.outputText,
    map: result.sourceMapText || '',
    warnings: [],
    errors: [],
  };
}

export const version = '0.0.0-shim';

export async function transform(code, options) {
  return transpile(code, options);
}

export function transformSync(code, options) {
  return transpile(code, options);
}

export async function build() {
  throw new Error('esbuild build is not supported by the local shim');
}

export function buildSync() {
  throw new Error('esbuild buildSync is not supported by the local shim');
}

export async function context() {
  throw new Error('esbuild context is not supported by the local shim');
}

export async function initialize() {}

export async function stop() {}

export async function formatMessages() {
  return [];
}

export function formatMessagesSync() {
  return [];
}

const esbuild = {
  version,
  transform,
  transformSync,
  build,
  buildSync,
  context,
  initialize,
  stop,
  formatMessages,
  formatMessagesSync,
};

export default esbuild;

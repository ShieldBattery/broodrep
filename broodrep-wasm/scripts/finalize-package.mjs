import { readFileSync, rmSync, writeFileSync } from 'node:fs'
import path from 'node:path'

const output = process.argv[2]
if (output !== 'pkg' && output !== 'pkg-node') {
  throw new Error('Expected a wasm-pack output directory: pkg or pkg-node')
}

const outputDir = path.resolve(import.meta.dirname, '..', output)
// The parent package defines our exports. wasm-pack's generated ignore file would also cause npm
// to exclude these artifacts from the published tarball; our parent .gitignore still covers them.
for (const file of ['package.json', '.gitignore']) {
  rmSync(path.join(outputDir, file), { force: true })
}

// wasm-bindgen emits Symbol.dispose methods. Include their types even when consumers target an
// earlier ECMAScript version, without requiring them to change their tsconfig's lib setting.
const declarationsPath = path.join(outputDir, 'broodrep_wasm.d.ts')
const declarations = readFileSync(declarationsPath, 'utf8')
const disposableTypes = '/// <reference lib="esnext.disposable" />\n'
if (!declarations.startsWith(disposableTypes)) {
  writeFileSync(declarationsPath, disposableTypes + declarations)
}

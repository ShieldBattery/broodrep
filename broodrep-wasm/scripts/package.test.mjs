import assert from 'node:assert/strict'
import { execSync } from 'node:child_process'
import { readFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import path from 'node:path'
import { test } from 'node:test'
import * as esm from '@shieldbattery/broodrep'

const require = createRequire(import.meta.url)
const commonjs = require('@shieldbattery/broodrep')
const fixture = readFileSync(new URL('../../broodrep/testdata/sb_data.rep', import.meta.url))

test('npm includes both WASM runtimes and their declarations in the published package', () => {
  const [packed] = JSON.parse(execSync('npm pack --dry-run --ignore-scripts --json', {
    cwd: path.resolve(import.meta.dirname, '..'),
    encoding: 'utf8',
  }))
  const files = new Set(packed.files.map(file => file.path))
  for (const output of ['pkg', 'pkg-node']) {
    for (const file of ['broodrep_wasm.js', 'broodrep_wasm.d.ts', 'broodrep_wasm_bg.wasm']) {
      assert.ok(files.has(`${output}/${file}`), `Published package is missing ${output}/${file}`)
    }
  }
})

// Exercise package exports, not direct paths into pkg-node: both consumer entry points must work
// without an explicit initialization call after wasm-pack generates the published artifacts.
for (const [name, api] of [['ES modules', esm], ['CommonJS', commonjs]]) {
  test(`${name} can parse a replay through the package entry point`, () => {
    const metadata = api.parseReplayMetadata(fixture)
    const replay = api.parseReplay(fixture)
    try {
      assert.deepEqual(replay.header, metadata.header)
      assert.deepEqual(replay.slots(), metadata.slots)
      assert.equal(replay.format, metadata.format)
      const sb = replay.getShieldBatterySection()
      assert.equal(sb.gameId, '019878ca-6a88-7ebb-9b93-20d6e6bd892a')
      assert.equal(sb.disabledLogicFixes, undefined)
    } finally {
      replay.free()
    }
  })
}

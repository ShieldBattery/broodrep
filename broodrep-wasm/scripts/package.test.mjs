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
const chineseFixture = readFileSync(
  new URL('../../broodrep/testdata/chinese_player_names.rep', import.meta.url),
)
const randomPicksFixture = readFileSync(
  new URL('../../broodrep/testdata/sb_random_picks.rep', import.meta.url),
)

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
  test(`${name} exposes extended Chinese player names in both metadata APIs`, () => {
    const expected = ['123', '66', '电死你', '龙池', '白匪斩', '星际争霸']
    const metadata = api.parseReplayMetadata(chineseFixture)
    assert.deepEqual(metadata.slots.slice(0, 6).map(player => player.name), expected)
    const replay = api.parseReplay(chineseFixture)
    try {
      assert.deepEqual(replay.players().map(player => player.name), expected)
      assert.deepEqual(replay.slots(), metadata.slots)
      assert.equal(replay.hostPlayer().name, '白匪斩')
      assert.equal(replay.header.title, '[KK]白匪斩')
      const messages = replay.queryCommands({ includeKinds: ['chat'] })
      assert.ok(messages.some(command => command.command.message === '去骚扰z'))
    } finally {
      replay.free()
    }
  })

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
      assert.equal(sb.randomPicks, undefined)
    } finally {
      replay.free()
    }
  })

  test(`${name} indexes ShieldBattery player data by slotId`, () => {
    const replay = api.parseReplay(randomPicksFixture)
    try {
      const sb = replay.getShieldBatterySection()
      const lookups = replay.players().map(player => [
        player.name,
        sb.userIds[player.slotId],
        sb.randomPicks?.[player.slotId],
      ])
      assert.deepEqual(lookups, [
        ['Delta Squadron', 0, true],
        ['claude-1', 25, true],
      ])
    } finally {
      replay.free()
    }
  })
}

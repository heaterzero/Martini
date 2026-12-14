import assert from 'node:assert/strict'
import test from 'node:test'
import { recoveryPreset } from '../src/recoveryPreset.ts'

test('crash isolation uses real launch options and preserves unrelated settings', () => {
  const preset = recoveryPreset()
  assert.equal(preset.disableNativeMods, true)
  assert.equal(preset.useMfgUnlocker, false)
  assert.equal(preset.gpuCrashDiagnostics, true)
  assert.equal(preset.textureStability, 'streaming')
  assert.equal(preset.prepareMode, 'full')
  for (const key of ['cardBudget', 'streamBudget', 'keptMipsMb', 'mipBias']) assert.equal(preset[key], null)
  for (const key of ['console', 'resolution', 'frameGeneration', 'rt', 'paths', 'dataDir', 'bindings', 'frameTiming', 'gpuTiming']) assert.equal(Object.hasOwn(preset, key), false)
})
test('each crash isolation request creates its own independent preset', () => {
  const preset = recoveryPreset()
  preset.textureStability = 'strict'
  assert.equal(recoveryPreset().textureStability, 'streaming')
})

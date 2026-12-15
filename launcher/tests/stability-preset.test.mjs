import assert from 'node:assert/strict'
import test from 'node:test'
import { stabilityPreset } from '../src/stabilityPreset.ts'
import { graphicsTabFields, advancedEngineFields, upscalingTabFields, launchFields } from '../src/controls.ts'
const hw = (gib, cores) => ({ vramBytes: gib * 2 ** 30, logicalCores: cores })
test('hardware stability preset covers small and larger GPUs without forcing FG or quality', () => {
  const small = stabilityPreset(hw(8, 8))
  assert.equal(small.console, 'series-s')
  assert.equal(small.pipelineWorkers, '1')
  assert.equal(small.textureStability, 'streaming')
  assert.equal(small.historyGuard, 'on')
  assert.equal(small.pressureRecovery, 'on')
  assert.equal(small.cardBudget, null)
  assert.equal(small.prepareMode, 'full')
  assert.equal(stabilityPreset(hw(16, 16)).console, undefined)
  assert.equal(stabilityPreset(hw(8, 16)).pipelineWorkers, 'auto')
  for (const key of ['resolution','frameGeneration','disableNativeMods','useMfgUnlocker','rt','vsync','rrGuideAge','frameTiming','gpuTiming']) {
    assert.equal(Object.hasOwn(small, key), false, key)
  }
})
test('invalid or undetected hardware never produces a preset', () => {
  for (const bad of [undefined, hw(0, 8), hw(NaN, 8), hw(8, 0), hw(8, 2.5), hw(Infinity, 8), hw(8, NaN)]) assert.equal(stabilityPreset(bad), null)
})
test('new fields appear once in native settings and are independently resettable', () => {
  for (const [key, group] of [['historyGuard', upscalingTabFields], ['rrGuideAge', upscalingTabFields], ['pressureRecovery', advancedEngineFields], ['frameTiming', advancedEngineFields], ['gpuTiming', advancedEngineFields]]) {
    assert.equal(group.filter(k => k === key).length, 1)
    assert.equal(launchFields.filter(f => f.key === key).length, 1)
    assert.equal(graphicsTabFields.includes(key), false)
  }
})

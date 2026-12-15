import assert from 'node:assert/strict'
import test from 'node:test'
import { runInNewContext } from 'node:vm'
import ts from 'typescript'
import { launcherScript, statements } from './launcher-source.mjs'
import { updateFrameMetrics } from '../src/frameMetrics.ts'
import { newAdvisor, observeMemory, observeFrame, advice, adviceText } from '../src/performanceAdvisor.ts'

const ingest = statements.find(node => ts.isFunctionDeclaration(node) && node.name?.text === 'ingestLogMetrics')
assert.ok(ingest)
const script = launcherScript(ingest.getText())

test('unrelated and malformed log messages never advance live advisory counters', () => {
  let now = 0
  const advisor = newAdvisor()
  const s = {
    advisor, advice, adviceText, observeMemory, observeFrame, updateFrameMetrics,
    Date: { now: () => ++now * 1000 },
    process: { active: true, kind: 'play' },
    telemetry: { startedAt: 0, fps: null, frameMs: null },
    config: { launch: { performanceMode: 'performance' } },
    el: () => undefined,
  }
  runInNewContext(script, s)
  const line = text => s.ingestLogMetrics({ text, source: 'stderr' })
  line('card memory summary card_mb=7900 budget_mb=8000 level=2')
  line('card memory: unrelated diagnostic')
  line('card memory summary card_mb=bad budget_mb=8000')
  assert.equal(advisor.pressureWindows, 1)
  line('card memory summary card_mb=7900 budget_mb=8000 level=2')
  line('card memory summary card_mb=7900 budget_mb=8000 level=2')
  assert.equal(advisor.pressureWindows, 3)
  const report = 'times between presents over 30 frames: 99th 90; total interval 1000000 us'
  line(report)
  line('times between presents over 30 frames: malformed')
  line('times between presents over 0 frames: total interval 0 us')
  assert.equal(advisor.lowWindows, 1)
  assert.equal(advisor.pacingWindows, 1)
  line(report)
  line(report)
  assert.equal(advisor.lowWindows, 3)
  assert.equal(advisor.pacingWindows, 3)
})

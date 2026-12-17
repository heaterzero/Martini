// Isolated storage benchmark; excludes DOM rendering, IPC and disk.
// Run with Node 24+: node launcher/tests/log-buffer.bench.mjs
import assert from 'node:assert/strict'
import { performance } from 'node:perf_hooks'
import { LogBuffer, MAX_LOG_LINES } from '../src/pages/log-buffer.ts'

// Storage algorithm before the ring change, with identical count/index work.
class ShiftingBuffer {
  lines = []
  counts = { all: 0, game: 0, shaders: 0, launcher: 0, problems: 0 }
  nextIndex = 0
  count(line, delta) {
    this.counts.all += delta
    this.counts[line.category] += delta
    if (line.level === 'warn' || line.level === 'error') this.counts.problems += delta
  }
  append(batch, timestamp) {
    const excess = Math.max(0, this.lines.length + batch.length - MAX_LOG_LINES)
    for (const line of this.lines.splice(0, excess)) this.count(line, -1)
    const skip = Math.max(0, batch.length - MAX_LOG_LINES)
    this.nextIndex += skip
    for (let i = skip; i < batch.length; i++) {
      const line = batch[i]
      this.lines.push({ ...line, timestamp, index: this.nextIndex++ })
      this.count(line, 1)
    }
  }
}

const records = Array.from({ length: 120001 }, (_, index) => ({
  source: 'stderr', category: index % 3 ? 'game' : 'shaders',
  level: index % 7 ? 'info' : 'warn', text: 'diagnostic ' + index,
}))
for (const batchSize of [1, 256]) {
  const batches = []
  for (let i = 0; i < records.length; i += batchSize) batches.push(records.slice(i, i + batchSize))
  function run(Buffer) {
    const buffer = new Buffer()
    const start = performance.now()
    for (const batch of batches) buffer.append(batch, '00:00')
    const ms = performance.now() - start
    return { ms, buffer }
  }
  const times = [[], []]
  const types = [ShiftingBuffer, LogBuffer]
  for (let i = -2; i < 7; i++) {
    const results = []
    for (const variant of i % 2 === 0 ? [0, 1] : [1, 0]) {
      results[variant] = run(types[variant])
      if (i >= 0) times[variant].push(results[variant].ms)
    }
    assert.deepEqual(results[0].buffer.lines, results[1].buffer.lines)
    assert.deepEqual(results[0].buffer.counts, results[1].buffer.counts)
    assert.equal(results[0].buffer.nextIndex, results[1].buffer.nextIndex)
  }
  const medians = times.map(values => values.sort((a, b) => a - b)[3].toFixed(2))
  console.log(`batch=${batchSize}: shifting=${medians[0]} ms, ring=${medians[1]} ms (7-run medians)`)
}

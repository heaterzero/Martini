import type { LiveTelemetry } from './types'

// The interval distribution spans the full reporting window. The FPS line
// immediately after it covers only the most recent one-second sample.
export function updateFrameMetrics(stats: LiveTelemetry, text: string): boolean {
  if (/\bcard memory summary\b/.test(text)) {
    const read = (key: string) => {
      const value = text.match(new RegExp(`\\b${key}=(-?\\d+)(?=\\s|$|,)`))
      const n = value ? Number(value[1]) : NaN
      return Number.isSafeInteger(n) ? n : undefined
    }
    const used = read('card_mb'), budget = read('budget_mb'), pressure = read('level')
    if (used == null || used < 0 || budget == null || budget <= 0) return false
    stats.cardMb = used
    stats.cardBudgetMb = budget
    stats.texturePressure = pressure != null && pressure >= 0 && pressure <= 4 ? pressure : undefined
    stats.minHeadroomMb = read('min_headroom_mb')
    return true
  }
  const report = text.match(/\btimes between presents over (\d+) frames:.*\btotal interval (\d+) us\b/)
  if (report) {
    const frames = Number(report[1])
    const us = Number(report[2])
    if (!Number.isSafeInteger(frames) || !Number.isSafeInteger(us) || frames <= 0 || us <= 0) return false
    stats.fps = frames * 1e6 / us
    stats.frameMs = us / (frames * 1000)
    const tail = text.match(/\b99th(?: percentile)? (\d+(?:\.\d+)?)/)
    const p99 = tail ? Number(tail[1]) : NaN
    stats.p99Ms = Number.isFinite(p99) && p99 >= 0 ? p99 : undefined
    stats.hasIntervalTotal = true
    return true
  }

  // Older runtimes only have the paired FPS and frame-time line. Avoid
  // mixing that sample with a full window or with unrelated FPS mentions.
  if (stats.hasIntervalTotal) return false
  const sample = text.match(/\b(\d+(?:\.\d+)?)\s*fps,?\s+(\d+(?:\.\d+)?)\s*ms\/frame\b/i)
  if (!sample) return false
  const fps = Number(sample[1])
  const ms = Number(sample[2])
  if (!Number.isFinite(fps) || !Number.isFinite(ms)) return false
  stats.fps = fps
  stats.frameMs = ms
  return true
}

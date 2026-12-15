import type { LiveTelemetry } from './types'

// Reports arrive at different cadences. Never infer CPU/GPU limits from FPS
// alone or reuse old readings after a pause. Only consecutive observed windows.
export type Advice = 'collecting' | 'memory' | 'below-target' | 'pacing' | 'no-signal'
export interface AdvisorState {
  memoryAt?: number
  frameAt?: number
  pressureWindows: number
  lowWindows: number
  pacingWindows: number
  target?: number
}
export const newAdvisor = (): AdvisorState => ({ pressureWindows: 0, lowWindows: 0, pacingWindows: 0 })
const MEMORY_TTL = 120_000
const FRAME_TTL = 30_000
const next = (previous: number, condition: boolean, fresh: boolean) => condition ? (fresh ? Math.min(3, previous + 1) : 1) : 0
const recent = (at: number | undefined, now: number, ttl: number) => at != null && now >= at && now - at <= ttl

export function observeMemory(s: AdvisorState, m: LiveTelemetry, now: number): void {
  if (m.cardMb == null || m.cardBudgetMb == null || !Number.isFinite(m.cardMb) || !Number.isFinite(m.cardBudgetMb) || m.cardMb < 0 || m.cardBudgetMb <= 0) return
  if (s.memoryAt != null && now <= s.memoryAt) return
  const pressure = m.cardMb / m.cardBudgetMb >= 0.95 || (m.texturePressure ?? 0) >= 2
  s.pressureWindows = next(s.pressureWindows, pressure, recent(s.memoryAt, now, MEMORY_TTL))
  s.memoryAt = now
}
export function observeFrame(s: AdvisorState, m: LiveTelemetry, target: number | undefined, now: number): void {
  if (!m.hasIntervalTotal || m.fps == null || m.frameMs == null || !Number.isFinite(m.fps) || !Number.isFinite(m.frameMs) || m.fps <= 0 || m.frameMs <= 0) return
  if (s.frameAt != null && now <= s.frameAt) return
  const validTarget = target != null && Number.isFinite(target) && target >= 20 && target <= 240 ? target : undefined
  const fresh = recent(s.frameAt, now, FRAME_TTL) && s.target === validTarget
  s.lowWindows = next(s.lowWindows, validTarget != null && m.fps < validTarget * 0.9, fresh)
  s.pacingWindows = next(s.pacingWindows, m.p99Ms != null && m.p99Ms >= Math.max(m.frameMs * 2, 40), fresh)
  s.frameAt = now
  s.target = validTarget
}
export function advice(s: AdvisorState, now: number): Advice {
  if (recent(s.memoryAt, now, MEMORY_TTL) && s.pressureWindows >= 3) return 'memory'
  if (!recent(s.frameAt, now, FRAME_TTL)) return 'collecting'
  if (s.pacingWindows >= 3) return 'pacing'
  if (s.lowWindows >= 3) return 'below-target'
  return 'no-signal'
}
export const adviceText: Record<Advice, string> = {
  collecting: 'Collecting fresh gameplay telemetry. No settings are changed automatically.',
  memory: 'Sustained VRAM pressure. Compare automatic budgets and Streaming, or one lower texture-detail level. Confirm quality before keeping changes.',
  'below-target': 'Native FPS remains below the selected target. Compare a lower render resolution at fixed settings; capture CPU and GPU timings to identify the limit.',
  pacing: 'Repeated long-tail frame times. Compare warmed routes and inspect shader, copy and synchronization waits. FPS alone cannot identify the cause.',
  'no-signal': 'No sustained pressure or pacing signal detected in recent samples. Continue testing; this is not a stability guarantee.',
}

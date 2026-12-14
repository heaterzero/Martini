import type { LaunchOptions } from './types'

// Deliberately exclude paths, saves, mods, and title-specific settings.ini.
// These slots compare the stability policies only, not complete game profiles.
const choices = {
  textureStability: ['off', 'streaming', 'strict', 'balanced', 'soft'],
  historyGuard: ['auto', 'on', 'off'],
  pressureRecovery: ['auto', 'on', 'off'],
  pipelineWorkers: ['auto', '1', '2', '3'],
  translatorWorkers: ['auto', '1', '2', '4', '6', '8', '10', '12', '16'],
  submissionStrategy: ['auto', 'unsplit', 'two', 'three'],
  prepareMode: ['full', 'balanced', 'fast'],
  rrGuideAge: ['auto', '1', '2', '4'],
  anisotropyFloor: ['auto', '4', '8', '16'],
} as const
const toggles = ['frameTiming', 'gpuTiming', 'adaptiveQuality', 'tlasCache'] as const
type Key = keyof typeof choices | typeof toggles[number]
export type StabilityProfile = Pick<LaunchOptions, Key>
export function validateProfile(value: unknown): StabilityProfile | null {
  if (!value || typeof value !== 'object') return null
  const source = value as Record<string, unknown>
  const selected: Record<string, unknown> = {}
  for (const [key, allowed] of Object.entries(choices)) {
    if (typeof source[key] !== 'string' || !(allowed as readonly string[]).includes(source[key] as string)) return null
    selected[key] = source[key]
  }
  for (const key of toggles) {
    if (typeof source[key] !== 'boolean') return null
    selected[key] = source[key]
  }
  return selected as StabilityProfile
}
export function decodeProfile(raw: string | null): StabilityProfile | null {
  if (raw == null) return null
  try {
    const value = JSON.parse(raw)
    if (!value || typeof value !== 'object' || Array.isArray(value)) return null
    // Older local slots used the runtime's automatic scheduling.
    return validateProfile({ translatorWorkers: 'auto', submissionStrategy: 'auto', anisotropyFloor: 'auto', adaptiveQuality: false, tlasCache: false, ...value })
  } catch { return null }
}

/** An offline benchmark may choose a profile, but cannot silently write settings.
 * Only the thirteen allowlisted launch controls cross the import boundary. */
export function decodeBenchmarkProfile(raw: string): StabilityProfile | null {
  if (raw.length > 1024 * 1024) return null
  try {
    const result = JSON.parse(raw)
    if (result?.tuning?.version !== 1 || result.tuning.verdict !== result.recommendation?.verdict ||
        !['candidate-for-confirmation', 'retain-baseline'].includes(result.tuning.verdict)) return null
    const profile = validateProfile(result.tuning.profile)
    return profile && !profile.adaptiveQuality ? profile : null
  } catch { return null }
}

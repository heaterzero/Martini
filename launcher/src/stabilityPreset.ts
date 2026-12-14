import type { Hardware, LaunchOptions } from './types'

/** Conservative starting point, not a benchmark or automatic overclock. */
export function stabilityPreset(hardware: Hardware | undefined): Partial<LaunchOptions> | null {
  const bytes = hardware?.vramBytes
  const cores = hardware?.logicalCores
  if (typeof bytes !== 'number' || !Number.isFinite(bytes) || bytes <= 0 ||
      typeof cores !== 'number' || !Number.isSafeInteger(cores) || cores <= 0) return null
  return {
    ...(bytes < 11 * 2 ** 30 ? { console: 'series-s' } : {}),
    textureStability: 'streaming',
    historyGuard: 'on',
    pressureRecovery: 'on',
    adaptiveQuality: false,
    tlasCache: false,
    prepareMode: 'full',
    pipelineWorkers: cores <= 8 ? '1' : 'auto',
    translatorWorkers: 'auto',
    submissionStrategy: 'auto',
    streamBudget: null,
    cardBudget: null,
    keptMipsMb: null,
    mipBias: null,
    anisotropyFloor: 'auto',
  }
}

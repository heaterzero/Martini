import type { LaunchOptions } from './types'

/** Explicit crash isolation, not an automatic fix. Only launch options. */
export function recoveryPreset(): Partial<LaunchOptions> {
  return {
    disableNativeMods: true,
    useMfgUnlocker: false,
    gpuCrashDiagnostics: true,
    textureStability: 'streaming',
    historyGuard: 'on',
    pressureRecovery: 'on',
    adaptiveQuality: false,
    tlasCache: false,
    pipelineWorkers: 'auto',
    translatorWorkers: 'auto',
    submissionStrategy: 'auto',
    prepareMode: 'full',
    cardBudget: null,
    streamBudget: null,
    keptMipsMb: null,
    mipBias: null,
    anisotropyFloor: 'auto',
  }
}

import type { LaunchOptions } from './types'

export const AUTO_MANAGED_KEYS = new Set<keyof LaunchOptions>([
  'textureStability', 'historyGuard', 'pressureRecovery', 'pipelineWorkers', 'translatorWorkers',
  'submissionStrategy', 'prepareMode', 'streamBudget', 'cardBudget', 'keptMipsMb', 'adaptiveQuality', 'tlasCache',
])

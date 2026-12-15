/** Launcher-only preference, deliberately separate from game settings. */
export type MotionPreference = 'full' | 'reduced' | 'off'
const KEY = 'martini.motion.v1'
let preference: MotionPreference = 'full'
let initialized = false
let activeAnimation: Animation | undefined

export function normalizeMotion(value: unknown): MotionPreference {
  return value === 'reduced' || value === 'off' ? value : 'full'
}
export function effectiveMotion(value: MotionPreference, systemReduced: boolean, suspended: boolean): MotionPreference {
  return systemReduced || suspended ? 'off' : value
}
export function readMotion(): MotionPreference { return preference }
function syncMotion(): void {
  const mode = effectiveMotion(preference, window.matchMedia('(prefers-reduced-motion: reduce)').matches, document.hidden)
  document.documentElement.dataset.motion = mode
  if (mode !== 'full') activeAnimation?.cancel()
}
export function initMotion(): void {
  if (!initialized) {
    initialized = true
    try { preference = normalizeMotion(localStorage.getItem(KEY)) } catch { /* session only */ }
    document.addEventListener('visibilitychange', syncMotion)
    window.matchMedia('(prefers-reduced-motion: reduce)').addEventListener('change', syncMotion)
  }
  syncMotion()
}
export function setMotion(value: unknown): void {
  preference = normalizeMotion(value)
  try { localStorage.setItem(KEY, preference) } catch { /* session only */ }
  activeAnimation?.cancel()
  syncMotion()
}
export function animatePage(pane: HTMLElement): void {
  activeAnimation?.cancel()
  const mode = document.documentElement.dataset.motion
  if (mode === 'off' || document.hidden || window.matchMedia('(prefers-reduced-motion: reduce)').matches) return
  activeAnimation = pane.animate(
    mode === 'reduced' ? [{ opacity: .85 }, { opacity: 1 }] :
      [{ opacity: .75, transform: 'translateY(3px)' }, { opacity: 1, transform: 'translateY(0)' }],
    { duration: mode === 'reduced' ? 80 : 140, easing: 'ease-out' },
  )
}

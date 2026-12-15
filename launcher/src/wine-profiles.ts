import { setNotice } from './feedback'
import { t } from './i18n'
import { saveConfig } from './persistence'
import { el, isBusyProcess, tx } from './render'
import { recoveryPreset } from './recoveryPreset'
import { stabilityPreset } from './stabilityPreset'
import { decodeBenchmarkProfile, decodeProfile, validateProfile } from './stabilityProfiles'
import { state } from './state'
import type { LaunchOptions } from './types'
import { views } from './views'

function locked(): boolean {
  return isBusyProcess() || state.stopping || state.modsBusy || state.runtimeBusy || !!state.setupBusy || state.updateInstalling || !!state.boot?.platform?.importPath
}
const slotKey = (slot: string) => `vodka.stability.profile.v1.${slot}`

export function renderWineProfiles(): string {
  const disabled = locked() ? ' disabled' : ''
  const button = (action: string, label: string, unavailable = false) => `<button type="button" class="btn sm" data-action="${action}"${unavailable ? ' disabled' : disabled}>${tx(label)}</button>`
  const row = (label: string, description: string, controls: string) => `<div class="setting-row"><div class="setting-info"><span class="setting-label">${tx(label)}</span><p class="setting-desc">${tx(description)}</p></div><div class="setting-control-cell">${controls}</div></div>`
  return `<details class="card adv-disclosure"><summary>${tx('Developer diagnostics & profiles')}</summary><div class="flat-rows">
    ${row('Recommended stability settings', 'Switches to Manual and applies the conservative hardware-based preset. Use Automatic instead for everyday play.', button('apply-stability-preset', 'Apply recommended settings', !stabilityPreset(state.hardware)))}
    ${row('Stability comparison profiles', 'Save or restore thirteen stability policy controls in two local slots. Loading switches to Manual. Keep adaptive texture quality off during matched-quality benchmarks. Paths, mods and game settings stay unchanged.', ['A', 'B'].map(slot => `<div>${button(`stability-save-${slot}`, 'Save')} ${slot} · ${button(`stability-load-${slot}`, 'Load')} ${slot}</div>`).join(''))}
    ${row('Benchmark-selected stability profile', 'Import a verified benchmark-result.json into slot B, replacing that slot only. Load B explicitly to try the selected policies. No game settings or paths change on import.', `<input type="file" id="benchmark-profile-file" accept=".json,application/json" hidden data-benchmark-profile="1">${button('import-benchmark-profile', 'Import into B')}`)}
    ${row('Crash isolation', 'Switches to Manual for the next diagnostic run: disables native mods and MFG-Unlocker, enables GPU crash details and resets experimental memory and shader overrides. Keeps save paths and resolution. Turn Frame Generation off separately in Upscaling. Restore your preferred settings manually after testing.', button('apply-crash-isolation', 'Apply crash isolation'))}
  </div></details>`
}

async function applyOptions(options: Partial<LaunchOptions>, message: string): Promise<void> {
  if (locked()) return
  const previous = { ...state.config.launch }
  const next = { ...options, performanceMode: 'manual' as const }
  Object.assign(state.config.launch, next)
  try { await saveConfig(t(message)) }
  catch (error) {
    for (const key of Object.keys(next) as (keyof LaunchOptions)[]) {
      if (state.config.launch[key] === next[key]) Object.assign(state.config.launch, { [key]: previous[key] })
    }
    setNotice(error, true)
  }
  views.refreshSettingsViewPreservingFocus()
}

export async function runWineProfileAction(name: string): Promise<boolean> {
  if (!/^(apply-(crash-isolation|stability-preset)|stability-(save|load)-[AB]|import-benchmark-profile)$/.test(name)) return false
  if (locked()) return true
  try {
    if (name === 'import-benchmark-profile') el<HTMLInputElement>('benchmark-profile-file')?.click()
    else if (name.startsWith('stability-save-')) {
      if (state.config.launch.performanceMode !== 'manual') setNotice(t('Choose Manual before saving a comparison profile.'), true)
      else {
        const profile = validateProfile(state.config.launch)
        if (!profile) setNotice(t('Invalid stability profile'), true)
        else { localStorage.setItem(slotKey(name.slice(-1)), JSON.stringify(profile)); setNotice(t('Stability profile saved.')) }
      }
    } else if (name.startsWith('stability-load-')) {
      const profile = decodeProfile(localStorage.getItem(slotKey(name.slice(-1))))
      if (profile) await applyOptions(profile, 'Stability profile loaded.')
      else setNotice(t('No valid stability profile in this slot.'), true)
    } else if (name === 'apply-crash-isolation') await applyOptions(recoveryPreset(), 'Crash isolation applied. Turn Frame Generation off in Upscaling before testing.')
    else {
      const preset = stabilityPreset(state.hardware)
      if (preset) await applyOptions(preset, 'Recommended settings applied.')
    }
  } catch (error) { setNotice(error, true) }
  return true
}

export async function importWineBenchmark(input: HTMLInputElement): Promise<void> {
  const file = input.files?.[0]
  input.value = ''
  if (!file || locked()) return
  try {
    if (file.size > 1024 * 1024) throw new Error(t('Invalid stability profile'))
    const profile = decodeBenchmarkProfile(await file.text())
    if (locked()) return
    if (!profile) throw new Error(t('Invalid stability profile'))
    localStorage.setItem(slotKey('B'), JSON.stringify(profile))
    setNotice(t('Stability profile saved.'))
  } catch (error) { setNotice(error, true) }
}

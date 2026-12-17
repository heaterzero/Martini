import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { getPreset, resolveEffectiveTokens, buildThemeForPreset } from '../src/palette.ts'
const read = path => readFileSync(new URL(path, import.meta.url), 'utf8')

test('Martini default theme is consistent in launcher CSS, palette and overlay', () => {
  const palette = getPreset('ember')
  assert.equal(palette.name, 'Martini Olive')
  assert.equal(palette.tokens.accent, '#879650')
  assert.equal(palette.tokens['accent-fg'], '#101211')
  assert.deepEqual(buildThemeForPreset('ember'), { preset: 'ember', colors: {} })
  const css = read('../src/theme.css').split(':root[data-theme="obsidian"]')[0]
  for (const [key, value] of Object.entries(palette.tokens)) assert.ok(css.includes(`--${key}: ${value};`), key)
  const overlay = read('../../crates/larp-gpu/src/overlay.rs').split('const OBSIDIAN:')[0]
  assert.match(overlay, /accent: \[0x87, 0x96, 0x50\]/)
  assert.equal(resolveEffectiveTokens({ preset: 'ember', colors: { accent: '#123456' } }).accent, '#123456')
  assert.equal(getPreset('obsidian').tokens.accent, '#f5f5f5')
})

test('Martini launcher branding retains upstream attribution and compatibility IDs', () => {
  const main = read('../src/shell.ts') + read('../src/updates.ts')
  assert.match(main, /class="signature-title"[^>]*><svg class="wordmark-mark"/)
  assert.match(main, /<strong[^>]*>Martini<\/strong><bdi class="signature-version"/)
  assert.match(main, /class="signature-version"[^>]*>v\$\{esc\(state\.boot\?\.appVersion/)
  assert.equal((main.match(/class="wordmark-mark"/g) ?? []).length, 1)
  assert.match(read('../src/pages/settings/rows.ts'), /Wine is a fork of VODKA\./)
  assert.doesNotMatch(main, /data-link="(?:fluxer|kofi)"/)
  assert.match(read('../index.html'), /<title>Martini<\/title>/)
  const conf = JSON.parse(read('../src-tauri/tauri.conf.json'))
  assert.equal(conf.productName, 'Martini')
  assert.equal(conf.app.windows[0].title, 'Martini')
  assert.equal(conf.identifier, 'app.heaterzero.martini')
})


test('Martini navigation omits community and donation buttons but retains update control', () => {
  const main = read('../src/shell.ts') + read('../src/updates.ts')
  assert.doesNotMatch(main, /class="rail-link (fluxer|kofi)"/)
  assert.match(main, /id="rail-update-btn"/)
})


test('Martini keeps the fork update guard and compatibility names while removing stock links from rendered controls', () => {
  const ui = read('../src/shell.ts') + read('../src/updates.ts') + read('../src/pages/settings/rows.ts') + read('../src/pages/crash-card.ts')
  assert.doesNotMatch(ui, /data-link="(?:fluxer|kofi)"|data-action="report-issue"/)
  assert.match(read('../src-tauri/src/main.rs'), /Upstream updates are disabled in this development fork/)
  assert.match(read('../src-tauri/src/platform/windows/shortcut.rs'), /NAME: &str = "Martini\.lnk"/)
  assert.match(read('../src-tauri/src/platform/windows/desktop.rs'), /w!\("Martini Launcher"\)/)
})

test('Martini uses its own read-only release channel', () => {
  const main = read('../src-tauri/src/main.rs')
  const shell = read('../src/shell.ts')
  const release = read('../src-tauri/src/updater/wine_release.rs')
  assert.match(main, /app_version: updater::WINE_VERSION/)
  assert.match(main, /reply\(updater::check_wine_release\(\)\)/)
  assert.match(main, /"releases", "https:\/\/github\.com\/heaterzero\/Martini\/releases"/)
  assert.match(main, /ensure_fork_update_channel\(\)\?;\s*let state = state\.inner/)
  assert.match(release, /https:\/\/api\.github\.com\/repos\/heaterzero\/Martini\/releases/)
  assert.match(shell, /case 'review-update':\s*await invoke<void>\('open_link', \{ name: 'releases' \}\)/)
  assert.match(shell, /case 'previous-versions':\s*await invoke<void>\('open_link', \{ name: 'releases' \}\)/)
  assert.doesNotMatch(shell, /showUpdate\(\)|showPreviousVersions\(\)/)
  assert.match(read('../src/main.ts'), /checkForUpdates\(false\)/)
})

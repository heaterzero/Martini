import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { getPreset, resolveEffectiveTokens, buildThemeForPreset } from '../src/palette.ts'
const read = path => readFileSync(new URL(path, import.meta.url), 'utf8')

test('Wine default theme is consistent in launcher CSS, palette and overlay', () => {
  const palette = getPreset('ember')
  assert.equal(palette.name, 'Wine Red')
  assert.equal(palette.tokens.accent, '#b74a67')
  assert.equal(palette.tokens['accent-fg'], '#ffffff')
  assert.deepEqual(buildThemeForPreset('ember'), { preset: 'ember', colors: {} })
  const css = read('../src/theme.css').split(':root[data-theme="obsidian"]')[0]
  for (const [key, value] of Object.entries(palette.tokens)) assert.ok(css.includes(`--${key}: ${value};`), key)
  const overlay = read('../../crates/larp-gpu/src/overlay.rs').split('const OBSIDIAN:')[0]
  assert.match(overlay, /accent: \[0xb7, 0x4a, 0x67\]/)
  assert.equal(resolveEffectiveTokens({ preset: 'ember', colors: { accent: '#123456' } }).accent, '#123456')
  assert.equal(getPreset('obsidian').tokens.accent, '#f5f5f5')
})

test('Wine launcher branding retains upstream attribution and compatibility IDs', () => {
  const main = read('../src/main.ts')
  assert.match(main, /class="wordmark-name"[^>]*>Wine<\/span>/)
  assert.match(main, /class="wordmark-by"[^>]*VODKA.*by skuza/)
  assert.match(read('../index.html'), /<title>Wine<\/title>/)
  const conf = JSON.parse(read('../src-tauri/tauri.conf.json'))
  assert.equal(conf.productName, 'Wine')
  assert.equal(conf.app.windows[0].title, 'Wine')
  assert.equal(conf.identifier, 'app.skuza.vodka')
})

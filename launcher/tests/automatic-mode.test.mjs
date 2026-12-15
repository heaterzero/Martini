import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { runInNewContext } from 'node:vm'
import test from 'node:test'
import ts from 'typescript'
import { graphicsTabFields, advancedEngineFields, launchFields } from '../src/controls.ts'
const read = p => readFileSync(new URL(p, import.meta.url), 'utf8')
const source = ts.createSourceFile('settings.ts', read('../src/pages/settings.ts') + '\n' + read('../src/wine-policy.ts').replace('export const', 'const') + '\n' + read('../src/render.ts'), ts.ScriptTarget.Latest, true)
const parts = source.statements.filter(n => (ts.isFunctionDeclaration(n) && ['setLaunchOptionValue','launchChoiceLabel'].includes(n.name?.text)) || (ts.isVariableStatement(n) && n.declarationList.declarations[0].name.getText() === 'AUTO_MANAGED_KEYS'))
const code = ts.transpileModule('const state = globalThis;\n' + parts.map(n => n.getText()).join('\n'), {compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.None}}).outputText
function fixture() {
  const config = { launch:{performanceMode:'automatic',console:'series-s',textureStability:'off'} }
  const saves=[]
  const state={config,launchFields,t:x=>x,getLanguage:()=> 'en',formatChoiceLabel:String,refreshSettingsViewPreservingFocus(){},saveConfig:async()=>saves.push({...config.launch})}
  runInNewContext(code,state)
  return {...state,saves}
}
test('ordinary choices preserve automatic mode; managed overrides explicitly switch to Manual',()=>{
  const s=fixture()
  s.setLaunchOptionValue('console','series-x')
  assert.equal(s.config.launch.performanceMode,'automatic')
  s.setLaunchOptionValue('textureStability','strict')
  assert.equal(s.config.launch.performanceMode,'manual')
  assert.equal(s.saves.at(-1).textureStability,'strict')
  s.setLaunchOptionValue('performanceMode','adaptive')
  assert.equal(s.config.launch.textureStability,'strict')
  assert.equal(s.config.launch.performanceMode,'adaptive')
})
test('everyday Graphics has a single mode selection; manual texture controls are Advanced',()=>{
  assert.equal(graphicsTabFields.filter(k=>k==='performanceMode').length,1)
  assert.deepEqual(launchFields.find(f=>f.key==='performanceMode').choices.map(c=>c[0]),['automatic','quality','balanced','performance','manual'])
  for (const key of ['textureStability','adaptiveQuality']) {
    assert.equal(graphicsTabFields.includes(key),false)
    assert.equal(advancedEngineFields.includes(key),true)
  }
  assert.match(read('../src/pages/settings/rows.ts'), /DLSS and performance/)
  assert.match(read('../src-tauri/src/config.rs'), /performance_mode: "automatic"\.into\(\)/)
  assert.match(read('../src-tauri/src/process/plan.rs'), /config\.launch\.apply_performance_mode/)
})

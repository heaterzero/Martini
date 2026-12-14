import assert from 'node:assert/strict'
import test from 'node:test'
import { validateProfile, decodeProfile } from '../src/stabilityProfiles.ts'
const valid={textureStability:'strict',historyGuard:'on',pressureRecovery:'auto',pipelineWorkers:'2',prepareMode:'full',rrGuideAge:'2',frameTiming:true,gpuTiming:false}
test('only the eight validated policy values are stored and restored',()=>{
  const p=validateProfile({...valid, paths:{gameDir:'wrong'},disableNativeMods:true, resolution:'123'})
  assert.deepEqual(p,valid)
  assert.deepEqual(decodeProfile(JSON.stringify(p)),valid)
})
test('reject corrupt, partial, unknown and invalid slots',()=>{
  for(const p of [null,[],{}, {...valid,textureStability:'bogus'}, {...valid,frameTiming:'true'}, {...valid,pipelineWorkers:'0'}]) assert.equal(validateProfile(p),null)
  for(const raw of [null,'','{','null']) assert.equal(decodeProfile(raw),null)
})

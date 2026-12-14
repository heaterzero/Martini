import assert from 'node:assert/strict'
import test from 'node:test'
import { validateProfile, decodeProfile, decodeBenchmarkProfile } from '../src/stabilityProfiles.ts'
const valid={textureStability:'strict',historyGuard:'on',pressureRecovery:'auto',pipelineWorkers:'2',translatorWorkers:'auto',submissionStrategy:'auto',prepareMode:'full',anisotropyFloor:'auto',rrGuideAge:'2',frameTiming:true,gpuTiming:false,adaptiveQuality:false,tlasCache:false}
test('only the thirteen validated policy values are stored and restored',()=>{
  const p=validateProfile({...valid, paths:{gameDir:'wrong'},disableNativeMods:true, resolution:'123'})
  assert.deepEqual(p,valid)
  assert.deepEqual(decodeProfile(JSON.stringify(p)),valid)
})
test('old local slots migrate to automatic scheduling but old benchmark profiles cannot assert a measured CPU policy',()=>{
  const { translatorWorkers, submissionStrategy, anisotropyFloor, adaptiveQuality, tlasCache, ...old }=valid
  assert.deepEqual(decodeProfile(JSON.stringify(old)),valid)
  assert.equal(validateProfile(old),null)
  assert.equal(validateProfile({...valid,translatorWorkers:'0'}),null)
  assert.equal(validateProfile({...valid,submissionStrategy:'4'}),null)
  assert.equal(validateProfile({...valid,anisotropyFloor:'32'}),null)
  assert.equal(validateProfile({...valid,anisotropyFloor:'16'}).anisotropyFloor,'16')
})
test('reject corrupt, partial, unknown and invalid slots',()=>{
  for(const p of [null,[],{}, {...valid,textureStability:'bogus'}, {...valid,frameTiming:'true'}, {...valid,pipelineWorkers:'0'}]) assert.equal(validateProfile(p),null)
  for(const raw of [null,'','{','null']) assert.equal(decodeProfile(raw),null)
})

test('benchmark import validates the decision and allowlisted policy fields only',()=>{
  const result={recommendation:{verdict:'candidate-for-confirmation'}, tuning:{version:1,verdict:'candidate-for-confirmation',profile:{...valid,paths:{dataDir:'bad'}}}}
  assert.deepEqual(decodeBenchmarkProfile(JSON.stringify(result)),valid)
  assert.equal(decodeBenchmarkProfile(JSON.stringify({...result,recommendation:{verdict:'hold'}})),null)
  assert.equal(decodeBenchmarkProfile(JSON.stringify({...result,tuning:{...result.tuning,version:2}})),null)
  assert.equal(decodeBenchmarkProfile(JSON.stringify({...result,tuning:{...result.tuning,profile:{...valid,pipelineWorkers:'4'}}})),null)
  assert.equal(decodeBenchmarkProfile('x'.repeat(1024*1024+1)),null)
  assert.equal(decodeBenchmarkProfile('not json'),null)
})

test('adaptive quality cannot be imported as a matched-quality benchmark winner',()=>{
  const result={recommendation:{verdict:'candidate-for-confirmation'},tuning:{version:1,verdict:'candidate-for-confirmation',profile:{...valid,adaptiveQuality:true}}}
  assert.equal(decodeBenchmarkProfile(JSON.stringify(result)),null)
  assert.equal(decodeProfile(JSON.stringify(result.tuning.profile)).adaptiveQuality,true)
})

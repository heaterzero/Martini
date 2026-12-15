import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {sweep} from '../../tools/Worker-Sweep.mjs';
const fixture=()=>{const m=JSON.parse(readFileSync(new URL('../../tools/worker-sweep.example.json',import.meta.url),'utf8'));return {...m,matchedSettingsVerified:true,frameGenerationDisabled:true,visualQualityVerified:true,profileMeasurementsVerified:true};};
const evaluator=(best='4',mixed=false)=>async m=>{
  const better=m.candidateProfile.translatorWorkers===best;
  const worse=m.baselineProfile.translatorWorkers===best;
  const verdict=better?'candidate-for-confirmation':worse?'retain-baseline':'hold';
  return {baselineBuilds:['A'],candidateBuilds:[mixed?'B':'A'],recommendation:{verdict},tuning:better?{profile:m.candidateProfile}:null};
};
test('strict winner exports existing launcher-compatible profile',async()=>{
  const r=await sweep(fixture(),'.',evaluator()); assert.equal(r.tuning.profile.translatorWorkers,'4');assert.equal(r.recommendation.verdict,'candidate-for-confirmation');
});
test('no unambiguous winner or mixed builds does not export',async()=>{
  assert.equal((await sweep(fixture(),'.',evaluator('16'))).tuning,null);
  assert.equal((await sweep(fixture(),'.',evaluator('4',true))).tuning,null);
});
test('reject duplicates, settings differences and absent attestation',async()=>{
  let m=fixture();m.groups[1].runs[0]=m.groups[0].runs[0]; await assert.rejects(()=>sweep(m,'.',evaluator()),/more than once/);
  m=fixture();m.groups[1].profile.gpuTiming=true;await assert.rejects(()=>sweep(m,'.',evaluator()),/Only the translator/);
  m=fixture();m.visualQualityVerified=false;await assert.rejects(()=>sweep(m,'.',evaluator()),/Confirm/);
});

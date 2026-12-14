import assert from 'node:assert/strict';
import test from 'node:test';
import { summarize, compare, hitchBreakdown, recommendation } from '../../tools/Benchmark.mjs';
const runs=(fps,limit=65)=>fps.map(f=>({fps:f,duration:120,low:f-5,p99:25,perMin:2,min:300,limit}));
test('compares medians with observed ranges, not pooled FPS',()=>{
 const r=compare(runs([40,42,60]),runs([43,45,46]));
 assert.deepEqual(r.baseline.fps,{median:42,min:40,max:60});
 assert.equal(r.difference.fps,3);assert.equal(r.difference.low,3);assert.equal(r.hitchThresholdMs,65);
});
test('missing metrics remain unknown and incompatible hitch thresholds are suppressed',()=>{
 const r=compare(runs([30,31,32]),runs([31,33,35],100));
 assert.equal(r.baseline.drops,null);assert.equal(r.difference.drops,null);assert.equal(r.difference.perMin,null);
 assert.throws(()=>summarize(runs([40,41])),/three/);
 assert.throws(()=>summarize(runs([40,0,41])),/Invalid/);
});

test('hitch breakdown counts only observed nonnegative counters without adding overlapping times',()=>{
 const result=hitchBreakdown([{events:[{f:{gpu_wait_ms:40,prep_ms:60}},{f:{gpu_wait_ms:20,prep_ms:-1}}]}]);
 assert.deepEqual(result.gpu_wait_ms,{samples:2,events:2,median:20,maximum:40});
 assert.deepEqual(result.prep_ms,{samples:1,events:2,median:60,maximum:60});
 assert.equal(result.pso_wait_ms,undefined);
});

test('recommendations require visual verification and non-overlapping FPS ranges',()=>{
 const good=compare(runs([30,31,32]),runs([35,36,37]));
 assert.equal(recommendation(good,false).verdict,'hold');
 assert.equal(recommendation(good,true).verdict,'candidate-for-confirmation');
 assert.equal(recommendation(compare(runs([30,31,32]),runs([31,32,33])),true).verdict,'hold');
 assert.equal(recommendation(compare(runs([35,36,37]),runs([30,31,32])),true).verdict,'retain-baseline');
 assert.equal(recommendation(compare(runs([30,31,32]),runs([35,36,37],90)),true).verdict,'hold');
 const bad=runs([35,36,37]).map(r=>({...r,p99:50}));
 assert.equal(recommendation(compare(runs([30,31,32]),bad),true).verdict,'retain-baseline');
});

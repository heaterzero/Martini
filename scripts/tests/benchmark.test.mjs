import assert from 'node:assert/strict';
import test from 'node:test';
import { summarize, compare, hitchBreakdown, recommendation, tuningProfile, matchedRecommendation, evaluateManifest, releaseComparison } from '../../tools/Benchmark.mjs';
const runs=(fps,limit=65)=>fps.map(f=>({fps:f,duration:120,frames:f*120,exact:true,bad:0,timingVerified:true,low:f-5,p99:25,perMin:2,min:300,drops:0,pressure:0,limit}));
test('compares medians with observed ranges, not pooled FPS',()=>{
 const r=compare(runs([40,42,60]),runs([43,45,46]));
 assert.deepEqual(r.baseline.fps,{median:42,min:40,max:60});
 assert.equal(r.difference.fps,3);assert.equal(r.difference.low,3);assert.equal(r.hitchThresholdMs,65);
});
test('missing metrics remain unknown and incompatible hitch thresholds are suppressed',()=>{
 const r=compare(runs([30,31,32]).map(r=>({...r,drops:undefined})),runs([31,33,35],100));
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

test('explicit graphics failures or mixed GPUs block two and three build recommendations',()=>{
 const a=runs([30,31,32]).map(r=>({...r,gpuModel:'10de:0012'}));
 const b=runs([36,37,38]).map(r=>({...r,gpuModel:'1002:1234'}));
 const mismatch=compare(a,b);
 assert.equal(mismatch.evidenceComplete,false);
 assert.equal(recommendation(mismatch,true).verdict,'hold');
 assert.match(recommendation(mismatch,true).reason,/different GPU/);
 const legacy=runs([40,41,42]);
 assert.match(releaseComparison(a,b,legacy,{}).recommendation.reason,/different GPU/);
 assert.equal(recommendation(compare(a,legacy),true).verdict,'candidate-for-confirmation');
 legacy[1].graphicsIssue='Host ray tracing setup failed.';
 const failed=compare(a,legacy);
 assert.equal(failed.evidenceComplete,false);
 assert.equal(recommendation(failed,true).verdict,'hold');
 assert.equal(recommendation(failed,true).reason,legacy[1].graphicsIssue);
});

test('measured tuning exports only a single varied policy from matching builds and verified comparisons',()=>{
 const profile={textureStability:'streaming',historyGuard:'on',pressureRecovery:'on',pipelineWorkers:'auto',translatorWorkers:'auto',submissionStrategy:'auto',prepareMode:'full',anisotropyFloor:'auto',rrGuideAge:'auto',frameTiming:true,gpuTiming:false,adaptiveQuality:false,tlasCache:false};
 const result={...compare(runs([30,31,32]),runs([35,36,37])),baselineBuilds:['a'],candidateBuilds:['a']};
 const manifest={visualQualityVerified:true,profileMeasurementsVerified:true,matchedSettingsVerified:true,frameGenerationDisabled:true,baselineProfile:profile,candidateProfile:{...profile,pipelineWorkers:'2'}};
 assert.deepEqual(tuningProfile(result,manifest),{version:1,verdict:'candidate-for-confirmation',profile:manifest.candidateProfile});
 assert.equal(tuningProfile(result,{...manifest,profileMeasurementsVerified:false}),null);
 assert.equal(tuningProfile(result,{...manifest,baselineProfile:{...profile,adaptiveQuality:true},candidateProfile:{...manifest.candidateProfile,adaptiveQuality:true}}),null);
 assert.deepEqual(tuningProfile(result,{...manifest,candidateProfile:{...profile,translatorWorkers:'6'}})?.profile,{...profile,translatorWorkers:'6'});
 assert.equal(tuningProfile(result,{...manifest,candidateProfile:{...profile,translatorWorkers:'6',submissionStrategy:'two'}}),null);
 assert.equal(tuningProfile(result,{...manifest,candidateProfile:{...manifest.candidateProfile,gpuTiming:true}}),null);
 assert.equal(tuningProfile(result,{...manifest,candidateProfile:profile}),null);
 assert.equal(tuningProfile({...result,candidateBuilds:['b']},manifest),null);
 assert.equal(tuningProfile({...result,baselineBuilds:[''],candidateBuilds:['']},manifest),null);
 assert.equal(tuningProfile({...result,...compare(runs([30,31,32]),runs([31,32,33]))},manifest),null);
 assert.deepEqual(tuningProfile({...result,...compare(runs([35,36,37]),runs([30,31,32]))},manifest)?.profile,profile);
});

test('performance tuner rejects newly dropped draws or worse pressure and holds over-budget trials',()=>{
 const a=runs([30,31,32]).map(r=>({...r,drops:0,pressure:0,min:200}));
 const b=runs([35,36,37]).map(r=>({...r,drops:0,pressure:0,min:200}));
 assert.equal(recommendation(compare(a,b),true).verdict,'candidate-for-confirmation');
 assert.equal(recommendation(compare(a,b.map(r=>({...r,drops:1}))),true).verdict,'retain-baseline');
 assert.equal(recommendation(compare(a,b.map(r=>({...r,pressure:2}))),true).verdict,'retain-baseline');
 assert.equal(recommendation(compare(a,b.map(r=>({...r,min:-1}))),true).verdict,'hold');
});


test('matched build recommendations require attestation and a single identified build per group',()=>{
 const result={...compare(runs([30,31,32]),runs([35,36,37])),baselineBuilds:['dev11'],candidateBuilds:['dev12']};
 const verified={visualQualityVerified:true,matchedSettingsVerified:true,frameGenerationDisabled:true};
 assert.equal(matchedRecommendation(result,verified).verdict,'candidate-for-confirmation');
 for (const key of Object.keys(verified)) assert.equal(matchedRecommendation(result,{...verified,[key]:false}).verdict,'hold');
 for(const ids of [[],[''],['a','b']]) assert.equal(matchedRecommendation({...result,candidateBuilds:ids},verified).verdict,'hold');
});

test('a hardlinked log is not a separate benchmark session', async t => {
  const { mkdtemp, writeFile, link, rm } = await import('node:fs/promises');
  const { tmpdir } = await import('node:os');
  const { join } = await import('node:path');
  const dir = await mkdtemp(join(tmpdir(), 'martini-benchmark-'));
  t.after(()=>rm(dir,{recursive:true,force:true}));
  const log = join(dir,'run.log');
  await writeFile(log,'[launcher] Play • test\nVODKA-BUILD-ID:123456789abc-20261215000000;\ntimes between presents over 200 frames: shortest 25 ms, median 25, 95th percentile 25, 99th 25, longest 25; total interval 5000000 us\n');
  await link(log,join(dir,'alias.log'));
  const run = name=>({log:name,session:1,skip:0,seconds:5});
  const manifest = {scene:'alias test',baseline:[run('run.log'),run('alias.log'),run('run.log')],candidate:[]};
  await assert.rejects(evaluateManifest(manifest,dir),/selected more than once/);
});

test('Martini-only benchmark recognizes pacing gains at unchanged throughput with complete safety evidence',()=>{
 const a=runs([30,31,32]).map(r=>({...r,drops:0,pressure:0,min:300,p99:45,perMin:4}));
 const b=a.map(r=>({...r,p99:30,perMin:1}));
 assert.equal(recommendation(compare(a,b),true).verdict,'candidate-for-confirmation');
 assert.equal(recommendation(compare(a,a),true).verdict,'hold');
 assert.equal(recommendation(compare(a,b),false).verdict,'hold');
 assert.equal(recommendation(compare(a,b.map(r=>({...r,fps:r.fps-1}))),true).verdict,'hold');
 assert.equal(recommendation(compare(a,b.map(r=>({...r,p99:50}))),true).verdict,'retain-baseline');
 assert.equal(recommendation(compare(a,b.map(r=>({...r,drops:undefined}))),true).verdict,'hold');
 assert.equal(recommendation(compare(a,b.map(r=>({...r,min:undefined}))),true).verdict,'hold');
 assert.equal(recommendation(compare(a,b.map(r=>({...r,pressure:undefined}))),true).verdict,'hold');
 assert.equal(recommendation(compare(a,b.map(r=>({...r,drops:1}))),true).verdict,'retain-baseline');
 assert.equal(recommendation(compare(a,b.map(r=>({...r,pressure:1}))),true).verdict,'retain-baseline');
 assert.equal(recommendation(compare(a,b.map(r=>({...r,min:-1}))),true).verdict,'hold');
});
test('a disabled hitch threshold is not evidence of no hitches',()=>{
 const a=runs([30,31,32],0),b=runs([40,41,42],0);
 const r=compare(a,b);
 assert.equal(r.hitchThresholdMs,null);
 assert.equal(r.difference.perMin,null);
 assert.equal(recommendation(r,true).verdict,'hold');
});

test('throughput winners require the same complete safety evidence as pacing winners',()=>{
 const a=runs([30,31,32]), b=runs([40,41,42]);
 const change=(rs,patch)=>rs.map(r=>({...r,...patch}));
 for(const [left,right] of [
   [change(a,{drops:undefined}),b],
   [a,change(b,{min:undefined})],
   [a,change(b,{pressure:undefined})],
   [change(a,{drops:1}),change(b,{drops:1})],
   [change(a,{min:-1}),change(b,{min:-1})],
   [a,change(b,{timingVerified:false})],
   [a,change(b,{frames:99})],
   [a,change(b,{duration:50})],
   [a,change(b,{bad:1})],
   [a,change(b,{exact:false})],
   [a,change(b,{pressure:-1})],
 ]) assert.equal(recommendation(compare(left,right),true).verdict,'hold');
 assert.equal(recommendation(compare(a,b),true).verdict,'candidate-for-confirmation');
});
test('direct profile export fails closed on unknown safety or missing matched attestation',()=>{
 const profile={textureStability:'streaming',historyGuard:'on',pressureRecovery:'on',pipelineWorkers:'auto',translatorWorkers:'auto',submissionStrategy:'auto',prepareMode:'full',anisotropyFloor:'auto',rrGuideAge:'auto',frameTiming:true,gpuTiming:false,adaptiveQuality:false,tlasCache:false};
 const result={...compare(runs([30,31,32]),runs([40,41,42])),baselineBuilds:['a'],candidateBuilds:['a']};
 const manifest={visualQualityVerified:true,profileMeasurementsVerified:true,matchedSettingsVerified:true,frameGenerationDisabled:true,baselineProfile:profile,candidateProfile:{...profile,pipelineWorkers:'2'}};
 assert.ok(tuningProfile(result,manifest));
 assert.equal(tuningProfile({...result,evidenceComplete:false},manifest),null);
 assert.equal(tuningProfile({...result,candidate:{...result.candidate,drops:null}},manifest),null);
 assert.equal(tuningProfile(result,{...manifest,matchedSettingsVerified:false}),null);
 assert.equal(tuningProfile(result,{...manifest,frameGenerationDisabled:false}),null);
});


test('three-build release comparison requires native case and distinct verified build IDs',()=>{
  const group = (id,fps)=>runs(fps).map(r=>({...r,build:id}));
  const a=group('martini-041',[30,31,32]), u=group('vodka-077',[32,33,34]), b=group('martini-050',[40,41,42]);
  const m={nativeResolutionVerified:true,frameGenerationDisabled:true,frameWarpDisabled:true,stockRuntimesVerified:true,
    modsDisabled:true,matchedSettingsVerified:true,visualQualityVerified:true,releaseCase:{
      profile:'series-x',resolution:'1920x1080',internalResolution:'1920x1080',cacheState:'warm',hardware:'fixture',driver:'fixture',
      baselineBuild:'martini-041',upstreamBuild:'vodka-077',candidateBuild:'martini-050'
    }};
  // Make the pacing deterministic and no worse than both references.
  assert.equal(releaseComparison(a,u,b,m).recommendation.verdict,'candidate-for-confirmation');
  const result=releaseComparison(a,u,b,m);
  assert.equal(result.upstream.difference.fps,8);
  assert.equal(result.baseline.difference.fps,10);
  assert.equal(releaseComparison(a,u,b,{...m,nativeResolutionVerified:false}).recommendation.verdict,'hold');
  assert.equal(releaseComparison(a,u,b,{...m,releaseCase:{...m.releaseCase,internalResolution:'1280x720'}}).recommendation.verdict,'hold');
  assert.equal(releaseComparison(a,a,b,m).recommendation.verdict,'hold');
  assert.equal(releaseComparison(a,u,b.map(r=>({...r,timingVerified:false})),m).recommendation.verdict,'hold');
  assert.equal(releaseComparison(a,u,group('martini-050',[24,25,26]),m).recommendation.verdict,'retain-baseline');
});

test('reports worst interval and fixed threshold rates across runs without estimating missing samples',()=>{
  const a=runs([30,31,32]).map((r,i)=>({...r,worst:120+i,hitches65PerMin:4+i,hitches100PerMin:2}));
  const b=runs([32,33,34],100).map(r=>({...r,worst:80,hitches65PerMin:2,hitches100PerMin:0}));
  const result=compare(a,b);
  assert.equal(result.difference.worst,-41);
  assert.equal(result.difference.perMin,null);
  assert.equal(result.difference.hitches65PerMin,-3);
  assert.equal(result.difference.hitches100PerMin,-2);
  assert.equal(compare(runs([30,31,32]),b).baseline.hitches100PerMin,null);
});

// SPDX-License-Identifier: GPL-3.0-or-later
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import vm from 'node:vm';
const html = readFileSync(new URL('../../tools/Frame-Report.html', import.meta.url), 'utf8');
const code = html.match(/<script id="engine">([\s\S]*?)<\/script>/)[1];
const {loadLog, aggregate, measureRoute} = vm.runInNewContext(code + '\n;({loadLog, aggregate, measureRoute})', {TextDecoder});
const read = text => loadLog(new Blob([text]));
const build = '[stderr] 2026-12-14T02:17:05.654Z INFO larp: vodka build build="VODKA-BUILD-ID:0585b4086b34-20261214002053;"';
const play = '[launcher] Play • D:\\test\\vodka.exe\r\n'+build+'\r\n';
const line = (n,us,p99=50,max=50) =>
  '[stderr] 2026-12-14T02:17:05.654Z INFO larp_gpu::host: times between presents over '+n+
  ' frames: shortest 16.0 ms, median 20.0, 95th percentile 23.0, 99th '+p99+', longest '+max+
  '; change from one to the next: median 1.0 ms, 95th percentile 2.0, largest 8.3; total interval '+us+' us\r\n';
const raw = (values,limit=65)=>'frame report v1: dropped=7 hitch_ms='+limit+' samples_us=['+values.join(', ')+']\r\n';
const hitch = '[stderr] WARN larp_gpu::host: hitch: frame interval exceeded threshold dt_ms=145.0 gpu_wait_ms=104.2 texture_pressure=2\n';
test('stock windows weight by elapsed time without inventing tail results',async()=>{
  const [s]=await read(play+line(100,5000000)+line(300,6000000));
  const a=aggregate(s);
  assert.equal(a.fps,400/11);assert.equal(a.low,null);assert.equal(a.drops,null);
  assert.equal(a.p99,null);assert.equal(a.min,null);
  assert.equal(s.id,'0585b4086b34-20261214002053');
  assert.equal(aggregate(s,1,10).frames,300);
  assert.equal(aggregate(s,1,4),null);
});
test('valid raw data supports run-wide tails, pressure and dropped draws',async()=>{
  const x=[...Array(99).fill(20000),120000], y=[...Array(99).fill(20000),80000];
  const [s]=await read(play+raw(x)+line(100,2100000,20,120)+raw(y)+line(100,2060000,20,80));
  const a=aggregate(s);
  assert.equal(a.low,10);assert.equal(a.p99,20);assert.equal(a.drops,14);
  assert.equal(a.limit,65);assert.equal(a.worst,120);
});
test('incomplete samples, bad totals and truncated records never supply a low',async()=>{
  for (const block of [raw(Array(99).fill(20000)),raw(Array(100).fill(20001)),raw([0,1]).slice(0,-3)+'\n']){
    const [s]=await read(block+line(100,2000000));
    assert.equal(aggregate(s).low,null);assert.equal(s.bad,1);
  }
});
test('launcher sessions, CLI build markers and trailing events stay separate',async()=>{
  const log=play+line(220,5500000)+hitch+play+hitch+
    'DLSS frame generation: paused for frame reason="no_inputs"\n'+
    'card memory summary min_headroom_mb=-7 level=3\n'+line(200,5500000,54,145)+
    build+'\n'+line(210,5250000)+hitch;
  const runs=await read(log);assert.equal(runs.length,3);
  assert.equal(aggregate(runs[0]).hitches,0);assert.equal(aggregate(runs[2]).hitches,0);
  const a=aggregate(runs[1]);assert.equal(a.pauses,1);assert.equal(a.hitches,1);
  assert.equal(a.min,-7);assert.equal(a.pressure,3);
  assert.equal(a.events[0].f.gpu_wait_ms,104.2);
});
test('UTF-16, ANSI sequences and a missing final newline',async()=>{
  const input='\ufeff'+play+'\x1b[1m'+line(200,5000000).trim()+'\x1b[0m';
  assert.equal(aggregate((await read(Buffer.from(input,'utf16le')))[0]).fps,40);
});
test('long logs with split records preserve exact windows',async()=>{
  const runs=await read('x'.repeat(1024*1024-30)+'\n'+line(120,5000000));
  assert.equal(runs[0].elapsed,5000000);
});
test('invalid logs and zero-duration records reject cleanly',async()=>{
  for(const arg of ['', 'no data',line(100,0)])await assert.rejects(read(arg),/No complete/);
});
test('short runs and partial coverage exclude run-wide tail estimates',async()=>{
  const [s]=await read(raw(Array(80).fill(70000),0)+line(80,5600000,70,70)+line(250,5000000));
  const a=aggregate(s,0,6);assert.equal(a.low,null);assert.equal(a.limit,0);
  assert.equal(aggregate(s).exact,false);
});
test('pressure is available from a fork hitch even without a card summary',async()=>{
  const [s]=await read(hitch+line(200,5000000,50,145));
  assert.equal(aggregate(s).pressure,2);
});
test('a gap in the window sequence suppresses exact run totals', async()=>{
  const good=raw(Array(100).fill(20000))+line(100,2000000);
  const [s]=await read(good+'times between presents over [lost record]\n'+good);
  assert.equal(aggregate(s).low,null);assert.equal(s.bad,1);
});
test('texture guard counts require complete windows and keep real zeroes',async()=>{
  const record=(n,k)=>'INFO texture stability: partial chain events clamped='+n+' kept='+k+' mode=Streaming\n'+line(250,5000000);
  const [s]=await read(play+record(3,1)+record(2,0)+line(250,5000000));
  assert.equal(aggregate(s,0,10).clamped,5);
  assert.equal(aggregate(s,0,10).kept,1);
  assert.equal(aggregate(s,5,5).kept,0);
  assert.equal(aggregate(s).clamped,null);
  assert.equal(aggregate(s).kept,null);
  const [bad]=await read(play+record(-1,1));
  assert.equal(aggregate(bad).kept,null);
});

test('graphics calibration markers are bounded to their actual run',async()=>{
 const context='a'.repeat(64),adapter='b'.repeat(70);
 const trial=`[launcher] Wine Dev18 calibration: context=${context} adapter=${adapter} candidate=baseline target=30\n`;
 const end=`[launcher] Wine Dev18 calibration end: context=${context} candidate=baseline clean=1\n`;
 const [a,b]=await read(play+trial+line(200,5000000)+end+play+line(200,5000000));
 assert.equal(a.graphicsClean,true);assert.equal(a.graphicsTrial.context,context);assert.equal(b.graphicsTrial,undefined);
 const [bad]=await read(play+trial+trial+line(200,5000000)+end);assert.equal(bad.bad,1);
 const [mismatch]=await read(play+trial+line(200,5000000)+end.replace('baseline','rr'));assert.equal(mismatch.bad,1);
});


function routeLog({dropAt=-1,missingAt=-1,pause=false}={}){
  const samples=Array(201).fill(25000);
  return play+(pause?'DLSS frame generation: paused for frame reason="test"\n':'')+
    Array.from({length:32},(_,i)=>
      'Wine calibration runtime: fg_or_nr=0\n'+
      (i===missingAt?'':'card memory summary min_headroom_mb=500 level=0\n')+
      `frame report v1: dropped=${i===dropAt?1:0} hitch_ms=65 samples_us=[${samples.join(',')}]\n`+
      line(201,5025000,25,25)).join('');
}
test('continuous 90s route includes exact raw intervals across reporting boundaries',async()=>{
  const [s]=await read(routeLog());
  assert.equal(aggregate(s,30,90).duration,85.425);
  const a=measureRoute(s,30,90);
  assert.equal(a.duration,90);assert.equal(a.frames,3600);assert.equal(a.fps,40);
  assert.equal(a.low,40);assert.equal(a.p99,25);assert.equal(a.edgeBeforeUs,0);assert.equal(a.edgeAfterUs,0);
});
test('partial route windows do not conceal drops, missing memory, or paused FG',async()=>{
  for(const options of [{dropAt:5},{missingAt:5},{pause:true}]){
    const [s]=await read(routeLog(options));
    assert.throws(()=>measureRoute(s,30.01,110),/Unsafe|contradictory/);
  }
  const [s]=await read(routeLog());
  const a=measureRoute(s,30.01,110);
  assert.equal(a.edgeBeforeUs,10000);assert.equal(a.edgeAfterUs,15000);
  assert.equal(a.duration,110.025);assert.equal(a.frames,4401);
});

function logV2({count=120,room=503,peak=2,indirect=0}={}) {
  const samples=Array(120).fill(25000);
  return play+'Wine calibration runtime: fg_or_nr=0\n'+
    'frame report v2: dropped=0 indirect='+indirect+' budget_samples='+count+
    ' min_headroom_mb='+room+' peak_pressure='+peak+' hitch_ms=65 samples_us=['+
    samples.join(', ')+']\n'+line(120,3000000,25,25);
}
test('v2 measures every sampled interval without a separate 900-frame memory log',async()=>{
  const [s]=await read(logV2());
  const report=measureRoute(s,0,3);
  assert.deepEqual([report.fps,report.min,report.pressure,report.drops],[40,503,2,0]);
});
test('v2 retains indirect losses and rejects missing evidence even with a legacy memory line',async()=>{
  for(const opts of [{indirect:1},{count:119},{count:0,room:'unknown'},{room:-1}]){
    const [s]=await read(logV2(opts).replace('frame report v2:', 'card memory summary min_headroom_mb=500 level=0\nframe report v2:'));
    assert.equal(aggregate(s).drops,opts.indirect??0);
    assert.throws(()=>measureRoute(s,0,3),/Unsafe/);
  }
});
test('invalid v2 counters and torn raw lines never qualify',async()=>{
  for(const opts of [{count:121},{count:1,room:'unknown'},{count:0},{peak:5},{indirect:'9007199254740992'}]){
    const [s]=await read(logV2(opts));
    assert.equal(s.bad,1);
    assert.throws(()=>measureRoute(s,0,3));
  }
});

const losses=(direct,indirect,reasons)=>`[stderr] WARN larp_gpu::host: command drops v1: direct=${direct} indirect=${indirect} reasons=[${reasons}]\n`;
const reset=(id,kind,request,callback,elapsed)=>
  `[stderr] INFO larp_gpu::dlss: upscaler transition v1: id=${id} present=${kind} request_to_reset_ms=${request} callback_ms=${callback} reset_to_present_ms=${elapsed}\n`;
const beforeReport=(prefix,options)=>logV2(options).replace('frame report v2:',prefix+'frame report v2:');

const gpu='[stderr] INFO larp_gpu::host: Martini GPU v1: vendor=10de device=0012 memory=discrete sm66=yes barriers=yes mesh=yes dxr=1.1\n';
const ready="host ray tracing: on, the triangles' positions are copied into a pool mb=64\n";
const failed="host ray tracing: off, the title's build, rehydrate and copy calls make no structures\n";
const rayDrop='host ray tracing: a program translated with ray queries is dispatched before the host side is ready\n';
const adapter='host device: selected hardware adapter name="Fixture GPU" vendor=0x10de device=0x0012 vram_mib=16050 rdna2=false\n';
const legacyFacts=adapter+
 'Martini intelligence: actual adapter memory capabilities (capacity, not budget) memory_arch=Some((false, false)) shared_memory_mib=16212\n'+
 'host device: mesh shaders supported=true\n'+
 "host ray tracing: the device's ray-tracing tier tier=1.2\n";
test('existing host diagnostics confirm individual facts without inventing startup checks',async()=>{
  const [legacy,newer,failedQuery]=await read(beforeReport(legacyFacts+ready)+
    beforeReport(adapter+gpu.replace('mesh=yes dxr=1.1','mesh=unknown dxr=unknown')+legacyFacts)+
    beforeReport(legacyFacts.replace('supported=true','supported=false').replace('tier=1.2','tier=0.0')));
  for(const r of [legacy,newer]){
    assert.deepEqual([r.gpu.name,r.gpu.memory,r.gpu.mesh,r.gpu.dxr],['Fixture GPU','discrete','yes','1.2']);
    assert.equal(measureRoute(r,0,3).gpuModel,'10de:0012');
  }
  assert.equal(legacy.gpu.checked,undefined);
  assert.equal(newer.gpu.checked,true);
  assert.deepEqual([failedQuery.gpu.mesh,failedQuery.gpu.dxr],['unknown','unknown']);
});
test('contradictory adapter identities, tiers and memory architectures cannot be combined',async()=>{
  for(const conflicting of [adapter.replace('0x0012','0x0013'),legacyFacts,legacyFacts.replace('false, false','true, false').replace('tier=1.2','tier=1.1')]){
    const [s]=await read(beforeReport(conflicting+gpu));
    assert.throws(()=>measureRoute(s,0,3),/inconsistent/);
  }
});
test('selected device capabilities and setup are independent and isolated by session',async()=>{
  const [s,t,u,v]=await read(beforeReport(gpu+ready)+beforeReport(gpu.replace('mesh=yes dxr=1.1','mesh=unknown dxr=unknown'))+
    beforeReport(gpu.replace('mesh=yes dxr=1.1','mesh=no dxr=0.0'))+logV2());
  assert.deepEqual([s.gpu.memory,s.gpu.mesh,s.gpu.dxr,s.rt],['discrete','yes','1.1','ready']);
  assert.equal(measureRoute(s,0,3).gpuModel,'10de:0012');
  assert.deepEqual([t.gpu.mesh,t.gpu.dxr,t.rt],['unknown','unknown',undefined]);
  assert.deepEqual([u.gpu.mesh,u.gpu.dxr,u.rt],['no','0.0',undefined]);
  assert.equal(v.gpu,undefined);
  for(const r of [t,u,v])assert.equal(measureRoute(r,0,3).fps,40);
});
test('failed or disabled rendering stays visible without promoting incomplete work',async()=>{
  for(const evidence of [ready+failed,failed+ready,'host ray tracing: LARP_RT=off, rays trace against an empty TLAS\n',
    'host pipeline: none for this pipeline, mesh shader support unavailable on the selected device\n',
    'host pipeline: none for this pipeline, the host GPU has no mesh shaders (or no shader model 6.6)\n',
    rayDrop,gpu,gpu.replace('dxr=1.1','dxr=invalid')]){
    const [s]=await read(beforeReport(gpu+evidence));
    assert.ok(aggregate(s).graphicsIssue);
    assert.equal(aggregate(s).fps,40);
    assert.throws(()=>measureRoute(s,0,3));
  }
});
test('a ray query dropped during startup remains attached to the affected window after setup',async()=>{
  const [s]=await read(beforeReport(gpu+rayDrop+ready)+logV2().slice(play.length));
  assert.equal(aggregate(s).dropWarnings,1);
  assert.throws(()=>measureRoute(s,0,3),/Unsafe/);
  assert.equal(measureRoute(s,3,3).fps,40);
});

test('loss batches reconcile exactly once with the raw frame report, including multiple drains',async()=>{
  const prefix=losses(1,2,'MissingPipeline=1,PrepareFailed=1')+losses(0,1,'PrepareFailed=1');
  const [run]=await read(beforeReport(prefix,{indirect:3}).replace('dropped=0','dropped=1'));
  const a=aggregate(run);
  assert.deepEqual([a.bad,a.drops,a.indirect,a.loggedDirect],[0,4,3,1]);
  assert.deepEqual(Array.from(a.reasons,([key,n])=>[key,n]),[['MissingPipeline',1],['PrepareFailed',2]]);
  assert.throws(()=>measureRoute(run,0,3),/Unsafe/);
  const [summary]=await read(play+losses(2,0,'')+line(100,3000000));
  assert.equal(aggregate(summary).loggedDirect,2);
  assert.equal(aggregate(summary).drops,null);
});
test('torn reason batches, duplicate reasons and inconsistent counts never qualify',async()=>{
  for(const bad of [losses(0,2,'MissingList=1'),losses(0,2,'MissingList=1,MissingList=1'),
      losses(1,0,'A=0'),losses(0,1,'MissingList=1'),losses(1,0,''),losses(0,0,''),
      losses('9007199254740992',0,''),'command drops v1: direct=1\n']){
    const [run]=await read(beforeReport(bad));
    assert.ok(run.bad);
    assert.throws(()=>measureRoute(run,0,3));
  }
});
test('suppressed legacy warnings veto the affected window even with a reported zero',async()=>{
  const warning='[stderr] WARN larp_gpu::list: indirect execution: dropped (said once per signature) stride=12 args=[[10, 0, 0, 0]] max=1\n';
  const [run]=await read(beforeReport(warning)+logV2().slice(play.length));
  assert.equal(aggregate(run).dropWarnings,1);
  assert.throws(()=>measureRoute(run,0,3),/Unsafe/);
  assert.equal(measureRoute(run,3,3).frames,120);
});
test('reset timing is scoped to the correct selection and delegated presents stay separate',async()=>{
  const [run]=await read(beforeReport(reset(1,'direct',0,5,1100)+reset(2,'delegated','unknown',0,9))+logV2().slice(play.length));
  const a=aggregate(run,0,3);
  assert.deepEqual(JSON.parse(JSON.stringify(a.transitions)),[
    {id:1,kind:'direct',request:0,callback:5,elapsed:1100},
    {id:2,kind:'delegated',request:null,callback:0,elapsed:9}]);
  assert.throws(()=>measureRoute(run,0,3),/Unsafe/);
  assert.equal(aggregate(run,3,3).transitions.length,0);
  assert.equal(measureRoute(run,3,3).fps,40);
  for(const broken of [reset(0,'direct',1,0,0),reset(9,'direct',3,30,20),reset(2,'bad',0,1,1)]){
    const [bad]=await read(beforeReport(broken));
    assert.equal(bad.bad,1);
  }
});
test('observed warp activity blocks a clean comparison only in that session',async()=>{
  const [enabled]=await read(beforeReport('frame timing: Frame Warp enabled in this window\n'));
  assert.throws(()=>measureRoute(enabled,0,3),/Warp/);
  const [warped,clean]=await read(beforeReport('frame warp (Reflex 2): telemetry gpu_us=2 warped=3 first_person=false\n')+
    beforeReport('frame warp (Reflex 2): telemetry gpu_us=0 warped=0 first_person=false\n'));
  assert.throws(()=>measureRoute(warped,0,3),/Warp/);
  assert.equal(measureRoute(clean,0,3).frames,120);
});
test('fixed thresholds include exact boundaries and ignore disabled hitch logging',async()=>{
  const samples=[...Array(96).fill(20000),64999,65000,99999,100000];
  const us=samples.reduce((a,b)=>a+b,0);
  const record=limit=>play+'Wine calibration runtime: fg_or_nr=0\ncard memory summary min_headroom_mb=500 level=0\n'+
    raw(samples,limit).replace('dropped=7','dropped=0')+line(100,us,100,100);
  const [disabled,enabled]=await read(record(0)+record(75));
  for(const data of [aggregate(disabled),measureRoute(enabled,0,us/1e6)]){
    assert.equal(data.hitches65PerMin,3*60e6/us);
    assert.equal(data.hitches100PerMin,60e6/us);
  }
  const [stock]=await read(play+line(100,us,100,100));
  assert.equal(aggregate(stock).hitches65PerMin,null);
});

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

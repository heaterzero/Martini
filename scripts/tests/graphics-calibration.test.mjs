// SPDX-License-Identifier: GPL-3.0-or-later
import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {select,calibrate,timingDigest} from '../../tools/Graphics-Calibration.mjs';
const context='a'.repeat(64), adapter='b'.repeat(70);
function fixture(candidate='series-x',a=40,b=35){
  const manifest={candidate,matchedRouteVerified:true,actualSettingsVerified:true,frameGenerationDisabled:true,visualQualityVerified:true,visualUpgradeVerified:true,allowQualityReduction:true,qualityLock:false};
  const make=(scene,candidate,fps)=>Array.from({length:3},(_,i)=>({key:`${scene}/${candidate}/${i}`,launchId:createHash('sha256').update(`${scene}/${candidate}/${i}`).digest('hex').slice(0,56),evidenceDigest:createHash('sha256').update(`evidence/${scene}/${candidate}/${i}`).digest('hex'),routeDigest:createHash('sha256').update(`route/${scene}/${candidate}/${i}`).digest('hex'),fgVerified:true,routeSkip:30,routeSeconds:90,start:30e6,build:'dev18-test',trial:{context,adapter,candidate,target:30},clean:true,exact:true,bad:0,fps,low:fps-4,p99:1000/(fps-4),perMin:0,min:500,pressure:0,drops:0,duration:90,limit:65}));
  return [manifest,['city','night'].map(scene=>({scene,baseline:make(scene,'baseline',a),candidate:make(scene,candidate,b)}))];
}
test('graphics calibration accepts attested quality upgrade with repeated target coverage',()=>{
 const [m,g]=fixture();const result=select(m,g,123);
 assert.equal(result.verdict,'candidate-for-confirmation');assert.equal(result.context,context);assert.equal(result.created_at,123);assert.equal(result.summaries.length,2);
});
test('graphics calibration reduces quality only for a repeatable performance win',()=>{
 assert.equal(select(...fixture('draw-90',24,35)).verdict,'candidate-for-confirmation');
 assert.equal(select(...fixture('draw-90',31,40)).verdict,'hold');
 assert.equal(select(...fixture('draw-90',24,25)).verdict,'hold');
});
test('rejects frame generation and missing attestation',()=>{
 assert.throws(()=>select(...fixture('fg')),/FG/);
 const [m,g]=fixture();m.visualUpgradeVerified=false;assert.throws(()=>select(m,g),/visually/);
 m.visualUpgradeVerified=true;m.frameGenerationDisabled=false;assert.throws(()=>select(m,g),/Attest/);
});
test('rejects mismatched build, duplicate run and missing clean exit',()=>{
 for(const edit of [r=>r.build='other',r=>r.clean=false,r=>r.key='city/baseline/0',r=>r.trial.context='c'.repeat(64)]){
  const [m,g]=fixture();edit(g[1].candidate[2]);assert.throws(()=>select(m,g),/Mixed|Duplicate|clean exit/);
 }
});
test('rejects incomplete, over-budget or dropped-draw samples; holds tail regression',()=>{
 for(const edit of [r=>r.exact=false,r=>r.drops=1,r=>r.min=-1,r=>r.low=null]){
  const [m,g]=fixture();edit(g[0].candidate[0]);assert.throws(()=>select(m,g),/unsafe sample/);
 }
 const [m,g]=fixture();g[0].candidate[0].p99=60;assert.equal(select(m,g).verdict,'hold');
});

test('rejects copied launch evidence, runtime FG and different route boundaries',()=>{
  for (const [change,reason] of [
    [(g)=>{g[1].candidate[2].launchId=g[0].candidate[0].launchId},/Duplicate/],
    [(g)=>{g[1].candidate[2].fgVerified=false},/FG/],
    [(g)=>{g[1].candidate[2].routeSkip=35},/boundaries/],
  ]) {const [m,g]=fixture();change(g);assert.throws(()=>select(m,g),reason);}
});


test('normalized timing digests ignore filenames, IDs and window boundaries',()=>{
  const wrap=values=>({raw:{values}});
  assert.equal(timingDigest([wrap([1,23]),wrap([45])]),timingDigest([wrap([1,23,45])]));
  assert.notEqual(timingDigest([wrap([1,23,45])]),timingDigest([wrap([12,3,45])]));
});
test('rejects regenerated IDs on duplicate evidence, uneven counts and locked quality',()=>{
  for(const [edit,reason] of [
    [(m,g)=>{g[1].candidate[0].evidenceDigest=g[0].baseline[0].evidenceDigest},/normalized/],
    [(m,g)=>{g[1].candidate[0].routeDigest=g[0].baseline[0].routeDigest},/normalized/],
    [(m,g)=>{g[0].candidate.pop();g[0].candidate.push({...g[0].candidate[0],key:'extra',launchId:'c'.repeat(56),evidenceDigest:'c'.repeat(64),routeDigest:'d'.repeat(64)});g[0].candidate.push({...g[0].candidate[0],key:'extra2',launchId:'d'.repeat(56),evidenceDigest:'d'.repeat(64),routeDigest:'e'.repeat(64)})},/Unequal/],
    [(m,g)=>{m.qualityLock=true},/tradeoff/],
    [(m,g)=>{m.allowQualityReduction=false},/tradeoff/],
  ]){const [m,g]=fixture('draw-90',24,35);edit(m,g);assert.throws(()=>select(m,g),reason);}
});
test('successful proxy comparison cannot be installed as an automatic profile',()=>{
  const result=select(...fixture());
  assert.equal(result.evidence_schema,3);assert.equal(result.installable,false);
  assert.equal(result.measurementKind,'title-present-interval-proxy');
});

test('offline log reader detects copied timings despite regenerated launch IDs',async t=>{
  const {mkdtemp,writeFile,rm}=await import('node:fs/promises');
  const {tmpdir}=await import('node:os');
  const {join}=await import('node:path');
  const dir=await mkdtemp(join(tmpdir(),'wine-evidence-'));
  t.after(()=>rm(dir,{recursive:true,force:true}));
  const [m]=fixture();m.scenes=[];
  let seq=0;
  async function make(candidate,route,i,copied=false){
    const tag=String(++seq).padStart(56,'0');
    const dt=(candidate==='baseline'?25000:28000)+(copied?0:seq);
    const n=201,values=Array(n).fill(dt).join(',');
    const sample=`Wine calibration runtime: fg_or_nr=0\ncard memory summary min_headroom_mb=500 level=0\nframe report v1: dropped=0 hitch_ms=65 samples_us=[${values}]\ntimes between presents over ${n} frames: shortest 25 ms, median 25, 95th percentile 28, 99th 28, longest 28; total interval ${n*dt} us\n`;
    const log=`[launcher] Play • test\nVODKA-BUILD-ID:dev19-test;\n[launcher] Wine Dev19 session: id=${tag}\n[launcher] Wine Dev18 calibration: context=${context} adapter=${adapter} candidate=${candidate} target=30\n${sample.repeat(26)}[launcher] Wine Dev18 calibration end: context=${context} candidate=${candidate} clean=1\n`;
    const name=`${route}-${candidate}-${i}.log`;
    await writeFile(join(dir,name),log);
    return {log:name,session:1,skip:30,seconds:90};
  }
  for(const scene of ['city','night']){
    const group={scene,seconds:90,baseline:[],candidate:[]};
    for(let i=0;i<3;i++){
      group.baseline.push(await make('baseline',scene,i));
      group.candidate.push(await make(m.candidate,scene,i));
    }m.scenes.push(group);
  }
  const result=await calibrate(m,dir);assert.equal(result.verdict,'candidate-for-confirmation');assert.equal(result.installable,false);
  for(const group of m.scenes)for(let i=0;i<3;i++){
    group.baseline[i]=await make('baseline',group.scene,i,true);
    group.candidate[i]=await make(m.candidate,group.scene,i,true);
  }
  await assert.rejects(calibrate(m,dir),/Duplicate or missing normalized/);
});

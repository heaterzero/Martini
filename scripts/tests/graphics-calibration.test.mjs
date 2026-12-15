// SPDX-License-Identifier: GPL-3.0-or-later
import {test} from 'node:test';
import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {select} from '../../tools/Graphics-Calibration.mjs';
const context='a'.repeat(64), adapter='b'.repeat(70);
function fixture(candidate='series-x',a=40,b=35){
  const manifest={candidate,matchedRouteVerified:true,actualSettingsVerified:true,frameGenerationDisabled:true,visualQualityVerified:true,visualUpgradeVerified:true};
  const make=(scene,candidate,fps)=>Array.from({length:3},(_,i)=>({key:`${scene}/${candidate}/${i}`,launchId:createHash('sha256').update(`${scene}/${candidate}/${i}`).digest('hex').slice(0,56),fgVerified:true,routeSkip:30,routeSeconds:90,start:30e6,build:'dev18-test',trial:{context,adapter,candidate,target:30},clean:true,exact:true,bad:0,fps,low:fps-4,p99:1000/(fps-4),perMin:0,min:500,pressure:0,drops:0,duration:90,limit:65}));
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

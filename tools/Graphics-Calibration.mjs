// SPDX-License-Identifier: GPL-3.0-or-later
// Opt-in, offline recommendation from separate native-FPS runs. No write to
// settings or saves. A local profile is a user attestation, not signed proof.
import {readFile,realpath} from 'node:fs/promises';
import {openAsBlob} from 'node:fs';
import {createHash} from 'node:crypto';
import {resolve,dirname} from 'node:path';
import {pathToFileURL} from 'node:url';
import vm from 'node:vm';
const upgrades=new Set(['series-x','rr']);
const reductions=new Set(['sun-medium','local-medium','reflection-medium','draw-90']);
const candidates=new Set([...upgrades,...reductions]);
// Exclude identifiers, paths, route labels, dates and formatting. Use the
// ordered interval sequence itself to catch a copied session even if the
// launcher ID or trial labels have been changed. This is not authentication.
export function timingDigest(windows){
  const h=createHash('sha256');
  for(const w of windows) {
    if(!w.raw) throw Error('Missing raw measurement for session digest.');
    for(const dt of w.raw.values) h.update(String(dt)+',');
  }
  return h.digest('hex');
}
export function select(manifest,groups,at=Math.floor(Date.now()/1000)){
  if(manifest?.matchedRouteVerified!==true||manifest.actualSettingsVerified!==true||manifest.frameGenerationDisabled!==true||manifest.visualQualityVerified!==true)
    throw Error('Attest matching routes, actual applied settings, FG off, and visual correctness.');
  if(!candidates.has(manifest.candidate))throw Error('Unknown candidate or FG is not eligible for a native-FPS profile.');
  if(upgrades.has(manifest.candidate)&&manifest.visualUpgradeVerified!==true)throw Error('A quality upgrade must be visually confirmed.');
  if(!Array.isArray(groups)||groups.length<2||groups.length>8||new Set(groups.map(g=>String(g.scene).trim().toLowerCase())).size!==groups.length)throw Error('Use 2–8 distinct representative scenes.');
  if(reductions.has(manifest.candidate)&&(manifest.allowQualityReduction!==true||manifest.qualityLock!==false))
    throw Error('Explicit visual tradeoff permission and unlocked quality are required.');
  let context,adapter,target,build;
  const all=new Set(), ids=new Set(), digests=new Set(), routeDigests=new Set(), summaries=[];
  for(const g of groups){
    for(const [expected,runs] of [['baseline',g.baseline],[manifest.candidate,g.candidate]]){
      if(!Array.isArray(runs)||runs.length<3||runs.length>12)throw Error('Each scene needs 3–12 complete runs for both configurations.');
      for(const r of runs){
        const t=r.trial;
        if(typeof r.key!=='string'||all.has(r.key))throw Error('Duplicate or unknown log session.');
        all.add(r.key);
        if(typeof r.launchId!=='string'||! /^[a-f0-9]{56}$/.test(r.launchId)||ids.has(r.launchId))throw Error('Duplicate or unknown launch ID. Dev19 logs are required.');
        ids.add(r.launchId);
        for(const [digest,set] of [[r.evidenceDigest,digests],[r.routeDigest,routeDigests]]){
          if(typeof digest!=='string'||! /^[a-f0-9]{64}$/.test(digest)||set.has(digest))throw Error('Duplicate or missing normalized timing evidence.');
          set.add(digest);
        }
        if(r.fgVerified!==true)throw Error('Runtime FG/NR state is active, missing or contradictory.');
        if(!t||!r.clean||t.candidate!==expected||!r.build||!/^([a-f0-9]{64})$/.test(t.context)||!/^([a-f0-9:]{70})$/.test(t.adapter)||![30,45,60].includes(t.target))throw Error('Missing/mismatched trial marker or clean exit.');
        context??=t.context;adapter??=t.adapter;target??=t.target;build??=r.build;
        if(t.context!==context||t.adapter!==adapter||t.target!==target||r.build!==build)throw Error('Mixed build, hardware, configuration or target.');
        if(!r.exact||r.bad||![r.fps,r.low,r.p99,r.perMin,r.min,r.pressure,r.drops,r.duration,r.limit].every(Number.isFinite)||r.duration<65||r.fps<=0||r.low<=0||r.p99<=0||r.perMin<0||r.min<0||r.pressure<0||r.drops!==0||r.limit<=0)throw Error('Incomplete or unsafe sample: require complete native timings, zero dropped draws, and nonnegative VRAM headroom.');
      }
    }
    const a=g.baseline,b=g.candidate,allRuns=[...a,...b];
    if(a.length!==b.length)throw Error('Unequal baseline and candidate repetition counts.');
    if(!allRuns.every(r=>Number.isFinite(r.routeSkip)&&Number.isFinite(r.routeSeconds)&&r.routeSkip>=0&&r.routeSeconds>=65&&r.routeSeconds<=600&&r.routeSkip===allRuns[0].routeSkip&&r.routeSeconds===allRuns[0].routeSeconds))throw Error('Measured route boundaries differ.');
    if(!allRuns.every(r=>r.limit===allRuns[0].limit))throw Error('Hitch thresholds differ.');
    const min=(rs,k)=>Math.min(...rs.map(r=>r[k])),max=(rs,k)=>Math.max(...rs.map(r=>r[k]));
    const median=(rs,k)=>{const xs=rs.map(r=>r[k]).sort((x,y)=>x-y);return (xs[Math.floor((xs.length-1)/2)]+xs[Math.floor(xs.length/2)])/2};
    const fpsFloor=target*.98;
    const qualitySafe=min(b,'fps')>=fpsFloor&&min(b,'low')>=target*.8&&max(b,'p99')<=1500/target&&max(b,'pressure')<=max(a,'pressure')&&max(b,'perMin')<=max(a,'perMin');
    if(!qualitySafe)return {verdict:'hold',reason:`${g.scene}: candidate missed target, tail, memory or hitch gates.`};
    if(reductions.has(manifest.candidate)&&(median(a,'fps')>=fpsFloor||min(b,'fps')<=max(a,'fps')||median(b,'low')<median(a,'low')||median(b,'p99')>median(a,'p99')))
      return {verdict:'hold',reason:`${g.scene}: lowering visual quality was unnecessary or the candidate did not win beyond repeat ranges.`};
    summaries.push({scene:g.scene,baselineFpsMedian:median(a,'fps'),candidateFpsMedian:median(b,'fps'),candidateWorstRunFps:min(b,'fps'),candidateWorstLow:min(b,'low'),candidateWorstP99:max(b,'p99'),baselineRuns:a.length,candidateRuns:b.length,candidateMinHeadroom:min(b,'min'),candidateMaxPressure:max(b,'pressure'),baselineMaxPressure:max(a,'pressure'),candidateMaxHitches:max(b,'perMin'),baselineMaxHitches:max(a,'perMin'),routeSkip:a[0].routeSkip,routeSeconds:a[0].routeSeconds,measuredStarts:allRuns.map(r=>r.start/1e6),measuredDurations:allRuns.map(r=>r.duration),runs:allRuns.map(r=>({candidate:r.trial.candidate,launchId:r.launchId,evidenceDigest:r.evidenceDigest,routeDigest:r.routeDigest,frames:r.frames,fps:r.fps,low:r.low,p95:r.p95,p99:r.p99,worst:r.worst,perMin:r.perMin,minHeadroom:r.min,pressure:r.pressure,edgeBeforeUs:r.edgeBeforeUs,edgeAfterUs:r.edgeAfterUs,duration:r.duration}))});
  }
  return {version:1,evidence_schema:3,context,candidate:manifest.candidate,target,created_at:at,verdict:'candidate-for-confirmation',build,summaries,installable:false,measurementKind:'title-present-interval-proxy',note:'Advisory only. Effective runtime state and frame IDs are not proven by these logs. Automatic reuse is disabled in this checkpoint.'};
}
export async function calibrate(manifest,base){
  const html=await readFile(new URL('./Frame-Report.html',import.meta.url),'utf8');
  const code=html.match(/<script id="engine">([\s\S]*?)<\/script>/)?.[1];
  if(!code)throw Error('Missing frame report engine.');
  const {loadLog,measureRoute}=vm.runInNewContext(code+'\n;({loadLog,measureRoute})',{TextDecoder});
  if(!Array.isArray(manifest.scenes)||manifest.scenes.length<2||manifest.scenes.length>8)throw Error('Supply 2–8 scenes.');
  const readGroup=async(group,seconds)=>{
    if(!Array.isArray(group)||group.length<3||group.length>12)throw Error('Each group needs 3–12 runs.');
    return Promise.all(group.map(async r=>{
      if(typeof r.log!=='string'||!Number.isSafeInteger(r.session)||r.session<1||!Number.isFinite(r.skip)||r.skip<0||r.seconds!==seconds)throw Error('Invalid log selection or mismatched duration.');
      const path=await realpath(resolve(base,r.log));
      const run=(await loadLog(await openAsBlob(path)))[r.session-1];
      if(!run)throw Error('Session not found.');
      const data=measureRoute(run,r.skip,seconds);
      const evidenceDigest=timingDigest(run.windows);
      const routeDigest=timingDigest([{raw:{values:data.values}}]);
      delete data.values;
      return {...data,key:JSON.stringify([path.toLowerCase(),r.session]),launchId:run.launchId,evidenceDigest,routeDigest,fgVerified:true,routeSkip:r.skip,routeSeconds:seconds,build:run.id,trial:run.graphicsTrial,clean:run.graphicsClean===true};
    }));
  };
  const groups=[];
  for(const s of manifest.scenes){
    if(typeof s.scene!=='string'||!s.scene.trim()||s.scene.length>100||!Number.isFinite(s.seconds)||s.seconds<65||s.seconds>600)throw Error('Name each scene and select a 65–600s route.');
    groups.push({scene:s.scene,baseline:await readGroup(s.baseline,s.seconds),candidate:await readGroup(s.candidate,s.seconds)});
  }
  return select(manifest,groups);
}
if(process.argv[1]&&import.meta.url===pathToFileURL(resolve(process.argv[1])).href){
  (async()=>{if(!process.argv[2])throw Error('Usage: node tools/Graphics-Calibration.mjs manifest.json');
    const p=resolve(process.argv[2]);const result=await calibrate(JSON.parse(await readFile(p,'utf8')),dirname(p));
    console.log(JSON.stringify(result,null,2));if(result.verdict==='hold')process.exitCode=2;
  })().catch(e=>{console.error(e.message);process.exitCode=1});
}

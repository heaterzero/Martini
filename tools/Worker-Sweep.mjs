// SPDX-License-Identifier: GPL-3.0-or-later
// Offline selection; no automatic modification of game settings or saves.
import {readFile} from 'node:fs/promises';
import {resolve,dirname} from 'node:path';
import {pathToFileURL} from 'node:url';
import {evaluateManifest} from './Benchmark.mjs';
import {validateProfile} from '../launcher/src/stabilityProfiles.ts';

export async function sweep(manifest,base,evaluate=evaluateManifest) {
  if (manifest?.matchedSettingsVerified!==true || manifest.frameGenerationDisabled!==true ||
      manifest.visualQualityVerified!==true || manifest.profileMeasurementsVerified!==true)
    throw Error('Confirm matching route, settings, native FPS (FG off), visual correctness and measured profiles.');
  const groups=manifest.groups;
  if (!Array.isArray(groups)||groups.length<2||groups.length>8) throw Error('Supply 2–8 worker-count groups.');
  const seen=new Set(), counts=new Set();
  let duration;
  const profiles=groups.map(group=>{
    const p=validateProfile(group?.profile);
    if(!p||p.adaptiveQuality||!p.frameTiming||counts.has(p.translatorWorkers)||!Array.isArray(group.runs)||group.runs.length<3)
      throw Error('Each worker count needs a distinct valid profile, frame timing, no adaptive quality, and at least three runs.');
    counts.add(p.translatorWorkers);
    for(const r of group.runs){
      if(typeof r?.log!=='string'||!Number.isSafeInteger(r.session)||r.session<1||!Number.isFinite(r.seconds)||r.seconds<=0)
        throw Error('Invalid log session or duration.');
      duration ??= r.seconds;
      if(r.seconds!==duration) throw Error('All route durations must match.');
      const key=JSON.stringify([resolve(base,r.log).toLowerCase(),r.session]);
      if(seen.has(key)) throw Error('A log session was selected more than once.');
      seen.add(key);
    }
    return p;
  });
  if(profiles.some(p=>Object.keys(p).some(k=>k!=='translatorWorkers'&&p[k]!==profiles[0][k])))
    throw Error('Only the translator worker count may vary.');
  const comparisons=[], wins=Array(groups.length).fill(0);
  for(let i=0;i<groups.length;i++) for(let j=i+1;j<groups.length;j++){
    const result=await evaluate({...manifest,baseline:groups[i].runs,candidate:groups[j].runs,
      baselineProfile:profiles[i],candidateProfile:profiles[j]},base);
    const sameBuild=result.baselineBuilds?.length===1&&result.candidateBuilds?.length===1&&
      !!result.baselineBuilds[0]&&result.baselineBuilds[0]===result.candidateBuilds[0];
    // A loss due to quality, pressure, or dropped draws must not be treated as
    // a positive performance win. Require the identical strict rule in both directions.
    const verdict=result.recommendation?.verdict;
    if(sameBuild&&verdict==='candidate-for-confirmation'&&result.tuning?.profile?.translatorWorkers===profiles[j].translatorWorkers) wins[j]++;
    else if(sameBuild&&verdict==='retain-baseline'){
      const reverse=await evaluate({...manifest,baseline:groups[j].runs,candidate:groups[i].runs,
        baselineProfile:profiles[j],candidateProfile:profiles[i]},base);
      if(reverse.recommendation?.verdict==='candidate-for-confirmation'&&reverse.tuning?.profile?.translatorWorkers===profiles[i].translatorWorkers) wins[i]++;
    }
    comparisons.push({baseline:profiles[i].translatorWorkers,candidate:profiles[j].translatorWorkers,sameBuild,verdict,metrics:result.difference});
  }
  const index=wins.findIndex(n=>n===groups.length-1);
  if(index<0) return {recommendation:{verdict:'hold',reason:'No worker count strictly outperformed every alternative. Retain existing settings.'},tuning:null,comparisons};
  const verdict='candidate-for-confirmation';
  return {recommendation:{verdict,reason:'One worker count beat every alternative under the matched benchmark gate. Confirm another representative route.'},
    tuning:{version:1,verdict,profile:profiles[index]},comparisons};
}
if(process.argv[1]&&import.meta.url===pathToFileURL(resolve(process.argv[1])).href){
  (async()=>{if(!process.argv[2])throw Error('Usage: node tools/Worker-Sweep.mjs worker-sweep.json');
    const file=resolve(process.argv[2]); console.log(JSON.stringify(await sweep(JSON.parse(await readFile(file,'utf8')),dirname(file)),null,2));
  })().catch(e=>{console.error(e.message);process.exitCode=1});
}

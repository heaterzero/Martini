// SPDX-License-Identifier: GPL-3.0-or-later
import { openAsBlob } from 'node:fs';
import { readFile, realpath, stat } from 'node:fs/promises';
import { resolve, dirname } from 'node:path';
import { pathToFileURL } from 'node:url';
import vm from 'node:vm';
import { validateProfile } from '../launcher/src/stabilityProfiles.ts';

export function summarize(runs) {
  if (!Array.isArray(runs) || runs.length < 3) throw Error('At least three measured runs are required per group.');
  if (runs.some(r => !r || !Number.isFinite(r.duration) || r.duration <= 0 || !Number.isFinite(r.fps) || r.fps <= 0)) throw Error('Invalid run metrics.');
  const metric = key => {
    const xs = runs.map(r => r[key]);
    if (!xs.every(Number.isFinite)) return null;
    xs.sort((a,b)=>a-b);
    const middle = Math.floor(xs.length/2);
    return { median: xs.length%2 ? xs[middle] : (xs[middle-1]+xs[middle])/2, min: xs[0], max: xs.at(-1) };
  };
  return Object.fromEntries(['fps','low','p99','worst','perMin','hitches65PerMin','hitches100PerMin',
    'min','pressure','drops','clamped','kept'].map(k=>[k,metric(k)]));
}
// Independent counters can overlap. Summaries are clues, not exclusive wall-clock attribution.
const hitchFields=['present_ms','dlssfg_ms','prep_ms','pre_prep_ms','gpu_wait_ms','thin_wait_ms','reflex_ms','frame_wait_ms','heapfeed_ms','pso_wait_ms','copies_ms','copyback_ms'];
export function hitchBreakdown(runs) {
  const events=runs.flatMap(r=>Array.isArray(r.events)?r.events:[]);
  const result={};
  for (const key of hitchFields) {
    const values=events.map(e=>e.f?.[key]).filter(v=>Number.isFinite(v)&&v>=0).sort((a,b)=>a-b);
    if(values.length) result[key]={samples:values.length, events:events.length, median:values[Math.floor((values.length-1)/2)], maximum:values.at(-1)};
  }
  return result;
}
export function compare(a,b) {
  const A=summarize(a),B=summarize(b);
  const comparable = [...a,...b].every(r => Number.isFinite(r.limit) && r.limit > 0 && r.limit === a[0].limit);
  if(!comparable) { A.perMin=null; B.perMin=null; }
  const delta=Object.fromEntries(Object.keys(A).map(k=>[k,A[k] && B[k] ? B[k].median-A[k].median:null]));
  const all = [...a,...b];
  const gpuModels = [...new Set(all.map(r=>r.gpuModel).filter(Boolean))];
  const graphicsIssue = gpuModels.length>1 ? 'The sessions used different GPU models.' :
    all.find(r=>r.graphicsIssue)?.graphicsIssue ?? null;
  const longest = Math.max(...all.map(r=>r.duration));
  const evidenceComplete = !graphicsIssue && comparable && all.every(r=>r.exact === true && r.bad === 0 &&
    r.timingVerified === true && Number.isSafeInteger(r.frames) && r.frames >= 100 &&
    r.duration >= longest * 0.85);
  return { baseline:A, candidate:B, difference:delta, evidenceComplete, gpuModels, graphicsIssue,
    hitchThresholdMs:comparable?a[0].limit:null, hitchBreakdown:comparable?{baseline:hitchBreakdown(a),candidate:hitchBreakdown(b)}:null };
}
// Both promotion paths and direct profile export must have measured safety data.
function safeEvidence(result) {
  const { baseline: a, candidate: b } = result;
  const valid = m => m && [m.min,m.median,m.max].every(Number.isFinite) &&
    m.min >= 0 && m.min <= m.median && m.median <= m.max;
  return result.evidenceComplete === true &&
    Number.isFinite(result.hitchThresholdMs) && result.hitchThresholdMs > 0 &&
    [a,b].every(r=>['fps','low','p99','perMin','drops','min','pressure'].every(k=>valid(r[k])) &&
      r.fps.min > 0 && r.low.min > 0 && r.p99.min > 0 && r.drops.max === 0);
}
// A conservative suggestion only. Reject an obvious regression; do not
// call overlapping repeat ranges a win or silently change game settings.
export function recommendation(result, qualityVerified = false) {
  if (result.graphicsIssue) return { verdict: 'hold', reason: result.graphicsIssue };
  if (qualityVerified !== true) return { verdict: 'hold', reason: 'Visual quality and matched-route verification required.' };
  const { baseline: a, candidate: b } = result;
  const fields = ['fps','low','p99','perMin'];
  if (!fields.every(k => a[k] && b[k])) return { verdict: 'hold', reason: 'Complete FPS, low, p99 and matched hitch metrics required.' };
  if (a.drops && b.drops && b.drops.max > 0 && b.drops.max > a.drops.max)
    return { verdict: 'retain-baseline', reason: 'Candidate introduced or increased dropped draws.' };
  if (a.pressure && b.pressure && b.pressure.min > a.pressure.max)
    return { verdict: 'retain-baseline', reason: 'Candidate increased texture pressure beyond observed repeat ranges.' };
  if (!safeEvidence(result))
    return { verdict: 'hold', reason: 'Complete comparable timing, zero observed drops, nonnegative budget headroom and texture pressure are required in both groups.' };
  if (b.pressure.max > a.pressure.max)
    return { verdict: 'hold', reason: 'Candidate texture pressure exceeded the baseline maximum.' };
  if (b.fps.max < a.fps.min || b.low.max < a.low.min || b.p99.min > a.p99.max || b.perMin.min > a.perMin.max)
    return { verdict: 'retain-baseline', reason: 'At least one candidate metric regressed beyond observed repeat ranges.' };
  const pacingNotWorse = b.low.median >= a.low.median && b.p99.median <= a.p99.median && b.perMin.median <= a.perMin.median;
  if (b.fps.min > a.fps.max && pacingNotWorse)
    return { verdict: 'candidate-for-confirmation', reason: 'Native FPS improved beyond observed repeat ranges without median pacing regressions. Confirm with another scene.' };
  // Recognize a real pacing improvement even when throughput is unchanged.
  // Require observed safety metrics on both sides; missing is not zero.
  const pacingImproved = b.low.min > a.low.max || b.p99.max < a.p99.min || b.perMin.max < a.perMin.min;
  if (pacingImproved && pacingNotWorse && b.fps.median >= a.fps.median)
    return { verdict: 'candidate-for-confirmation', reason: 'Pacing improved beyond observed repeat ranges without median FPS or other pacing regressions. Confirm with another scene.' };
  return { verdict: 'hold', reason: 'No unambiguous performance improvement; repeat or investigate tradeoffs.' };
}
// Select exactly one experimentally varied policy. The manifest's explicit
// confirmation is a user attestation, not a measurement of visual quality.
// Do not emit a usable tuning profile from mixed builds or incomplete evidence.
export function tuningProfile(result, manifest) {
  if (manifest.profileMeasurementsVerified !== true || manifest.visualQualityVerified !== true ||
      manifest.matchedSettingsVerified !== true || manifest.frameGenerationDisabled !== true ||
      !safeEvidence(result) || result.candidate.pressure.max > result.baseline.pressure.max) return null;
  const a = validateProfile(manifest.baselineProfile), b = validateProfile(manifest.candidateProfile);
  if (!a || !b || a.adaptiveQuality || b.adaptiveQuality || a.frameTiming !== b.frameTiming || a.gpuTiming !== b.gpuTiming) return null;
  if (Object.keys(a).filter(k => a[k] !== b[k]).length !== 1) return null;
  const builds = [...(result.baselineBuilds ?? []), ...(result.candidateBuilds ?? [])];
  if (builds.length !== 2 || !builds[0] || builds[0] !== builds[1]) return null;
  const verdict = recommendation(result, true).verdict;
  if (verdict !== 'candidate-for-confirmation' && verdict !== 'retain-baseline') return null;
  return { version: 1, verdict, profile: verdict === 'candidate-for-confirmation' ? b : a };
}
// Explicit attestation is necessary but not proof. Do not automatically
// recommend a candidate from mixed build groups or unverified quality/FG.
export function matchedRecommendation(result, manifest) {
  if (manifest.matchedSettingsVerified !== true || manifest.frameGenerationDisabled !== true)
    return { verdict: 'hold', reason: 'Confirm matched settings/route and frame generation disabled for both groups.' };
  if (![result.baselineBuilds, result.candidateBuilds].every(b => Array.isArray(b) && b.length === 1 && typeof b[0] === 'string' && b[0].trim()))
    return { verdict: 'hold', reason: 'Each group must contain one identified build.' };
  return recommendation(result, manifest.visualQualityVerified);
}
// A release comparison is descriptive unless all three identified builds
// use a matched native case and pass the existing conservative evidence gate.
// Attestations do not replace visual review or GPU profiling.
export function releaseComparison(baseline, upstream, candidate, manifest) {
  const ids = group => [...new Set(group.map(r=>r.build))];
  const local = {...compare(baseline,candidate),baselineBuilds:ids(baseline),candidateBuilds:ids(candidate)};
  const stock = {...compare(upstream,candidate),baselineBuilds:ids(upstream),candidateBuilds:ids(candidate)};
  const mixedGpu = new Set([...local.gpuModels,...stock.gpuModels]).size>1;
  if (mixedGpu || local.graphicsIssue || stock.graphicsIssue) {
    const hold = {verdict:'hold',reason:mixedGpu?'The sessions used different GPU models.':local.graphicsIssue||stock.graphicsIssue};
    return {baseline:{...local,recommendation:hold},upstream:{...stock,recommendation:hold},recommendation:hold};
  }
  const expected = manifest.releaseCase;
  const groups = [ids(baseline),ids(upstream),ids(candidate)];
  const identities = groups.map(g=>g[0]);
  const distinct = groups.every(g=>g.length===1 && typeof g[0]==='string' && g[0].trim()!=='' && g[0]!=='unknown')
    && new Set(identities).size === 3;
  const dimensions = ['1920x1080','2560x1440','3840x2160'];
  const validCase = expected &&
    ['series-s','series-x'].includes(expected.profile) &&
    dimensions.includes(expected.resolution) && expected.internalResolution===expected.resolution &&
    ['cold','warm'].includes(expected.cacheState) &&
    ['hardware','driver'].every(k=>typeof expected[k]==='string'&&expected[k].trim()) &&
    distinct && ['baselineBuild','upstreamBuild','candidateBuild'].every((k,i)=>expected[k]===identities[i]);
  const attestations = ['nativeResolutionVerified','frameGenerationDisabled','frameWarpDisabled','stockRuntimesVerified',
    'modsDisabled','matchedSettingsVerified','visualQualityVerified'].every(k=>manifest[k]===true);
  if (!validCase || !attestations) {
    const hold = {verdict:'hold',reason:'Confirm three distinct build IDs, a matched native-resolution case, stock runtimes, no FG/warp/mods and reviewed visual quality.'};
    return {baseline:{...local,recommendation:hold},upstream:{...stock,recommendation:hold},recommendation:hold};
  }
  local.recommendation = matchedRecommendation(local,manifest);
  stock.recommendation = matchedRecommendation(stock,manifest);
  const verdicts = [local.recommendation.verdict,stock.recommendation.verdict];
  const recommendation = verdicts.includes('retain-baseline') ?
    {verdict:'retain-baseline',reason:'A comparison regressed against an identified reference.'} :
    verdicts.every(v=>v==='candidate-for-confirmation') ?
      {verdict:'candidate-for-confirmation',reason:'Both matched comparisons passed the evidence gate for this case; confirm other cases and actual GPU performance before release.'} :
      {verdict:'hold',reason:'Both reference comparisons need complete, unambiguous evidence before promotion.'};
  return {baseline:local,upstream:stock,recommendation};
}

export async function evaluateManifest(manifest, base) {
  if(typeof manifest.scene!=='string' || !manifest.scene.trim()) throw Error('Specify the matched scene in benchmark.json.');
  const html=await readFile(new URL('./Frame-Report.html',import.meta.url),'utf8');
  const code=html.match(/<script id="engine">([\s\S]*?)<\/script>/)?.[1];
  if(!code) throw Error('Missing report parser.');
  const {loadLog,aggregate,measureRoute}=vm.runInNewContext(code+'\n;({loadLog,aggregate,measureRoute})',{TextDecoder});
  const seen=new Set();
  const readGroup=async group=>{
    if(!Array.isArray(group)||group.length<3) throw Error('Provide at least three distinct sessions in each group.');
    const runs=[];
    for(const r of group){
      if(typeof r.log!=='string'||!Number.isSafeInteger(r.session)||r.session<1||!Number.isFinite(r.skip)||r.skip<0||!Number.isFinite(r.seconds)||r.seconds<=0) throw Error('Each run needs log, 1-based session, skip and seconds.');
      const log=await realpath(resolve(base,r.log));
      const info=await stat(log,{bigint:true});
      if(!info.isFile()) throw Error('Expected a benchmark log file: '+log);
      // Realpath catches aliases and symlinks; device/inode also catches hardlinks.
      // Fall back to the canonical path where the filesystem cannot expose an ID.
      const identity=info.ino!==0n ? ['file',String(info.dev),String(info.ino)] :
        ['path',process.platform==='win32'?log.toLowerCase():log];
      const key=JSON.stringify([identity,r.session]);
      if(seen.has(key)) throw Error('A log session was selected more than once.');
      seen.add(key);
      const sessions=await loadLog(await openAsBlob(log));
      const s=sessions[r.session-1];
      if(!s) throw Error('Session not found: '+log+' #'+r.session);
      const a=aggregate(s,r.skip,r.seconds);
      if(!a || a.duration < r.seconds*.85) throw Error('Insufficient complete windows for requested route: '+log);
      if(a.bad) throw Error('Malformed or incomplete timing record: '+log);
      // Keep descriptive results for legacy logs, but only promote with verified
      // route coverage, raw positive intervals and explicit native-mode evidence.
      let measured;
      try { measured=measureRoute(s,r.skip,r.seconds); } catch { /* incomplete evidence: hold */ }
      runs.push(measured ? {...measured,events:a.events,clamped:a.clamped,kept:a.kept,build:s.id,timingVerified:true}
        : {...a,build:s.id,timingVerified:false});
    }
    return runs;
  };
  const a=await readGroup(manifest.baseline),b=await readGroup(manifest.candidate);
  const hasUpstream = Object.hasOwn(manifest,'upstream');
  const upstream = hasUpstream ? await readGroup(manifest.upstream) : null;
  const requested=[...manifest.baseline,...manifest.candidate,...(hasUpstream?manifest.upstream:[])].map(r=>r.seconds);
  if(!requested.every(v=>v===requested[0])) throw Error('Use the same requested route duration for every run.');
  const result={scene:manifest.scene,baselineBuilds:[...new Set(a.map(r=>r.build))],candidateBuilds:[...new Set(b.map(r=>r.build))], ...compare(a,b),note:'Title frame intervals, not generated FPS. Matched route/settings and visual correctness require manual verification; a difference is not proof of causation.'};
  if (hasUpstream) {
    result.releaseComparison = releaseComparison(a,upstream,b,manifest);
    result.recommendation = result.releaseComparison.recommendation;
    result.tuning = null; // Three-build validation must never export a tuning policy.
  } else {
    result.recommendation = matchedRecommendation(result, manifest);
    result.tuning = result.recommendation.verdict === "hold" ? null : tuningProfile(result, manifest);
  }
  return result;
}
async function main(path) {
  if(!path) throw Error('Usage: node tools/Benchmark.mjs benchmark.json');
  const file=resolve(path), manifest=JSON.parse(await readFile(file,'utf8'));
  process.stdout.write(JSON.stringify(await evaluateManifest(manifest,dirname(file)),null,2)+'\n');
}
if(process.argv[1] && import.meta.url===pathToFileURL(resolve(process.argv[1])).href) main(process.argv[2]).catch(e=>{console.error(e.message);process.exitCode=1});

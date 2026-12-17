// SPDX-License-Identifier: GPL-3.0-or-later
// Offline analysis of existing, truncated LARP_CARD_TIMES reports. Do not
// interpret queue sums as frame latency or missing top-N entries as zero.
import { readFile } from 'node:fs/promises';
import { pathToFileURL } from 'node:url';
// Source IDs are the program names under shaders/replace. A missing
// program may simply be outside a report's top N.
const targets = new Map([
  ['compute-dispatch:compute:2dc364df5d3278b8', 'Radiance probe lighting'],
  ['compute-dispatch:compute:34fb51b8a0312e82', 'Temporal global illumination'],
  ['compute-dispatch:compute:41d9434155880e8a', 'Reflection ray traversal'],
  ['graphics-last-stage:pixel:6539386abadf88c7', 'Foliage draws'],
]);
const header = /the card's time by what ran \(LARP_CARD_TIMES\), per frame over (\d+) frames: graphics queue ([\d.]+) ms in (\d+) kinds, compute queue ([\d.]+) ms in (\d+) kinds, ([\d.]+) marks not taken \(list full\); the heaviest as ms a frame \(stretches a frame, the longest stretch in ms\): (.*); the draws of all pipelines by their last stage's program \(the pixel program where there is one\), the heaviest thirty of (\d+) as ms a frame: (.*)$/;
const timed = /^(.+) (\d+\.\d+) \(\d+\.\d+, \d+\.\d+\)$/;
const draw = /^(.+) (\d+\.\d+)$/;
function program(name) {
  return name.match(/(?:^|\[)([a-z][a-z0-9_-]*) ([a-f0-9]{16})\]?$/i);
}
export function analyze(text, first = 1, last = Infinity) {
  if (!Number.isSafeInteger(first) || first < 1 || !(last === Infinity || Number.isSafeInteger(last)) || last < first) throw Error('Invalid line range.');
  const stats = new Map();
  const observed = new Map([...targets.keys()].map(k=>[k,[]]));
  let build = null, selectedBuild = null, session = 0, selectedSession;

  let frames = 0, windows = 0, incomplete = 0, malformed = 0;
  const lines = text.replace(/\x1b\[[0-?]*[ -/]*[@-~]/g, '').split(/\r?\n/);
  for (let i = 0; i < Math.min(lines.length,last); i++) {
    const line = lines[i];
    if (/^\[launcher\] (?:Play|Prepare Shaders|NVIDIA Shader Profile)\s+•/.test(line)) {
      session++;
      build = null;
    }
    const marker = line.match(/VODKA-BUILD-ID:([a-z0-9._-]{1,80});/i);
    if (marker) {
      session++;
      build = marker[1];
    }
    if (i < first - 1) continue;
    if (!line.includes("the card's time by what ran (LARP_CARD_TIMES)")) continue;
    const m = line.match(header);
    if (!m || !Number.isSafeInteger(+m[1]) || +m[1] <= 0 || !m.slice(2,7).every(v=>Number.isFinite(+v))) { malformed++; continue; }
    if (selectedSession!==undefined && session!==selectedSession)
      throw Error('More than one session in this selection. Choose a line range from one launch.');
    selectedSession=session;
    selectedBuild=build;
    const n = +m[1], local = new Map();
    function record(kind, name, ms) {
      const p = program(name);
      if (!p || !Number.isFinite(ms) || ms < 0) return;
      const key = `${kind}:${p[1]}:${p[2].toLowerCase()}`;
      local.set(key, (local.get(key) ?? 0) + ms);
    }
    for (const entry of m[7].split('; ')) {
      const x = entry.match(timed);
      if (!x || x[1].startsWith('draws:') || x[1].includes(' + ')) continue;
      const name = x[1].replace(/ \(compute queue\)$/, '');
      if (program(name)?.[1] === 'compute') record('compute-dispatch', name, +x[2]);
    }
    for (const entry of m[9].split('; ')) {
      const x = entry.match(draw);
      if (x) record('graphics-last-stage', x[1], +x[2]);
    }
    frames += n; windows++;
    if (+m[6] > 0) incomplete++;
    for (const [key, ms] of local) {
      observed.get(key)?.push(ms);
      const s = stats.get(key) ?? { key, observedWindows:0, observedFrames:0, reportedMs:0 };
      s.observedWindows++; s.observedFrames += n; s.reportedMs += ms*n; stats.set(key,s);
    }
  }
  if (!windows) throw Error('No valid LARP_CARD_TIMES reports in the selected line range. Enable GPU timings for a diagnostic run.');
  const ranking = [...stats.values()].map(s=>({...s, reportedContributionMsPerSelectedFrame:s.reportedMs/frames, observedMsPerFrame:s.reportedMs/s.observedFrames})).sort((a,b)=>b.reportedMs-a.reportedMs);
  const focus = [...targets].map(([key,label])=>{
    const values=observed.get(key).sort((a,b)=>a-b);
    const n=values.length;
    return {key,label,observedWindows:n,missingWindows:windows-n,
      medianWindowMs:n?(values[(n-1)>>1]+values[n>>1])/2:null,
      p95WindowMs:n?values[Math.ceil(.95*n)-1]:null};
  });
  return {build:selectedBuild, frames, windows, focus, windowsWithDroppedMarks:incomplete, malformedReports:malformed, ranking, caveat:'Top-N reports are truncated; missing entries are unknown. Contributions are observed lower bounds, subject to rounding/sampling. Last-stage timing covers whole draws, not isolated shader execution. Queue work overlaps; do not sum into frame latency. Select one gameplay session only; use Nsight Graphics for occupancy.'};
}
if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    const [path, first, last] = process.argv.slice(2);
    if (!path) throw Error('Usage: node tools/Shader-Hotspots.mjs LOG [FIRST_LINE LAST_LINE]');
    const bytes = await readFile(path);
    const text = new TextDecoder(bytes[0] === 255 && bytes[1] === 254 ? 'utf-16le' : 'utf-8').decode(bytes);
    console.log(JSON.stringify(analyze(text, first === undefined ? 1 : Number(first), last === undefined ? Infinity : Number(last)), null, 2));
  } catch (e) { console.error(e.message); process.exitCode = 1; }
}

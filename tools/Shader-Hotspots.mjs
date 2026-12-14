// SPDX-License-Identifier: GPL-3.0-or-later
// Offline analysis of existing, truncated LARP_CARD_TIMES reports. Do not
// interpret queue sums as frame latency or missing top-N entries as zero.
import { readFile } from 'node:fs/promises';
import { pathToFileURL } from 'node:url';
const header = /the card's time by what ran \(LARP_CARD_TIMES\), per frame over (\d+) frames: graphics queue ([\d.]+) ms in (\d+) kinds, compute queue ([\d.]+) ms in (\d+) kinds, ([\d.]+) marks not taken \(list full\); the heaviest as ms a frame \(stretches a frame, the longest stretch in ms\): (.*); the draws of all pipelines by their last stage's program \(the pixel program where there is one\), the heaviest thirty of (\d+) as ms a frame: (.*)$/;
const timed = /^(.+) (\d+\.\d+) \(\d+\.\d+, \d+\.\d+\)$/;
const draw = /^(.+) (\d+\.\d+)$/;
function program(name) {
  return name.match(/(?:^|\[)([a-z][a-z0-9_-]*) ([a-f0-9]{16})\]?$/i);
}
export function analyze(text, first = 1, last = Infinity) {
  if (!Number.isSafeInteger(first) || first < 1 || !(last === Infinity || Number.isSafeInteger(last)) || last < first) throw Error('Invalid line range.');
  const stats = new Map();
  let frames = 0, windows = 0, incomplete = 0, malformed = 0;
  const lines = text.replace(/\x1b\[[0-?]*[ -/]*[@-~]/g, '').split(/\r?\n/);
  for (let i = first - 1; i < Math.min(lines.length,last); i++) {
    const line = lines[i];
    if (!line.includes("the card's time by what ran (LARP_CARD_TIMES)")) continue;
    const m = line.match(header);
    if (!m || !Number.isSafeInteger(+m[1]) || +m[1] <= 0 || !m.slice(2,7).every(v=>Number.isFinite(+v))) { malformed++; continue; }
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
      const s = stats.get(key) ?? { key, observedWindows:0, observedFrames:0, reportedMs:0 };
      s.observedWindows++; s.observedFrames += n; s.reportedMs += ms*n; stats.set(key,s);
    }
  }
  if (!windows) throw Error('No valid LARP_CARD_TIMES reports in the selected line range. Enable GPU timings for a diagnostic run.');
  const ranking = [...stats.values()].map(s=>({...s, reportedContributionMsPerSelectedFrame:s.reportedMs/frames, observedMsPerFrame:s.reportedMs/s.observedFrames})).sort((a,b)=>b.reportedMs-a.reportedMs);
  return {frames, windows, windowsWithDroppedMarks:incomplete, malformedReports:malformed, ranking, caveat:'Top-N reports are truncated; missing entries are unknown. Contributions are observed lower bounds, subject to rounding/sampling. Last-stage timing covers whole draws, not isolated shader execution. Queue work overlaps; do not sum into frame latency. Select one gameplay session only; use Nsight Graphics for occupancy.'};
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

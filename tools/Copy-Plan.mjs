// SPDX-License-Identifier: GPL-3.0-or-later
// Dev 12 copy-queue diagnostics. Not GPU busy time or PCIe bus telemetry.
import { readFile } from 'node:fs/promises';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
const pattern = /Wine copy plan \(LARP_CARD_TIMES\): frames=(\d+) batches=(\d+) input_calls=(\d+) input_bytes=(\d+) output_calls=(\d+) output_bytes=(\d+)\s*$/;
export function analyzeCopyPlan(text, first=1, last=Infinity) {
  if (!Number.isSafeInteger(first) || first<1 || !(last===Infinity || Number.isSafeInteger(last)) || last<first) throw Error('Invalid line range.');
  const total={frames:0,batches:0,inputCalls:0,inputBytes:0,outputCalls:0,outputBytes:0};
  let windows=0, malformed=0;
  const lines=text.replace(/\x1b\[[0-?]*[ -/]*[@-~]/g,'').split(/\r?\n/);
  for(let i=first-1;i<Math.min(last,lines.length);i++) {
    if(!lines[i].includes('Wine copy plan (LARP_CARD_TIMES):')) continue;
    const m=lines[i].match(pattern), values=m?.slice(1).map(Number);
    if(!values || !values.every(Number.isSafeInteger) || !values[0] || !values[1] || values[5]>values[3]) { malformed++; continue; }
    for(const [index,key] of Object.keys(total).entries()) {
      total[key]+=values[index];
      if(!Number.isSafeInteger(total[key])) throw Error('Counter exceeds safe integer precision.');
    }
    windows++;
  }
  if(!windows) throw Error('No valid Dev 12 copy-plan windows. Enable GPU timing and select one gameplay session.');
  return {windows, malformed, total, inputCallsPerReportedFrame:total.inputCalls/total.frames,
    outputCallsPerReportedFrame:total.outputCalls/total.frames,
    inputMBPerReportedFrame:total.inputBytes/total.frames/1e6,
    outputMBPerReportedFrame:total.outputBytes/total.frames/1e6,
    netCallsRemoved:total.inputCalls-total.outputCalls,
    overwrittenBytesRemoved:total.inputBytes-total.outputBytes,
    caveat:'Copy-queue planner only; excludes compute scatter and other transfers. Splitting overwritten ranges can increase call count. Counts cover reported nonempty windows only; no claim of bus traffic, GPU time or FPS improvement. Select one matched route per session.'};
}
if(process.argv[1] && import.meta.url===pathToFileURL(resolve(process.argv[1])).href) {
  try {
    const [path,first,last]=process.argv.slice(2);
    if(!path) throw Error('Usage: node tools/Copy-Plan.mjs LOG [FIRST_LINE LAST_LINE]');
    const bytes=await readFile(path);
    const text=new TextDecoder(bytes[0]===255&&bytes[1]===254?'utf-16le':'utf-8').decode(bytes);
    console.log(JSON.stringify(analyzeCopyPlan(text,first===undefined?1:Number(first),last===undefined?Infinity:Number(last)),null,2));
  } catch(e) { console.error(e.message); process.exitCode=1; }
}

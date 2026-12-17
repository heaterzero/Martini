import { test } from 'node:test';
import assert from 'node:assert/strict';
import { analyze } from '../../tools/Shader-Hotspots.mjs';
const report=(n, compute, draws, lost='0.0')=>`INFO the card's time by what ran (LARP_CARD_TIMES), per frame over ${n} frames: graphics queue 5.00 ms in 3 kinds, compute queue 2.00 ms in 2 kinds, ${lost} marks not taken (list full); the heaviest as ms a frame (stretches a frame, the longest stretch in ms): ${compute}; the draws of all pipelines by their last stage's program (the pixel program where there is one), the heaviest thirty of 3 as ms a frame: ${draws}`;
const a=report(100,'compute 0123456789abcdef (compute queue) 2.000 (1.0, 2.000); draws: vertex 1111111111111111 + pixel 2222222222222222 4.000 (1.0, 4.000)','pixel 2222222222222222 4.000');
const b=report(50,'Other [compute 3333333333333333] 3.000 (1.0, 3.000)','pixel 2222222222222222 1.000','0.1');
test('weights reported contributions without treating omitted programs as measured zero',()=>{const r=analyze(a+'\n'+b); assert.equal(r.frames,150); assert.equal(r.windowsWithDroppedMarks,1); const c=r.ranking.find(x=>x.key.includes('012345')); assert.equal(c.observedMsPerFrame,2); assert.equal(c.reportedContributionMsPerSelectedFrame,200/150); assert.equal(c.observedWindows,1); assert.equal(r.ranking[0].observedMsPerFrame,3);});
test('line range isolates selected window; counts malformed records',()=>{ const r=analyze(a+'\n'+b,2,2); assert.equal(r.frames,50); assert.equal(r.ranking.length,2); assert.equal(analyze(a+'\n'+a.slice(0,110)).malformedReports,1); });
test('invalid input fails closed',()=>{assert.throws(()=>analyze('nothing')); assert.throws(()=>analyze(a,0)); assert.throws(()=>analyze(a,2,1));});

test('named shader windows preserve unknowns and combine the same program within a report',()=>{
  const one=report(10,'compute 2dc364df5d3278b8 0.125 (1.0, 0.125); compute 2dc364df5d3278b8 (compute queue) 0.375 (1.0, 0.375)','pixel 6539386abadf88c7 1.750');
  const two=report(20,'compute 2dc364df5d3278b8 1.000 (1.0, 1.000)','pixel 1111111111111111 0.250');
  const r=analyze(['VODKA-BUILD-ID:one;',one,two].join('\n'),2,3);
  assert.equal(r.build,'one');
  assert.equal(r.focus[0].medianWindowMs,0.75);
  assert.equal(r.focus[0].p95WindowMs,1);
  assert.equal(r.focus[2].medianWindowMs,null);
  assert.equal(r.focus[3].missingWindows,1);
  assert.equal(r.focus[3].medianWindowMs,1.75);
});
test('separate launches of even the same build cannot be silently combined',()=>{
  const text=['VODKA-BUILD-ID:one;',a,'VODKA-BUILD-ID:one;',b].join('\n');
  assert.throws(()=>analyze(text),/More than one session/);
  assert.equal(analyze(text,4).frames,50);
});

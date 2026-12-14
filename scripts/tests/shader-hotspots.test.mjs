import { test } from 'node:test';
import assert from 'node:assert/strict';
import { analyze } from '../../tools/Shader-Hotspots.mjs';
const report=(n, compute, draws, lost='0.0')=>`INFO the card's time by what ran (LARP_CARD_TIMES), per frame over ${n} frames: graphics queue 5.00 ms in 3 kinds, compute queue 2.00 ms in 2 kinds, ${lost} marks not taken (list full); the heaviest as ms a frame (stretches a frame, the longest stretch in ms): ${compute}; the draws of all pipelines by their last stage's program (the pixel program where there is one), the heaviest thirty of 3 as ms a frame: ${draws}`;
const a=report(100,'compute 0123456789abcdef (compute queue) 2.000 (1.0, 2.000); draws: vertex 1111111111111111 + pixel 2222222222222222 4.000 (1.0, 4.000)','pixel 2222222222222222 4.000');
const b=report(50,'Other [compute 3333333333333333] 3.000 (1.0, 3.000)','pixel 2222222222222222 1.000','0.1');
test('weights reported contributions without treating omitted programs as measured zero',()=>{const r=analyze(a+'\n'+b); assert.equal(r.frames,150); assert.equal(r.windowsWithDroppedMarks,1); const c=r.ranking.find(x=>x.key.includes('012345')); assert.equal(c.observedMsPerFrame,2); assert.equal(c.reportedContributionMsPerSelectedFrame,200/150); assert.equal(c.observedWindows,1); assert.equal(r.ranking[0].observedMsPerFrame,3);});
test('line range isolates selected window; counts malformed records',()=>{ const r=analyze(a+'\n'+b,2,2); assert.equal(r.frames,50); assert.equal(r.ranking.length,2); assert.equal(analyze(a+'\n'+a.slice(0,110)).malformedReports,1); });
test('invalid input fails closed',()=>{assert.throws(()=>analyze('nothing')); assert.throws(()=>analyze(a,0)); assert.throws(()=>analyze(a,2,1));});

import assert from 'node:assert/strict';
import test from 'node:test';
import { analyzeCopyPlan } from '../../tools/Copy-Plan.mjs';
const line=(f,b,i,ib,o,ob)=>`INFO Wine copy plan (LARP_CARD_TIMES): frames=${f} batches=${b} input_calls=${i} input_bytes=${ib} output_calls=${o} output_bytes=${ob}`;
test('copy plan totals use reported frames, not average of window averages',()=>{
  const r=analyzeCopyPlan([line(10,3,160,16000,20,12000),line(30,4,300,30000,120,30000)].join('\n'));
  assert.equal(r.windows,2); assert.equal(r.inputCallsPerReportedFrame,11.5); assert.equal(r.outputCallsPerReportedFrame,3.5);
  assert.equal(r.netCallsRemoved,320); assert.equal(r.overwrittenBytesRemoved,4000);
});
test('splits can add calls; bad records are counted, selection does not mix sessions',()=>{
  const r=analyzeCopyPlan([line(10,1,2,200,3,150),line(10,1,2,200,3,300),line(10,1,900,900,1,900)].join('\n'),1,2);
  assert.equal(r.windows,1); assert.equal(r.malformed,1); assert.equal(r.netCallsRemoved,-1);
  assert.throws(()=>analyzeCopyPlan('none'),/No valid/); assert.throws(()=>analyzeCopyPlan('none',2,1),/Invalid/);
});

import assert from 'node:assert/strict'
import test from 'node:test'
import { newAdvisor, observeMemory, observeFrame, advice } from '../src/performanceAdvisor.ts'
const mem=(cardMb,texturePressure=0)=>({cardMb,cardBudgetMb:8000,texturePressure})
const frame=(fps,p99Ms)=>({hasIntervalTotal:true,fps,frameMs:1000/fps,p99Ms})
test('memory pressure requires three successive fresh reports and expires',()=>{
 const s=newAdvisor();
 observeMemory(s,mem(7800),1000);observeMemory(s,mem(7800),2000);
 assert.equal(advice(s,2000),'collecting');observeMemory(s,mem(6000,2),3000);
 assert.equal(advice(s,3000),'memory');assert.equal(advice(s,124000),'collecting');
 observeMemory(s,mem(7800),125000);assert.equal(advice(s,125000),'collecting');
 observeMemory(s,mem(1000),126000);assert.equal(s.pressureWindows,0);
});
test('low native FPS is not a CPU/GPU diagnosis; cap changes reset evidence',()=>{
 const s=newAdvisor();for(const now of [1000,2000,3000]) observeFrame(s,frame(30,33),60,now);
 assert.equal(advice(s,3000),'below-target');observeFrame(s,frame(30,33),30,4000);assert.equal(advice(s,4000),'no-signal');
 observeFrame(s,frame(10,100),undefined,5000);assert.equal(s.lowWindows,0);assert.equal(advice(s,36000),'collecting');
});
test('tail issues require three windows; invalid, duplicate and stale inputs cannot advance the count',()=>{
 const s=newAdvisor();observeFrame(s,frame(50,60),60,1000);observeFrame(s,frame(50,60),60,1000);
 observeFrame(s,frame(NaN,60),60,2000);assert.equal(s.pacingWindows,1);
 observeFrame(s,frame(50,60),60,2000);observeFrame(s,frame(50,60),60,3000);assert.equal(advice(s,3000),'pacing');
 observeFrame(s,frame(50,20),60,4000);assert.equal(s.pacingWindows,0);
});

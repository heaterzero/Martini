import assert from 'node:assert/strict'
import test from 'node:test'
import { effectiveMotion, normalizeMotion, initMotion, setMotion, setMotionSuspended, animatePage } from '../src/motion.ts'
test('Signature preference accepts only supported values', () => {
  for (const value of ['full', 'reduced', 'off']) assert.equal(normalizeMotion(value), value)
  for (const value of [undefined, null, '', 'unknown', 7, {}]) assert.equal(normalizeMotion(value), 'full')
})
test('system preferences and hidden window take priority', () => {
  for (const value of ['full', 'reduced', 'off']) {
    assert.equal(effectiveMotion(value, false, false), value)
    assert.equal(effectiveMotion(value, true, false), 'off')
    assert.equal(effectiveMotion(value, false, true), 'off')
    assert.equal(effectiveMotion(value, true, true), 'off')
  }
})

test('page transitions are perceptible and cancel during gameplay or accessibility override', () => {
  const old = Object.fromEntries(['window','document','localStorage'].map(key=>[key,Object.getOwnPropertyDescriptor(globalThis,key)]))
  let reduced = false, cancelled = 0
  const calls = [], listeners = new Map()
  const media = { get matches() { return reduced }, addEventListener(name, fn) { listeners.set(name, fn) } }
  const doc = { hidden:false, documentElement:{dataset:{}}, addEventListener(name,fn){listeners.set(name,fn)} }
  const win = { matchMedia:()=>media }
  const storage = {getItem:()=>null,setItem(){}}
  for(const [key,value] of Object.entries({window:win,document:doc,localStorage:storage})) Object.defineProperty(globalThis,key,{value,configurable:true,writable:true})
  try {
    initMotion()
    const pane = {animate(frames,options){calls.push({frames,options});return {cancel(){cancelled++}}}}
    animatePage(pane)
    assert.equal(calls[0].options.duration,260)
    assert.equal(calls[0].frames[0].transform,'translateY(12px)')
    setMotionSuspended(true)
    assert.equal(doc.documentElement.dataset.motion,'off')
    assert.ok(cancelled>0)
    animatePage(pane)
    assert.equal(calls.length,1)
    setMotionSuspended(false)
    setMotion('reduced')
    animatePage(pane)
    assert.equal(calls.at(-1).options.duration,120)
    assert.equal(calls.at(-1).frames[0].transform,undefined)
    reduced=true;listeners.get('change')()
    animatePage(pane)
    assert.equal(calls.length,2)
    assert.equal(doc.documentElement.dataset.motion,'off')
  } finally {
    for(const [key,desc] of Object.entries(old)) { if(desc) Object.defineProperty(globalThis,key,desc); else delete globalThis[key] }
  }
})

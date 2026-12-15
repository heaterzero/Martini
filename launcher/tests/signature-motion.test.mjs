import assert from 'node:assert/strict'
import test from 'node:test'
import { effectiveMotion, normalizeMotion } from '../src/motion.ts'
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

import test from 'node:test';
import assert from 'node:assert/strict';
import { emptyProfile, importProfile, normalizeProfile, encodeProfile, pathNotices, MAX_BYTES } from '../ui/profile.mjs';
test('original profile round-trips and independent drafts do not share paths', () => {
  const a = emptyProfile(), b = emptyProfile();
  a.paths.runtime = 'D:\\Martini\\martini.exe';
  a.graphics.resolution = '3840x2160';
  assert.deepEqual(importProfile(encodeProfile(a)), a);
  assert.equal(b.paths.runtime, '');
});
test('legacy paths and supported console preferences import without modifying source', () => {
  const old = { paths: { larpExe: 'C:\\VODKA\\vodka.exe', gameDir: 'D:\\Game', dataDir: 'E:\\Saves',
    cacheDir: 'G:\\Cache', shaderReplace: 'H:\\Shaders', modsDir:'I:\\Mods', bindings:'J:\\controls.ini' },
    launch: { console: 'series-x', resolution: '2560x1440', adaptiveQuality: true, dlssInt8: 'force' } };
  const text = JSON.stringify(old);
  const parsed = importProfile(text);
  assert.equal(parsed.paths.runtime, old.paths.larpExe);
  assert.equal(parsed.paths.data, old.paths.dataDir);
  assert.equal(parsed.paths.bindings, old.paths.bindings);
  assert.deepEqual(parsed.graphics, { console:'series-x', resolution:'2560x1440' });
  assert.equal(JSON.stringify(old), text);
  assert(pathNotices(parsed).some(x=>x.includes('VODKA')));
  assert(pathNotices(parsed).some(x=>x.includes('martini.exe')));
});
test('rejects invalid schemas, malformed JSON, invalid values, excessive input and invalid paths', () => {
  for (const bad of ['{', 'null', '{}', '{"schema":2}', '{"paths":[]}', ' '.repeat(MAX_BYTES+1)]) {
    assert.throws(() => importProfile(bad));
  }
  const p=emptyProfile();
  for (const value of [null, 7, 'x\u0000y', 'x'.repeat(32768)]) {
    p.paths.game=value; assert.throws(()=>normalizeProfile(p));
  }
  p.paths.game=''; p.graphics.resolution='0x0'; assert.throws(()=>normalizeProfile(p));
});
test('malicious keys are not copied and unknown legacy settings are not activated', () => {
  const p=importProfile('{"paths":{"larpExe":"C:/Martini/martini.exe","__proto__":{"polluted":true}},"launch":{"console":"unknown","resolution":"custom","experimental":true}}');
  assert.equal(({}).polluted,undefined);
  assert.equal(p.paths.runtime,'C:/Martini/martini.exe');
  assert.equal(p.graphics.resolution,'auto');
  assert.equal(p.graphics.experimental,undefined);
});
test('path review catches shared storage without claiming native verification', () => {
  const p=emptyProfile();
  p.paths.runtime='C:/Martini/martini.exe';
  p.paths.game='D:/Game'; p.paths.data='E:/Data/'; p.paths.cache='e:\\DATA';
  assert(pathNotices(p).some(x=>x.includes('same folder')));
});
test('serialized aggregate profile cannot exceed IPC size limit', () => {
  const p=emptyProfile();
  for (const key in p.paths) p.paths[key]='x'.repeat(32767);
  assert.throws(()=>encodeProfile(p));
});

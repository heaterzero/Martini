// SPDX-License-Identifier: GPL-3.0-or-later
import {test} from 'node:test';
import assert from 'node:assert/strict';
import {existsSync} from 'node:fs';
import {mkdir,mkdtemp,writeFile,readFile,rm,symlink,realpath} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import {join,dirname} from 'node:path';
import {backup} from '../../tools/Backup-Profile.mjs';

async function fixture(t) {
  const dir=await mkdtemp(join(tmpdir(),'vodka-profile-'));
  t.after(()=>rm(dir,{recursive:true,force:true}));
  const root=join(dir,'Test-Build');
  await mkdir(join(root,'data','slot'),{recursive:true});
  await writeFile(join(root,'vodka-portable.txt'),'');
  await writeFile(join(root,'data','slot','save'),'abc');
  await writeFile(join(root,'bindings.ini'),'test');
  return root;
}

test('separate verified backups, exact saves and bindings, only inventories mods',async t=>{
  const root=await fixture(t);
  await mkdir(join(root,'mods','.disabled'),{recursive:true});
  await writeFile(join(root,'mods','worldsmith.dll'),'placeholder');
  await writeFile(join(root,'mods','.disabled','WorldSmith.dll'),'disabled');
  await writeFile(join(root,'launcher-config.json'),JSON.stringify({paths:{dataDir:join(root,'data')}}));
  await writeFile(join(root,'unrelated.log'),'never copy');
  const a=await backup(root);
  await writeFile(join(root,'data','slot','save'),'new');
  const b=await backup(root);
  assert.notEqual(a.out,b.out);
  assert.equal(await readFile(join(a.out,'data','slot','save'),'utf8'),'abc');
  assert.equal(await readFile(join(b.out,'bindings.ini'),'utf8'),'test');
  assert.equal(a.files.find(f=>f.name.endsWith('save')).sha256,'ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad');
  assert.equal(a.mods.filter(m=>m.enabledByName).length,1);
  assert.match(a.warnings.join(' '),/Multiple WorldSmith/);
  assert.ok(existsSync(join(b.out,'verified.json')));
  for(const file of ['mods','unrelated.log']) assert.ok(!existsSync(join(b.out,file)));
});

test('refuses external save roots and unmarked folders',async t=>{
  const root=await fixture(t);
  await writeFile(join(root,'launcher-config.json'),JSON.stringify({paths:{dataDir:join(root,'..','other')}}));
  await assert.rejects(backup(root),/Custom data/);
  await rm(join(root,'vodka-portable.txt'));
  await assert.rejects(backup(root),/ENOENT/);
});

test('skips no validation when a link points outside the profile',async t=>{
  const root=await fixture(t);
  await mkdir(join(root,'other'));
  await symlink(join(root,'other'),join(root,'data','alias'),process.platform==='win32'?'junction':'dir');
  await assert.rejects(backup(root),/Refusing a link/);
});

test('rejects a profile reached through a directory link, even when the destination is valid',async t=>{
  const root=await fixture(t);
  const parent=dirname(root);
  const alias=join(parent,'linked-parent');
  await symlink(await realpath(parent),alias,process.platform==='win32'?'junction':'dir');
  await assert.rejects(backup(join(alias,'Test-Build')),/Refusing a link/);
});

test('canonical and original local path spellings preserve the same data and bindings',async t=>{
  const root=await fixture(t);
  const canonical=await realpath(root);
  for(const spelling of [root,canonical]){
    await writeFile(join(root,'launcher-config.json'),JSON.stringify({paths:{dataDir:join(spelling,'data'),bindings:join(spelling,'bindings.ini')}}));
    const result=await backup(root);
    assert.equal(await readFile(join(result.out,'data','slot','save'),'utf8'),'abc');
    assert.ok(!result.warnings.some(w=>/configured bindings/.test(w)));
  }
});

// SPDX-License-Identifier: GPL-3.0-or-later
// Local, offline snapshots of the portable test copy. Never load a mod or write to the source.
import {createHash} from 'node:crypto';
import {execFileSync} from 'node:child_process';
import {constants, createReadStream, existsSync} from 'node:fs';
import {copyFile, lstat, mkdir, mkdtemp, readFile, readdir, realpath, writeFile} from 'node:fs/promises';
import {basename, dirname, join, relative, resolve, sep} from 'node:path';
import {fileURLToPath} from 'node:url';

async function sha256(file) {
  const hash = createHash('sha256');
  for await (const block of createReadStream(file)) hash.update(block);
  return hash.digest('hex');
}

async function checked(file) {
  const meta = await lstat(file);
  if (meta.isSymbolicLink() || (!meta.isFile() && !meta.isDirectory()) ||
      relative(resolve(file), await realpath(file)) !== '') {
    throw Error('Refusing a link or special file at '+file);
  }
  return meta;
}

async function inventory(root) {
  const entries = [];
  async function scan(name) {
    const file = join(root,name);
    const stat = await checked(file);
    if (stat.isDirectory()) {
      for(const part of (await readdir(file)).sort()) await scan(join(name,part));
    } else {
      entries.push({name,bytes:stat.size,modified:stat.mtimeMs});
    }
  }
  for(const name of (await readdir(root)).sort()) {
    if (/^(?:data|launcher-config\.json|bindings\.ini|controls\.ini|options\.ini)$/i.test(name)) await scan(name);
  }
  return entries;
}

async function modList(root) {
  const mods = [];
  for (const folder of ['mods',join('mods','.disabled')]) {
    const path = join(root,folder);
    if (!existsSync(path)) continue;
    if (!(await checked(path)).isDirectory()) throw Error('Expected a folder at '+path);
    for (const name of (await readdir(path)).sort()) {
      const match = name.match(/^(.+\.(?:dll|asi))(\.(?:off|disabled))?$/i);
      if(!match) continue;
      const file = join(path,name);
      if (!(await checked(file)).isFile()) continue;
      mods.push({name:match[1],path:join(folder,name),enabledByName:folder==='mods'&&!match[2],sha256:await sha256(file)});
    }
  }
  return mods;
}

export async function backup(input) {
  const root = resolve(input);
  if (basename(root).toLowerCase()!=='test-build' || !(await checked(root)).isDirectory()
      || !(await checked(join(root,'vodka-portable.txt'))).isFile()
      || !(await checked(join(root,'data'))).isDirectory()) throw Error('Expected a portable Test-Build with a data folder.');
  const before = await inventory(root);
  const warnings = [];
  const cfg = join(root,'launcher-config.json');
  if (existsSync(cfg)) {
    const {paths={},launch={}}=JSON.parse((await readFile(cfg,'utf8')).replace(/^\uFEFF/,''));
    if (paths.dataDir && relative(join(root,'data'),resolve(root,paths.dataDir))!=='') {
      throw Error('Custom data directory detected. Back up that folder separately. No snapshot created.');
    }
    if (paths.modsDir) warnings.push('Extra mods folder excluded.');
    if (paths.bindings && relative(join(root,'bindings.ini'),resolve(root,paths.bindings))!=='') warnings.push('Check the configured bindings file separately.');
    if (launch.disableNativeMods) warnings.push('Native mods are disabled in this profile.');
  }
  if (!before.some(f=>f.name.startsWith('data'+sep))) warnings.push('Local data folder contains no files.');
  const mods = await modList(root);
  if (mods.filter(m=>/^worldsmith\.dll$/i.test(m.name)).length>1) warnings.push('Multiple WorldSmith copies found. Review enabled entries in Mods.');
  const out = await mkdtemp(join(dirname(root),'Backup-'+new Date().toISOString().replace(/[:.]/g,'-')+'-'));
  const files=[];
  for(const entry of before) {
    const src=join(root,entry.name), dst=join(out,entry.name);
    await checked(src);
    await mkdir(dirname(dst),{recursive:true});
    await copyFile(src,dst,constants.COPYFILE_EXCL);
    const hash = await sha256(dst);
    if (hash!==await sha256(src)) throw Error('Source changed while copying '+entry.name);
    files.push({...entry,sha256:hash});
  }
  if (JSON.stringify(before)!==JSON.stringify(await inventory(root))) throw Error('Profile changed during copy. Close VODKA and retry.');
  const manifest={created:new Date().toISOString(),files,mods,warnings};
  // Only completed, verified snapshots have this marker.
  await writeFile(join(out,'verified.json'),JSON.stringify(manifest,null,2)+'\n',{flag:'wx'});
  return {out,...manifest};
}

if(process.argv[1] && resolve(process.argv[1])===fileURLToPath(import.meta.url)){
  try {
    if (process.platform==='win32') {
      const list=execFileSync(join(process.env.SystemRoot,'System32','tasklist.exe'),['/FO','CSV','/NH'],{encoding:'utf8',windowsHide:true});
      if (/^"vodka(?:-launcher)?\.exe",/im.test(list)) throw Error('Close VODKA and the launcher before copying.');
    }
    const result=await backup(process.argv[2]??'Test-Build');
    console.log('Verified '+result.files.length+' local files in '+result.out);
    console.log('Only the local test profile was copied. External files, game folders and mods are excluded.');
    for (const m of result.mods.filter(m=>/^worldsmith\.dll$/i.test(m.name))) console.log(m.path+'  '+(m.enabledByName?'enabled by filename':'disabled by filename'));
    for(const warning of result.warnings) console.warn(warning);
  } catch(error) {
    console.error(error.message+' Ignore any incomplete folder without verified.json.');
    process.exitCode=1;
  }
}

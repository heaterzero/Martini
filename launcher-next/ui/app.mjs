// SPDX-License-Identifier: GPL-3.0-or-later
import { PATHS, MAX_BYTES, emptyProfile, normalizeProfile, importProfile, encodeProfile, pathNotices } from './profile.mjs';

const q = id => document.getElementById(id);
const storageKey = 'martini-launcher-next:profile:v1';
const invoke = globalThis.__TAURI__?.core?.invoke;
let profile = emptyProfile();
let saving = false;
let stored = false;
let auditRunning = false;
let restoreRunning = false;
let loaded = false;
let restoredPack = null;
function notify(message) { q('status').textContent = message; }
for (const [key, label] of PATHS) {
  const row = document.createElement('div');
  row.className = 'path-row';
  const name = document.createElement('label');
  name.htmlFor = 'path-' + key;
  name.textContent = label;
  const input = document.createElement('input');
  input.type = 'text';
  input.id = name.htmlFor;
  input.autocomplete = 'off';
  input.spellcheck = false;
  input.maxLength = 32767;
  input.placeholder = key === 'runtime' ? 'C:\\Games\\Martini\\martini.exe' : 'Not selected';
  input.addEventListener('input', () => { profile.paths[key] = input.value; edited(); });
  row.append(name, input);
  q('paths').append(row);
}
function edited() {
  stored = false;
  updateAuditControl();
  notify('Unsaved changes.');
  review();
}
function review() {
  const list = q('notices');
  list.replaceChildren();
  let notices;
  try { notices = pathNotices(profile); }
  catch (err) { notices = [err.message]; }
  for (const message of notices.length ? notices : ['Profile configured. Native validation is still required.']) {
    const li = document.createElement('li');
    li.textContent = message;
    list.append(li);
  }
}
function reflect() {
  for (const [key] of PATHS) q('path-' + key).value = profile.paths[key];
  q('console').value = profile.graphics.console;
  q('resolution').value = profile.graphics.resolution;
  review();
  updateAuditControl();
}
function updateControls(disabled) {
  for (const control of document.querySelectorAll('input,select,#save,#export')) control.disabled = disabled;
  q('previous-profile').disabled = disabled || !invoke;
}
for (const key of ['console', 'resolution']) {
  q(key).addEventListener('change', () => { profile.graphics[key] = q(key).value; edited(); });
}
for (const button of document.querySelectorAll('[data-view]')) {
  button.addEventListener('click', () => {
    const view = button.dataset.view;
    for (const section of ['setup','graphics','system']) q(section).hidden = section !== view;
    q('heading').textContent = {setup:'Installation', graphics:'Graphics', system:'System'}[view];
    for (const other of document.querySelectorAll('[data-view]')) {
      other.classList.toggle('active', other === button);
      if (other === button) other.setAttribute('aria-current', 'page');
      else other.removeAttribute('aria-current');
    }
  });
}
q('import').addEventListener('change', async () => {
  const file = q('import').files[0];
  if (!file) return;
  const allow = stored || JSON.stringify(profile) === JSON.stringify(emptyProfile()) ||
    confirm('Replace this unsaved draft with a copy of the selected profile?');
  if (!allow) { q('import').value = ''; return; }
  updateControls(true);
  try {
    if (file.size > MAX_BYTES) throw new Error('Profile file exceeds 128 KiB.');
    profile = importProfile(await file.text());
    reflect();
    edited();
    notify('Imported as an unsaved copy. Review the paths and save to keep it.');
  } catch (err) { notify('Import failed: ' + (err?.message ?? String(err))); }
  finally { q('import').value = ''; updateControls(false); }
});
q('save').addEventListener('click', async () => {
  if (saving) return;
  saving = true; updateControls(true); updateAuditControl();
  try {
    const data = encodeProfile(profile);
    if (invoke) await invoke('save_profile', { text: data });
    else localStorage.setItem(storageKey, data);
    stored = true;
    notify('Profile saved. Existing installation files are unchanged.');
  } catch (err) { notify('Save failed: ' + (err?.message ?? String(err))); }
  finally { saving = false; updateControls(false); updateAuditControl(); }
});
q('previous-profile').addEventListener('click', async () => {
  if (!invoke || !loaded || saving || restoreRunning || auditRunning) return;
  if (!confirm('Load the previous saved profile as an unsaved draft? Current draft changes will be discarded.')) return;
  saving = true; updateControls(true); updateAuditControl();
  try {
    const data = await invoke('load_previous_profile');
    if (data === null) { notify('No previous saved profile is available.'); return; }
    profile = normalizeProfile(JSON.parse(data));
    reflect(); edited();
    notify('Previous profile loaded as an unsaved draft. Save to apply.');
  } catch (err) { notify('Recovery failed: ' + (err?.message ?? String(err))); }
  finally { saving = false; updateControls(false); updateAuditControl(); }
});
q('export').addEventListener('click', () => {
  try {
    const url = URL.createObjectURL(new Blob([encodeProfile(profile)], { type: 'application/json' }));
    const a = document.createElement('a');
    a.href = url; a.download = 'martini-profile-v1.json'; a.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
    notify('Profile exported.');
  } catch (err) { notify('Export failed: ' + (err?.message ?? String(err))); }
});
function line(list, value) {
  const li = document.createElement('li');
  li.textContent = value;
  list.append(li);
}
function gib(bytes) {
  return Number.isFinite(bytes) && bytes > 0 ? `${(bytes / 2**30).toFixed(1)} GiB` : 'Not reported';
}
async function detectHardware() {
  const status = q('hardware-status'), results = q('hardware-results');
  if (!invoke) {
    status.textContent = 'Native hardware detection is unavailable in a browser preview.';
    return;
  }
  try {
    const data = await invoke('detect_hardware');
    results.replaceChildren();
    line(results, `Available logical processors: ${data.logical_processors_available ?? 'Not reported'}`);
    line(results, `Physical RAM: ${gib(data.physical_memory_bytes)}`);
    for (const adapter of data.adapters) {
      const rec = adapter.recommendation === 'series-s' ? 'Series S' : adapter.recommendation === 'series-x' ? 'Series X' : 'None — dedicated memory not reported';
      line(results, `${adapter.name || 'Unnamed adapter'} — dedicated: ${gib(adapter.dedicated_bytes)}, shared: ${gib(adapter.shared_bytes)}. Suggested profile: ${rec}.`);
    }
    status.textContent = data.adapters.length ?
      'Detected hardware. Select your rendering adapter’s suggested profile under Graphics if appropriate. No settings were changed.' :
      'No hardware adapter reported. Keep your existing graphics settings.';
  } catch (err) { status.textContent = 'Hardware detection failed: ' + (err?.message ?? String(err)); }
}
let auditedFolder = null;
function updateAuditControl() {
  q('verify-shaders').disabled = !invoke || saving || auditRunning || restoreRunning || !profile.paths.replacements;
  q('restore-stock').disabled = !invoke || !loaded || saving || auditRunning || restoreRunning;
  q('use-stock').disabled = !loaded || restoreRunning || auditRunning || saving || !restoredPack;
  if (auditedFolder !== profile.paths.replacements && !auditRunning) {
    q('shader-results').replaceChildren();
    q('shader-status').textContent = !invoke ? 'Native verification is unavailable in a browser preview.' :
      profile.paths.replacements ? 'Ready to check stock replacements.' : 'Choose a folder under Installation.';
    auditedFolder = null;
  }
}
q('verify-shaders').addEventListener('click', async () => {
  if (!invoke || saving || auditRunning || restoreRunning || !profile.paths.replacements) return;
  const folder = profile.paths.replacements;
  auditRunning = true;
  updateAuditControl();
  const list = q('shader-results'), status = q('shader-status');
  list.replaceChildren();
  status.textContent = 'Checking replacement files…';
  try {
    const result = await invoke('verify_stock_shaders', {folder});
    if (profile.paths.replacements !== folder) return;
    auditedFolder = folder;
    status.textContent = `${result.verified} of ${result.expected} expected stock files verified. Other files are not certified by this check.`;
    for (const [label, files] of [['Missing', result.missing], ['Different / custom', result.mismatched], ['Unreadable', result.unreadable]]) {
      if (files.length) {
        line(list, `${label}: ${files.length}`);
        for (const name of files) line(list, `  ${name}`);
      }
    }
  } catch (err) {
    if (profile.paths.replacements === folder) {
      auditedFolder = folder;
      status.textContent = 'Verification failed: ' + (err?.message ?? String(err));
    }
  } finally {
    auditRunning = false;
    updateAuditControl();
  }
});
q('restore-stock').addEventListener('click', async () => {
  if (!invoke || !loaded || saving || restoreRunning || auditRunning) return;
  if (!confirm('Create a separate verified stock pack? Your current replacement folder and custom files will not be changed or copied.')) return;
  restoreRunning = true;
  restoredPack = null;
  updateAuditControl();
  const status = q('restore-status');
  status.textContent = 'Writing and verifying a new stock pack…';
  try {
    const result = await invoke('restore_stock_shaders');
    restoredPack = result.folder;
    status.textContent = `Restored ${result.verified} verified stock files in ${result.folder}. Your existing folder is unchanged.`;
  } catch (err) { status.textContent = 'Restoration failed: ' + (err?.message ?? String(err)); }
  finally { restoreRunning = false; updateAuditControl(); }
});
q('use-stock').addEventListener('click', () => {
  if (!restoredPack || !loaded || restoreRunning || auditRunning || saving) return;
  if (!confirm('Use the clean stock folder in this draft? Any custom replacements in the previous folder will not be active. The previous folder remains untouched.')) return;
  profile.paths.replacements = restoredPack;
  reflect();
  edited();
  notify('Restored stock pack selected as an unsaved path. Save to keep the new selection.');
});
async function startup() {
  updateControls(true);
  q('storage-mode').textContent = invoke ? 'Martini app storage' : 'Browser-local draft';
  try {
    const data = invoke ? await invoke('load_profile') : localStorage.getItem(storageKey);
    if (data !== null) { profile = normalizeProfile(JSON.parse(data)); stored = true; }
    reflect(); notify(data !== null ? 'Saved profile loaded.' : 'No profile saved yet.');
  } catch (err) {
    reflect();
    notify('Could not load profile: ' + (err?.message ?? String(err)) + '. Previous data was not changed.');
    // Do not let a corrupt/unreadable previous configuration be overwritten silently.
    return;
  }
  loaded = true;
  updateControls(false);
}
await startup();
updateAuditControl();
void detectHardware();

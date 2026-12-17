// SPDX-License-Identifier: GPL-3.0-or-later
import { PATHS, MAX_BYTES, emptyProfile, normalizeProfile, importProfile, encodeProfile, pathNotices } from './profile.mjs';

const q = id => document.getElementById(id);
const storageKey = 'martini-launcher-next:profile:v1';
const invoke = globalThis.__TAURI__?.core?.invoke;
let profile = emptyProfile();
let saving = false;
let stored = false;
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
}
function updateControls(disabled) {
  for (const control of document.querySelectorAll('input,select,#save,#export')) control.disabled = disabled;
}
for (const key of ['console', 'resolution']) {
  q(key).addEventListener('change', () => { profile.graphics[key] = q(key).value; edited(); });
}
for (const button of document.querySelectorAll('[data-view]')) {
  button.addEventListener('click', () => {
    const setup = button.dataset.view === 'setup';
    q('setup').hidden = !setup;
    q('graphics').hidden = setup;
    q('heading').textContent = setup ? 'Installation' : 'Graphics';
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
  saving = true; updateControls(true);
  try {
    const data = encodeProfile(profile);
    if (invoke) await invoke('save_profile', { text: data });
    else localStorage.setItem(storageKey, data);
    stored = true;
    notify('Profile saved. Existing installation files are unchanged.');
  } catch (err) { notify('Save failed: ' + (err?.message ?? String(err))); }
  finally { saving = false; updateControls(false); }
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
  updateControls(false);
}
await startup();

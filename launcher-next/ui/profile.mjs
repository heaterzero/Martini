// SPDX-License-Identifier: GPL-3.0-or-later
export const PATHS = Object.freeze([
  ['runtime', 'Martini runtime'],
  ['game', 'Game folder'],
  ['data', 'Save / settings folder'],
  ['cache', 'Shader cache folder'],
  ['replacements', 'Stock shader replacements'],
  ['mods', 'Custom mods folder'],
  ['bindings', 'Custom bindings file']
]);
export const CONSOLES = ['series-s', 'series-x'];
export const RESOLUTIONS = ['auto', '1920x1080', '2560x1440', '3840x2160'];
export const MAX_BYTES = 128 * 1024;
const legacyKeys = { runtime: 'larpExe', game: 'gameDir', data: 'dataDir', cache: 'cacheDir',
  replacements: 'shaderReplace', mods: 'modsDir', bindings: 'bindings' };
const own = (obj, key) => Object.hasOwn(obj, key);
const record = x => x !== null && typeof x === 'object' && !Array.isArray(x);
function pathValue(value) {
  if (typeof value !== 'string' || value.length > 32767 || /[\u0000-\u001f]/u.test(value)) {
    throw new TypeError('A path is invalid or too long.');
  }
  return value;
}
function pick(value, allowed, label) {
  if (!allowed.includes(value)) throw new TypeError('Unsupported ' + label + '.');
  return value;
}
export function emptyProfile() {
  return { schema: 1, paths: Object.fromEntries(PATHS.map(([key]) => [key, ''])),
    graphics: { console: 'series-s', resolution: 'auto' } };
}
export function normalizeProfile(profile) {
  if (!record(profile) || profile.schema !== 1 || !record(profile.paths) || !record(profile.graphics)) {
    throw new TypeError('Unsupported Martini launcher profile.');
  }
  const paths = Object.fromEntries(PATHS.map(([key]) => {
    if (!own(profile.paths, key)) throw new TypeError('Missing path: ' + key);
    return [key, pathValue(profile.paths[key])];
  }));
  return { schema: 1, paths, graphics: {
    console: pick(profile.graphics.console, CONSOLES, 'console profile'),
    resolution: pick(profile.graphics.resolution, RESOLUTIONS, 'resolution')
  } };
}
export function importProfile(source) {
  if (typeof source !== 'string' || new TextEncoder().encode(source).length > MAX_BYTES)
    throw new TypeError('Profile file exceeds 128 KiB.');
  const raw = JSON.parse(source);
  if (record(raw) && own(raw, 'schema')) return normalizeProfile(raw);
  if (!record(raw) || !record(raw.paths) || !Object.values(legacyKeys).some(key => own(raw.paths, key))) {
    throw new TypeError('This is not a recognized launcher configuration.');
  }
  const draft = emptyProfile();
  for (const [key, legacy] of Object.entries(legacyKeys)) {
    if (own(raw.paths, legacy)) draft.paths[key] = pathValue(raw.paths[legacy]);
  }
  if (CONSOLES.includes(raw.launch?.console)) draft.graphics.console = raw.launch.console;
  if (RESOLUTIONS.includes(raw.launch?.resolution)) draft.graphics.resolution = raw.launch.resolution;
  // Import only supported fields; never mutate or write the source config.
  return normalizeProfile(draft);
}
export function encodeProfile(value) {
  const encoded = JSON.stringify(normalizeProfile(value), null, 2) + '\n';
  if (new TextEncoder().encode(encoded).length > MAX_BYTES) throw new TypeError('Profile exceeds 128 KiB.');
  return encoded;
}
export function pathNotices(profile) {
  const { paths } = normalizeProfile(profile);
  const notices = [];
  if (!paths.runtime || !paths.game) notices.push('Select Martini and the game folder before launch integration.');
  else if (!/(^|[\\/])martini\.exe$/i.test(paths.runtime))
    notices.push('The imported runtime is not named martini.exe. Review this path before running.');
  if (!paths.data || !paths.cache) notices.push('Separate Martini data and cache paths are required.');
  if (paths.data && paths.cache && normalizeWindowsPath(paths.data) === normalizeWindowsPath(paths.cache))
    notices.push('Data and cache paths must not be the same folder.');
  if (Object.values(paths).some(p => /(^|[\\/])vodka([\\/]|$)/i.test(p)))
    notices.push('A path still references VODKA. Existing files remain untouched until you explicitly review the path.');
  return notices;
}
function normalizeWindowsPath(path) {
  return path.replaceAll('/', '\\').replace(/\\+$/u, '').toLowerCase();
}

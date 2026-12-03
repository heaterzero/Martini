"""Compare observed shader translations in two Foxhound logs (Python 3)."""
import argparse
import re
from collections import Counter
from pathlib import Path

ANSI = re.compile(r'\x1b\[[0-?]*[ -/]*[@-~]')
HASH = re.compile(r'\bhash=([0-9a-f]+)\b', re.I)

def scan(path):
    failed, translated, missing = {}, set(), {}
    version = 'unknown'
    with Path(path).open(encoding='utf-8-sig', errors='replace') as f:
        for raw in f:
            line = ANSI.sub('', raw)
            if line.startswith('# launcher '):
                version = line.split(';', 1)[0].removeprefix('# launcher ')
            if 'shader does not translate' in line or 'shader translated' in line:
                match = HASH.search(line)
                if not match: continue
                h = match[1].lower()
                if 'shader does not translate' in line:
                    failed[h] = line.partition('error=')[2].split(' compute=', 1)[0].strip()
                else:
                    translated.add(h)
            if 'missing pipeline use (sampled cumulative calls)' in line and 'reason="untranslated shader"' in line:
                h = re.search(r'\bshaders=([0-9a-f]+)\s*$', line, re.I)
                calls = re.search(r'\bcalls=(\d+)', line)
                if h and calls:
                    key = h[1].lower()
                    missing[key] = max(missing.get(key, 0), int(calls[1]))
    return version, failed, translated, missing

def compare(before, after):
    _, old, _, old_missing = before
    _, new, success, _ = after
    return [(h, 'conflicting records' if h in new and h in success else
              'still failed' if h in new else 'translated (GPU unverified)' if h in success else
              'not observed', old_missing.get(h, 0)) for h in sorted(old, key=lambda h: (-old_missing.get(h, 0), h))]

def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('baseline'); p.add_argument('retest'); a = p.parse_args()
    before, after = scan(a.baseline), scan(a.retest)
    rows = compare(before, after)
    print(f'Launcher {before[0]} -> {after[0]}; unique failures {len(before[1])} -> {len(after[1])}')
    print('Status counts:', dict(Counter(r[1] for r in rows)))
    print('Hash              Status                        Prior max sampled counter')
    for h, status, count in rows: print(f'{h:16}  {status:28}  {count}')
    for h in sorted(after[1].keys() - before[1].keys()): print(f'New failure: {h}: {after[1][h]}')
    print('Not observed is not a fix. Translation does not prove pipeline creation or correct GPU execution. Counters are sampled maxima, not totals.')

if __name__ == '__main__': main()

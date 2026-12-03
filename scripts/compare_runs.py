"""Compare logged native FPS intervals, resource pressure and shader failures.

Use the same scene/settings and exclude loading using explicit elapsed-second
windows (relative to the first FPS sample in each log). These are interval
samples, not individual frame times, and cannot measure true 1% lows.
"""
import argparse
import datetime as dt
import json
import re
import statistics
from pathlib import Path

from compare_shaders import ANSI, scan as shaders, compare as compare_shaders

STAMP = re.compile(r'^(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d+)?Z)')
FPS = re.compile(r'victory_gpu::host:\s+(\d+(?:\.\d+)?) fps, (\d+(?:\.\d+)?) ms/frame')
PRIVATE = re.compile(r'\bprivate_bytes=(\d+)\b')
GROW = re.compile(r'\bcalls=(\d+)\s+total_us=(\d+)\s+max_us=(\d+)')


def summarize(path, start=0.0, end=None):
    if start < 0 or (end is not None and end <= start):
        raise ValueError('window must be nonnegative with end > start')
    origin = None
    rates, times, private = [], [], []
    growth_first = growth_last = None
    version = 'unknown'
    with Path(path).open(encoding='utf-8-sig', errors='replace') as stream:
        for raw in stream:
            line = ANSI.sub('', raw)
            if line.startswith('# launcher '):
                version = line.split(';', 1)[0].removeprefix('# launcher ')
            stamp = STAMP.match(line)
            if not stamp:
                continue
            now = dt.datetime.fromisoformat(stamp[1].replace('Z', '+00:00'))
            match = FPS.search(line)
            if origin is None:
                if not match:
                    continue
                origin = now
            elapsed = (now - origin).total_seconds()
            if elapsed < start or (end is not None and elapsed >= end):
                continue
            if match:
                rates.append(float(match[1]))
                times.append(float(match[2]))
            if 'memory inventory;' in line:
                mem = PRIVATE.search(line)
                if mem:
                    private.append(int(mem[1]) / 2**30)
            if 'texture heap growth under pool lock' in line:
                m = GROW.search(line)
                if m:
                    item = tuple(map(int, m.groups()))
                    if growth_first is None:
                        growth_first = item
                    growth_last = item
    result = {'launcher': version, 'window_seconds': [start, end], 'fps_interval_samples': len(rates),
              'median_interval_fps': statistics.median(rates) if rates else None,
              'median_interval_ms': statistics.median(times) if times else None,
              'lowest_interval_fps': min(rates) if rates else None,
              'peak_sampled_private_gib': max(private) if private else None,
              'growth_counter_delta': None}
    if growth_first is not None and growth_last is not None:
        d = [growth_last[i] - growth_first[i] for i in range(2)]
        if min(d) >= 0:
            result['growth_counter_delta'] = {'calls_between_samples': d[0], 'total_us_between_samples': d[1],
                                              'last_session_max_us': growth_last[2]}
    return result


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('baseline'); p.add_argument('candidate')
    for prefix in ('baseline', 'candidate'):
        p.add_argument(f'--{prefix}-start', type=float, default=0)
        p.add_argument(f'--{prefix}-end', type=float)
    args = p.parse_args()
    try:
        old = summarize(args.baseline, args.baseline_start, args.baseline_end)
        new = summarize(args.candidate, args.candidate_start, args.candidate_end)
    except (ValueError, OSError) as e:
        p.error(str(e))
    a, b = shaders(args.baseline), shaders(args.candidate)
    rows = compare_shaders(a, b)
    print(json.dumps({'baseline': old, 'candidate': new,
                      'shader_failures_entire_logs': [len(a[1]), len(b[1])],
                      'old_failures': [{'hash': h, 'status': status, 'old_max_sampled_calls': count}
                                       for h, status, count in rows],
                      'new_failures': sorted(b[1].keys() - a[1].keys()),
                      'limitations': 'Interval statistics are not per-frame metrics; no 1% lows. Shader results cover entire logs. Not observed is not fixed.'}, indent=2))


if __name__ == '__main__':
    main()

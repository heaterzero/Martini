"""Summarize logged work counters for a selected elapsed-time window.

Origin is the first renderer FPS line; samples are not individual frames.
Use matched workloads and report unavailable counters as null, not zero.
"""
import argparse
import datetime as dt
import json
import math
import re
import statistics
from pathlib import Path
from compare_runs import STAMP, FPS
from compare_shaders import ANSI

PATTERNS = {
    'translation_calls': r'list calls translated by threads of ours per frame \(VICTORY_THIN\): ([\d.]+) in',
    'translation_worker_ms': r'list calls translated by threads of ours per frame \(VICTORY_THIN\): [\d.]+ in ([\d.]+) ms',
    'prepare_ms': r'preparing per frame, the submitting thread: ([\d.]+) ms',
    'readback_pieces': r'buffer transfers per frame \([^)]*\): ([\d.]+) readback pieces',
    'readback_copy_commands': r'buffer transfers per frame \([^)]*\): [\d.]+ readback pieces, ([\d.]+) copy commands',
    'upload_mb': r'bytes of submissions\' own sent up per frame \([^)]*\): ([\d.]+) MB',
    'refresh_ms': r'preparing per frame, the submitting thread:.*?refreshes ([\d.]+) in',
    'refresh_checks': r'preparing per frame, the submitting thread:.*?flushes of ([\d.]+),',
    'refresh_no_copy': r'preparing per frame, the submitting thread:.*?flushes of [\d.]+, ([\d.]+) of them known to copy nothing',
    'gpu_busy_pct': r'the card\'s clock per frame:.*?card about ([\d.]+)% busy',
    'gpu_queue_idle_ms': r'the card\'s clock per frame: nothing of ours queued ([\d.]+) ms',
    'texture_worker_ms': r'texture refreshes per frame, all threads: ([\d.]+) ms',
}
PATTERNS = {key: re.compile(value) for key, value in PATTERNS.items()}


def summarize(path, start=0.0, end=None):
    if not math.isfinite(start) or start < 0 or (end is not None and (not math.isfinite(end) or end <= start)):
        raise ValueError('window must be finite, nonnegative, and end > start')
    samples = {key: [] for key in PATTERNS}
    samples['refresh_no_copy_pct'] = []
    origin = None
    with Path(path).open(encoding='utf-8-sig', errors='replace') as stream:
        for raw in stream:
            line = ANSI.sub('', raw)
            stamp = STAMP.match(line)
            if stamp is None:
                continue
            when = dt.datetime.fromisoformat(stamp[1].replace('Z', '+00:00'))
            if origin is None:
                if not FPS.search(line):
                    continue
                origin = when
            elapsed = (when - origin).total_seconds()
            if elapsed < start or (end is not None and elapsed >= end):
                continue
            current = {}
            for key, pattern in PATTERNS.items():
                match = pattern.search(line)
                if match:
                    try:
                        number = float(match[1])
                    except ValueError:
                        continue
                    if math.isfinite(number):
                        samples[key].append(number)
                        current[key] = number
            count = current.get('refresh_checks', 0)
            skipped = current.get('refresh_no_copy')
            if count > 0 and skipped is not None and 0 <= skipped <= count:
                samples['refresh_no_copy_pct'].append(100 * skipped / count)
    return {key: {'samples': len(values), 'median': statistics.median(values) if values else None,
                  'max': max(values) if values else None} for key, values in samples.items()}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('log')
    parser.add_argument('--start', type=float, default=0)
    parser.add_argument('--end', type=float)
    args = parser.parse_args()
    try:
        print(json.dumps(summarize(args.log, args.start, args.end), indent=2))
    except (OSError, ValueError) as error:
        parser.error(str(error))


if __name__ == '__main__':
    main()

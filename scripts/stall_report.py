"""Where a foxhound run froze, read from its log (0.10.6.2; see STUTTER-0.10.6.2.md).

Prints, in this order: the session in brief; the one-second frame-time windows whose longest frame
reached a threshold, each with the card's-clock split of the same window; the stalls by time bucket
beside the memory figures; the launcher's memory lines; the 0.10.6.2 lines (thread pools and the
core plan, dropped log lines, the per-window lines and the stall watchdog's lines near the long
frames shown); and every "stall:" report the watchdog wrote.

0.10.6.2.1 adds, and this reads: the split of dropped log lines by severity ("...: X info or lower,
Y warnings, Z errors" in the writer's line about drops; "N dropped (X info or lower, Y warnings,
Z errors)" in the line a second when any were), and how often and how long the watchdog suspended
threads to read where they were ("threads suspended N times, T ms in all (longest L us, average A us)",
in the line a second and a report's first line; "no thread suspended (VICTORY_STALL_IP=0)" with the
switch off), with any warning that a thread may have stayed suspended. Totals of suspension time weight
each line's average by its count: a line's "ms in all" is rounded to 0.1 ms, its average is not.

ANSI colour codes are stripped (0.10.6.1 wrote them into every line). t is seconds since the first
frame-time window. Windows are one-second summaries, not single frames. The log is only read.
"""
import argparse
import bisect
import datetime as dt
import math
import re
import sys
from collections import Counter
from pathlib import Path

# The same patterns as compare_shaders.ANSI and compare_runs.STAMP, kept here so that this script
# runs on its own (also with python -I).
ANSI = re.compile(r'\x1b\[[0-?]*[ -/]*[@-~]')
STAMP = re.compile(r'^(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d+)?Z)')
EVENT = re.compile(r'^(\S+)\s+(TRACE|DEBUG|INFO|WARN|ERROR)\s+(.*)$')
TARGET = re.compile(r'([A-Za-z_]\w*(?:::\w+)*):\s')
WINDOW = re.compile(r'frame times: (\d+) frames, median ([\d.]+) ms, p95 ([\d.]+), p99 ([\d.]+), '
                    r'longest ([\d.]+); (\d+) over 50 ms, (\d+) over 100 ms')
# The card's clock line. 0.10.6.1: "... queued I ms (...), B ms of that while the submitting thread
# was working (...), the rest while the title had not submitted; ...". 0.10.6.2 inserts the time the
# line stood at a title wait, held lists still being translated and ran a present or other work of
# ours, and gives the rest in ms.
CLOCK = {
    'idle': re.compile(r'nothing of ours queued ([\d.]+) ms'),
    'busy': re.compile(r'card about ([\d.]+)% busy'),
    'behind': re.compile(r'([\d.]+) ms of that while the submitting thread was working'),
    'wait': re.compile(r'([\d.]+) ms while our line stood at a wait'),
    'lists': re.compile(r'([\d.]+) ms while it held lists still being translated'),
    'ran': re.compile(r'([\d.]+) ms while it ran a present or other work of ours'),
    'rest': re.compile(r'the rest \(([\d.]+) ms\)'),
    'stood': re.compile(r'stood waiting for the card ([\d.]+) ms'),
}
PRESENTS = re.compile(r'presents per window: the title (\d+), shown (\d+)')
METER = re.compile(r'the frame meter took ([\d.]+) ms \(longest ([\d.]+)\)')
DROPPED = re.compile(r'log: (\d+) lines? dropped')  # matched at the start of a message or raw line
# 0.10.6.2.1: the drops by severity after the queue's size.
DROP_SPLIT = re.compile(r'\(VICTORY_LOG_QUEUE=\d+\): (\d+) info or lower, (\d+) warnings?, (\d+) errors?')
# The log writer's clause of the line a second: "N dropped", and since 0.10.6.2.1, when N is not 0, the
# split by severity after it.
SECOND_DROPS = re.compile(r'; log \d+ lines, [\d.]+ KiB, (\d+) dropped'
                          r'(?: \((\d+) info or lower, (\d+) warnings?, (\d+) errors?\))?')
# 0.10.6.2.1: the watchdog's thread suspensions, in the line a second and a report's first line.
SUSPENDED = re.compile(r'threads suspended (\d+) times?, ([\d.]+) ms in all \(longest (\d+) us, average (\d+) us\)'
                       r'(?:, failed at SuspendThread (\d+), GetThreadContext (\d+), ReadProcessMemory (\d+), '
                       r'ResumeThread (\d+))?')
NOT_SUSPENDED = 'no thread suspended (VICTORY_STALL_IP=0)'
UNRESUMED = re.compile(r'suspended threads (\d+) times and resumed them (\d+) times')
STEPS = ('SuspendThread', 'GetThreadContext', 'ReadProcessMemory', 'ResumeThread')
HARD = re.compile(r'(\d+) hard faults?\b|\bhard[ _]faults?\W{0,3}(\d+)')
PRIVATE = re.compile(r'\bprivate_bytes=(\d+)')
WORKING = re.compile(r'\bworking_set_bytes=(\d+)')
PRESSURE = re.compile(r'\bprivate_pressure=(true|false)\b')
MEMORY = re.compile(r'^# memory t=(\d+)s\b(.*)$')
FIELDS = re.compile(r'(\w+)=(\S+)')
STARTED = re.compile(r'threads started:|VICTORY_CORE_PLAN|\bcore plan\b')    # 0.10.6.2 pool starts, the plan
POOLS = re.compile(r'\bworkers\b|\bthreads=\d')                             # pool sizes logged before 0.10.6.2
# Targets of the 0.10.6.2 per-window and watchdog lines (W1 stamps, W4 watchdog).
NEW_TARGETS = ('victory_hle::stall', 'victory_gpu::stall_marks', 'victory_gpu::host::stall')
# Switches worth seeing next to a stall table (from the launcher's header line), by prefix. The last three are
# those the 0.10.6.2.1 A/B recipe sets (VICTORY_WC_NO_BACK also takes in VICTORY_WC_NO_BACK_MIN_KB).
NOTED = ('VICTORY_STALL_', 'VICTORY_CORE_PLAN', 'VICTORY_LOG_QUEUE', 'VICTORY_LOG=', 'VICTORY_PRIVATE_TARGET_MB',
         'VICTORY_VRAM_BUDGET_MB', 'VICTORY_DSTORAGE_WORKERS', 'VICTORY_PIPELINE_WORKERS', 'VICTORY_THIN_THREADS',
         'VICTORY_LAND_THREADS', 'VICTORY_HELPER_PRIORITY', 'VICTORY_PROCESS_PRIORITY',
         'VICTORY_LOG_WARN_WAIT_MS', 'VICTORY_WC_NO_BACK', 'VICTORY_TEXTURE_NO_WAIT')
# Lines of one stall report are written back to back; two reports are at least a stall apart.
REPORT_GAP_S = 0.04


def clean(raw):
    """One log line without ANSI codes and line ends."""
    return ANSI.sub('', raw).rstrip('\r\n').rstrip()


def when_of(stamp):
    try:
        return dt.datetime.fromisoformat(stamp.replace('Z', '+00:00'))
    except ValueError:
        return None


def event(line):
    """(when, level, target, message) of a timestamped tracing line, else None."""
    m = EVENT.match(line)
    if not m or not STAMP.match(line):
        return None
    when = when_of(m[1])
    if when is None:
        return None
    rest = m[3]
    t = TARGET.search(rest)
    if t is None:
        return when, m[2], '', rest
    return when, m[2], t[1], rest[t.end():]


def frame_window(message):
    m = WINDOW.search(message)
    if not m:
        return None
    return {'frames': int(m[1]), 'median': float(m[2]), 'p95': float(m[3]), 'p99': float(m[4]),
            'longest': float(m[5]), 'over50': int(m[6]), 'over100': int(m[7])}


def card_clock(message):
    """The card's clock split in ms. 'measured' is True only for the 0.10.6.2 wording with the time the
    line ran work of ours. The 0.10.6.1 wording's rest is idle minus the submitting thread's work: by
    elimination, so with the async line it also covers time the line stood at a title fence wait, held
    lists still being translated, or ran a present or other work of ours. A wording with the wait and
    the lists but not the line's own work (a 0.10.6.2 build before that was measured) still leaves that
    work in the rest."""
    out = {}
    for key, pattern in CLOCK.items():
        m = pattern.search(message)
        if m:
            out[key] = float(m[1])
    out['measured'] = 'ran' in out
    if 'rest' not in out and 'idle' in out:
        out['rest'] = max(0.0, out['idle'] - sum(out.get(k, 0.0) for k in ('behind', 'wait', 'lists', 'ran')))
    return out


def hard_faults(message):
    m = HARD.search(message)
    if not m:
        return None
    return int(m[1] or m[2])


def drop_split(message):
    """(info or lower, warnings, errors) of a 0.10.6.2.1 line about dropped log lines; None before."""
    m = DROP_SPLIT.search(message)
    return (int(m[1]), int(m[2]), int(m[3])) if m else None


def second_drops(message):
    """(dropped, (info or lower, warnings, errors) or None) of the log clause of a line a second; None if
    the line has no such clause. The split is None when nothing was dropped or the line is 0.10.6.2's."""
    m = SECOND_DROPS.search(message)
    if not m:
        return None
    return int(m[1]), (tuple(int(m[i]) for i in range(2, 5)) if m[2] is not None else None)


def suspensions(message):
    """The watchdog's thread suspensions in a line (0.10.6.2.1): count, ms in all, the longest and the
    average in us, and the failures by step (SuspendThread, GetThreadContext, ReadProcessMemory,
    ResumeThread); None if the line does not say."""
    m = SUSPENDED.search(message)
    if not m:
        return None
    failed = tuple(int(m[i]) for i in range(5, 9)) if m[5] is not None else (0, 0, 0, 0)
    return {'count': int(m[1]), 'ms': float(m[2]), 'longest_us': int(m[3]), 'average_us': int(m[4]), 'failed': failed}


def suspension_totals(found):
    """The sum of suspension clauses: lines, count, ms, the longest, the average (us) and failures by step.
    The average weights each line's average by its count (each is exact to 1 us, while a line's "ms in all"
    is rounded to 0.1 ms: lines of short suspensions say 0.0 ms); the time in all is the larger of the sum
    of the lines' ms and the sum of average times count."""
    if not found:
        return None
    count = sum(s['count'] for s in found)
    weighted_us = sum(s['average_us'] * s['count'] for s in found)
    return {'lines': len(found), 'count': count, 'ms': max(sum(s['ms'] for s in found), weighted_us / 1000),
            'longest_us': max(s['longest_us'] for s in found),
            'average_us': weighted_us / count if count else 0.0,
            'failed': tuple(sum(s['failed'][i] for s in found) for i in range(len(STEPS)))}


class Log:
    def __init__(self):
        self.header = None
        self.preset = None
        self.lines = 0
        self.levels = Counter()
        self.first = self.last = None
        self.windows = []    # dicts: when, frames, median, p95, p99, longest, over50, over100, clock, presents, meter
        self.inventory = []  # (when, private bytes, working set bytes, pressure or None)
        self.memory = []     # (launcher t in s, {field: value})
        self.marks = []      # (when, target, message): 0.10.6.2 per-window and watchdog lines
        self.pools = []      # (when, target, message)
        self.dropped = []    # (when, lines, message)
        self.stalls = []     # (when, message)
        self.new = 0         # lines only 0.10.6.2 writes
        # 0.10.6.2.1: the watchdog's thread suspensions.
        self.suspended = []        # (when, suspensions()) from the lines a second
        self.ip_off = 0            # lines a second with no thread suspended (VICTORY_STALL_IP=0)
        self.stall_suspended = []  # (when, suspensions()) from the reports' first lines
        self.unresumed = []        # (when, message): warnings that a thread may still be suspended
        self.second_drops = []     # (when, dropped, split or None): lines a second that dropped log lines

    @property
    def origin(self):
        if self.windows:
            return self.windows[0]['when']
        return self.first

    def t(self, when):
        origin = self.origin
        return (when - origin).total_seconds() if origin is not None and when is not None else float('nan')


def scan(lines):
    """Collects what the report needs from the lines of a log (any iterable of str)."""
    log = Log()
    for raw in lines:
        line = clean(raw)
        if not line:
            continue
        log.lines += 1
        if line.startswith('# launcher '):
            if log.header is None:
                log.header = line
            continue
        if line.startswith('# preset='):
            if log.preset is None:
                log.preset = line
            continue
        m = MEMORY.match(line)
        if m:
            log.memory.append((int(m[1]), dict(FIELDS.findall(m[2]))))
            continue
        e = event(line)
        if e is None:
            # The log writer reports its own drops; such a line may come without a timestamp.
            d = DROPPED.match(line)
            if d:
                log.dropped.append((log.last, int(d[1]), line))
                log.new += 1
            continue
        when, level, target, message = e
        log.levels[level] += 1
        if log.first is None:
            log.first = when
        log.last = when
        if message.startswith('frame times:'):
            w = frame_window(message)
            if w:
                w.update(when=when, clock=None, presents=None, meter=None)
                log.windows.append(w)
            continue
        if message.startswith("the card's clock per frame:"):
            w = recent(log, when)
            if w is not None and w['clock'] is None:
                w['clock'] = card_clock(message)
            continue
        if message.startswith('stall:'):
            log.stalls.append((when, message))
            log.new += 1
            s = suspensions(message)
            if s:
                log.stall_suspended.append((when, s))
            continue
        if 'memory inventory' in message:
            p, ws, pr = PRIVATE.search(message), WORKING.search(message), PRESSURE.search(message)
            if p or ws:
                log.inventory.append((when, int(p[1]) if p else None, int(ws[1]) if ws else None,
                                      (pr[1] == 'true') if pr else None))
            continue
        d = DROPPED.match(message)
        if d:
            log.dropped.append((when, int(d[1]), message))
            log.new += 1
            continue
        # The per-window and watchdog lines first: one may well name a switch such as VICTORY_CORE_PLAN,
        # and it is still a mark (its hard faults counted), not a pool line.
        if target.startswith(NEW_TARGETS) or 'presents per window:' in message:
            log.marks.append((when, target, message))
            log.new += 1
            if message.startswith('this second:'):
                s = suspensions(message)
                if s:
                    log.suspended.append((when, s))
                elif NOT_SUSPENDED in message:
                    log.ip_off += 1
                d = second_drops(message)
                if d and d[0]:
                    log.second_drops.append((when, d[0], d[1]))
            if UNRESUMED.search(message):
                log.unresumed.append((when, message))
            pm, mm = PRESENTS.search(message), METER.search(message)
            if pm or mm:
                w = recent(log, when)
                if w is not None:
                    if pm and w['presents'] is None:
                        w['presents'] = (int(pm[1]), int(pm[2]))
                    if mm and w['meter'] is None:
                        w['meter'] = (float(mm[1]), float(mm[2]))
            continue
        if STARTED.search(message):
            log.pools.append((when, target, message))
            log.new += 1
            continue
        if level == 'INFO' and POOLS.search(message):
            log.pools.append((when, target, message))
    log.marks.sort(key=lambda x: x[0])
    return log


def recent(log, when):
    """The window this per-window line belongs to: the last one, if it was closed within a second."""
    if not log.windows:
        return None
    w = log.windows[-1]
    return w if 0 <= (when - w['when']).total_seconds() < 1.0 else None


def read(path):
    with Path(path).open(encoding='utf-8-sig', errors='replace') as stream:
        return scan(stream)


def reports(log):
    """The stall reports as lists of (when, message): lines written back to back form one report."""
    out = []
    for when, message in log.stalls:
        if out and (when - out[-1][-1][0]).total_seconds() <= REPORT_GAP_S:
            out[-1].append((when, message))
        else:
            out.append([(when, message)])
    return out


def clock_of(when):
    return when.strftime('%H:%M:%S.') + f'{when.microsecond // 1000:03d}' if when else '-'


def num(value, digits=1):
    return '-' if value is None or (isinstance(value, float) and math.isnan(value)) else f'{value:.{digits}f}'


def long_windows(log, threshold_ms, limit):
    over = [w for w in log.windows if w['longest'] >= threshold_ms]
    shown = sorted(over, key=lambda w: -w['longest'])[:limit] if limit else over
    return over, sorted(shown, key=lambda w: w['when'])


def buckets(log, threshold_ms, bucket_s):
    """Rows of the time-bucketed stall table."""
    rows = {}

    def row(when):
        t = log.t(when)
        index = max(0, int(t // bucket_s)) if not math.isnan(t) else 0
        return rows.setdefault(index, {'windows': 0, 'over': 0, 'over1s': 0, 'over2s': 0, 'longest': None,
                                       'private': None, 'ws': [], 'pressure': [], 'hard': None, 'reports': 0})

    for w in log.windows:
        r = row(w['when'])
        r['windows'] += 1
        r['over'] += w['longest'] >= threshold_ms
        r['over1s'] += w['longest'] >= 1000
        r['over2s'] += w['longest'] >= 2000
        r['longest'] = max(r['longest'] or 0.0, w['longest'])
    for when, private, ws, pressure in log.inventory:
        r = row(when)
        if private is not None:
            r['private'] = max(r['private'] or 0, private)
        if ws is not None:
            r['ws'].append(ws)
        if pressure is not None:
            r['pressure'].append(pressure)
    for when, _, message in log.marks:
        n = hard_faults(message)
        if n is not None:
            r = row(when)
            r['hard'] = (r['hard'] or 0) + n
    for report in reports(log):
        row(report[0][0])['reports'] += 1
    return [(index, rows[index]) for index in sorted(rows)]


def second_drop_summary(log):
    """The log lines dropped as the lines a second count them (each second's own), with their split by
    severity (0.10.6.2.1); None if no line a second dropped any."""
    if not log.second_drops:
        return None
    total = sum(n for _, n, _ in log.second_drops)
    known = [s for _, _, s in log.second_drops if s]
    text = f'log lines dropped by the lines a second: {total} in {len(log.second_drops)} seconds'
    if known:
        info, warn, error = (sum(s[i] for s in known) for i in range(3))
        unsplit = len(log.second_drops) - len(known)
        text += (f' ({info} info or lower, {warn} warnings, {error} errors'
                 + (f'; {unsplit} seconds without the split, as 0.10.6.2 wrote them' if unsplit else '') + ')')
    return text


def suspension_summary(log):
    """Lines on the watchdog's thread suspensions (0.10.6.2.1): from the lines a second, the reports and
    its warnings that a thread may still be suspended."""
    out = []
    t = suspension_totals([s for _, s in log.suspended])
    if t:
        text = (f'threads the watchdog suspended (lines a second): {t["count"]} times in {t["lines"]} lines, '
                f'{t["ms"]:.1f} ms in all, the longest {t["longest_us"]} us, on average {t["average_us"]:.0f} us')
        if any(t['failed']):
            text += '; failed at ' + ', '.join(f'{step} {n}' for step, n in zip(STEPS, t['failed']))
        out.append(text)
    if log.ip_off:
        out.append(f'lines a second with no thread suspended (VICTORY_STALL_IP=0): {log.ip_off}')
    if not t and not log.ip_off:
        out.append('threads the watchdog suspended: not said in this log (0.10.6.2 and older do not say)')
    r = suspension_totals([s for _, s in log.stall_suspended])
    if r:
        out.append(f'threads suspended in the reported stalls: {r["count"]} times in {r["lines"]} reports, '
                   f'{r["ms"]:.1f} ms in all, the longest {r["longest_us"]} us')
    if log.unresumed:
        out.append(f'warnings that a thread may still be suspended (a ResumeThread failed): {len(log.unresumed)}')
    return out


def render(log, threshold_ms=500.0, bucket_s=180.0, limit=40, all_window_lines=False, name='log'):
    out = []
    say = out.append
    say(f'foxhound stall report: {name}')
    if log.header:
        head, _, switches = log.header.partition('; switches: ')
        say(head)
        noted = [s for s in switches.split() if s.startswith(NOTED)]
        if noted:
            say('switches that bear on stalls: ' + ' '.join(noted))
    if log.preset:
        say(log.preset)
    levels = ', '.join(f'{k} {log.levels[k]}' for k in ('ERROR', 'WARN', 'INFO', 'DEBUG', 'TRACE') if log.levels[k])
    say(f'{log.lines} lines ({levels or "no tracing lines"})')
    if log.windows:
        first, last = log.windows[0]['when'], log.windows[-1]['when']
        longest = max(log.windows, key=lambda w: w['longest'])
        say(f'{len(log.windows)} frame-time windows from {clock_of(first)} to {clock_of(last)} '
            f'({(last - first).total_seconds():.0f} s); t is seconds since the first')
        counts = '; '.join(f'>= {ms:g} ms: {sum(w["longest"] >= ms for w in log.windows)}'
                           for ms in sorted({threshold_ms, 1000.0, 2000.0}))
        say(f'windows with a frame {counts}; the longest frame {longest["longest"]:.1f} ms '
            f'(window closed {clock_of(longest["when"])}, t={log.t(longest["when"]):.0f})')
    else:
        say('no frame-time windows in this log (the title never presented, or it is not a run log)')

    over, shown = long_windows(log, threshold_ms, limit)
    say('')
    say(f'== windows with a frame of {threshold_ms:g} ms or more: {len(over)}'
        + (f', the {len(shown)} longest shown in time order (--limit 0: all)' if len(shown) < len(over) else '') + ' ==')
    if shown:
        say('window closed   t (s)  frames  median     p99   longest  >100ms | card idle  behind    wait   lists     ran'
            '    rest  busy% | title/shown presents')
        elision = False
        for w in shown:
            c = w['clock'] or {}
            mark = '' if not c or c.get('measured') else '*'
            elision = elision or bool(mark)
            presents = f'{w["presents"][0]}/{w["presents"][1]}' if w['presents'] else '-'
            say(f'{clock_of(w["when"])}  {log.t(w["when"]):6.0f}  {w["frames"]:6d}  {w["median"]:6.1f}  {w["p99"]:6.1f}  '
                f'{w["longest"]:8.1f}  {w["over100"]:6d} | {num(c.get("idle")):>9}  {num(c.get("behind")):>6}  '
                f'{num(c.get("wait")):>6}  {num(c.get("lists")):>6}  {num(c.get("ran")):>6}  {num(c.get("rest")) + mark:>7}  '
                f'{num(c.get("busy"), 0):>5} | {presents}')
        if elision:
            say('* by elimination (an older wording): the idle time the line does not split out; with the async line it')
            say('  may include time the line stood at a title fence wait, held lists still being translated, or ran a')
            say('  present or other work of ours.')

    say('')
    say(f'== stalls by time, buckets of {bucket_s:g} s (memory from the memory inventory lines) ==')
    say('t from-to     start         windows  >=thr  >=1s  >=2s  longest ms | private GiB  working set GiB  pressure'
        ' | hard faults  stall reports')
    origin = log.origin
    for index, r in buckets(log, threshold_ms, bucket_s):
        start = origin + dt.timedelta(seconds=index * bucket_s) if origin else None
        ws = f'{min(r["ws"]) / 2**30:.1f}-{max(r["ws"]) / 2**30:.1f}' if r['ws'] else '-'
        pressure = f'{100 * sum(r["pressure"]) / len(r["pressure"]):.0f}%' if r['pressure'] else '-'
        private = f'{r["private"] / 2**30:.1f}' if r['private'] is not None else '-'
        span = f'{index * bucket_s:g}-{(index + 1) * bucket_s:g}'
        say(f'{span:<12}  {clock_of(start):<12}  {r["windows"]:7d}  {r["over"]:5d}  {r["over1s"]:4d}  {r["over2s"]:4d}  '
            f'{num(r["longest"]):>10} | {private:>11}  {ws:>15}  {pressure:>8} | {num(r["hard"], 0):>11}  '
            f'{r["reports"]:13d}')
    say(f'(>=thr: windows with a frame of {threshold_ms:g} ms or more)')

    say('')
    say(f'== the launcher\'s memory lines: {len(log.memory)} (t from the launcher\'s start) ==')
    for t, f in log.memory:
        if 'game_pid' in f:
            say(f't={t}s game working set {f.get("game_working_set_GiB", "-")} GiB, private {f.get("game_private_bytes_GiB", "-")} GiB; '
                f'system available {f.get("system_available_GiB", "-")} GiB, commit {f.get("system_commit_GiB", "-")} of '
                f'{f.get("system_commit_limit_GiB", "-")} GiB')
        else:
            say(f't={t}s ' + ' '.join(f'{k}={v}' for k, v in f.items()))

    say('')
    say('== 0.10.6.2 lines ==')
    if not log.new:
        say('none in this log: written by 0.10.6.1 or older, or with VICTORY_STALL_WATCH=0')
    say(f'thread pools and the core plan: {len(log.pools)}')
    for when, target, message in log.pools[:limit or None]:
        say(f'  {clock_of(when)}  {target}: {message}')
    total = sum(n for _, n, _ in log.dropped)
    splits = [drop_split(message) for _, _, message in log.dropped]
    known = [s for s in splits if s]
    split = ''
    if known:
        info, warn, error = (sum(s[i] for s in known) for i in range(3))
        unsplit = len(splits) - len(known)
        split = (f' ({info} info or lower, {warn} warnings, {error} errors'
                 + (f'; {unsplit} lines without the split, as 0.10.6.2 wrote them' if unsplit else '') + ')')
    say(f'log lines dropped because the writer could not keep up: {total} in {len(log.dropped)} lines{split}')
    for when, _, message in log.dropped[:limit or None]:
        say(f'  {clock_of(when)}  t={log.t(when):.0f}  {message}')
    text = second_drop_summary(log)
    if text:
        say(text)
    for text in suspension_summary(log):
        say(text)
    for when, message in log.unresumed[:limit or None]:
        say(f'  {clock_of(when)}  t={log.t(when):.0f}  {message}')
    say(f'per-window and watchdog lines: {len(log.marks)}'
        + ('' if all_window_lines else ', those near the long frames shown above (--all-window-lines: all)'))
    if all_window_lines:
        for when, target, message in log.marks:
            say(f'  {clock_of(when)}  t={log.t(when):.0f}  {target}: {message}')
    elif log.marks:
        times = [m[0] for m in log.marks]
        for w in shown:
            low = w['when'] - dt.timedelta(seconds=w['longest'] / 1000 + 1.5)
            high = w['when'] + dt.timedelta(seconds=0.5)
            near = log.marks[bisect.bisect_left(times, low):bisect.bisect_right(times, high)]
            if near:
                say(f'  around the window closed {clock_of(w["when"])} (longest {w["longest"]:.1f} ms):')
                for when, target, message in near:
                    say(f'    {clock_of(when)}  {target}: {message}')

    found = reports(log)
    say('')
    say(f'== stall reports: {len(found)} ({len(log.stalls)} lines) ==')
    for report in found:
        for when, message in report:
            say(f'{clock_of(when)}  t={log.t(when):.1f}  {message}')
    return out


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument('log', help='a foxhound-*.log (or any file of the renderer\'s output)')
    p.add_argument('--threshold-ms', type=float, default=500.0, help='a window counts as long if its longest frame reached this (default 500)')
    p.add_argument('--bucket-s', type=float, default=180.0, help='seconds per row of the stall table (default 180)')
    p.add_argument('--limit', type=int, default=40, help='long windows (the longest) and one-off lines shown; 0: all (default 40)')
    p.add_argument('--all-window-lines', action='store_true', help='print every 0.10.6.2 per-window and watchdog line')
    args = p.parse_args(argv)
    if not (math.isfinite(args.threshold_ms) and args.threshold_ms > 0):
        p.error('--threshold-ms must be a positive number')
    if not (math.isfinite(args.bucket_s) and args.bucket_s > 0):
        p.error('--bucket-s must be a positive number')
    if args.limit < 0:
        p.error('--limit must be 0 or more')
    try:
        log = read(args.log)
    except OSError as error:
        p.error(str(error))
    try:
        sys.stdout.reconfigure(errors='replace')
    except (AttributeError, ValueError):
        pass
    print('\n'.join(render(log, args.threshold_ms, args.bucket_s, args.limit, args.all_window_lines, Path(args.log).name)))
    return 0


if __name__ == '__main__':
    sys.exit(main())

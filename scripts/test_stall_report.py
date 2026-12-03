"""Log-parser tests for stall_report.py with synthetic lines (no real logs: asset policy)."""
import contextlib
import io
import re
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))  # siblings, also under python -I
ROOT = Path(__file__).resolve().parents[1]
import stall_report as sr  # noqa: E402
from compare_runs import STAMP  # noqa: E402
from compare_shaders import ANSI  # noqa: E402

E = '\x1b'


def line(stamp, target, message, level='INFO'):
    """A line in the shape 0.10.6.1 wrote: dim time, green level, dim target, CRLF from the launcher."""
    return f'{E}[2m2026-12-02T{stamp}Z{E}[0m {E}[32m {level}{E}[0m {E}[2m{target}{E}[0m{E}[2m:{E}[0m {message}\r\n'


def field(key, value):
    return f'{E}[3m{key}{E}[0m{E}[2m={E}[0m{value}'


OLD_CLOCK = ("the card's clock per frame: nothing of ours queued {idle} ms (the card about 2% busy by this count), "
             "{behind} ms of that while the submitting thread was working (the card idle behind us), the rest while "
             "the title had not submitted; the submitting thread stood waiting for the card 1.7 ms")
NEW_CLOCK = ("the card's clock per frame: nothing of ours queued 1549.1 ms (the card about 2% busy by this count), "
             "12.1 ms of that while the submitting thread was working (the card idle behind us), 900.0 ms while our "
             "line stood at a wait the title queued, 100.0 ms while it held lists still being translated, 400.0 ms "
             "while it ran a present or other work of ours, the rest (137.0 ms) while the title had not submitted; "
             "the submitting thread stood waiting for the card 0.0 ms")
# The wording of a 0.10.6.2 build before the line's own work was measured: its rest still holds that work.
MID_CLOCK = ("the card's clock per frame: nothing of ours queued 1549.1 ms (the card about 2% busy by this count), "
             "12.1 ms of that while the submitting thread was working (the card idle behind us), 900.0 ms while our "
             "line stood at a wait the title queued, 100.0 ms while it held lists still being translated, the rest "
             "(537.0 ms) while the title had not submitted; the submitting thread stood waiting for the card 0.0 ms")


def window(longest, frames=30):
    return (f'frame times: {frames} frames, median 33.3 ms, p95 33.7, p99 {longest}, longest {longest}; '
            f'{int(longest >= 50)} over 50 ms, {int(longest >= 100)} over 100 ms')


def inventory(private, ws, pressure):
    return ('memory inventory; capacities are not additive ' + field('private_bytes', private) + ' '
            + field('working_set_bytes', ws) + ' ' + field('private_pressure', pressure))


NEW_LOG = ''.join([
    '# launcher 0.10.6.2; card: Test card 16.0 GB; console=series-s; display=fullscreen; switches: VICTORY_CORE_PLAN=1 '
    'VICTORY_DLSS=1 VICTORY_LOG_QUEUE=16384 VICTORY_STALL_MS=100\r\n',
    '# preset=foxhound; shader preparation=translation scan completed\r\n',
    '# memory t=0s system_available_GiB=24.65 system_commit_GiB=8.48 system_commit_limit_GiB=63.67\r\n',
    '# memory t=30s game_pid=7 game_working_set_GiB=5.01 game_private_bytes_GiB=8.15 system_available_GiB=19.01 '
    'system_commit_GiB=21.32 system_commit_limit_GiB=63.67\r\n',
    'foxhound renderer 0.10.6.2\r\n',
    line('10:00:00.100000', 'victory_gpu::cores', 'the core plan (VICTORY_CORE_PLAN=1): 8 physical cores of 16'),
    line('10:00:00.200000', 'victory_gpu::list::thin', 'list translation threads started: 8 (VICTORY_THIN_THREADS)'),
    line('10:00:00.300000', 'victory_hle::modules::dstorage', 'dstorage: workers (VICTORY_DSTORAGE_WORKERS) workers=8'),
    line('10:00:01.000000', 'victory_gpu::frame_times', window(33.8)),
    line('10:00:01.000100', 'victory_gpu::host', OLD_CLOCK.format(idle='10.0', behind='4.0')),
    line('10:00:01.500000', 'victory_gpu::memory_inventory', inventory(2**34, 2**33, 'true')),
    line('10:00:02.000000', 'victory_gpu::device', 'something the title asked for went wrong', 'WARN'),
    line('10:00:03.500000', 'victory_hle::stall', 'this second: 1234 hard faults, 56000 page faults; the title 900 ms CPU'),
    line('10:00:04.500000', 'victory_hle::stall', 'this second: hard faults 66, page faults 900'),
    line('10:00:05.000000', 'victory_gpu::frame_times', window(3134.4, 2)),
    line('10:00:05.000100', 'victory_gpu::host', NEW_CLOCK),
    line('10:00:05.000200', 'victory_gpu::stall_marks',
         'presents per window: the title 2, shown 2; the frame meter took 3.1 ms (longest 1.2)'),
    line('10:00:05.001000', 'victory_hle::stall', 'stall: 3134 ms without a title present, 156 samples'),
    line('10:00:05.001010', 'victory_hle::stall', 'stall: title-main paging 80%, called from victory-image-0011.dll+0x1234'),
    line('10:00:05.001020', 'victory_hle::stall', 'stall: host context at the start: submit phase none'),
    'log: 12 lines dropped because the writer could not keep up (VICTORY_LOG_QUEUE=16384)\r\n',
    line('10:00:09.000000', 'victory_hle::stall', 'stall: 400 ms without a title present, 20 samples'),
    line('10:03:10.000000', 'victory_gpu::frame_times', window(1200.0, 20)),
    line('10:03:10.000100', 'victory_gpu::host', OLD_CLOCK.format(idle='1000.0', behind='10.0')),
    line('10:03:10.500000', 'victory_gpu::memory_inventory', inventory(2**35, 2**32, 'false')),
    line('10:03:11.000000', 'victory_gpu::host', 'the device was removed', 'ERROR'),
])

def plain(stamp, target, message, level='INFO'):
    """A line in the shape 0.10.6.2 writes to the launcher's pipe: no colours."""
    return f'2026-12-03T{stamp}Z {level:>5} {target}: {message}\n'


def rust_text(path):
    """A Rust source with its string continuations (a backslash, the line end, the indent) joined, so
    that a message split over lines reads as it is logged."""
    return re.sub(r'\\\n\s*', '', (ROOT / path).read_text(encoding='utf-8'))


# The watchdog's lines exactly as crates/victory-hle/src/stall.rs writes them (its unit tests hold the
# same strings; RealWording checks that they still do).
REAL_START = ('the stall watchdog runs: no title present for 100 ms is a stall (VICTORY_STALL_MS), sampled every 20 ms '
              '(VICTORY_STALL_SAMPLE_MS), reported from 250 ms (VICTORY_STALL_REPORT_MS), at most 20 reports a minute '
              'under 1 s (VICTORY_STALL_REPORTS), instruction pointers read (VICTORY_STALL_IP=0: not read); a line a '
              'second (VICTORY_STALL_WATCH=0: no watchdog)')
REAL_SECOND = ('this second: 1234 hard faults, 56000 page faults; CPU ms the title 900, ours 420, driver and system 60; 3 '
               'threads ready but not running (1 of the title); card memory 9.0 of 14.0 GiB, shared 0.5 of 16.0 GiB; '
               'DirectStorage 120 done, 85.0 MiB, queue wait p50/p99/max 0.2/3.1/5.0 ms, latency 1.0/9.0/12.0 ms, 3 waiting, '
               '2 running, 2 waits for room (1.5 ms); log 53 lines, 18.0 KiB, 0 dropped, longest write 0.3 ms, queue peak '
               '60; the frame meter 1.2 ms (longest 0.9); stalls ended 2: 1 under 250 ms, 1 under 1 s, 0 of 1 s or more, 1 '
               'not reported; threads suspended 150 times, 4.6 ms in all (longest 95 us, average 30 us); the watchdog 0.8 ms')
# The same line written during a stall, by a watchdog that was itself held up.
REAL_SECOND_IN_STALL = ('this second: 7 hard faults, 300 page faults; CPU ms the title 20, ours 400, driver and system 5; 9 '
                        'threads ready but not running (2 of the title); card memory not read in a stall; DirectStorage 0 '
                        'done, 0.0 MiB, queue wait p50/p99/max 0.0/0.0/0.0 ms, latency 0.0/0.0/0.0 ms, 12 waiting, 4 '
                        'running, 0 waits for room (0.0 ms); log 3 lines, 1.2 KiB, 0 dropped, longest write 0.1 ms, queue '
                        'peak 3; the frame meter 0.0 ms (longest 0.0); stalls ended 0: 0 under 250 ms, 0 under 1 s, 0 of 1 '
                        's or more, 0 not reported; threads suspended 85 times, 3.9 ms in all (longest 402 us, average 45 '
                        'us), failed at SuspendThread 0, GetThreadContext 1, ReadProcessMemory 2, ResumeThread 0; the '
                        'watchdog 31.5 ms; the watchdog held up 350 ms')
REAL_REPORT = [
    'stall: 3134 ms without a title present, 150 samples every 20 ms; the process had 1234 hard faults and 56000 '
    'page faults meanwhile; 2 stalls not reported since the last report (VICTORY_STALL_REPORTS=20 a minute under 1 s); '
    'threads suspended 100 times, 3.4 ms in all (longest 120 us, average 34 us)',
    'stall: share of thread samples running/ready/paging/waiting on objects/sleeping/locks/other, CPU ms: the '
    'title (12 threads) 10/10/80/0/0/0/0% 400 ms; ours (80 threads) 0/0/0/40/10/50/0% 420 ms (victory-list 300, dstorage 80, '
    'victory-submit 40); thread pool (1 threads) 0/0/0/100/0/0/0% 0 ms',
    'stall: thread 42 title-main (presents, submits lists): paging 80%, running 20%; waits WrPageIn 80%; labels no '
    'label 80%, FrameWait 20%; code victory-image-0011.dll+0x1000 50%, ntdll.dll+0x9000 30%, '
    'victory-image-0011.dll+0x7000 20%; called from victory-image-0011.dll+0x2345 < victory-image-0011.dll+0x6000 '
    '40%, victory-image-0011.dll+0x3000 10%',
    'stall: thread 43 (waits for frames): not in the samples (it had ended, or the snapshots were lost)',
    'stall: at the start the submitting thread was waiting for the card to run a submission for 100 ms, our line '
    'held 3 and stood at lists being translated for 50 ms, the card idle for 200 ms; longest seen: waiting for the '
    'card to run a submission 2100 ms, our line at lists being translated 2050 ms, the card idle 2200 ms; '
    'DirectStorage at most 12 waiting and 4 running, the oldest request 300 ms; pipelines being made at most 0; '
    'submissions begun/finished 100/98 at the start, 100/98 at the last sample',
]
REAL_PLAN = ("threads of ours by the processor's cores (VICTORY_CORE_PLAN=1; 0: by its logical processors, as before; "
             'VICTORY_DSTORAGE_WORKERS and VICTORY_PIPELINE_WORKERS still win)')
REAL_WORKERS = 'dstorage: workers (VICTORY_DSTORAGE_WORKERS, VICTORY_DSTORAGE_PRIORITY); how many: '
REAL_HOW_MANY = ('as asked (VICTORY_DSTORAGE_WORKERS, at most 64)', "the core plan's (VICTORY_CORE_PLAN=1)",
                 "one per logical processor, as before (VICTORY_CORE_PLAN=1: the core plan's)")

REAL_LOG = ''.join([
    plain('10:00:00.010000', 'victory_hle::stall', REAL_START),
    plain('10:00:00.100000', 'victory_gpu::cores', REAL_PLAN + ' physical=8 logical=16 storage_workers=8 pipeline_workers=4'),
    plain('10:00:00.200000', 'victory_hle::modules::dstorage',
          REAL_WORKERS + REAL_HOW_MANY[1] + ' workers=8 priority=-1 chosen_by=VICTORY_CORE_PLAN'),
    plain('10:00:00.300000', 'victory_gpu::land', 'victory-land threads started: 3 beside the caller (VICTORY_LAND_THREADS=4)'),
    plain('10:00:00.400000', 'victory_gpu::shadow', 'victory-wide threads started: 4 (VICTORY_WIDE_THREADS)'),
    plain('10:00:01.000000', 'victory_gpu::frame_times', window(33.8)),
    plain('10:00:01.500000', 'victory_hle::stall', REAL_SECOND),
    plain('10:00:02.500000', 'victory_hle::stall', REAL_SECOND_IN_STALL),
    plain('10:00:04.200000', 'victory_gpu::frame_times', window(3134.4, 2)),
    plain('10:00:04.200100', 'victory_gpu::host', NEW_CLOCK),
    plain('10:00:04.200200', 'victory_gpu::host::stall',
          'presents per window: the title 2, shown 2; the frame meter took 3.1 ms (longest 1.2)'),
] + [plain(f'10:00:04.20{3 + i}000', 'victory_hle::stall', text) for i, text in enumerate(REAL_REPORT)])

OLD_LOG = ''.join([
    '# launcher 0.10.6.1; card: Test card; switches: VICTORY_PRIVATE_TARGET_MB=24576 VICTORY_THIN_THREADS=8\r\n',
    line('10:00:01.000000', 'victory_gpu::frame_times', window(700.0, 3)),
    line('10:00:01.000100', 'victory_gpu::host', OLD_CLOCK.format(idle='600.0', behind='12.5')),
])


class Parsing(unittest.TestCase):
    def setUp(self):
        self.log = sr.scan(io.StringIO(NEW_LOG.replace('\r\n', '\n')))

    def test_same_patterns_as_the_other_scripts(self):
        self.assertEqual(sr.ANSI.pattern, ANSI.pattern)
        self.assertEqual(sr.STAMP.pattern, STAMP.pattern)

    def test_lines_and_header(self):
        log = self.log
        self.assertTrue(log.header.startswith('# launcher 0.10.6.2; card: Test card'))
        self.assertTrue(log.preset.startswith('# preset=foxhound'))
        self.assertEqual(log.levels['ERROR'], 1)
        self.assertEqual(log.levels['WARN'], 1)
        self.assertEqual([len(log.windows), len(log.memory), len(log.inventory)], [3, 2, 2])
        self.assertEqual(log.memory[1][1]['game_private_bytes_GiB'], '8.15')
        self.assertEqual(log.origin, log.windows[0]['when'])
        self.assertAlmostEqual(log.t(log.windows[2]['when']), 189.0)

    def test_ansi_fields(self):
        # 0.10.6.1 logs colour key=value pairs; a parser that does not strip ANSI misses private_pressure=true.
        self.assertEqual([x[3] for x in self.log.inventory], [True, False])
        self.assertEqual(self.log.inventory[0][1], 2**34)
        raw = NEW_LOG.splitlines()[10]
        self.assertIn(E, raw)
        self.assertNotIn(E, sr.clean(raw))
        self.assertIn('private_pressure=true', sr.clean(raw))

    def test_windows_and_card_clock(self):
        quiet, frozen, late = self.log.windows
        self.assertEqual((frozen['frames'], frozen['longest'], frozen['over100']), (2, 3134.4, 1))
        self.assertFalse(quiet['clock']['measured'])
        self.assertAlmostEqual(quiet['clock']['rest'], 6.0)
        c = frozen['clock']
        self.assertTrue(c['measured'])
        self.assertEqual((c['idle'], c['behind'], c['wait'], c['lists'], c['ran'], c['rest'], c['busy']),
                         (1549.1, 12.1, 900.0, 100.0, 400.0, 137.0, 2.0))
        # Without the line's own work the rest is still partly by elimination.
        mid = sr.card_clock(MID_CLOCK)
        self.assertFalse(mid['measured'])
        self.assertEqual((mid['wait'], mid['lists'], mid['rest']), (900.0, 100.0, 537.0))
        self.assertNotIn('ran', mid)
        self.assertAlmostEqual(late['clock']['rest'], 990.0)
        self.assertEqual(frozen['presents'], (2, 2))
        self.assertEqual(frozen['meter'], (3.1, 1.2))
        self.assertIsNone(quiet['presents'])

    def test_new_lines(self):
        log = self.log
        self.assertEqual(len(log.pools), 3)
        self.assertEqual(len(log.marks), 3)
        self.assertEqual([sr.hard_faults(m[2]) for m in log.marks], [1234, 66, None])
        self.assertEqual([d[1] for d in log.dropped], [12])
        self.assertEqual(log.dropped[0][0], log.stalls[2][0])  # a line without a time takes the last one seen
        found = sr.reports(log)
        self.assertEqual([len(r) for r in found], [3, 1])

    def test_a_watchdog_line_naming_a_pool_switch_is_a_mark(self):
        # The watchdog's per-second line may name the core plan (house style puts the switch in
        # parentheses); it stays a mark, and its hard faults reach the bucket table.
        log = sr.scan(io.StringIO(''.join([
            line('10:00:01.000000', 'victory_gpu::frame_times', window(33.8)),
            line('10:00:01.500000', 'victory_hle::stall',
                 'this second: 5 hard faults, 900 page faults; 3 threads ready but not running '
                 '(VICTORY_CORE_PLAN=0: the pools by the logical processors)'),
        ])))
        self.assertEqual(log.pools, [])
        self.assertEqual(len(log.marks), 1)
        self.assertEqual(sr.hard_faults(log.marks[0][2]), 5)
        self.assertEqual(dict(sr.buckets(log, 500.0, 180.0))[0]['hard'], 5)

    def test_buckets(self):
        rows = dict(sr.buckets(self.log, 500.0, 180.0))
        self.assertEqual(sorted(rows), [0, 1])
        first, second = rows[0], rows[1]
        self.assertEqual((first['windows'], first['over'], first['over1s'], first['over2s']), (2, 1, 1, 1))
        self.assertEqual((first['longest'], first['hard'], first['reports']), (3134.4, 1300, 2))
        self.assertEqual((second['windows'], second['over'], second['over1s'], second['over2s']), (1, 1, 1, 0))
        self.assertEqual((second['private'], second['pressure'], second['hard']), (2**35, [False], None))
        self.assertEqual(sorted(dict(sr.buckets(self.log, 500.0, 60.0))), [0, 3])

    def test_render(self):
        text = '\n'.join(sr.render(self.log, 500.0, 180.0, 40, False, 'x.log'))
        self.assertIn('switches that bear on stalls: VICTORY_CORE_PLAN=1 VICTORY_LOG_QUEUE=16384 VICTORY_STALL_MS=100', text)
        self.assertNotIn('VICTORY_DLSS', text)
        self.assertIn('windows with a frame >= 500 ms: 2; >= 1000 ms: 2; >= 2000 ms: 1', text)
        self.assertIn('400.0    137.0 ', text)
        self.assertIn('990.0*', text)
        self.assertIn('* by elimination', text)
        self.assertIn('2/2', text)
        self.assertIn('t=30s game working set 5.01 GiB, private 8.15 GiB', text)
        self.assertIn('log lines dropped because the writer could not keep up: 12 in 1 lines', text)
        self.assertIn('around the window closed 10:00:05.000 (longest 3134.4 ms):', text)
        self.assertIn('victory_hle::stall: this second: 1234 hard faults', text)
        self.assertIn('== stall reports: 2 (4 lines) ==', text)
        self.assertIn('stall: title-main paging 80%, called from victory-image-0011.dll+0x1234', text)
        self.assertNotIn('none in this log', text)
        short = '\n'.join(sr.render(self.log, 500.0, 180.0, 1, False, 'x.log'))
        self.assertIn('the 1 longest shown', short)
        self.assertNotIn('990.0*', short)
        every = '\n'.join(sr.render(self.log, 2000.0, 180.0, 0, True, 'x.log'))
        self.assertIn('victory_hle::stall: this second: hard faults 66', every)

    def test_old_log(self):
        log = sr.scan(io.StringIO(OLD_LOG))
        text = '\n'.join(sr.render(log, 500.0, 180.0, 40, False, 'old.log'))
        self.assertIn('none in this log: written by 0.10.6.1 or older', text)
        self.assertIn('587.5*', text)
        self.assertIn('== stall reports: 0 (0 lines) ==', text)
        empty = '\n'.join(sr.render(sr.scan(io.StringIO('')), 500.0, 180.0, 40, False, 'empty.log'))
        self.assertIn('no frame-time windows in this log', empty)


class RealWording(unittest.TestCase):
    """The parser on the lines as the 0.10.6.2 code writes them (no colours)."""

    def test_the_card_clock_fixture_is_the_code_s_wording(self):
        # The format string with its numbers taken out reads as the fixture with its numbers taken out.
        code = rust_text('crates/victory-gpu/src/host/stall.rs')
        format = re.search(r'"(the card\'s clock per frame: [^"]*)"', code)[1]
        words = re.sub(r'\{[^}]*\}', '#', format)
        self.assertEqual(words, re.sub(r'\d+(?:\.\d+)?', '#', NEW_CLOCK))
        for clause in ('ms while it ran a present or other work of ours, the rest (', 'ms) while the title had not submitted'):
            self.assertIn(clause, words)

    def test_the_fixture_is_the_code_s_wording(self):
        tests = rust_text('crates/victory-hle/src/stall/tests.rs')
        self.assertIn(REAL_SECOND, tests)
        for text in REAL_REPORT:
            self.assertIn(text, tests)
        stall = rust_text('crates/victory-hle/src/stall.rs')
        start = re.search(r'"(the stall watchdog runs: [^"]*)"', stall)[1]
        self.assertEqual(start.format(100, 20, 250, 20, 'read'), REAL_START)
        for piece in ('"this second: ', '; card memory not read in a stall', '; the watchdog held up {} ms',
                      '; called from {called}', '" < {}"'):
            self.assertIn(piece, stall)
        self.assertIn('"' + REAL_PLAN + '"', rust_text('crates/victory-gpu/src/cores.rs'))
        dstorage = rust_text('crates/victory-hle/src/modules/dstorage.rs')
        self.assertIn('"' + REAL_WORKERS + '{}"', dstorage)
        for words in REAL_HOW_MANY:
            self.assertIn('"' + words + '"', dstorage)
        self.assertIn('"{name} threads started: {started} beside the caller ({switch}={threads})"',
                      rust_text('crates/victory-gpu/src/land.rs'))

    def test_the_lines_land_where_the_report_wants_them(self):
        log = sr.scan(io.StringIO(REAL_LOG))
        self.assertEqual(log.levels['INFO'], 16)
        self.assertEqual([m[2] for m in log.marks],
                         [REAL_START, REAL_SECOND, REAL_SECOND_IN_STALL,
                          'presents per window: the title 2, shown 2; the frame meter took 3.1 ms (longest 1.2)'])
        self.assertEqual([sr.hard_faults(m[2]) for m in log.marks], [None, 1234, 7, None])
        self.assertEqual([p[1] for p in log.pools], ['victory_gpu::cores', 'victory_hle::modules::dstorage',
                                                     'victory_gpu::land', 'victory_gpu::shadow'])
        frozen = log.windows[1]
        self.assertEqual((frozen['presents'], frozen['meter']), ((2, 2), (3.1, 1.2)))
        self.assertTrue(frozen['clock']['measured'])
        found = sr.reports(log)
        self.assertEqual([len(r) for r in found], [5])
        self.assertEqual([m for _, m in found[0]], REAL_REPORT)
        self.assertEqual(dict(sr.buckets(log, 500.0, 180.0))[0]['hard'], 1241)
        self.assertEqual(dict(sr.buckets(log, 500.0, 180.0))[0]['reports'], 1)
        text = '\n'.join(sr.render(log, 500.0, 180.0, 40, False, 'real.log'))
        self.assertIn('== stall reports: 1 (5 lines) ==', text)
        self.assertIn('called from victory-image-0011.dll+0x2345 < victory-image-0011.dll+0x6000 40%', text)
        self.assertIn('the watchdog held up 350 ms', text)
        self.assertIn('thread pools and the core plan: 4', text)

    def test_each_how_many_lands_in_the_pools(self):
        for words in REAL_HOW_MANY:
            log = sr.scan(io.StringIO(plain('10:00:00.200000', 'victory_hle::modules::dstorage',
                                            REAL_WORKERS + words + ' workers=8 priority=-1')))
            self.assertEqual(len(log.pools), 1, words)
            self.assertEqual(log.marks, [])

    def test_the_0_10_6_2_1_fixtures_are_the_code_s_wording(self):
        tests = rust_text('crates/victory-hle/src/stall/tests.rs')
        self.assertIn(REAL_UNRESUMED, tests)
        stall = rust_text('crates/victory-hle/src/stall.rs')
        for piece in ('"threads suspended {} times, {:.1} ms in all (longest {} us, average {} us)"',
                      '", failed at SuspendThread {}, GetThreadContext {}, ReadProcessMemory {}, ResumeThread {}"',
                      '"; no thread suspended (VICTORY_STALL_IP=0)"'):
            self.assertIn(piece, stall)
        # The writer's line about drops: 0.10.6.2's words, then the split; the fixture, with its numbers
        # taken out, reads as the format with its fields taken out.
        # The line a second's drops by severity, when there were any.
        self.assertIn(REAL_SECOND_DROPPING, tests)
        for piece in ('"; log {} lines, {:.1} KiB, {} dropped"', '" ({} info or lower, {} warnings, {} errors)"',
                      '", longest write {:.1} ms, queue peak {}; the frame meter {:.1} ms (longest {:.1}); stalls ended {}: '
                      '{} under 250 ms, {} under 1 s, {} of 1 s or more, {} not reported"'):
            self.assertIn(piece, stall)
        logging = rust_text('crates/victory-core/src/logging.rs')
        format = re.search(r'WARN victory_core::logging: (log: [^"]*?)\\n"', logging)[1]
        self.assertTrue(format.startswith('log: {} lines dropped because the writer could not keep up '
                                          '(VICTORY_LOG_QUEUE={capacity})'), format)
        self.assertEqual(re.sub(r'\{[^}]*\}', '#', format), re.sub(r'\d+', '#', REAL_DROPPED))


# 0.10.6.2.1: the writer's line about drops with their split by severity, as crates/victory-core/src/logging.rs
# writes it; the line a second with VICTORY_STALL_IP=0; the watchdog's warning after a ResumeThread that failed
# (crates/victory-hle/src/stall/tests.rs holds the same words).
REAL_DROPPED = ('log: 9 lines dropped because the writer could not keep up (VICTORY_LOG_QUEUE=16384): 6 info or lower, '
                '2 warnings, 1 errors')
REAL_SECOND_IP_OFF = REAL_SECOND.replace('threads suspended 150 times, 4.6 ms in all (longest 95 us, average 30 us)',
                                         'no thread suspended (VICTORY_STALL_IP=0)')
REAL_UNRESUMED = ('the stall watchdog suspended threads 2 times and resumed them 1 times: a ResumeThread failed, and a '
                  'thread may still be suspended (VICTORY_STALL_IP=0: none suspended)')
# The line a second when log lines were dropped that second: the split by severity follows the count.
REAL_SECOND_DROPPING = REAL_SECOND.replace(
    'log 53 lines, 18.0 KiB, 0 dropped, longest write 0.3 ms, queue peak 60;',
    'log 53 lines, 18.0 KiB, 9 dropped (6 info or lower, 2 warnings, 1 errors), longest write 250.0 ms, queue peak 16384;')
# Short suspensions: each line's time in all rounds to 0.0 ms, its average does not.
SHORT_SUSPENSIONS = REAL_SECOND.replace('threads suspended 150 times, 4.6 ms in all (longest 95 us, average 30 us)',
                                        'threads suspended 2 times, 0.0 ms in all (longest 30 us, average 20 us)')


class DiagnosticRefinement(unittest.TestCase):
    """0.10.6.2.1: log lines dropped by severity, and the watchdog's thread suspensions."""

    LOG = ''.join([
        plain('10:00:00.500000', 'victory_gpu::frame_times', window(33.8)),
        plain('10:00:01.000000', 'victory_hle::stall', REAL_SECOND),
        plain('10:00:02.000000', 'victory_hle::stall', REAL_SECOND_IN_STALL),
        plain('10:00:02.100000', 'victory_core::logging', REAL_DROPPED, 'WARN'),
        plain('10:00:02.200000', 'victory_hle::stall', REAL_UNRESUMED, 'WARN'),
        # The 0.10.6.2 words, without a time and without the split.
        'log: 3 lines dropped because the writer could not keep up (VICTORY_LOG_QUEUE=16384)\n',
        plain('10:00:03.000000', 'victory_hle::stall', REAL_SECOND_IP_OFF),
    ] + [plain(f'10:00:04.20{3 + i}000', 'victory_hle::stall', text) for i, text in enumerate(REAL_REPORT)])

    def test_the_clause_is_parsed(self):
        self.assertEqual(sr.suspensions(REAL_SECOND),
                         {'count': 150, 'ms': 4.6, 'longest_us': 95, 'average_us': 30, 'failed': (0, 0, 0, 0)})
        self.assertEqual(sr.suspensions(REAL_SECOND_IN_STALL),
                         {'count': 85, 'ms': 3.9, 'longest_us': 402, 'average_us': 45, 'failed': (0, 1, 2, 0)})
        self.assertEqual(sr.suspensions(REAL_REPORT[0])['count'], 100)
        self.assertIsNone(sr.suspensions(REAL_SECOND_IP_OFF))
        self.assertIn(sr.NOT_SUSPENDED, REAL_SECOND_IP_OFF)
        self.assertIsNone(sr.suspensions('this second: 1234 hard faults, 56000 page faults; the title 900 ms CPU'))
        # The clause changes nothing else the reader takes from the line.
        for line in (REAL_SECOND, REAL_SECOND_IN_STALL, REAL_SECOND_IP_OFF, REAL_UNRESUMED):
            self.assertIsNone(sr.STARTED.search(line), line)
            self.assertIsNone(sr.DROPPED.match(line), line)
        self.assertEqual([sr.hard_faults(x) for x in (REAL_SECOND, REAL_SECOND_IN_STALL, REAL_UNRESUMED)], [1234, 7, None])

    def test_drops_by_severity_are_parsed(self):
        self.assertEqual(sr.drop_split(REAL_DROPPED), (6, 2, 1))
        self.assertTrue(sr.DROPPED.match(REAL_DROPPED))
        self.assertIsNone(sr.drop_split('log: 12 lines dropped because the writer could not keep up (VICTORY_LOG_QUEUE=16384)'))

    def test_the_lines_land_and_are_summed(self):
        log = sr.scan(io.StringIO(self.LOG))
        self.assertEqual([d[1] for d in log.dropped], [9, 3])
        self.assertEqual([s['count'] for _, s in log.suspended], [150, 85])
        self.assertEqual(log.ip_off, 1)
        self.assertEqual([s['count'] for _, s in log.stall_suspended], [100])
        self.assertEqual([m for _, m in log.unresumed], [REAL_UNRESUMED])
        self.assertEqual(log.pools, [])
        self.assertEqual([sr.hard_faults(m[2]) for m in log.marks], [1234, 7, None, 1234])
        self.assertEqual([len(r) for r in sr.reports(log)], [5])
        totals = sr.suspension_totals([s for _, s in log.suspended])
        self.assertEqual((totals['lines'], totals['count'], totals['longest_us'], totals['failed']), (2, 235, 402, (0, 1, 2, 0)))
        self.assertAlmostEqual(totals['ms'], 8.5)
        self.assertIsNone(sr.suspension_totals([]))
        text = '\n'.join(sr.render(log, 500.0, 180.0, 40, True, 'refined.log'))
        self.assertIn('log lines dropped because the writer could not keep up: 12 in 2 lines (6 info or lower, 2 warnings, '
                      '1 errors; 1 lines without the split, as 0.10.6.2 wrote them)', text)
        # The average weights each line's by its count: (150 * 30 + 85 * 45) / 235 = 35.4 us.
        self.assertAlmostEqual(totals['average_us'], 8325 / 235)
        self.assertIn('threads the watchdog suspended (lines a second): 235 times in 2 lines, 8.5 ms in all, the longest '
                      '402 us, on average 35 us; failed at SuspendThread 0, GetThreadContext 1, ReadProcessMemory 2, '
                      'ResumeThread 0', text)
        self.assertIn('lines a second with no thread suspended (VICTORY_STALL_IP=0): 1', text)
        self.assertIn('threads suspended in the reported stalls: 100 times in 1 reports, 3.4 ms in all, the longest 120 us', text)
        self.assertIn('warnings that a thread may still be suspended (a ResumeThread failed): 1', text)
        self.assertIn(REAL_UNRESUMED, text)
        self.assertIn('== stall reports: 1 (5 lines) ==', text)

    def test_short_suspensions_average_their_lines_averages(self):
        """Lines of "0.0 ms in all": the average and the time in all come from the lines' averages and counts."""
        log = sr.scan(io.StringIO(''.join(
            plain(f'10:00:0{i}.500000', 'victory_hle::stall', SHORT_SUSPENSIONS) for i in range(5))))
        self.assertEqual([s['ms'] for _, s in log.suspended], [0.0] * 5)
        totals = sr.suspension_totals([s for _, s in log.suspended])
        self.assertEqual((totals['lines'], totals['count'], totals['longest_us']), (5, 10, 30))
        self.assertAlmostEqual(totals['average_us'], 20.0)
        self.assertAlmostEqual(totals['ms'], 0.2)   # 10 suspensions of 20 us, not 0.0
        text = '\n'.join(sr.suspension_summary(log))
        self.assertIn('threads the watchdog suspended (lines a second): 10 times in 5 lines, 0.2 ms in all, the longest '
                      '30 us, on average 20 us', text)
        # Lines of different counts: each average weighs as much as its count.
        mixed = [sr.suspensions(SHORT_SUSPENSIONS), sr.suspensions(REAL_SECOND)]
        totals = sr.suspension_totals(mixed)
        self.assertAlmostEqual(totals['average_us'], (2 * 20 + 150 * 30) / 152)
        self.assertAlmostEqual(totals['ms'], 4.6)  # the lines' own sum is the larger here
        zero = sr.suspension_totals([sr.suspensions(REAL_SECOND.replace(
            'threads suspended 150 times, 4.6 ms in all (longest 95 us, average 30 us)',
            'threads suspended 0 times, 0.0 ms in all (longest 0 us, average 0 us)'))])
        self.assertEqual((zero['count'], zero['ms'], zero['average_us']), (0, 0.0, 0.0))

    def test_drops_by_severity_in_the_line_a_second(self):
        self.assertEqual(sr.second_drops(REAL_SECOND_DROPPING), (9, (6, 2, 1)))
        self.assertEqual(sr.second_drops(REAL_SECOND), (0, None))
        self.assertEqual(sr.second_drops(REAL_SECOND_IN_STALL), (0, None))
        # 0.10.6.2 wrote only the count.
        old = REAL_SECOND.replace('0 dropped, longest write', '7 dropped, longest write')
        self.assertEqual(sr.second_drops(old), (7, None))
        self.assertIsNone(sr.second_drops('this second: 5 hard faults, 900 page faults'))
        # The clause changes nothing else the reader takes from the line.
        self.assertIsNone(sr.DROPPED.match(REAL_SECOND_DROPPING))
        self.assertIsNone(sr.drop_split(REAL_SECOND_DROPPING))
        self.assertEqual(sr.suspensions(REAL_SECOND_DROPPING), sr.suspensions(REAL_SECOND))
        self.assertEqual(sr.hard_faults(REAL_SECOND_DROPPING), 1234)
        log = sr.scan(io.StringIO(''.join([
            plain('10:00:01.000000', 'victory_hle::stall', REAL_SECOND),
            plain('10:00:02.000000', 'victory_hle::stall', REAL_SECOND_DROPPING),
            plain('10:00:03.000000', 'victory_hle::stall', old),
        ])))
        self.assertEqual([(n, s) for _, n, s in log.second_drops], [(9, (6, 2, 1)), (7, None)])
        self.assertEqual(len(log.marks), 3)
        self.assertEqual(log.dropped, [])  # not the writer's own line about drops
        text = '\n'.join(sr.render(log, 500.0, 180.0, 40, False, 'drops.log'))
        self.assertIn('log lines dropped by the lines a second: 16 in 2 seconds (6 info or lower, 2 warnings, 1 errors; '
                      '1 seconds without the split, as 0.10.6.2 wrote them)', text)
        quiet = '\n'.join(sr.render(sr.scan(io.StringIO(self.LOG)), 500.0, 180.0, 40, False, 'quiet.log'))
        self.assertNotIn('log lines dropped by the lines a second', quiet)

    def test_the_header_shows_the_switches_an_a_b_sets(self):
        """The switches the 0.10.6.2.1 A/B recipe sets are shown next to the stall table, so two runs can be matched."""
        header = ('# launcher 0.10.6.2.1; card: Test card 16.0 GB; console=series-s; display=fullscreen; switches: '
                  'VICTORY_DLSS=1 VICTORY_HELPER_PRIORITY=1 VICTORY_LOG_WARN_WAIT_MS=250 VICTORY_TEXTURE_NO_WAIT=1 '
                  'VICTORY_WC_NO_BACK=1 VICTORY_WC_NO_BACK_MIN_KB=1024\r\n')
        text = '\n'.join(sr.render(sr.scan(io.StringIO(header + self.LOG)), 500.0, 180.0, 40, False, 'ab.log'))
        self.assertIn('\nswitches that bear on stalls: VICTORY_HELPER_PRIORITY=1 VICTORY_LOG_WARN_WAIT_MS=250 '
                      'VICTORY_TEXTURE_NO_WAIT=1 VICTORY_WC_NO_BACK=1 VICTORY_WC_NO_BACK_MIN_KB=1024\n', text)
        self.assertNotIn('VICTORY_DLSS', text)
        # 0.10.6.2.1's launcher defaults: both shortcuts written out as 0, no warning wait (the code's 10 ms).
        plain_run = ('# launcher 0.10.6.2.1; card: Test card 16.0 GB; switches: VICTORY_HELPER_PRIORITY=1 '
                     'VICTORY_TEXTURE_NO_WAIT=0 VICTORY_WC_NO_BACK=0 VICTORY_WC_NO_BACK_MIN_KB=1024\r\n')
        text = '\n'.join(sr.render(sr.scan(io.StringIO(plain_run)), 500.0, 180.0, 40, False, 'plain.log'))
        self.assertIn('\nswitches that bear on stalls: VICTORY_HELPER_PRIORITY=1 VICTORY_TEXTURE_NO_WAIT=0 '
                      'VICTORY_WC_NO_BACK=0 VICTORY_WC_NO_BACK_MIN_KB=1024\n', text)
        for switch in ('VICTORY_LOG_WARN_WAIT_MS', 'VICTORY_WC_NO_BACK', 'VICTORY_TEXTURE_NO_WAIT'):
            self.assertTrue(switch.startswith(sr.NOTED), switch)

    def test_older_logs_say_nothing_of_suspensions(self):
        for fixture in (NEW_LOG.replace('\r\n', '\n'), OLD_LOG):
            text = '\n'.join(sr.render(sr.scan(io.StringIO(fixture)), 500.0, 180.0, 40, False, 'older.log'))
            self.assertIn('threads the watchdog suspended: not said in this log (0.10.6.2 and older do not say)', text)
            self.assertNotIn('info or lower', text)
            self.assertNotIn('may still be suspended', text)


class Command(unittest.TestCase):
    def test_main_reads_a_file(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / 'run.txt'
            path.write_bytes(b'\xef\xbb\xbf' + NEW_LOG.encode('utf-8') + b'\xff\xfe broken bytes\r\n')
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                self.assertEqual(sr.main([str(path), '--threshold-ms', '1000', '--bucket-s', '60']), 0)
            text = out.getvalue()
            self.assertIn('foxhound stall report: run.txt', text)
            self.assertIn('windows with a frame >= 1000 ms: 2; >= 2000 ms: 1', text)
            self.assertIn('== stall reports: 2 (4 lines) ==', text)
            with contextlib.redirect_stderr(io.StringIO()):
                for bad in (['--threshold-ms', 'nan'], ['--bucket-s', '0'], ['--limit', '-1']):
                    with self.assertRaises(SystemExit):
                        sr.main([str(path)] + bad)
                with self.assertRaises(SystemExit):
                    sr.main([str(Path(temp) / 'missing.txt')])


if __name__ == '__main__':
    unittest.main()

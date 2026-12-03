"""Log-parser tests for stall_report.py with synthetic lines (no real logs: asset policy)."""
import contextlib
import io
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))  # siblings, also under python -I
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
             "12.1 ms of that while the submitting thread was working, 900.0 ms while our line stood at a wait the "
             "title queued, 100.0 ms while it held lists still being translated, the rest (537.0 ms) while the title "
             "had not submitted; the submitting thread stood waiting for the card 0.0 ms")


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
        self.assertEqual((c['idle'], c['behind'], c['wait'], c['lists'], c['rest'], c['busy']),
                         (1549.1, 12.1, 900.0, 100.0, 537.0, 2.0))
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
        self.assertIn('537.0 ', text)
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

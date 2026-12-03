import tempfile
import unittest
from pathlib import Path
from profile_hotspots import summarize


class HotspotsTests(unittest.TestCase):
    def test_window_and_missing_fields(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(temp) / 'log'
            path.write_text('2026-12-02T00:00:00Z INFO victory_gpu::host: 30.0 fps, 33.3 ms/frame\n'
                            '2026-12-02T00:00:01Z INFO victory_gpu::host: preparing per frame, the submitting thread: 57.0 ms in its submissions: refreshes 14.0 in 40 flushes of 100, 85 of them known to copy nothing\n'
                            '2026-12-02T00:00:02Z INFO victory_gpu::host: preparing per frame, the submitting thread: 99.0 ms in its submissions: refreshes 30.0 in 40 flushes of 0, 0 of them known to copy nothing\n')
            result = summarize(path, 0, 2)
            self.assertEqual(result['prepare_ms']['median'], 57)
            self.assertEqual(result['refresh_no_copy_pct']['median'], 85)
            self.assertIsNone(result['readback_pieces']['median'])
            self.assertEqual(summarize(path)['refresh_no_copy_pct']['samples'], 1)
            with self.assertRaises(ValueError):
                summarize(path, float('nan'))
            with self.assertRaises(ValueError):
                summarize(path, 2, 1)


if __name__ == '__main__':
    unittest.main()

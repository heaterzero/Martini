"""Tests exercise the actual log parser, not the native renderer."""
import tempfile
import unittest
from pathlib import Path
from compare_runs import summarize
from compare_shaders import compare, scan


class LogTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.path = Path(self.temp.name) / 'sample.log'
        self.path.write_text('# launcher 0.10.8.0; test\n'
            '2026-12-02T00:00:00Z INFO victory_gpu::host: 30.0 fps, 33.3 ms/frame\n'
            '2026-12-02T00:00:01Z INFO victory_gpu::host: 20.0 fps, 50.0 ms/frame\n'
            '2026-12-02T00:00:01Z INFO victory_gpu::memory_inventory: memory inventory; private_bytes=1073741824\n'
            '2026-12-02T00:00:01Z INFO victory_gpu::pool: texture heap growth under pool lock calls=3 total_us=100 max_us=50\n'
            '2026-12-02T00:00:02Z INFO victory_gpu::pool: texture heap growth under pool lock calls=4 total_us=160 max_us=60\n'
            '2026-12-02T00:00:03Z INFO victory_gpu::host: 10.0 fps, 100.0 ms/frame\n', encoding='utf-8')

    def test_window(self):
        data = summarize(self.path, 0, 3)
        self.assertEqual(data['fps_interval_samples'], 2)
        self.assertEqual(data['median_interval_fps'], 25)
        self.assertEqual(data['peak_sampled_private_gib'], 1)
        self.assertEqual(data['growth_counter_delta']['total_us_between_samples'], 60)
        self.assertEqual(data['growth_counter_delta']['calls_between_samples'], 1)

    def test_empty_window(self):
        data = summarize(self.path, 5, 6)
        self.assertIsNone(data['median_interval_fps'])
        self.assertIsNone(data['growth_counter_delta'])

    def test_invalid_window(self):
        with self.assertRaises(ValueError):
            summarize(self.path, 3, 1)

    def test_missing_shader_not_success(self):
        a = Path(self.temp.name) / 'a.log'; b = Path(self.temp.name) / 'b.log'
        a.write_text('shader does not translate hash=abcd error=unsupported\n')
        b.write_text('unrelated output\n')
        self.assertEqual(compare(scan(a), scan(b))[0][1], 'not observed')
        b.write_text('shader translated hash=abcd\n')
        self.assertEqual(compare(scan(a), scan(b))[0][1], 'translated (GPU unverified)')


if __name__ == '__main__':
    unittest.main()

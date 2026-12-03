"""Deterministic algorithm model checks, not Rust or GPU integration tests."""
import bisect
import random
import unittest

RNG = random.Random(950)


def fit_sorted(pool, n, most):
    neg = [-x for x in pool]
    end = bisect.bisect_right(neg, -n)
    if end == 0 or pool[end - 1] > most:
        return None
    return pool[bisect.bisect_left(neg, -pool[end - 1])]


def old_prefix(sizes, count, cap):
    total = kept = 0
    for size in sizes[:count]:
        total += size
        if kept and total > cap:
            break
        kept += 1
    return sizes[:kept]


def new_prefix(sizes, count, cap, strict=False):
    total = kept = 0
    for size in sizes[:count]:
        total += size
        if (strict or kept) and total > cap:
            break
        kept += 1
    return sizes[:kept]


class PerformanceModels(unittest.TestCase):
    def test_snapshot_pool(self):
        pool = []
        for _ in range(20000):
            n = RNG.randrange(0, 2049)
            most = max(64, n * 4)
            old = min((x for x in pool if n <= x <= most), default=None)
            fit = fit_sorted(pool, n, most)
            self.assertEqual(fit, old)
            if fit is not None:
                pool.remove(fit)
            cap, count = RNG.randrange(0, 4097), RNG.randrange(0, 40)
            x = RNG.randrange(0, 2049)
            pool.insert(bisect.bisect_right([-p for p in pool], -x), x)
            self.assertEqual(pool, sorted(pool, reverse=True))
            self.assertEqual(new_prefix(pool, count, cap), old_prefix(pool, count, cap))
            self.assertLessEqual(sum(new_prefix(pool, count, cap, True)), cap)
            pool = new_prefix(pool, count, cap)

    def test_retired_send_buffer_eviction(self):
        for _ in range(10000):
            sizes = sorted((RNG.randrange(1, 2000) for _ in range(RNG.randrange(0, 64))), reverse=True)
            cap = RNG.randrange(0, 20000)
            old = sizes.copy()
            while sum(old) > cap:
                old.pop(0)
            total = sum(sizes)
            remove = 0
            for size in sizes:
                if total <= cap:
                    break
                total -= size
                remove += 1
            self.assertEqual(sizes[remove:], old)

    def test_dirty_masks_and_job_coverage(self):
        for _ in range(10000):
            pages = [(RNG.randrange(0, 2), RNG.randrange(0, 65536)) for _ in range(RNG.randrange(0, 100))]
            enabled = bool(RNG.randrange(2))
            old = [0xffff if not enabled or last == 0 else mask for last, mask in pages]
            masks = [mask for _, mask in pages] if enabled and any(last for last, _ in pages) else None
            new = [0xffff if last == 0 or masks is None else masks[i] for i, (last, _) in enumerate(pages)]
            self.assertEqual(new, old)
            n = RNG.randrange(0, 4000)
            base = RNG.choice([2, 8])
            job = max(base, 8 if n >= 128 else 4 if n >= 48 else 1)
            self.assertEqual([i for start in range(0, n, job) for i in range(start, min(start+job, n))], list(range(n)))

    def test_bitmap_boundaries(self):
        for count in [0, 1, 63, 64, 65, 127, 128, 2047, 2048, 2049, 4096]:
            indexes = [i for i in range(count) if RNG.randrange(4) == 0]
            words = (count + 63) // 64
            bits = [0] * words
            for i in indexes:
                bits[i // 64] |= 1 << (i % 64)
            restored = [j for j in range(count) if bits[j // 64] & (1 << (j % 64))]
            self.assertEqual(restored, indexes)
            self.assertEqual(words <= 32, count <= 2048)


if __name__ == '__main__':
    unittest.main()

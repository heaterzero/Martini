"""Deterministic models of v0.9.6 algorithms. Not Rust or GPU validation."""
import bisect
import itertools
import random
import unittest

RNG = random.Random(96)
BLOCK = 65536


def flagged_range(flags, copy, first, count):
    low = bisect.bisect_left(flags, (copy, first))
    high = bisect.bisect_left(flags, (copy, first + count), lo=low)
    return flags[low:high]


def ordered(pieces, in_place):
    order = sorted(range(len(pieces)), key=lambda i: pieces[i][1] // BLOCK)
    out = []
    for _, group_iter in itertools.groupby(order, key=lambda i: pieces[i][1] // BLOCK):
        group = list(group_iter)
        if len(group) < 2 or any(pieces[i][0] != pieces[group[0]][0] for i in group):
            out.extend((i, *pieces[i][1:]) for i in group)
            continue
        if in_place:
            group.sort(key=lambda i: pieces[i][1])
        else:
            group = sorted(group, key=lambda i: pieces[i][1])
        begun = len(out)
        for i in group:
            _, at, length = pieces[i]
            if len(out) > begun and at <= out[-1][1] + out[-1][2]:
                old, start, size = out[-1]
                out[-1] = (old, start, max(start + size, at + length) - start)
            else:
                out.append((i, at, length))
    return out


def reduce_spans(steps):
    spans = {}
    for kind, copy, start, end in steps:
        if kind == 0:
            f, t, written = spans.setdefault(copy, (start, end, False))
            if not written:
                spans[copy] = min(f, start), max(t, end), False
        elif kind == 1 and copy in spans:
            f, t, _ = spans[copy]
            spans[copy] = f, t, True
    return {k: (f, t) for k, (f, t, written) in spans.items() if written}


class Models(unittest.TestCase):
    def test_flagged_range(self):
        for _ in range(20000):
            flags = sorted(set((RNG.randrange(6), RNG.randrange(64)) for _ in range(RNG.randrange(80))))
            copy, first, count = RNG.randrange(8), RNG.randrange(70), RNG.randrange(40)
            old = [(copy, p) for p in range(first, first + count) if (copy, p) in flags]
            self.assertEqual(flagged_range(flags, copy, first, count), old)
        top = 2**32-1
        self.assertEqual(flagged_range([(1, top), (2, 0)], 1, top, 1), [(1, top)])
        self.assertEqual(flagged_range([], 0, 0, 0), [])

    def test_stable_landing_order(self):
        for _ in range(10000):
            pieces = []
            for _ in range(RNG.randrange(60)):
                block, off = RNG.randrange(5), RNG.randrange(0, BLOCK, 512)
                length = RNG.randrange(1, min(BLOCK-off, 4096)+1)
                pieces.append((RNG.randrange(3), block*BLOCK+off, length))
            self.assertEqual(ordered(pieces, False), ordered(pieces, True))

    def test_streamed_refresh_plan(self):
        for _ in range(10000):
            steps = []
            for _ in range(RNG.randrange(100)):
                start = RNG.randrange(1000)
                steps.append((RNG.randrange(3), RNG.randrange(15), start, start + RNG.randrange(1, 100)))
            # Independent reference: gather only refreshes before each copy's
            # first write following a refresh, if that write actually occurs.
            expected = {}
            for copy in range(15):
                refreshes = []
                for kind, k, start, end in steps:
                    if k != copy:
                        continue
                    if kind == 0:
                        refreshes.append((start, end))
                    elif kind == 1 and refreshes:
                        expected[copy] = (min(f for f, t in refreshes), max(t for f, t in refreshes))
                        break
            self.assertEqual(reduce_spans(iter(steps)), expected)

    def test_refresh_chunks(self):
        for size in (1, 2, 8, 16, 31, 32):
            for _ in range(1000):
                dirty = [bool(RNG.randrange(2)) for _ in range(RNG.randrange(200))]
                found = []
                for start in range(0, len(dirty), size):
                    mask = sum(int(v) << i for i, v in enumerate(dirty[start:start+size]))
                    while mask:
                        bit = (mask & -mask).bit_length()-1
                        found.append(start+bit)
                        mask &= mask-1
                self.assertEqual(found, [i for i,v in enumerate(dirty) if v])


if __name__ == '__main__':
    unittest.main()

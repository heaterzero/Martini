"""Independent policy models, not tests of the Windows renderer."""
import random
import unittest

MIB = 1 << 20
TARGET = 24 << 30

def private_next(was, size, target):
    return size > target - 512 * MIB if was else size >= target

def snapshot_trim(sizes, cap, count):
    out = []
    total = 0
    for n in sorted(sizes, reverse=True)[:count]:
        total += n
        if total > cap:
            break
        out.append(n)
    return out

def send_trim(sizes, cap):
    sizes = sorted(sizes, reverse=True)
    total = sum(sizes)
    n = 0
    while total > cap:
        total -= sizes[n]
        n += 1
    return sizes[n:]

def refresh(hash_, data, complete):
    # Model the guarded, partially mapped branch and subsequent full read.
    if hash_ == data or (not complete and not any(data)):
        return hash_, False
    return data, True

class Research(unittest.TestCase):
    def test_private(self):
        self.assertFalse(private_next(False, TARGET-1, TARGET))
        self.assertTrue(private_next(False, TARGET, TARGET))
        self.assertTrue(private_next(True, TARGET-1, TARGET))
        self.assertFalse(private_next(True, TARGET-512*MIB, TARGET))
    def test_pools(self):
        rng = random.Random(97)
        for _ in range(10000):
            sizes = [rng.randrange(1, 2048) for _ in range(rng.randrange(50))]
            cap = rng.randrange(10000)
            count = rng.randrange(50)
            a = snapshot_trim(sizes, cap, count)
            b = send_trim(sizes, cap)
            self.assertLessEqual(sum(a), cap)
            self.assertLessEqual(sum(b), cap)
            self.assertLessEqual(len(a), count)
            self.assertEqual(a, sorted(a, reverse=True))
            self.assertEqual(b, sorted(b, reverse=True))
    def test_partial_zero_hash(self):
        for old in (None, b'\x01\x02', b'\x00\x00'):
            zero = b'\x00\x00'
            held, changed = refresh(old, zero, False)
            self.assertEqual(held, old)
            self.assertFalse(changed)
            held, changed = refresh(held, zero, True)
            self.assertEqual(held, zero)
            self.assertEqual(changed, old != zero)
    def test_chunks(self):
        for n in range(513):
            for chunk in (1, 4, 8, 16, 32):
                claimed = [i for start in range(0,n,chunk) for i in range(start,min(n,start+chunk))]
                self.assertEqual(claimed, list(range(n)))
if __name__ == '__main__': unittest.main()

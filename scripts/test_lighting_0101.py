"""Model checks and static integration checks; not execution of HLSL or Rust."""
from pathlib import Path
import math
import random
import unittest
ROOT = Path(__file__).resolve().parents[1]

def slot(base, dword, resident, dynamic, remap):
    if base % 32 or dword % 8:
        return None
    first = base // 32
    index = first + dword // 8
    if remap:
        if resident + dynamic >= 2**32: return None
        return index if first >= resident and index < resident + dynamic else None
    return index if index < resident else None

def mean(history, now, fresh):
    now = [max(0, min(x,65408)) for x in now] if all(map(math.isfinite, now)) else [0,0,0]
    valid = history[3] == 1 and all(math.isfinite(x) and 0 <= x <= 65408 for x in history[:3])
    return now if fresh or not valid else [x*.55+y*.45 for x,y in zip(history,now)]

class Lighting(unittest.TestCase):
    def test_pool_bounds(self):
        rng=random.Random(101)
        for _ in range(20000):
            resident,dynamic = rng.randrange(1,128),rng.randrange(0,128)
            base,dword = rng.randrange(0,256)*32+rng.choice([0,0,1]),rng.randrange(0,256)*8+rng.choice([0,0,1])
            for remap in (False,True):
                got=slot(base,dword,resident,dynamic,remap)
                first=base//32; candidate=first+dword//8
                allowed=range(resident,resident+dynamic) if remap else range(resident)
                expected=candidate if base%32==0 and dword%8==0 and first in allowed and candidate in allowed else None
                self.assertEqual(got,expected)
    def test_snapshot_ownership(self):
        owner, heap, first, n = 1,2,100,5
        def contains(o,h,b,i): return (o,h,b)==(owner,heap,first) and first<=i<first+n
        self.assertTrue(contains(1,2,100,104))
        for case in [(1,2,100,105),(1,2,99,100),(1,3,100,101),(2,2,100,101)]: self.assertFalse(contains(*case))
    def test_history(self):
        for old in ([float('nan'),1,1,1],[1,float('inf'),1,1],[-1,1,1,1],[1,1,1,0],[1,1,1,2]):
            self.assertEqual(mean(old,[2,3,4],False),[2,3,4])
        self.assertEqual(mean([1,1,1,1],[2,3,4],True),[2,3,4])
        self.assertEqual(mean([1,1,1,1],[float('nan'),3,4],True),[0,0,0])
        self.assertAlmostEqual(mean([1,1,1,1],[2,3,4],False)[0],1.45)
    def test_wiring(self):
        a=(ROOT/'crates/victory-gpu/src/ambient.rs').read_text()
        d=(ROOT/'crates/victory-gpu/src/draw.rs').read_text()
        l=(ROOT/'launcher/Launcher.cs').read_text()
        self.assertIn('lighting_slot(base, offset, heap.count(), heap.dynamic_capacity()',d)
        self.assertIn('first == base / 32 && index.checked_sub(first)',d)
        self.assertIn('if self.ambient_tables.iter().any(|m| m.0 == 0) { return None; }',d)
        self.assertIn('if (w != width || h != height || dw != width || dh != height) return;',a)
        self.assertIn('{estimate}{fresh}{SOURCE}',a)
        self.assertIn('env["VICTORY_AMBIENT_FRESH_MEAN"] = "0";',l)
        baseline=dict(x.split('=',1) for x in (ROOT/'Stability-Switches.txt').read_text().splitlines() if x)
        profile=dict(x.split('=',1) for x in (ROOT/'Lighting-Switches.txt').read_text().splitlines() if x)
        self.assertEqual({k for k in baseline if baseline[k]!=profile[k]},{'VICTORY_AMBIENT_ESTIMATE_ONLY'})
        self.assertEqual(profile['VICTORY_AMBIENT_FRESH_MEAN'],'0')
if __name__=='__main__': unittest.main()

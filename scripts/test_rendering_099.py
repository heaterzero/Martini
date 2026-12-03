"""Independent semantic models and wiring checks; not Rust/C#/GPU execution."""
from pathlib import Path
import itertools, random, unittest
ROOT = Path(__file__).resolve().parents[1]

class Rendering(unittest.TestCase):
    def test_positive_first_lane_condition(self):
        # Truth tables: accepting one atom requires it on every satisfying assignment.
        values = list(itertools.product((False,True), repeat=4))
        rng = random.Random(99)
        for _ in range(10000):
            table = [bool(rng.getrandbits(1)) for _ in values]
            for atom in range(4):
                accepted = any(table) and not any(t and not v[atom] for v,t in zip(values,table))
                self.assertEqual(accepted, bool([v for v,t in zip(values,table) if t]) and all(v[atom] for v,t in zip(values,table) if t))
        self.assertFalse(all(a for a,b in ((False, True),(True,False),(True,True))))
    def test_counter_partition(self):
        self.assertEqual(len({op*5+reason for op in range(5) for reason in range(5)}),25)
    def test_descriptor_span_limit(self):
        rng=random.Random(2026)
        for _ in range(10000):
            count=1245184; base=rng.randrange(count); capacity=rng.randrange(1,500000); n=rng.randrange(1,600000)
            old = n<=min(262144,capacity) and base+n<=count
            new = n<=capacity and base+n<=count
            if old: self.assertTrue(new)
            if new: self.assertLessEqual(n,capacity); self.assertLessEqual(base+n,count)
    def test_rt_explicit_disable(self):
        for builder, value in itertools.product((False,True),(None,'0','1','invalid')):
            skip = not builder if value is None else value!='1'
            if value=='0': self.assertTrue(skip)
            if value=='1': self.assertFalse(skip)
            if not builder and value is None: self.assertTrue(skip)
    def test_water_switches_fingerprinted_and_validated(self):
        cache=(ROOT/'crates/victory-gpu/src/shader_cache.rs').read_text()
        launcher=(ROOT/'launcher/Launcher.cs').read_text()
        for k in ('VICTORY_WATER_TILE_APPEND','VICTORY_WATER_LOCAL_PLAIN','VICTORY_WATER_ALL_WRITE'):
            self.assertIn('"'+k+'"',cache)
            self.assertIn('env["'+k+'"] = "1";',launcher)
            self.assertIn('"'+k+'"',launcher.split('static readonly HashSet<string> IntegerKeys')[0])
            self.assertNotIn('"'+k+'"',launcher.split('public static readonly string[] NotOfShaders = {')[1].split('};')[0])
    def test_composed_fallback_is_not_approximate(self):
        source=(ROOT/'crates/victory-shader/src/emit/mod.rs').read_text()
        self.assertIn('if !exact && i >= 2 { continue; }',source)
        self.assertIn('forms.iter().take(2)',source)
        self.assertIn('idiom(p, st) == exact',source)

if __name__=='__main__': unittest.main()

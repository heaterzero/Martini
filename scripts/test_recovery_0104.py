"""Regression models and source wiring, not execution of D3D12 or Rust."""
import random, unittest
from pathlib import Path
from test_rendering_0102 import read_profile
ROOT=Path(__file__).resolve().parents[1]
GPU=ROOT/'crates/victory-gpu/src'
MAX=(1<<64)-1

def contains(base,width,address,length):
    return length>0 and base+width<=MAX and address+length<=MAX and base<=address and address+length<=base+width

class Recovery(unittest.TestCase):
    def test_backing(self):
        for base in range(12):
            for width in range(12):
                for start in range(12):
                    for length in range(12):
                        self.assertEqual(contains(base,width,start,length), length>0 and set(range(start,start+length)).issubset(range(base,base+width)))
        self.assertFalse(contains(MAX-1,2,MAX-1,1))
        self.assertFalse(contains(0,128,126,4))
        self.assertTrue(contains(0,128,124,4))
        self.assertFalse(contains(0,128,128,0))
    def test_backing_wiring(self):
        s=(GPU/'descriptor/host.rs').read_text()
        self.assertIn('let complete = crate::range_safety::contains_span',s)
        self.assertEqual(s.count('complete.then_some(shadow)'),2)
        self.assertEqual(s.count('view_home(shadow.clone(), start, view_len, kind)?'),2)
        self.assertIn('let shadow = crate::shadow::find(base, width)?;',s)
        self.assertIn('address.checked_add(len).is_none()', (GPU/'shadow.rs').read_text())
    def test_geometry_read(self):
        s=(GPU/'draw.rs').read_text(); rect=s.split('fn rectangles(&self',1)[1].split('pub(crate) fn draw_indexed',1)[0]
        self.assertNotIn('from_raw_parts(from as',rect)
        self.assertNotIn('title_memory_reading()',rect)
        self.assertIn('again_after_change(since',rect)
        self.assertIn('dst.fill(0)',rect)
        self.assertIn('index view lacks complete logical backing',s)
    def test_cache_pressure(self):
        for system in (False,True):
            for private in (False,True):
                self.assertEqual(system or private,any([system,private]))
        self.assertIn('pressured() || private_pressure()', (GPU/'residency.rs').read_text())
        self.assertIn('cache_pressure() || crate::residency::critical_commit()', (GPU/'ahead.rs').read_text())
        self.assertIn('trim_exact_pool(crate::residency::cache_pressure())', (GPU/'shadow.rs').read_text())
        self.assertIn('let ahead_bytes = crate::ahead::trim_idle()', (GPU/'host.rs').read_text())
        self.assertIn('let pressured = crate::residency::cache_pressure()', (GPU/'draw.rs').read_text())
    def test_profile_and_version(self):
        b=read_profile('Rendering-Baseline-Switches.txt')
        self.assertEqual(read_profile('Descriptor-Isolation-Switches.txt'),b|{'VICTORY_ROOT_INDEX_REMAP':'1'})
        self.assertEqual(read_profile('Geometry-Strict-Isolation-Switches.txt'),b|{'VICTORY_THIN':'0','VICTORY_ASYNC_SUBMIT':'0','VICTORY_GEOMETRY_STRICT':'1'})
        self.assertEqual(read_profile('History-Independent-Switches.txt'),b|{'VICTORY_AMBIENT':'constant:0.35','VICTORY_AMBIENT_FLAT':'1','VICTORY_AMBIENT_AIR_MAX':'0.05','VICTORY_AMBIENT_SPECULAR':'0'})
        self.assertIn('foxhound renderer 0.10.6.2.1',(ROOT/'apps/victory/src/run.rs').read_text())
        self.assertIn('unified-0.10.6.2.1-diagnostic',(ROOT/'Build-Unified.ps1').read_text())
    def test_diagnostic_semantics(self):
        s=(GPU/'ambient.rs').read_text()
        self.assertIn('Role::Miss => specular().is_some()',s)
        self.assertIn('SKIPPED[index].fetch_add',s)
        self.assertIn('reflection fallback intentionally skipped by layer policy',(GPU/'draw.rs').read_text())
        self.assertIn('threaded form rejected',(ROOT/'crates/victory-shader/src/emit/mod.rs').read_text())

if __name__=='__main__': unittest.main()

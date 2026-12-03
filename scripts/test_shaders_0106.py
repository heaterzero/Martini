import unittest, tempfile
from pathlib import Path
from compare_shaders import scan, compare
from test_rendering_0102 import read_profile
ROOT=Path(__file__).resolve().parents[1]
class Shaders(unittest.TestCase):
    def test_profiles(self):
        b=read_profile('Rendering-Baseline-Switches.txt')
        self.assertEqual(b['VICTORY_WAVE_ACTIVE_LOOP'],'0')
        self.assertEqual(read_profile('Wave-Checked-Loop-Switches.txt'),b|{'VICTORY_WAVE_ACTIVE_LOOP':'1'})
        self.assertEqual(read_profile('Wave-Combined-Retry-Switches.txt'),b|{'VICTORY_WAVE_ACTIVE_LOOP':'1','VICTORY_WAVE_DEEP_THREAD':'1'})
    def test_gate_wiring(self):
        m=(ROOT/'crates/victory-shader/src/emit/mod.rs').read_text()
        body=m.split('fn widen_checked_loop(',1)[1].split('/// The translated program',1)[0]
        for token in ['== 64','host_max_wave() != 32','Exit::Indirect','let [latch]','s_andn2_wrexec_b64','s_cbranch_scc1','active_loop::simple_loop','structure::structure_wide']:
            self.assertIn(token,body)
        self.assertNotIn('with_pair_meetings',body)
        self.assertNotIn('with_local_waves',body)
        self.assertIn('candidates.take(6)',m)
        self.assertIn('VICTORY_WAVE_ACTIVE_LOOP',(ROOT/'crates/victory-gpu/src/shader_cache.rs').read_text())
        self.assertIn('active_loop.rs',(ROOT/'Build-Unified.ps1').read_text())
    def test_compare(self):
        with tempfile.TemporaryDirectory() as d:
            old=Path(d)/'old'; new=Path(d)/'new'
            old.write_text('# launcher 0.10.5.0; test\n'+'\n'.join(f'shader does not translate hash={h} error=example' for h in ['ab','cd','ef','12'])+'\n\x1b[32m missing pipeline use (sampled cumulative calls) reason="untranslated shader" calls=8 shaders=ab\nmissing pipeline use (sampled cumulative calls) reason="untranslated shader" calls=16 shaders=ab\n')
            new.write_text('# launcher 0.10.6.0; test\nshader translated hash=ab\nshader does not translate hash=cd error=example\nshader translated hash=12\nshader does not translate hash=12 error=example\n')
            rows={h:(s,c) for h,s,c in compare(scan(old),scan(new))}
            self.assertEqual(rows,{'ab':('translated (GPU unverified)',16),'cd':('still failed',0),'ef':('not observed',0),'12':('conflicting records',0)})
if __name__=='__main__': unittest.main()

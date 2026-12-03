"""Model/static regression checks only; no native D3D12 execution."""
import math, random, unittest
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
LUMA=(.2126,.7152,.0722)
def limit(rgb,cap):
    if not all(map(math.isfinite,rgb)): return (0.,0.,0.)
    c=tuple(max(0.,x) for x in rgb)
    lum=sum(x*w for x,w in zip(c,LUMA))
    return tuple(x*(cap/lum) for x in c) if math.isfinite(cap) and cap>=0 and lum>cap else c

def read_profile(name):
    lines=[x.split('=',1) for x in (ROOT/name).read_text().splitlines() if x]
    assert len({k for k,v in lines})==len(lines)
    return dict(lines)

class Rendering(unittest.TestCase):
    def test_absolute_cap(self):
        r=random.Random(102)
        for _ in range(10000):
            c=tuple(r.uniform(-1000,1000) for _ in range(3)); cap=r.uniform(0,1)
            out=limit(c,cap)
            self.assertTrue(all(0<=v<=max(0,x) for v,x in zip(out,c)))
            self.assertLessEqual(sum(x*w for x,w in zip(out,LUMA)),cap+1e-12)
        self.assertEqual(limit((float('nan'),1,2),.05),(0,0,0))
        self.assertEqual(limit((float('inf'),1,2),.05),(0,0,0))
        self.assertEqual(limit((-1,-2,-3),.05),(0,0,0))
        self.assertEqual(limit((0,0,0),0),(0,0,0))
        self.assertEqual(limit((.01,.01,.01),.05),(.01,.01,.01))
        self.assertEqual(limit((1,2,3),float('nan')),(1,2,3))
    def test_isolation(self):
        b=read_profile('Rendering-Baseline-Switches.txt')
        for name,changes in [('Fog-Isolation-Switches.txt',{'VICTORY_AMBIENT_AIR_MAX':'0.05'}),('Diffuse-Isolation-Switches.txt',{'VICTORY_AMBIENT':'constant:0.35'}),('Geometry-Isolation-Switches.txt',{'VICTORY_THIN':'0','VICTORY_ASYNC_SUBMIT':'0'}),('Phone-Isolation-Switches.txt',{'VICTORY_AMBIENT_SPECULAR':'0'}),('Lighting-Switches.txt',{'VICTORY_AMBIENT_ESTIMATE_ONLY':'1'}),('Stability-Switches.txt',{})]:
            self.assertEqual(read_profile(name),b|changes)
        self.assertEqual(b['VICTORY_HELPER_PRIORITY'],'0')
    def test_wiring(self):
        s=(ROOT/'crates/victory-gpu/src/ambient.rs').read_text()
        q=(ROOT/'crates/victory-gpu/src/queue/behind.rs').read_text()
        self.assertIn('Role::Air => fixed_air.is_some()',s)
        self.assertIn('Role::Alpha => false',s)
        self.assertIn('if matches!(role, Role::Resolve | Role::Miss) && !flat',s)
        self.assertIn('!independent && !KEPT.load',s)
        self.assertIn('cap = air;',s)
        self.assertIn('let enabled = (requested || thin) && started();',q)
        self.assertIn('effective asynchronous submission policy',q)
        self.assertLess((ROOT/'Build-Unified.ps1').read_text().index("'victory-combined.exe') -Force"),(ROOT/'Build-Unified.ps1').read_text().index('--features diagnostics'))
if __name__=='__main__': unittest.main()

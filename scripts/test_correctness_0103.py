"""Model and source wiring checks; not native graphics execution."""
import random, unittest
from pathlib import Path
from test_rendering_0102 import read_profile
ROOT=Path(__file__).resolve().parents[1]
GPU=ROOT/'crates/victory-gpu/src'
MAX=(1<<64)-1
U32=(1<<32)-1

def span(base, size, first, count, unit, rectangle=False):
    if not base or not unit or (not rectangle and base%unit): return None
    if (first+count)*unit>size:return None
    n=count//3*3 if rectangle else count
    start=base+first*unit; length=n*unit
    if start+length>MAX or (rectangle and length*2>U32):return None
    return (start,length,length*2) if rectangle else (start,length)

class Correctness(unittest.TestCase):
    def test_ranges(self):
        r=random.Random(103)
        for _ in range(10000):
            first=r.randrange(100); count=r.randrange(100); unit=r.choice([2,4,16,32]); size=r.randrange(5000)
            result=span(128,size,first,count,unit,True)
            self.assertEqual(result is not None,(first+count)*unit<=size)
            if result:
                start,length,out=result
                self.assertLessEqual(start+length,128+size)
                self.assertEqual(out,2*length)
            result=span(128,size,first,count,unit)
            self.assertEqual(result is not None,(first+count)*unit<=size)
        self.assertIsNone(span(MAX-1,64,0,3,16,True))
        self.assertIsNone(span(128,U32,0,3,1<<30,True))
        self.assertIsNone(span(129,64,0,3,4))
    def test_profiles(self):
        b=read_profile('Rendering-Baseline-Switches.txt')
        for name,changes in [('Flat-Diffuse-Switches.txt',{'VICTORY_AMBIENT':'constant:0.35','VICTORY_AMBIENT_FLAT':'1'}),('Index-Guard-Switches.txt',{'VICTORY_GEOMETRY_STRICT':'1'}),('Phone-History-Switches.txt',{'VICTORY_REFLECT_MOST':'0.5'})]:
            self.assertEqual(read_profile(name),b|changes)
        self.assertEqual(b['VICTORY_RT_RESOLVE'],'0')
        self.assertEqual(b['VICTORY_BVH_BUILDER'],'0')
    def test_separate_shaders(self):
        s=(GPU/'ambient.rs').read_text()
        self.assertIn('#ifdef ABSOLUTE_AIR\n    cap = air;\n#else',s)
        f=s.split('#ifdef FLAT\nRWTexture2D<uint> flat_image',1)[1].split('#endif',1)[0]
        for forbidden in ('cells[','points[','depth.Load'):self.assertNotIn(forbidden,f)
        self.assertIn('if !independent {',s)
        self.assertIn('pass.air_absolute.is_none()',s)
        self.assertIn('pass.flat.is_none()',s)
    def test_diagnostics_and_guards(self):
        s=(GPU/'draw.rs').read_text(); p=(GPU/'pipeline/make.rs').read_text(); e=(ROOT/'crates/victory-shader/src/emit/mod.rs').read_text()
        for expr in ('range_safety::rectangle_span','range_safety::index_span','range_safety::lighting_depth_view','range_safety::lighting_image_view','(index_ok || !strict)'):self.assertIn(expr,s)
        self.assertIn('let skip = !builder ||',p)
        self.assertIn('let blocked = !super::builder_runs();',p)
        self.assertIn('if wide_on || driver_loop',e)
        self.assertIn('bases.into_iter().chain(composed).flatten()',e)
        self.assertIn('if n != 0 && !all',e)
        self.assertIn('?compute', (GPU/'pipeline.rs').read_text())
if __name__=='__main__':unittest.main()

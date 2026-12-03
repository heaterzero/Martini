"""CPU models and source integration checks; no native shader execution."""
import math, random, unittest
from pathlib import Path
from test_rendering_0102 import read_profile
ROOT=Path(__file__).resolve().parents[1]
GPU=ROOT/'crates/victory-gpu/src'
MAX=(1<<64)-1
LUMA=(.2126,.7152,.0722)
def table_last(table,heap,count):
    if table<heap or (table-heap)%32 or count<=0 or table+count*32-1>MAX: return None
    return table+(count-1)*32

def unpack(v):
    return tuple(((v>>s)&511)*2.**((v>>27)-24) for s in (0,9,18))
def pack(c):
    c=tuple(min(65408.,max(x,0.)) for x in c)
    top=max(c); e=min(31,max(0,math.floor(math.log2(max(top,1e-9)))+16))
    scale=2.**(24-e)
    if top*scale>=511.5: e=min(e+1,31); scale=2.**(24-e)
    m=[min(511,int(x*scale+.5)) for x in c]
    return m[0]|m[1]<<9|m[2]<<18|e<<27

def lum(c): return sum(x*w for x,w in zip(c,LUMA))
class Compatibility(unittest.TestCase):
    def test_table_ranges(self):
        r=random.Random(105)
        for _ in range(20000):
            heap=r.randrange(1<<64); table=heap+r.randrange(-1,4096); count=r.randrange(0,1024)
            v=table_last(table,heap,count)
            self.assertEqual(v is not None,table>=heap and (table-heap)%32==0 and count>0 and table+count*32-1<=MAX)
        self.assertEqual(table_last(MAX-31,0,1),MAX-31)
        self.assertIsNone(table_last(MAX-31,0,2))
        self.assertIsNone(table_last(65,64,1))
    def test_packed_reflection(self):
        r=random.Random(106)
        for _ in range(10000):
            bits=r.randrange(1<<32); color=unpack(bits); cap=10**r.uniform(-6,4); l=lum(color)
            out=bits if l<=cap else pack(tuple(v*cap/l for v in color))
            # Packed shared-exponent quantization can overshoot by half an LSB.
            step=2.**((out>>27)-24)
            self.assertLessEqual(lum(unpack(out)),cap+step*.5+1e-10)
            if l<=cap: self.assertEqual(out,bits)
    def test_profiles(self):
        b=read_profile('Rendering-Baseline-Switches.txt')
        for k in ('REFLECT_MAX','DESCRIPTOR_SAFE_HASH','WAVE_DEEP_THREAD','BVH_PREFLIGHT','BVH_BUILDER','RT_RESOLVE'):
            self.assertEqual(b['VICTORY_'+k],'0')
        for file, changes in [('Phone-Absolute-Switches.txt',{'REFLECT_MAX':'0.25'}),('Descriptor-Guarded-Switches.txt',{'ROOT_INDEX_REMAP':'1','DESCRIPTOR_SAFE_HASH':'1'}),('Wave-Exact-Retry-Switches.txt',{'WAVE_DEEP_THREAD':'1'}),('BVH-Preflight-Switches.txt',{'BVH_PREFLIGHT':'1'})]:
            self.assertEqual(read_profile(file),b|{'VICTORY_'+k:v for k,v in changes.items()})
    def test_reflection_wiring(self):
        s=(GPU/'ambient.rs').read_text(); section=s.split('#ifdef ABSOLUTE_HISTORY',1)[1].split('#endif',1)[0]
        self.assertIn('GetDimensions',section); self.assertNotIn('cells[',section);self.assertNotIn('depth.Load',section)
        self.assertIn('fixed_history.is_some()',s); self.assertIn('if !independent {',s)
        self.assertIn('passes.absolute_history.is_some()',s)
    def test_descriptor_wiring(self):
        s=(GPU/'draw.rs').read_text(); self.assertIn('descriptor_table_last(table, heap.start, n)',s)
        self.assertIn('index_at(self.max_dword).is_none_or',s)
        self.assertIn('unaligned fresh descriptor table refused',s)
        self.assertIn('fresh descriptor table unreadable; draw refused',s)
        self.assertIn('made.iter().any(|m| m.1 == u32::MAX)',s)
    def test_shader_and_builder_wiring(self):
        s=(ROOT/'crates/victory-shader/src/emit/mod.rs').read_text(); cache=(GPU/'shader_cache.rs').read_text()
        self.assertIn('deep skips then constant edges',s); self.assertIn('VICTORY_WAVE_DEEP_THREAD',cache)
        self.assertIn('final threaded candidate failed',s)
        p=(GPU/'pipeline.rs').read_text(); self.assertIn('builder_preflight();\n        return false;',p)
        self.assertIn('BVH pipeline preflight (no builder dispatches; runtime readiness unproven)',p)
        self.assertIn('b.pipelines.clone()',p)
        self.assertIn('0.10.6.2.1',(ROOT/'Build-Unified.ps1').read_text())
if __name__=='__main__': unittest.main()

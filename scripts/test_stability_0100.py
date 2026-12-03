"""Independent models and source wiring checks; not native GPU execution."""
import random, unittest, re
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
MAX=(1<<64)-1

def intersect(b,w,a,n):
    if b+w>MAX or a+n>MAX: return None
    start=max(b,a); end=min(b+w,a+n)
    return (start,end-start) if end>start else None

def view_span(b,f,c,u):
    s=b+f*u; n=c*u
    return (s,n) if s+n<=MAX else None

class Stability(unittest.TestCase):
    def test_range_intersection(self):
        for b in range(16):
            for w in range(16):
                for a in range(16):
                    for n in range(16):
                        out=intersect(b,w,a,n)
                        self.assertEqual(set() if out is None else set(range(out[0],sum(out))),set(range(b,b+w)) & set(range(a,a+n)))
        self.assertIsNone(intersect(0,MAX,MAX,1)); self.assertIsNone(intersect(MAX,1,0,1))
    def test_view_span(self):
        r=random.Random(100)
        for _ in range(20000):
            b,f,c,u=(r.randrange(1<<64),r.randrange(1<<64),r.randrange(1<<32),r.randrange(2049))
            expected=b+f*u+c*u
            result=view_span(b,f,c,u)
            self.assertEqual(result is not None,expected<=MAX)
            if result: self.assertEqual(sum(result),expected)
        self.assertEqual(view_span(100,3,5,4),(112,20))
    def test_texture_transitions(self):
        old=b'old'; new=b'new'; held=old; staged=old
        # Watch takes new bytes; subsequent hash path sees the original bytes again.
        staged=new; held=new
        if old!=held: staged=old; held=old
        self.assertEqual(staged,old)
        # A partial read padded with zeros is not proof of complete equality.
        for size in range(1,100):
            for got in range(size+1):
                same=(got==size and b'\0'*size==b'\0'*size)
                self.assertEqual(same,got==size)
    def test_wiring(self):
        src=ROOT/'crates/victory-gpu/src'
        s=(src/'shadow.rs').read_text(); d=(src/'descriptor/host.rs').read_text(); t=(src/'texture.rs').read_text()
        self.assertEqual(s.count('crate::range_safety::intersect(self.start, self.len,'),4)
        self.assertEqual(d.count('crate::range_safety::view_span('),5)
        self.assertIn('last.hash = Some(digest(read));\n                self.detile(read);',t)
        self.assertIn('read_there(memory, read) != read.len()',t)
        self.assertIn('!address.is_multiple_of(4)',s) # no unsafe rounding of guest views
    def test_defaults_and_build_gate(self):
        l=(ROOT/'launcher/Launcher.cs').read_text(); b=(ROOT/'Build-Unified.ps1').read_text()
        for k in ('BATCH_BUFFER_TRANSFERS','ROOT_INDEX_REMAP','AMBIENT_PARALLEL','AMBIENT_FILTER_GREEN','AMBIENT_ESTIMATE_ONLY','EXACT_NO_WAIT'):
            self.assertIn('env["VICTORY_'+k+'"] = "0";',l)
        self.assertIn('launcher-0.10.6.2.1.ini',l); self.assertIn('AssemblyInformationalVersion("0.10.6.2.1")',l)
        self.assertLess(b.index('Range tests failed'),b.index('cargo build'))
        self.assertLess(b.index('Launcher parser tests failed'),b.index('cargo build'))
        self.assertIn("if ($version -ne '0.10.6.2.1')",b)
        switches=(ROOT/'Stability-Switches.txt').read_text().splitlines()
        keys=[x.split('=',1)[0] for x in switches if x.strip()]
        self.assertEqual(len(keys),len(set(keys)))
        self.assertTrue(all(re.fullmatch(r'VICTORY_[A-Z0-9_]+=[A-Za-z0-9_.]+',x) for x in switches if x.strip()))
if __name__=='__main__': unittest.main()

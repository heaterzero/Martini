"""Models and source wiring for 0.10.6.2 (launcher, version, notes); not execution of the renderer."""
import re, unittest
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
# switch: (default, lowest, highest) as in the contract and STUTTER-0.10.6.2.md; booleans are 0..1.
SWITCHES={'VICTORY_STALL_WATCH':('1',0,1),'VICTORY_STALL_MS':('100',20,10000),'VICTORY_STALL_REPORT_MS':('250',50,60000),
          'VICTORY_STALL_SAMPLE_MS':('20',5,200),'VICTORY_STALL_IP':('1',0,1),'VICTORY_STALL_REPORTS':('20',1,120),
          'VICTORY_CORE_PLAN':('0',0,1),'VICTORY_LOG_QUEUE':('16384',0,1048576)}
BOOLEAN={'VICTORY_STALL_WATCH','VICTORY_STALL_IP','VICTORY_CORE_PLAN'}

def plan(physical):
    return max(4,min(16,physical)), max(2,min(8,physical//2))

def section(text,start,end):
    return text.split(start,1)[1].split(end,1)[0]

class Stutter(unittest.TestCase):
    def test_version(self):
        l=(ROOT/'launcher/Launcher.cs').read_text(); b=(ROOT/'Build-Unified.ps1').read_text()
        self.assertIn('println!("foxhound renderer 0.10.6.2");',(ROOT/'apps/victory/src/run.rs').read_text())
        self.assertIn('[assembly: AssemblyFileVersion("0.10.6.2")]',l)
        self.assertIn('"launcher-0.10.6.2.ini"',l)
        self.assertIn('launcher 0.10.6.2 entered Main',l)
        load=section(l,'public static Store Load()','if (!File.Exists(File_))')
        chain=[load.index('"launcher-'+v+'.ini"') for v in ('0.10.6.1','0.10.6','0.10.1','0.10.0','0.9.9')]
        self.assertEqual(chain,sorted(chain))
        self.assertNotIn('0.10.6.1")',l.replace('"launcher-0.10.6.1.ini"',''))
        self.assertIn("'target\\unified-0.10.6.2-stutter'",b)
        self.assertIn("if ($version -ne '0.10.6.2')",b)
        self.assertNotIn('0.10.6.1',b)
        self.assertIn('launcher-0.10.6.1.ini',(ROOT/'ARCHITECTURE-0.10.6.1.md').read_text(encoding='utf-8'))  # history kept
    def test_launcher_switches(self):
        l=(ROOT/'launcher/Launcher.cs').read_text()
        booleans=section(l,'static readonly HashSet<string> BooleanKeys','static readonly HashSet<string> IntegerKeys')
        integers=section(l,'static readonly HashSet<string> IntegerKeys','static bool ValidValue')
        stamp=section(l,'public static readonly string[] NotOfShaders = {','};')
        tests=(ROOT/'tests/FurtherSwitchTests.cs').read_text()
        ranges={k:(int(lo or 0),int(hi)) for k,lo,hi in re.findall(r'if \(key == "(VICTORY_STALL_\w+|VICTORY_LOG_QUEUE)"\) return (?:n >= (\d+) && )?n <= (\d+);',l)}
        for k,(default,lo,hi) in SWITCHES.items():
            self.assertIn('"'+k+'"',stamp)
            self.assertIn(k,tests)
            if k in BOOLEAN:
                self.assertIn('"'+k+'"',booleans); self.assertNotIn('"'+k+'"',integers)
            else:
                self.assertIn('"'+k+'"',integers); self.assertNotIn('"'+k+'"',booleans)
                self.assertEqual(ranges[k],(lo,hi))
                self.assertTrue(lo<=int(default)<=hi)
        self.assertEqual(set(ranges),set(SWITCHES)-BOOLEAN)
        self.assertNotIn('env["VICTORY_STALL',l)  # defaults live in the code, not the launcher
        self.assertNotIn('env["VICTORY_CORE_PLAN"]',l)
    def test_plan_model(self):
        self.assertEqual(plan(8),(8,4))
        self.assertEqual(plan(1),(4,2))
        self.assertEqual(plan(6),(6,3))
        self.assertEqual(plan(64),(16,8))
        for p in range(1,129):
            s,w=plan(p); self.assertTrue(4<=s<=16 and 2<=w<=8 and w<=s)
    def test_notes(self):
        n=(ROOT/'STUTTER-0.10.6.2.md').read_text(encoding='utf-8')
        rows={m[0]:(m[1],m[2]) for m in re.findall(r'^\| `(VICTORY_\w+)` \| `(\d+)` \| ([^|]+?) \|',n,re.M)}
        self.assertEqual(set(rows),set(SWITCHES))
        for k,(default,lo,hi) in SWITCHES.items():
            self.assertEqual(rows[k][0],default)
            self.assertEqual(rows[k][1],'`0`/`1`' if k in BOOLEAN else f'{lo}-{hi}')
        for phrase in ('by elimination','launcher-0.10.6.2.ini','Recovery preset','Further switches','scripts/stall_report.py',
                       'unified-0.10.6.2-stutter','## What the 0.10.6.1 log showed','## Reading a stall report',
                       '## A/B for `VICTORY_CORE_PLAN`','## What is not changed','## Validation and limitations',
                       'called from','StoragePoll','0.10.6.3','8 and 4 instead of 16 and 8','"log: N lines dropped'):
            self.assertIn(phrase,n)
        for name in ('title','ours','driver','d3d','thread pool','other'):
            self.assertRegex(n,r'\n\| '+name+r' \| ')
        for bucket in ('running','ready','paging','waiting on objects','sleeping','locks','other'):
            self.assertRegex(n,r'\n\| '+bucket+r' \| ')
        for reason in ('WrPageIn','Transition','DeferredReady','WrAlertByThreadId','DelayExecution','UserRequest'):
            self.assertIn(reason,n)
        for label in ('ExecuteLists','Present','PresentWait','FrameWait','PipelineWait','BakeWait','StorageLaneFull','StoragePoll','MapMemory'):
            self.assertIn('| `'+label+'` |',n)
        self.assertEqual([x for x in n.splitlines() if x.startswith('# ')],['# Foxhound Unified 0.10.6.2 \u2014 anti-stutter diagnostics candidate'])
    def test_readme_and_scripts(self):
        r=(ROOT/'README.md').read_text(encoding='utf-8')
        for k in ('VICTORY_STALL_WATCH','VICTORY_CORE_PLAN','VICTORY_LOG_QUEUE'):
            self.assertIn('| `'+k+'`',r)
        self.assertIn('[STUTTER-0.10.6.2.md](STUTTER-0.10.6.2.md)',r)
        s=(ROOT/'scripts/stall_report.py').read_text()
        self.assertIn("ANSI = re.compile(r'\\x1b\\[[0-?]*[ -/]*[@-~]')",s)
        self.assertTrue((ROOT/'scripts/test_stall_report.py').exists())
        self.assertFalse(list(ROOT.glob('scripts/*.log')))
if __name__=='__main__': unittest.main()

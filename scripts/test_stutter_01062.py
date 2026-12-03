"""Models and source wiring for 0.10.6.2 and 0.10.6.2.1 (launcher, version, notes); not execution of the renderer."""
import re, unittest
from pathlib import Path
ROOT=Path(__file__).resolve().parents[1]
# switch: (default, lowest, highest) as in the contract and STUTTER-0.10.6.2.md; booleans are 0..1.
SWITCHES={'VICTORY_STALL_WATCH':('1',0,1),'VICTORY_STALL_MS':('100',20,10000),'VICTORY_STALL_REPORT_MS':('250',50,60000),
          'VICTORY_STALL_SAMPLE_MS':('20',5,200),'VICTORY_STALL_IP':('1',0,1),'VICTORY_STALL_REPORTS':('20',1,120),
          'VICTORY_CORE_PLAN':('0',0,1),'VICTORY_LOG_QUEUE':('16384',0,1048576),
          # 0.10.6.2.1 (DIAGNOSTIC-0.10.6.2.1.md): how long a warning waits for room in a full log queue.
          'VICTORY_LOG_WARN_WAIT_MS':('10',0,250)}
BOOLEAN={'VICTORY_STALL_WATCH','VICTORY_STALL_IP','VICTORY_CORE_PLAN'}
# Switches 0.10.6.2.1 added: in DIAGNOSTIC-0.10.6.2.1.md's table, not in STUTTER-0.10.6.2.md's.
NEW_IN_2_1={'VICTORY_LOG_WARN_WAIT_MS'}
# Where each switch is read (once, at its doc comment).
READ_IN={'crates/victory-hle/src/stall.rs':[k for k in SWITCHES if k.startswith('VICTORY_STALL_')],
         'crates/victory-gpu/src/cores.rs':['VICTORY_CORE_PLAN'],
         'crates/victory-core/src/logging.rs':['VICTORY_LOG_QUEUE','VICTORY_LOG_WARN_WAIT_MS']}

def plan(physical):
    return max(4,min(16,physical)), max(2,min(8,physical//2))

def section(text,start,end):
    return text.split(start,1)[1].split(end,1)[0]

def rows_of(notes):
    """The switch table's rows of a note: switch -> (default, range)."""
    return {m[0]:(m[1],m[2]) for m in re.findall(r'^\| `(VICTORY_\w+)` \| `(\d+)` \| ([^|]+?) \|',notes,re.M)}

def fill(fmt,letters):
    """A Rust format string with each of its fields replaced, in order, by the letters given."""
    it=iter(letters)
    out=re.sub(r'\{[^}]*\}',lambda m:next(it),fmt)
    assert next(it,None) is None, fmt
    return out

def code_of(path):
    """A Rust source without its comment lines, string continuations joined."""
    text=(ROOT/path).read_text(encoding='utf-8')
    text='\n'.join(x for x in text.splitlines() if not x.lstrip().startswith('//'))
    return re.sub(r'\\\n\s*','',text)

class Stutter(unittest.TestCase):
    def test_version(self):
        """0.10.6.2.1 (Diagnostic Refinement) names the release; 0.10.6.2's and 0.10.6.1's settings stay apart."""
        l=(ROOT/'launcher/Launcher.cs').read_text(); b=(ROOT/'Build-Unified.ps1').read_text()
        self.assertIn('println!("foxhound renderer 0.10.6.2.1");',(ROOT/'apps/victory/src/run.rs').read_text())
        # The release's name is the product version: what Application.ProductVersion (the log's "# launcher"
        # line) and the file's Details show.
        self.assertIn('[assembly: AssemblyInformationalVersion("0.10.6.2.1")]',l)
        self.assertIn('log.WriteLine("# launcher " + Application.ProductVersion + ',l)
        # A Windows file version is four numbers of 0..65535: 0.10.6.21, newer than and different from 0.10.6.2.
        file_version=re.findall(r'\[assembly: AssemblyFileVersion\("([^"]*)"\)\]',l)
        self.assertEqual(file_version,['0.10.6.21'])
        parts=file_version[0].split('.')
        self.assertEqual(len(parts),4)
        self.assertTrue(all(p.isdigit() and int(p)<=65535 for p in parts))
        self.assertGreater(tuple(map(int,parts)),(0,10,6,2))
        self.assertIn('static string File_ { get { return Path.Combine(Dir, "launcher-0.10.6.2.1.ini"); } }',l)
        self.assertIn('launcher 0.10.6.2.1 entered Main',l)
        load=section(l,'public static Store Load()','if (!File.Exists(File_))')
        chain=[load.index('"launcher-'+v+'.ini"') for v in ('0.10.6.2','0.10.6.1','0.10.6','0.10.1','0.10.0','0.9.9')]
        self.assertEqual(chain,sorted(chain))
        self.assertNotIn('"launcher-0.10.6.2.1.ini"',load)
        self.assertNotIn('0.10.6.1")',l.replace('"launcher-0.10.6.1.ini"',''))
        self.assertNotIn('0.10.6.2")',l.replace('"launcher-0.10.6.2.ini"',''))
        self.assertNotIn('launcher 0.10.6.2 entered',l)
        self.assertIn("$dist = Join-Path $repo 'target\\unified-0.10.6.2.1-diagnostic'",b)
        self.assertIn('$version = $info.ProductVersion',b)
        self.assertIn("if ($version -ne '0.10.6.2.1')",b)
        self.assertIn("if ($info.FileVersion -ne '0.10.6.21')",b)
        self.assertNotIn('0.10.6.2-stutter',b)
        self.assertNotIn("-ne '0.10.6.2')",b)
        self.assertNotIn('0.10.6.1',b)
        self.assertIn('launcher-0.10.6.1.ini',(ROOT/'ARCHITECTURE-0.10.6.1.md').read_text(encoding='utf-8'))  # history kept
        self.assertIn('launcher-0.10.6.2.ini',(ROOT/'STUTTER-0.10.6.2.md').read_text(encoding='utf-8'))
    def test_base_turns_the_shortcuts_off_and_further_switches_win(self):
        """0.10.6.2.1: Base (every preset) writes VICTORY_WC_NO_BACK=0 and VICTORY_TEXTURE_NO_WAIT=0 out. The
        Further switches come after Base and before Recovery's locks, so a manual 1 brings 0.10.6.2's behaviour
        back (A/B) except under Recovery, which keeps both off."""
        l=(ROOT/'launcher/Launcher.cs').read_text()
        base=section(l,'public static readonly string[] Base = {','};')
        items=re.findall(r'"(VICTORY_\w+)=([^"]*)"',base)
        keys=[k for k,_ in items]
        self.assertEqual(len(keys),len(set(keys)))
        values=dict(items)
        self.assertEqual(values['VICTORY_WC_NO_BACK'],'0')
        self.assertEqual(values['VICTORY_TEXTURE_NO_WAIT'],'0')
        self.assertEqual(values['VICTORY_WC_NO_BACK_MIN_KB'],'1024')  # a manual WC_NO_BACK=1 keeps its 1 MiB floor
        self.assertEqual(values['VICTORY_HELPER_PRIORITY'],'1')       # left as it was
        launch=section(l,'public static Dictionary<string, string> Environment_(','public static Dictionary<string, string> Assemble(')
        self.assertIn('return Assemble(s, card, lightingTest);',launch)
        body=section(l,'public static Dictionary<string, string> Assemble(','public static bool IsGameFile(')
        base_at=body.index('foreach (string kv in Base)')
        manual_at=body.index('foreach (KeyValuePair<string, string> p in ManualSwitches(s)) env[p.Key] = p.Value;')
        recovery_at=body.index('if (preset == "recovery")')
        self.assertLess(base_at,manual_at); self.assertLess(manual_at,recovery_at)
        shortcuts=('VICTORY_WC_NO_BACK','VICTORY_TEXTURE_NO_WAIT','VICTORY_WC_NO_BACK_MIN_KB')
        for k in shortcuts:   # no preset sets them between Base and the Further switches
            self.assertNotIn('env["'+k+'"]',body[base_at:manual_at])
        locks=section(body[recovery_at:],'{','}')
        self.assertIn('env["VICTORY_TEXTURE_NO_WAIT"] = "0";',locks)
        self.assertIn('env["VICTORY_WC_NO_BACK"] = "0";',locks)
        after=body[manual_at:]
        for k in shortcuts:   # after the Further switches only Recovery's locks touch them
            self.assertEqual(after.count('env["'+k+'"]'),locks.count('env["'+k+'"]'),k)
        self.assertNotIn('File.',body); self.assertNotIn('Save()',body)   # no file written or read in its body
        tests=(ROOT/'tests/FurtherSwitchTests.cs').read_text()
        self.assertIn('Settings.Assemble(s, noCard)',tests)
        self.assertIn('s.Set("extra", "WC_NO_BACK=1\\nVICTORY_TEXTURE_NO_WAIT=1");',tests)
    def test_warning_wait_switch_in_the_launcher(self):
        """0.10.6.2.1: VICTORY_LOG_WARN_WAIT_MS (default 10 in the code; 0..250 ms; errors keep 250 ms) is checked
        by the launcher, left out of the shader stamp, and not set by the launcher."""
        l=(ROOT/'launcher/Launcher.cs').read_text()
        booleans=section(l,'static readonly HashSet<string> BooleanKeys','static readonly HashSet<string> IntegerKeys')
        integers=section(l,'static readonly HashSet<string> IntegerKeys','static bool ValidValue')
        stamp=section(l,'public static readonly string[] NotOfShaders = {','};')
        self.assertIn('"VICTORY_LOG_WARN_WAIT_MS"',integers); self.assertNotIn('"VICTORY_LOG_WARN_WAIT_MS"',booleans)
        self.assertIn('"VICTORY_LOG_WARN_WAIT_MS"',stamp)
        self.assertEqual(re.findall(r'if \(key == "VICTORY_LOG_WARN_WAIT_MS"\) return (?:n >= (\d+) && )?n <= (\d+);',l),[('','250')])
        self.assertNotIn('env["VICTORY_LOG_WARN_WAIT_MS"]',l)
        tests=(ROOT/'tests/FurtherSwitchTests.cs').read_text()
        for case in ('"VICTORY_LOG_WARN_WAIT_MS=0"','"LOG_WARN_WAIT_MS=250"','"VICTORY_LOG_WARN_WAIT_MS=251"','"VICTORY_LOG_WARN_WAIT_MS=-1"'):
            self.assertIn(case,tests)
    def test_launcher_switches(self):
        l=(ROOT/'launcher/Launcher.cs').read_text()
        booleans=section(l,'static readonly HashSet<string> BooleanKeys','static readonly HashSet<string> IntegerKeys')
        integers=section(l,'static readonly HashSet<string> IntegerKeys','static bool ValidValue')
        stamp=section(l,'public static readonly string[] NotOfShaders = {','};')
        tests=(ROOT/'tests/FurtherSwitchTests.cs').read_text()
        ranges={k:(int(lo or 0),int(hi)) for k,lo,hi in re.findall(r'if \(key == "(VICTORY_STALL_\w+|VICTORY_LOG_QUEUE|VICTORY_LOG_WARN_WAIT_MS)"\) return (?:n >= (\d+) && )?n <= (\d+);',l)}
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
    def test_each_switch_is_read_in_rust_and_left_out_of_the_shader_stamp(self):
        self.assertEqual(sorted(k for keys in READ_IN.values() for k in keys),sorted(SWITCHES))
        for path,keys in READ_IN.items():
            code=code_of(path)
            self.assertRegex(code,r'std::env::var(?:_os)?\(',path)
            for k in keys:
                # Read in code (not only named in a comment): env::var("K"), var_os("K"), or the
                # watchdog's on("K") / number("K", ..) over std::env::var.
                self.assertRegex(code,r'\b(?:var|var_os|on|number)\("'+k+'"',f'{k} in {path}')
        self.assertIn('Switches::read_with(|name| std::env::var(name).ok())',code_of('crates/victory-hle/src/stall.rs'))
        l=(ROOT/'launcher/Launcher.cs').read_text()
        stamp=section(l,'public static readonly string[] NotOfShaders = {','};')
        listed=set(re.findall(r'"(VICTORY_\w+)"',stamp))
        for k in SWITCHES:
            self.assertIn(k,listed,k)
    def test_plan_model(self):
        self.assertEqual(plan(8),(8,4))
        self.assertEqual(plan(1),(4,2))
        self.assertEqual(plan(6),(6,3))
        self.assertEqual(plan(64),(16,8))
        for p in range(1,129):
            s,w=plan(p); self.assertTrue(4<=s<=16 and 2<=w<=8 and w<=s)
    def test_notes(self):
        n=(ROOT/'STUTTER-0.10.6.2.md').read_text(encoding='utf-8')
        rows=rows_of(n)
        self.assertEqual(set(rows),set(SWITCHES)-NEW_IN_2_1)
        for k,(default,lo,hi) in SWITCHES.items():
            if k in NEW_IN_2_1: continue
            self.assertEqual(rows[k][0],default)
            self.assertEqual(rows[k][1],'`0`/`1`' if k in BOOLEAN else f'{lo}-{hi}')
        for phrase in ('by elimination','launcher-0.10.6.2.ini','Recovery preset','Further switches','scripts/stall_report.py',
                       'unified-0.10.6.2-stutter','## What the 0.10.6.1 log showed','## Reading a stall report',
                       '## A/B for `VICTORY_CORE_PLAN`','## What is not changed','## Validation and limitations',
                       'called from','StoragePoll','0.10.6.3','8 and 4 instead of 16 and 8','"log: N lines dropped'):
            self.assertIn(phrase,n)
        for name in ('the title','ours','driver','d3d','thread pool','other'):
            self.assertRegex(n,r'\n\| '+name+r' \| ')
        for bucket in ('running','ready','paging','waiting on objects','sleeping','locks','other'):
            self.assertRegex(n,r'\n\| '+bucket+r' \| ')
        for reason in ('WrPageIn','Transition','DeferredReady','WrAlertByThreadId','DelayExecution','UserRequest'):
            self.assertIn(reason,n)
        for label in ('ExecuteLists','Present','PresentWait','FrameWait','PipelineWait','BakeWait','StorageLaneFull','StoragePoll','MapMemory'):
            self.assertIn('| `'+label+'` |',n)
        self.assertEqual([x for x in n.splitlines() if x.startswith('# ')],['# Foxhound Unified 0.10.6.2 \u2014 anti-stutter diagnostics candidate'])
    def test_notes_quote_the_code(self):
        n=(ROOT/'STUTTER-0.10.6.2.md').read_text(encoding='utf-8')
        stall=code_of('crates/victory-hle/src/stall.rs')
        # The watchdog's lines as written.
        for words in ('this second:','card memory not read in a stall',
                      'card memory not read (no title present for half of VICTORY_STALL_MS)','; the watchdog held up ',
                      ' (every 200 ms after 5 s)',' threads new in the stall, not in a class yet'):
            self.assertIn(words,stall); self.assertTrue(words in n,words)
        self.assertIn('; called from {called}',stall)
        self.assertIn('" < {}"',stall)
        self.assertTrue('"A < B": A, called from B' in n)
        for name in ('"the title"','"ours"','"driver"','"d3d"','"thread pool"','"other"'):
            self.assertIn(name,stall)
        start=re.search(r'"(the stall watchdog runs: [^"]*)"',stall)[1]
        self.assertIn(start.format(100,20,250,20,'read'),n)
        # The plan's line, the DirectStorage workers line and the pools' start lines.
        plan=re.search(r'"(threads of ours by the processor\'s cores[^"]*)"',code_of('crates/victory-gpu/src/cores.rs'))[1]
        self.assertIn('"'+plan+'"',n)
        dstorage=code_of('crates/victory-hle/src/modules/dstorage.rs')
        head=re.search(r'"(dstorage: workers \([^"]*how many: )\{\}"',dstorage)[1]
        self.assertIn('"'+head+'"',n)
        for words in re.findall(r'WorkerRule::\w+ => "([^"]*)",',dstorage):
            if 'VICTORY_' in words and ' ' in words:
                self.assertIn('"'+words+'"',n)
        self.assertIn('"{name} threads started: {started} beside the caller ({switch}={threads})"',code_of('crates/victory-gpu/src/land.rs'))
        self.assertIn('"victory-land threads started: N beside the caller (VICTORY_LAND_THREADS=M)"',n)
        self.assertIn('"victory-wide threads started: N (VICTORY_WIDE_THREADS)"',n)
        self.assertIn('"uploads ahead threads started: 2 (VICTORY_UPLOAD_AHEAD)"',n)
        # StoragePoll is never set; MapMemory is, also on CopyPageMappingsBatchX's path.
        hle=[p for p in (ROOT/'crates').rglob('*.rs') if 'activity.rs' not in p.name]
        setters=[p.name for p in hle if 'Activity::StoragePoll' in p.read_text(encoding='utf-8')]
        self.assertEqual(setters,[])
        self.assertIn('never set in 0.10.6.2',n)
        xmem=code_of('crates/victory-hle/src/modules/xmem.rs')
        for f in ('pub fn map_alias(','pub fn map_aliases('):
            body=xmem.split(f,1)[1][:400]
            self.assertIn('Activity::MapMemory',body,f)
        self.assertIn('CopyPageMappingsBatchX',n)
        # Honest: it measures, it does not fix.
        self.assertIn('does not fix the freezes',n)
        self.assertIn('a quarter of',n)
    def test_notes_warn_while_base_turns_shortcuts_on(self):
        """While the launcher's Base list turns the 0.9.x shortcuts on, the notes must say so and the
        baseline block must turn them off, with no switch given twice (the launcher refuses that)."""
        l=(ROOT/'launcher/Launcher.cs').read_text(); n=(ROOT/'STUTTER-0.10.6.2.md').read_text(encoding='utf-8')
        base=section(l,'static readonly string[] Base = {','};')
        shortcuts=[k for k in ('VICTORY_WC_NO_BACK','VICTORY_TEXTURE_NO_WAIT','VICTORY_HELPER_PRIORITY') if '"'+k+'=1"' in base]
        if not shortcuts: return
        self.assertIn('### Before you run: the Further switches decide the shortcuts',n)
        block=section(section(n,'### Before you run','## What the 0.10.6.1 log showed'),'```\n','```')
        pairs=[x.split('=',1) for x in block.split()]
        keys=[k for k,_ in pairs]
        self.assertEqual(len(keys),len(set(keys)))
        for k in shortcuts:
            self.assertIn(k+'=1',n)
            self.assertIn([k,'0'],pairs)
        self.assertIn(['VICTORY_PRIVATE_TARGET_MB','24576'],pairs)
        self.assertIn('## Recommended A/B order',n)
        self.assertIn('Delete the line `VICTORY_PRIVATE_TARGET_MB=24576`',n)

    def test_diagnostic_notes(self):
        """DIAGNOSTIC-0.10.6.2.1.md: the switch row, the A/B recipes, the version facts and the limitations."""
        n=(ROOT/'DIAGNOSTIC-0.10.6.2.1.md').read_text(encoding='utf-8')
        self.assertEqual([x for x in n.splitlines() if x.startswith('# ')],['# Foxhound Unified 0.10.6.2.1 \u2014 diagnostic refinement candidate'])
        rows=rows_of(n)
        self.assertEqual(set(rows),NEW_IN_2_1)
        for k in NEW_IN_2_1:
            default,lo,hi=SWITCHES[k]
            self.assertEqual(rows[k],(default,f'{lo}-{hi}'))
        for heading in ('## CHANGELOG (since 0.10.6.2)','## New log wording','## Switches','## A/B against 0.10.6.2',
                        '## A/B against 0.10.6.1','## Version facts','## What is not changed','## LIMITATIONS'):
            self.assertIn('\n'+heading+'\n',n)
        def block(start,end):
            return section(section(n,start,end),'```\n','```').split()
        self.assertEqual(block('## A/B against 0.10.6.2\n','## A/B against 0.10.6.1'),
                         ['VICTORY_WC_NO_BACK=1','VICTORY_TEXTURE_NO_WAIT=1','VICTORY_LOG_WARN_WAIT_MS=250'])
        self.assertEqual(block('## A/B against 0.10.6.1\n','## Version facts'),['VICTORY_LOG_QUEUE=0','VICTORY_STALL_WATCH=0'])
        for phrase in ('launcher-0.10.6.2.1.ini','launcher-0.10.6.2.ini','one after another','Product version 0.10.6.2.1',
                       'file version 0.10.6.21','numeric product fields read 0.10.6.2','0.10.6.30 or 0.10.7.x',
                       'unified-0.10.6.2.1-diagnostic','No allocation-counting test','No `ResumeThread` retry',
                       'Panics while a thread is suspended','The game was not run','Timing tests have wide bounds',
                       '`scripts/play-foxhound.ps1`','`Play-VIctory.cmd`','VICTORY_WC_NO_BACK_MIN_KB=1024'):
            self.assertIn(phrase,n)
        # Every file the changelog names exists.
        changelog=section(n,'## CHANGELOG (since 0.10.6.2)','## New log wording')
        for name in set(re.findall(r'`((?:crates|apps|launcher|scripts|tests)/[\w./-]+|[\w.-]+\.(?:md|cmd|ps1))`',changelog)):
            self.assertTrue((ROOT/name).exists(),name)
        for name in ('crates/victory-core/src/logging.rs','crates/victory-hle/src/stall.rs','launcher/Launcher.cs',
                     'scripts/stall_report.py','scripts/play-foxhound.ps1','Play-VIctory.cmd','ROADMAP.md',
                     'STUTTER-0.10.6.2.md','README.md','crates/victory-loader/src/log_writer_tests.rs'):
            self.assertIn('`'+name+'`',changelog)
    def test_diagnostic_notes_quote_the_code(self):
        """The new log lines as DIAGNOSTIC-0.10.6.2.1.md quotes them are the code's format strings, fields lettered."""
        n=(ROOT/'DIAGNOSTIC-0.10.6.2.1.md').read_text(encoding='utf-8')
        logging=code_of('crates/victory-core/src/logging.rs')
        drops=re.search(r'WARN victory_core::logging: (log: [^"]*?)\\n"',logging)[1]
        self.assertIn('"'+fill(drops,'NCXYZ')+'"',n)
        stall=code_of('crates/victory-hle/src/stall.rs')
        clause=re.search(r'"(threads suspended [^"]*)"',stall)[1]
        self.assertIn('"'+fill(clause,'NTLA')+'"',n)
        failed=re.search(r'"(, failed at SuspendThread [^"]*)"',stall)[1]
        self.assertIn('"'+fill(failed,'abcd')+'"',n)
        warning=re.search(r'"(the stall watchdog suspended threads [^"]*)"',stall)[1]
        self.assertIn('"'+fill(warning,'SR')+'"',n)
        off=re.search(r'"; (no thread suspended [^"]*)"',stall)[1]
        self.assertIn('"'+off+'"',n)
        dropped=re.search(r'"; log \{\} lines, \{:\.1\} KiB, (\{\} dropped)"',stall)[1]
        split=re.search(r'"( \(\{\} info or lower, [^"]*)"',stall)[1]
        self.assertIn('"'+fill(dropped+split,'NXYZ')+'"',n)
        # The example line is the one the watchdog's unit test expects.
        example='9 dropped (6 info or lower, 2 warnings, 1 errors), longest write 250.0 ms, queue peak 16384; the frame meter'
        self.assertIn(example,n)
        self.assertIn(example,code_of('crates/victory-hle/src/stall/tests.rs'))
        self.assertIn('"foxhound renderer 0.10.6.2.1"',n)
        self.assertIn('println!("foxhound renderer 0.10.6.2.1");',(ROOT/'apps/victory/src/run.rs').read_text())
        self.assertIn('"# launcher 0.10.6.2.1; card: ..."',n)
        self.assertIn('"Combined recovery preview launcher 0.10.6.2.1 entered Main"',n)
        self.assertIn('launcher 0.10.6.2.1 entered Main',(ROOT/'launcher/Launcher.cs').read_text())
    def test_the_0_10_6_2_notes_say_0_10_6_2_1_turns_the_shortcuts_off(self):
        n=(ROOT/'STUTTER-0.10.6.2.md').read_text(encoding='utf-8')
        before=section(n,'### Before you run: the Further switches decide the shortcuts','## What the 0.10.6.1 log showed')
        note=before.strip().split('\n\n',1)[0]
        self.assertTrue(note.startswith('> **0.10.6.2.1:**'),note)
        for words in ('`VICTORY_WC_NO_BACK=0`','`VICTORY_TEXTURE_NO_WAIT=0`','kept as history','DIAGNOSTIC-0.10.6.2.1.md'):
            self.assertIn(words,note)
        self.assertIn('still turns on three 0.9.x-era shortcuts',before)   # the 0.10.6.2 text stays
        roadmap=(ROOT/'ROADMAP.md').read_text(encoding='utf-8')
        self.assertIn('### 0.10.6.2.1 \u2014 Diagnostic refinement (implementation done; exit runs pending)',roadmap)
    def test_start_scripts_turn_the_shortcuts_off_as_the_launcher_does(self):
        ps=(ROOT/'scripts/play-foxhound.ps1').read_text(encoding='utf-8-sig')
        settings=section(ps,'$settings = @{','\n}')
        values=dict(re.findall(r"(VICTORY_\w+) = '([^']*)'",settings))
        self.assertEqual((values['VICTORY_WC_NO_BACK'],values['VICTORY_TEXTURE_NO_WAIT'],values['VICTORY_WC_NO_BACK_MIN_KB']),('0','0','1024'))
        # -More is applied after the defaults: a manual 1 still wins.
        self.assertLess(ps.index('$settings = @{'),ps.index('foreach ($k in $More.Keys) { $settings[$k] = $More[$k] }'))
        cmd=(ROOT/'Play-VIctory.cmd').read_text()
        for k,v in (('VICTORY_TEXTURE_NO_WAIT','0'),('VICTORY_WC_NO_BACK','0')):
            self.assertIn(f'if not defined {k} set "{k}={v}"',cmd)
        self.assertNotIn('NO_WAIT=1"',cmd); self.assertNotIn('NO_BACK=1"',cmd)
        # No floor of its own, as 0.10.6.2's script: a manual VICTORY_WC_NO_BACK=1 through it behaves as it did then.
        self.assertNotIn('set "VICTORY_WC_NO_BACK_MIN_KB=',cmd)
        self.assertIn("To run as 0.10.6.2's script did,\nrem set VICTORY_TEXTURE_NO_WAIT=1 before starting",cmd)
    def test_readme_and_scripts(self):
        r=(ROOT/'README.md').read_text(encoding='utf-8')
        for k in ('VICTORY_STALL_WATCH','VICTORY_CORE_PLAN','VICTORY_LOG_QUEUE','VICTORY_LOG_WARN_WAIT_MS'):
            self.assertIn('| `'+k+'`',r)
        self.assertIn('[STUTTER-0.10.6.2.md](STUTTER-0.10.6.2.md)',r)
        self.assertIn('[DIAGNOSTIC-0.10.6.2.1.md](DIAGNOSTIC-0.10.6.2.1.md)',r)
        self.assertIn('- [ROADMAP.md](ROADMAP.md): the official Foxhound Unified development roadmap.',r)
        s=(ROOT/'scripts/stall_report.py').read_text()
        self.assertIn("ANSI = re.compile(r'\\x1b\\[[0-?]*[ -/]*[@-~]')",s)
        self.assertTrue((ROOT/'scripts/test_stall_report.py').exists())
        self.assertFalse(list(ROOT.glob('scripts/*.log')))
if __name__=='__main__': unittest.main()

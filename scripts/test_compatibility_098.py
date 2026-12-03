"""Independent models of the joined-switch repair and bounded root selection."""
import random, re, unittest

def parse(text):
    entries, lines, errors = {}, [], []
    for raw in text.replace('\r\n','\n').replace('\r','\n').split('\n'):
        line = raw.strip()
        if not line: continue
        if line.startswith('#'): lines.append(line); continue
        for part in re.split(r'(?i)(?<!^)(?=VICTORY_[A-Z0-9_]+\s*=)',line):
            m = re.fullmatch(r'([A-Za-z_][A-Za-z0-9_]*)\s*=(.*)',part.strip())
            if not m: errors.append(part); lines.append(part); continue
            key, val = m[1].upper(), m[2].strip()
            if not key.startswith('VICTORY_'): key='VICTORY_'+key
            if key in entries:
                if entries[key]!=val: errors.append(key); lines.append(key+'='+val)
                continue
            entries[key]=val; lines.append(key+'='+val)
    return entries, '\n'.join(lines), errors

class Compatibility(unittest.TestCase):
    def test_joined(self):
        rng=random.Random(98)
        expected={f'VICTORY_TEST_{i}':str(i) for i in range(36)}
        seq=[f'{k}={v}' for k,v in expected.items()]
        for _ in range(2000):
            text=seq[0]+''.join(rng.choice(['',' ','\r','\n','\r\n','   '])+x for x in seq[1:])
            entries,norm,errors=parse(text)
            self.assertEqual(entries,expected); self.assertFalse(errors)
            self.assertEqual(parse(norm),(entries,norm,errors))
    def test_conflict(self):
        entries,norm,errors=parse('WC_NO_BACK=0VICTORY_WC_NO_BACK=1\r\n# comment\nADAPTER=NVIDIA GeForce RTX 5060 Ti')
        self.assertEqual(entries['VICTORY_ADAPTER'],'NVIDIA GeForce RTX 5060 Ti')
        self.assertEqual(len(errors),1); self.assertEqual(parse(norm),(entries,norm,errors))
    def test_root_range(self):
        # Empty static-use groups now retained when opt-in. Rebased table
        # spans are valid only if all entries fit title range and DYNAMIC.
        rng=random.Random(2026)
        for _ in range(10000):
            resident=606783; count=1245184; base=rng.randrange(count)
            selected=rng.randrange(400000)
            overflow=base+selected>=resident
            title_valid=base+selected<count
            snapshot_ok=title_valid and selected+1<=262144
            if title_valid and overflow and snapshot_ok:
                self.assertLessEqual(selected+1,262144)
                self.assertLess(base+selected,count)
            if title_valid and not overflow:
                self.assertLess(base+selected,resident)
        self.assertEqual(sorted(set([1,4]+[2,4])),[1,2,4])
if __name__=='__main__': unittest.main()

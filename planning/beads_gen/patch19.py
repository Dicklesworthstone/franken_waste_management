"""Bead review round 3 recheck (cod2) generator fixes."""
import shutil

P = 'gen.py'
shutil.copy(P, 'gen.pre19.py')
s = open(P).read()


def rep(old, new, n=1):
    global s
    assert s.count(old) == n, (s.count(old), old[:90])
    s = s.replace(old, new)


# 1. a definition continues past a column-0 table when indented continuation lines follow it (ADR-GYM-02)
rep("""    out = [L[i][ind:]]
    j = i + 1
    while j < len(L):
        if L[j].strip() and len(L[j]) - len(L[j].lstrip(' ')) > ind:""",
    """    out = [L[i][ind:]]
    j = i + 1
    while True:
        j = _cont(i, ind, j, out)
        k = j + 1 if j < len(L) and not L[j].strip() else j
        if not (ind == 0 and k < len(L) and L[k].startswith('|')):
            return '\\n'.join(out)
        out.append('')
        while k < len(L) and L[k].startswith('|'):
            out.append(L[k])
            k += 1
        m = k
        while m < len(L) and not L[m].strip():
            m += 1
        if not (m < len(L) and len(L[m]) - len(L[m].lstrip(' ')) > ind and not _ishead(L[m])):
            return '\\n'.join(out)
        out.extend('' for _ in range(m - k))
        out.append(L[m][ind:])
        j = m + 1


def _cont(i, ind, j, out):
    \"\"\"Append continuation lines (indented deeper than the bullet, across blank lines); return the stop index.\"\"\"
    while j < len(L):
        if L[j].strip() and len(L[j]) - len(L[j].lstrip(' ')) > ind:""")
rep("""                out.extend('' for _ in range(k - j))
                j = k
                continue
        break
    k = j + 1 if j < len(L) and not L[j].strip() else j
    if ind == 0 and k < len(L) and L[k].startswith('|'):
        out.append('')
        while k < len(L) and L[k].startswith('|'):
            out.append(L[k])
            k += 1
    return '\\n'.join(out)
""", """                out.extend('' for _ in range(k - j))
                j = k
                continue
        break
    return j
""")

# 2. pulled-forward gates: only beads the deadline rule actually pulled, and only arms all of whose closers are due
rep("""            cl = [c for c in gate_closer.get((g, m), []) if SMS.get(c) in mss]
            if cl:""", """            _all = gate_closer.get((g, m), [])
            cl = [c for c in _all if c in PULLED and SMS.get(c) in mss]
            if cl and all(ORDER.index(SMS.get(c, 'M4')) <= ORDER.index(msn) for c in _all):""")

# 3. test kinds: no fault-injection cases for the allowlist check and the fixture registry (cod2 review)
rep("""        kinds = [(k, why) for k, pat, why in TEST_KINDS if re.search(pat, body)
                 and not (k == 'Property' and r['INV'])]""",
    """        kinds = [(k, why) for k, pat, why in TEST_KINDS if re.search(pat, body)
                 and not (k == 'Property' and r['INV']) and k not in CURATED_NO_KINDS.get(b['id'], ())]""")
rep("CURATED_HOME = {'BD-024': set()}", """CURATED_HOME = {'BD-024': set()}
CURATED_NO_KINDS = {'BD-010': {'Fault injection'}, 'BD-024': {'Fault injection'}}
# known answers that belong to another arm's bead (BD-125 is the M2 arm of GATE-MKT-01; KA-49 is the M1 arm's)
CURATED_KA_DROP = {'BD-125': {'49'}}
CURATED_ADD.setdefault('BD-125', []).append('ADR-VER-07')""")
rep("""    if b['id'] == 'BD-024':
        r['KA'] |= set(KA)
""", """    if b['id'] == 'BD-024':
        r['KA'] |= set(KA)
    r['KA'] -= CURATED_KA_DROP.get(b['id'], set())
""")

# 4. BD-152's record is the filing itself, cross-referenced upstream
rep("""        out += ['- Owner work, no product code. Evidence is a dated record (request sent, response, checkpoint) '
                'committed beside the plan; `fwaste-verify` checks the record exists and is signed off.',""",
    """        out += [('- Owner work, no product code. Evidence is the filing itself: a dated, signed record with the '
                 'upstream filing reference, committed beside the plan; a response or checkpoint alone does not '
                 'close this bead.' if b['id'] == 'BD-152' else
                 '- Owner work, no product code. Evidence is a dated record (request sent, response, checkpoint) '
                 'committed beside the plan; `fwaste-verify` checks the record exists and is signed off.'),""")
rep("""each with its '
                   'cross-reference to the bead or gate that consumes it; a check fails on a missing, duplicated or '
                   'unreferenced ask.'""", """each with its '
                   'upstream cross-reference (mining FD-FA-nn, aggregates UA-FA-n/UA-AGG-n); a check fails on a '
                   'missing, duplicated or unreferenced ask.'""")

# 5. BD-099b: the positive replay is part of the closing record, not only the refusal
rep("""    'BD-152': 'The filing check requires""", """    'BD-099b': 'The closing record binds two results: (a) one frozen `wasm-v1` artifact runs twice on each of two '
               'pinned worlds and each pair of runs has identical output digests (a positive run; an interpreter '
               'that refuses every artifact fails it); (b) an artifact that requests a host import is refused with '
               'REF-601. The e2e script runs both and logs the four output digests.',
    'BD-152': 'The filing check requires""")

open(P, 'w').write(s)
print('patched')

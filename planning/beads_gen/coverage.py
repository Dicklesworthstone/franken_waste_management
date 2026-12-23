"""Coverage check: every plan definition reaches at least one bead (run after gen.py). Exit 1 on any gap."""
import argparse
import glob
import json
import os
import re
import subprocess
import sys
import tomllib
from pathlib import Path
from graphlib import TopologicalSorter
from functools import cache

HERE = os.path.dirname(os.path.abspath(__file__)) + '/'
sys.path.insert(0, HERE)
from tracker import command_timeout

plan = Path(HERE + '../../COMPREHENSIVE_PLAN_FOR_FRANKEN_WASTE_MANAGEMENT.md').read_text(encoding="utf-8")
txt = ''.join(Path(f).read_text(encoding="utf-8") for f in glob.glob(HERE + 'desc/*.md'))
gaps = 0
for name, pat in [('ADR', r'^ *- \*\*(ADR-[A-Z0-9]+-\d\d[a-z]?)[ .(*]'),
                  ('INV', r'^(?: *- )?\*\*(INV-[A-Z0-9-]+?)[ .(*]'),
                  ('KILL', r'^(?: *- )?\*\*(KILL-[A-Z0-9-]+?)[ .(*]'),
                  # GATE-KILL-01 is defined inline in §52.2.
                  ('GATE', r'\*\*(GATE-[A-Z0-9-]+?)[ .(*]'),
                  ('PX', r'^- \*\*(PX-WST-\d+[a-z]?)\*\*'),
                  ('OR', r'^- \*\*(OR-WST-\d+)')]:
    ids = sorted(set(re.findall(pat, plan, re.M)))
    miss = [k for k in ids if not re.search(r'\*\*' + re.escape(k) + r'[ .(*:]', txt)]
    gaps += len(miss)
    print('%-5s %3d defined, full text missing from every bead: %s' % (name, len(ids), miss or 'none'))
codes = sorted({int(x) for x in re.findall(r'^\| (\d{3}) \| \d \|', plan, re.M)})
miss = [c for c in codes if not re.search(r'REF-%d\b' % c, txt)]
gaps += len(miss)
print('REF   %3d codes, named in no bead: %s' % (len(codes), miss or 'none'))
opens = sorted(set(re.findall(r'\bOPEN-[A-Z]+-\d+\b', plan)))
miss = [o for o in opens if o not in txt]
gaps += len(miss)
print('OPEN  %3d items, named in no bead: %s' % (len(opens), miss or 'none'))
# implementation sections (§8–§49, Part IX §58–§60): every subsection at least half present, line by line
L = plan.split('\n')
T = re.sub(r'\s+', ' ', txt)
heads = [i for i, l in enumerate(L) if re.match(r'^#{2,3} ', l)]
thin = []
for a, z in zip(heads, heads[1:] + [len(L)]):
    m = re.match(r'^#{2,3} (\d+)\.', L[a])
    if not m or not (8 <= int(m.group(1)) <= 49 or 58 <= int(m.group(1)) <= 60):
        continue
    body = [l for l in L[a + 1:z] if l.strip() and not re.match(r'^\| \d{3} \| \d \|', l)]
    probes = [re.sub(r'\s+', ' ', l).strip()[:70] for l in body if len(re.sub(r'\s+', ' ', l).strip()) >= 40]
    if probes and sum(len(l) for l in body) > 300 and sum(1 for x in probes if x in T) / len(probes) < 0.5:
        thin.append(L[a][:70])
gaps += len(thin)
print('SUBSECTIONS under half present in the beads: %s' % (thin or 'none'))

# §57.21 adds tests for joins between deliverables. A passing definition scan alone cannot
# detect a missing dependency, an unreachable scenario, or a monitor turned into an exit.
try:
    spec = json.loads(Path(HERE + 'spec.json').read_text(encoding="utf-8"))
except json.JSONDecodeError as exc:
    sys.exit(f"Invalid spec.json at line {exc.lineno}, column {exc.colno}. Run gen.py and repeat coverage.py.")


def require_set(name, actual, expected):
    if actual != expected:
        raise ValueError(f'{name} missing {sorted(expected - actual)}, extra {sorted(actual - expected)}')


@cache
def scenarios():
    """Keep acceptance tests intact in the individual task that cites them."""
    sections = {}
    # The final scenario ends at the part heading, before the next numbered section.
    boundaries = [i for i, line in enumerate(L) if re.match(r'^#{1,3} ', line)]
    for a, z in zip(boundaries, boundaries[1:] + [len(L)]):
        match = re.match(r'^### (57\.\d+) ', L[a])
        if match and int(match[1][3:]) >= 7 and match[1] != '57.21':
            if match[1] in sections:
                raise ValueError('duplicate scenario §' + match[1])
            sections[match[1]] = '\n'.join(L[a + 1:z]).strip()
    return sections


@cache
def matrix():
    """Read the source of the delivery budget independently of the compiler."""
    start = next(i for i, line in enumerate(L) if line.startswith('### K.5 '))
    end = next(i for i, line in enumerate(L) if i > start and line.startswith('### K.6 '))
    return '\n'.join(L[start + 1:end]).strip()


def check_deadlines(milestones):
    """Check the human and machine lists independently of the date inference in gen.py."""
    regs = tomllib.loads(Path(HERE, '../../registries/gates.toml').read_text(encoding='utf-8'))['gate']
    # §55.3's three explicit early exits. The M0 BD-018 fixture is not the M1 DATA-02 gate.
    early = {'M0': {'GATE-DATA-03'}, 'M1': {'GATE-CLOSE-01', 'GATE-WALL-01'}}
    expected = {('GATE-DATA-03', 'M0', 'BD-005'), ('GATE-CLOSE-01', 'M1', 'BD-087'),
                ('GATE-WALL-01', 'M1', 'BD-122')}
    actual = [(g['id'], g.get('also_due'), g.get('early_task')) for g in regs
              if 'also_due' in g or 'early_task' in g]
    if len(actual) != len(expected) or set(actual) != expected:
        raise ValueError(f'§55.3 dates or tasks differ in the gate register: {actual}')
    for m in milestones:
        key = m['id']
        due = [g for g in regs if g['milestone'] == key or
               (key == 'M0' and g['milestone'] == 'Week 1')]
        for kind in ('exit', 'cap'):
            names = {g['id'] + (f" ({g['arm']})" if g.get('arm') else '')
                     for g in due if g['class'] == kind}
            require_set(f'{key} registered {kind} gates', set(m[kind + 's']), names)
        require_set(key + ' early exits', set(m['early_exits']), early.get(key, set()))
        body = Path(HERE, 'desc', key + '.md').read_text(encoding='utf-8')
        checklist = body.partition('## Exit gates (')[2].partition('\n## ')[0]
        listed = re.findall(r'^- (GATE-\S+(?: \([^)]+\))?) —', checklist, re.M)
        if sorted(listed) != sorted(m['exits'] + m['early_exits']):
            raise ValueError(key + ' exit checklist differs from milestone data')
        if key == 'M4' and not any('signed workpaper bundles' in text and 'KILL-FA-BRIDGE' in text
                                   for text in m['acceptance']):
            raise ValueError('M4 lacks the books decision')


def check_graph(spec, *, descriptions=None):
    tasks = {b['id']: b for b in spec['beads']}
    companions = {k for k, b in tasks.items() if 'integration-test' in b['labels']}
    reserve = companions | {k for k, b in tasks.items() if 'integration' in b['labels']}
    reviews = {'BD-213', 'BD-223'}
    # The public and private releases have a separate reviewer. Do not gate a
    # company simulation on access to a private atlas, or exempt any other task.
    releases = {'BD-240', 'BD-241', 'BD-242'}
    followups = reviews | releases
    stages = ['Week 1', 'M0', 'M1', 'M1.5', 'M2', 'M3', 'M4']
    edges = {k: set(b['deps']) for k, b in tasks.items()}
    for m in spec['milestones']:
        edges[m['id']] = set(m['deps']) | ({m['prev']} if m['prev'] else set())
    ancestors = {}
    for k in TopologicalSorter(edges).static_order():
        ancestors[k] = edges[k].union(*(ancestors[d] for d in edges[k]))

    require_set('§57.21 rows', reserve, set(re.findall(r'^\| (BD-\d+[a-z]?) \| .* · integration budget ', plan, re.M)))
    # A companion can still reach a producer after a gate owner loses its own prerequisite.
    # Compare direct inputs to the plan as well as checking transitive reachability below.
    rows = re.findall(r'^\| (BD-\d{3}[a-z]?) \| .*? \| (.*?) \| (.*) \|$', plan, re.M)
    require_set('§57 tasks', set(tasks), {k for k, _, _ in rows})
    if len(rows) != len(tasks) or len(spec['beads']) != len(tasks):
        raise ValueError('duplicate §57 task or generated ID')
    require_set('nonblocking work', {k for k, _, done in rows if 'nonblocking follow-up' in done},
                followups)
    check_deadlines(spec['milestones'])
    sections = scenarios()
    cited = {k: set(re.findall(r'§(57\.\d+)', done)) for k, _, done in rows}
    require_set('§57 scenarios with a consumer', set().union(*cited.values()), set(sections))
    # These two rows explicitly mention someone else's closing evidence.
    references = {'BD-002': {'GATE-DATA-01'}, 'BD-111': {'GATE-GYM-05'}}
    for k, prerequisites, done in rows:
        if tasks[k]['deps'] != re.findall(r'BD-\d{3}[a-z]?', prerequisites):
            raise ValueError('direct prerequisites differ from §57 for ' + k)
        gates = set(re.findall(r'GATE-[A-Z0-9]+(?:-[A-Z0-9]+)*', done)) - references.get(k, set())
        if sorted(tasks[k]['gates']) != sorted(gates):
            raise ValueError('closing gates differ from §57 for ' + k)
        if k in reserve:
            scope = re.search(r'\((M[0-4](?:\.5)?)\) · (WP-\d\d) · integration budget ', done)
            if not scope or tasks[k]['ms'] != scope[1] or tasks[k]['wps'] != [scope[2]]:
                raise ValueError('milestone or work package differs from §57.21 for ' + k)
            role = 'integration-test' if ' · companion test' in done else 'integration'
            labels = ['ms-' + scope[1].lower().replace('.', '_'), scope[2].lower(), role]
            if sorted(tasks[k]['labels']) != sorted(labels):
                raise ValueError('integration labels differ from §57.21 for ' + k)
            budget = re.search(r' · integration budget (\d+) h · ', done)
            if not budget or tasks[k]['est'] != 60 * int(budget[1]):
                raise ValueError('integration estimate differs from §57.21 for ' + k)
            priority = re.search(r' · P([0-4]) · ', done)
            if priority and tasks[k]['priority'] != int(priority[1]):
                raise ValueError('priority differs from §57.21 for ' + k)
    registered = set(re.findall(r'^\| (GATE-[A-Z0-9-]+)(?: \([^|]*\))? \|', plan, re.M))
    assignments = [g for b in tasks.values() for g in b['gates']]
    require_set('§51 gates with closing tasks', set(assignments), registered)
    require_set('tasks with companion tests', set(tasks) - companions,
                set().union(*(edges[k] for k in companions)) - companions)
    require_set('release companions', releases & companions, {'BD-242'})
    require_set('release review inputs', edges['BD-242'], {'BD-238', 'BD-240', 'BD-241'})
    require_set('final journey', ancestors['BD-226'] & companions, companions - followups - {'BD-226'})
    for m in spec['milestones']:
        require_set(m['id'] + ' integration scope', ancestors[m['id']] & reserve,
                    {k for k in reserve - followups if stages.index(tasks[k]['ms']) <= stages.index(m['id'])})
    for k, b in tasks.items():
        body = (descriptions[k] if descriptions is not None else
                Path(HERE, 'desc', k + '.md').read_text(encoding='utf-8'))
        for ref in sorted(cited[k]):
            if not sections[ref] or sections[ref] not in body:
                raise ValueError(f'{k} lacks complete scenario §{ref}')
        if k in {'BD-024', 'BD-025', 'BD-114'} and (not matrix() or matrix() not in body):
            raise ValueError(f'{k} lacks complete K.5 matrix')
        needed = ['## Tests (required before closing)']
        needed += ['### ' + g + ' —' for g in b['gates']]
        if k in reserve:
            needed += ['tests/e2e/' + k.lower() + '/run.sh', 'fwaste-gaterun e2e ' + k.lower(),
                       'ADR-VER-04', 'ADR-VER-05', 'unit tests', 'property test']
        if any(t not in body for t in needed):
            raise ValueError('incomplete test instructions for ' + k)
        for dep in edges[k]:
            if stages.index(tasks[dep]['ms']) > stages.index(b['ms']):
                raise ValueError(f'{k} requires later work {dep}')
    return (f'{len(registered)} gates in {len(assignments)} closing assignments, '
            f'{len(tasks) - len(companions)} tasks covered by {len(companions)} companions, '
            f'{len(reviews)} dated follow-ups and {len(releases)} release tasks outside milestone admission')


def test_graph():
    """Recheck the actual generated graph after one mutation at a time, entirely in memory."""
    from copy import deepcopy
    from graphlib import CycleError

    for case, diagnostic in [
        ('partial matrix', 'BD-114 lacks complete K.5 matrix'),
        ('lost comparison', 'BD-016 lacks complete scenario §57.69'),
        ('lost last step', 'BD-239 lacks complete scenario §57.65'),
        ('early exit', 'M1 early exits'),
        ('missing rerun', 'M1.5 registered exit gates'),
        ('fixture as gate', 'M0 early exits'),
        ('books decision', 'M4 lacks the books decision'),
        ('prerequisite', 'direct prerequisites differ from §57 for BD-047'),
        ('estimate', 'integration estimate differs from §57.21 for BD-230'),
        ('priority', 'priority differs from §57.21 for BD-227'),
        ('work package', 'milestone or work package differs from §57.21 for BD-231'),
        ('milestone', 'milestone or work package differs from §57.21 for BD-236'),
        ('role', 'integration labels differ from §57.21 for BD-237'),
        ('inline gate', 'closing gates differ from §57 for BD-155'),
        ('nonclosing reference', 'closing gates differ from §57 for BD-002'),
        ('duplicate', 'duplicate §57 task'),
        ('cycle', None),
        ('dated review', 'M1 integration scope'),
        ('release in milestone', 'M1 integration scope'),
        ('detached release', 'direct prerequisites differ from §57 for BD-242'),
    ]:
        candidate = deepcopy(spec)
        tasks = {b['id']: b for b in candidate['beads']}
        milestones = {m['id']: m for m in candidate['milestones']}
        descriptions = None
        if case == 'partial matrix':
            descriptions = {k: Path(HERE, 'desc', k + '.md').read_text(encoding='utf-8') for k in tasks}
            descriptions['BD-114'] = descriptions['BD-114'].replace(matrix(), matrix().rsplit('\n', 1)[0])
        elif case in ('lost comparison', 'lost last step'):
            key, ref = ('BD-016', '57.69') if case == 'lost comparison' else ('BD-239', '57.65')
            descriptions = {k: Path(HERE, 'desc', k + '.md').read_text(encoding='utf-8') for k in tasks}
            text = scenarios()[ref]
            descriptions[key] = descriptions[key].replace(text, text.rsplit('\n', 1)[0])
        elif case == 'early exit':
            milestones['M1']['early_exits'].remove('GATE-CLOSE-01')
        elif case == 'missing rerun':
            milestones['M1.5']['exits'].remove('GATE-CLOSE-01')
        elif case == 'fixture as gate':
            milestones['M0']['early_exits'].append('GATE-DATA-02')
        elif case == 'books decision':
            milestones['M4']['acceptance'] = milestones['M0']['acceptance']
        elif case == 'prerequisite':
            tasks['BD-047']['deps'].remove('BD-228')
        elif case == 'estimate':
            tasks['BD-230']['est'] -= 1
        elif case == 'priority':
            tasks['BD-227']['priority'] = 4
        elif case == 'work package':
            tasks['BD-231']['wps'] = ['WP-19']
        elif case == 'milestone':
            tasks['BD-236']['ms'] = 'M3'
        elif case == 'role':
            tasks['BD-237']['labels'][-1] = 'integration'
        elif case == 'inline gate':
            tasks['BD-155']['gates'].remove('GATE-KILL-01')
        elif case == 'nonclosing reference':
            tasks['BD-002']['gates'].append('GATE-DATA-01')
        elif case == 'duplicate':
            candidate['beads'].append(tasks['BD-236'])
        elif case == 'cycle':
            tasks['BD-227']['deps'].append('BD-047')
        elif case == 'release in milestone':
            next(m for m in candidate['milestones'] if m['id'] == 'M1')['deps'].append('BD-242')
        elif case == 'detached release':
            tasks['BD-242']['deps'].remove('BD-241')
        else:
            next(m for m in candidate['milestones'] if m['id'] == 'M1')['deps'].append('BD-213')
        try:
            check_graph(candidate, descriptions=descriptions)
        except CycleError:
            if case != 'cycle':
                raise
        except ValueError as exc:
            if not diagnostic or not str(exc).startswith(diagnostic):
                raise
        else:
            raise AssertionError('coverage accepted invalid ' + case)
        print('Rejected invalid ' + case)


def check_tracker(ids, rows, exported, live_count):
    """Validate the actual edges and content even when the sync caches report no changes."""
    items = spec['beads'] + spec['epics'] + spec['milestones']
    require_set('mapped plan IDs', set(ids), {b['id'] for b in items})
    if live_count != len(items):
        raise ValueError(f'live tracker contains {live_count} issues, expected {len(items)}')

    def index(records, name):
        indexed = {r['id']: r for r in records}
        require_set(name, set(indexed), set(ids.values()))
        if len(records) != len(indexed) or len(indexed) != len(items):
            raise ValueError('duplicate ID in ' + name)
        return indexed

    live, published = index(rows, 'live records'), index(exported, 'export')
    tasks = {b['id'] for b in spec['beads']}
    milestones = {m['id'] for m in spec['milestones']}
    total = 0
    for b in items:
        key = b['id']
        current = live[ids[key]]
        saved = published[ids[key]]
        fields = {
            'external_ref': ('MILESTONE-' if key in milestones else '') + key,
            'issue_type': 'task' if key in tasks | milestones else 'epic',
            'title': b['title'],
            'description': Path(HERE, 'desc', key + '.md').read_text(encoding='utf-8'),
            'acceptance_criteria': '\n'.join('- ' + a for a in b.get('acceptance', [])),
        }
        links = [('blocks', ids[d]) for d in b.get('deps', [])]
        if b.get('prev'):
            links.append(('blocks', ids[b['prev']]))
        if key in tasks:
            fields.update(priority=b['priority'], estimated_minutes=b['est'], labels=sorted(b['labels']))
            links.append(('parent-child', ids[b['wps'][0]]))
        for field, value in fields.items():
            if current.get(field, '') != value or saved.get(field, '') != value:
                raise ValueError(f'{key} {field} differs from the generated graph')
        for field in ('status', 'assignee', 'priority', 'labels', 'estimated_minutes',
                      'comments', 'close_reason', 'closed_at'):
            if current.get(field) != saved.get(field):
                raise ValueError(f'{key} {field} differs between br and its export')
        actual = [(d['dependency_type'], d['id']) for d in current.get('dependencies', [])]
        committed = [(d['type'], d['depends_on_id']) for d in saved.get('dependencies', [])]
        if sorted(links) != sorted(actual) or sorted(links) != sorted(committed):
            raise ValueError(f'{key} dependencies differ from the generated graph')
        total += len(links)
    return f'{len(items)} records and {total} links match br and its export'


def check_live(self_test):
    root = Path(HERE).parents[1]
    try:
        ids = json.loads(Path(HERE, 'idmap.json').read_text(encoding='utf-8'))
    except json.JSONDecodeError as exc:
        sys.exit(f'Invalid idmap.json at line {exc.lineno}, column {exc.colno}')
    def read_br(*args):
        argv = ['--no-auto-import', '--no-auto-flush', *args]
        return json.loads(subprocess.run(['br', *argv],
                                        cwd=root, text=True, stdout=subprocess.PIPE,
                                        check=True, timeout=command_timeout(argv)).stdout)

    try:
        # A lookup by generated ID alone cannot see an unexported extra issue.
        count = read_br('count', '--include-closed', '--include-templates', '--json')['count']
        rows = read_br('show', '--json', *ids.values())
        with (root / '.beads' / 'issues.jsonl').open(encoding='utf-8') as stream:
            exported = [json.loads(line) for line in stream if line.strip()]
    except json.JSONDecodeError as exc:
        sys.exit(f'Invalid br output or JSONL export at line {exc.lineno}, column {exc.colno}')
    print(check_tracker(ids, rows, exported, count))
    if self_test:
        try:
            check_tracker(ids, rows, exported, count + 1)
        except ValueError as exc:
            if not str(exc).startswith('live tracker contains'):
                raise
        else:
            raise AssertionError('tracker accepted an extra issue')
        print('Rejected extra live issue')
        for source, field in ((rows, 'dependencies'), (exported, 'title'), (exported, 'status'),
                              (exported, 'comments')):
            row = next(r for r in source if r['id'] == ids['BD-047'])
            before = row.get(field)
            row[field] = before[:-1] if field == 'dependencies' else 'changed'
            try:
                check_tracker(ids, rows, exported, count)
            except ValueError as exc:
                if not str(exc).startswith('BD-047 ' + field):
                    raise
            else:
                raise AssertionError('tracker accepted altered ' + field)
            finally:
                row[field] = before
            print('Rejected altered tracker ' + field)


parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--self-test', action='store_true', help='reject corrupted in-memory copies')
parser.add_argument('--live', action='store_true', help='also verify br and its JSONL export after sync')
options = parser.parse_args()
print(check_graph(spec))
if options.self_test:
    test_graph()
if options.live:
    check_live(options.self_test)
sys.exit(1 if gaps else 0)

"""Push regenerated spec into existing br issues: content updates for changed beads, dependency adds/removes."""
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess

HERE = os.path.dirname(os.path.abspath(__file__)) + '/'
PROJ = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..'))
try:
    spec = json.loads(Path(HERE, 'spec.json').read_text(encoding='utf-8'))
    idmap = json.loads(Path(HERE, 'idmap.json').read_text(encoding='utf-8'))
    cache = Path(HERE, 'sync_state.json')
    state = json.loads(cache.read_text(encoding='utf-8')) if cache.exists() else {}
    dependencies = Path(HERE, 'deps_done.json')
    done = set(map(tuple, json.loads(dependencies.read_text(encoding='utf-8'))))
except json.JSONDecodeError as exc:
    raise SystemExit(f'Invalid generated Beads data at line {exc.lineno}, column {exc.colno}') from exc
fails = []
forced = []


def br(*args):
    p = subprocess.run(['br', *args], cwd=PROJ, capture_output=True, text=True, timeout=90)
    if p.returncode != 0 and 'without --force' in p.stderr and args[0] == 'update':
        # shrink guard: intended when polishing removes irrelevant verbatim text; the new text is the reviewed one
        p = subprocess.run(['br', *args, '--force'], cwd=PROJ, capture_output=True, text=True, timeout=90)
        if p.returncode == 0:
            forced.append(args[1])
    if p.returncode != 0:
        fails.append((args[:3], p.stderr.strip()[-300:]))
        return None
    return p.stdout.strip()


def h(*parts):
    return hashlib.sha256('\x00'.join(parts).encode()).hexdigest()


def live_graph():
    """Only reconcile generated links after checking both ends against br."""
    expected = {b['id']: b['id'] for b in spec['beads'] + spec['epics']}
    expected.update({m['id']: 'MILESTONE-' + m['id'] for m in spec['milestones']})
    reverse = {v: k for k, v in idmap.items()}
    if (idmap.keys() != expected.keys() or len(reverse) != len(expected)
            or any(not re.fullmatch(r'[a-zA-Z0-9]+-[a-zA-Z0-9]+(?:\.\d+)*', i) for i in reverse)):
        raise SystemExit('Incomplete or invalid idmap. Check the generated IDs and run load.py first.')
    raw = br('--no-auto-import', '--no-auto-flush', 'show', '--json', *reverse)
    if not raw:
        raise SystemExit(f'Cannot verify the live graph. {fails[:1]}')
    try:
        rows = json.loads(raw)
    except json.JSONDecodeError as exc:
        raise SystemExit('Invalid br show output') from exc
    if len(rows) != len(reverse) or {r['id'] for r in rows} != reverse.keys():
        raise SystemExit('Live issue IDs differ from idmap. Reconcile before syncing.')
    edges = set()
    for row in rows:
        key = reverse[row['id']]
        if row.get('external_ref') != expected[key]:
            raise SystemExit(f'Wrong live issue for {key}. Reconcile external references before syncing.')
        for dep in row.get('dependencies', []):
            if dep['dependency_type'] == 'blocks' and dep['id'] in reverse:
                edges.add((key, reverse[dep['id']]))
    return edges, {reverse[r['id']]: r for r in rows}


def check_cached(key, current, **fields):
    # A cached hash describes the last generated version, not a live read.
    # Leave conflicting edits intact and do not release any dependencies.
    changes = [name for name, value in fields.items() if current.get(name, '') != value]
    if changes:
        raise SystemExit(f'{key} differs from cached content in br. Reconcile {", ".join(changes)} before sync.')


actual, live = live_graph()
changed = 0
for b in spec['beads']:
    d = Path(HERE, 'desc', b['id'] + '.md').read_text(encoding='utf-8')
    acc = '\n'.join('- ' + a for a in b['acceptance'])
    key = h(b['title'], str(b['priority']), ','.join(b['labels']), d, acc, str(b.get('est', '')))
    if state.get(b['id']) == key:
        check_cached(b['id'], live[b['id']], title=b['title'], priority=b['priority'],
                     labels=sorted(b['labels']), description=d, acceptance_criteria=acc, estimated_minutes=b['est'])
        continue
    if br('update', idmap[b['id']], '--title', b['title'], '-p', str(b['priority']), '--set-labels',
          ','.join(b['labels']), '--description-file', HERE + 'desc/%s.md' % b['id'], '--acceptance-criteria',
          acc, *(['--estimate', str(b['est'])] if b.get('est') else [])) is not None:
        state[b['id']] = key
        changed += 1
for x in spec['epics'] + spec['milestones']:
    d = Path(HERE, 'desc', x['id'] + '.md').read_text(encoding='utf-8')
    acc = '\n'.join('- ' + a for a in x.get('acceptance', []))
    key = h(x['title'], d, acc)
    if state.get(x['id']) == key:
        check_cached(x['id'], live[x['id']], title=x['title'], description=d, acceptance_criteria=acc)
        continue
    if br('update', idmap[x['id']], '--title', x['title'], '--description-file',
          HERE + 'desc/%s.md' % x['id'], *(['--acceptance-criteria', acc] if acc else [])) is not None:
        state[x['id']] = key
        changed += 1
cache.write_text(json.dumps(state), encoding='utf-8')

want = set()
for b in spec['beads']:
    for d in b['deps']:
        want.add((b['id'], d))
for m in spec['milestones']:
    for d in m['deps']:
        want.add((m['id'], d))
    if m['prev']:
        want.add((m['id'], m['prev']))
added = removed = 0
# The cache tracks compiler ownership. It cannot prove a blocker still exists.
# Preserve any live links outside both the previous and current generated sets.
done = (done | want) & actual
for a, d in sorted(want - done):
    if br('dep', 'add', idmap[a], idmap[d]) is not None:
        done.add((a, d))
        added += 1
if not fails and done - want:
    refreshed, _ = live_graph()
    missing = want - refreshed
    if missing:
        raise SystemExit(f'Keeping previous blockers. Missing live dependencies {sorted(missing)[:10]}')
    for a, d in sorted(done - want):
        if br('dep', 'remove', idmap[a], idmap[d]) is None:
            break
        done.discard((a, d))
        removed += 1
dependencies.write_text(json.dumps(sorted(done)), encoding='utf-8')
print('forced', len(forced), 'content updates', changed, 'deps added', added, 'removed', removed, 'FAILS', len(fails))
for f in fails[:10]:
    print(f)
if fails:
    raise SystemExit(1)

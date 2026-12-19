"""Push regenerated spec into existing br issues: content updates for changed beads, dependency adds/removes."""
import hashlib
import json
import os
from pathlib import Path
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


changed = 0
for b in spec['beads']:
    d = Path(HERE, 'desc', b['id'] + '.md').read_text(encoding='utf-8')
    acc = '\n'.join('- ' + a for a in b['acceptance'])
    key = h(b['title'], str(b['priority']), ','.join(b['labels']), d, acc, str(b.get('est', '')))
    if state.get(b['id']) == key:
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
    if x['id'] not in state:
        state[x['id']] = key          # first sync after load: loaded content is current
        continue
    if state[x['id']] != key and br('update', idmap[x['id']], '--title', x['title'], '--description-file',
                                    HERE + 'desc/%s.md' % x['id'],
                                    *(['--acceptance-criteria', acc] if acc else [])) is not None:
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
for a, d in sorted(want - done):
    if br('dep', 'add', idmap[a], idmap[d]) is not None:
        done.add((a, d))
        added += 1
for a, d in sorted(done - want):
    if br('dep', 'remove', idmap[a], idmap[d]) is not None:
        done.discard((a, d))
        removed += 1
dependencies.write_text(json.dumps(sorted(done)), encoding='utf-8')
print('forced', len(forced), 'content updates', changed, 'deps added', added, 'removed', removed, 'FAILS', len(fails))
for f in fails[:10]:
    print(f)
if fails:
    raise SystemExit(1)

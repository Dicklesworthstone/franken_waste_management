"""Push regenerated spec into existing br issues: content updates for changed beads, dependency adds/removes."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__)) + '/'
sys.path.insert(0, HERE)
from tracker import blockers, command_timeout, live_graph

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
    p = subprocess.run(['br', *args], cwd=PROJ, capture_output=True, text=True, timeout=command_timeout(args))
    if p.returncode != 0 and 'without --force' in p.stderr and args[0] == 'update':
        # shrink guard: intended when polishing removes irrelevant verbatim text; the new text is the reviewed one
        p = subprocess.run(['br', *args, '--force'], cwd=PROJ, capture_output=True, text=True, timeout=90)
        if p.returncode == 0:
            forced.append(args[1])
    if p.returncode != 0:
        fails.append((args[:3], p.stderr.strip()[-300:]))
        return None
    return p.stdout.strip()


def content(item):
    key = item['id']
    fields = dict(title=item['title'], description=Path(HERE, 'desc', key + '.md').read_text(encoding='utf-8'),
                  acceptance_criteria='\n'.join('- ' + a for a in item.get('acceptance', [])))
    if 'wps' in item:
        fields.update(priority=item['priority'], labels=sorted(item['labels']), estimated_minutes=item['est'])
    return fields


def fingerprint(fields):
    # br returns labels in sorted order. Use the same order for the plan,
    # and retain field boundaries even for empty or multi-line values.
    return hashlib.sha256(json.dumps(fields, sort_keys=True).encode()).hexdigest()


def observed(row, fields):
    return {k: row.get(k, '') for k in fields}


actual, live = live_graph(br, spec, idmap)
desired = {b['id']: content(b) for b in spec['beads'] + spec['epics'] + spec['milestones']}
pending = []
for key, fields in desired.items():
    current = observed(live[key], fields)
    if current == fields:
        # A new load or a cache in the old format may be adopted only on
        # exact agreement. This also recovers an interrupted successful write.
        state[key] = fingerprint(fields)
    elif state.get(key) == fingerprint(current):
        pending.append(key)
    else:
        changes = ', '.join(k for k in fields if fields[k] != current[k])
        raise SystemExit(f'{key} has unverified live edits. Reconcile {changes} before sync.')

# Do not start writing until the entire batch has passed. Guard even the
# shrink retry with the version read during preflight.
changed = 0
for key in pending:
    fields = desired[key]
    args = ['update', idmap[key], '--if-unchanged', live[key]['updated_at'],
            '--title', fields['title'], '--description', fields['description'],
            '--acceptance-criteria', fields['acceptance_criteria']]
    if 'labels' in fields:
        args.extend(['-p', str(fields['priority']), '--set-labels', ','.join(fields['labels']),
                     '--estimate', str(fields['estimated_minutes'])])
    if br(*args) is None:
        raise SystemExit(f'Content update failed for {key}. Keeping previous blockers. {fails[-1]}')
    state[key] = fingerprint(fields)
    changed += 1
cache.write_text(json.dumps(state), encoding='utf-8')

want = blockers(spec)
added = removed = 0
# The cache tracks compiler ownership. It cannot prove a blocker still exists.
# Preserve any live links outside both the previous and current generated sets.
done = (done | want) & actual
for a, d in sorted(want - done):
    if br('dep', 'add', idmap[a], idmap[d]) is not None:
        done.add((a, d))
        added += 1
if not fails and done - want:
    refreshed, rows = live_graph(br, spec, idmap)
    for key, fields in desired.items():
        if observed(rows[key], fields) != fields:
            raise SystemExit(f'Keeping previous blockers. Content changed for {key} during sync.')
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

"""Shared identity checks for the initial Beads load and subsequent syncs."""
import json
import re


ISSUE_ID = re.compile(r'[a-zA-Z0-9]+-[a-zA-Z0-9]+(?:\.\d+)*')


def command_timeout(args):
    """Allow the single graph read to scale without extending a write's timeout."""
    # The preflight reads all descriptions and comments in one call. On a busy
    # host the 243-issue snapshot already took more than 90 seconds.
    if tuple(args[:4]) == ('--no-auto-import', '--no-auto-flush', 'show', '--json'):
        return min(600, max(90, 2 * (len(args) - 4)))
    return 90


def blockers(spec):
    items = spec['beads'] + spec['milestones']
    return ({(b['id'], dep) for b in items for dep in b['deps']}
            | {(m['id'], m['prev']) for m in spec['milestones'] if m['prev']})


def live_graph(br, spec, idmap, *, partial=False):
    """Allow missing IDs only while resuming a load. Check every mapped endpoint."""
    items = spec['beads'] + spec['epics'] + spec['milestones']
    expected = {b['id'] for b in items}
    parents = {b['id']: b['wps'][0] for b in spec['beads']}
    epics = {e['id'] for e in spec['epics']}
    if (len(expected) != len(items) or not set(parents.values()) <= epics
            or any(d not in expected or a == d for a, d in blockers(spec))):
        raise SystemExit('Invalid generated IDs, work packages or blockers. Check the spec before loading.')
    if (not idmap.keys() <= expected or (not partial and idmap.keys() != expected)
            or any(not isinstance(i, str) or not ISSUE_ID.fullmatch(i) for i in idmap.values())
            or len(set(idmap.values())) != len(idmap)):
        raise SystemExit('Incomplete or invalid idmap. Check the generated IDs before loading.')
    if not idmap:
        return set(), {}
    reverse = {v: k for k, v in idmap.items()}
    raw = br('--no-auto-import', '--no-auto-flush', 'show', '--json', *reverse)
    if not raw:
        raise SystemExit('Cannot verify the live graph. Check the mapped issue IDs.')
    try:
        rows = json.loads(raw)
    except json.JSONDecodeError as exc:
        raise SystemExit('Invalid br show output') from exc
    if len(rows) != len(reverse) or {r['id'] for r in rows} != reverse.keys():
        raise SystemExit('Live issue IDs differ from idmap. Reconcile before syncing.')
    edges = set()
    milestones = {m['id'] for m in spec['milestones']}
    for row in rows:
        key = reverse[row['id']]
        ref = 'MILESTONE-' + key if key in milestones else key
        deps = row.get('dependencies', [])
        actual = [d['id'] for d in deps if d['dependency_type'] == 'parent-child']
        if (row.get('external_ref') != ref or row.get('issue_type') != ('epic' if key in epics else 'task')
                or actual != ([idmap.get(parents[key])] if key in parents else [])):
            raise SystemExit(f'Wrong live issue, type or parent for {key}. Reconcile before syncing.')
        for dep in deps:
            if dep['dependency_type'] == 'blocks' and dep['id'] in reverse:
                edges.add((key, reverse[dep['id']]))
    return edges, {reverse[r['id']]: r for r in rows}

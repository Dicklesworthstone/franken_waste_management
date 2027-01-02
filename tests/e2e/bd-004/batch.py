"""Check how the mirror handles two pages published at the same instant."""
import argparse
from datetime import datetime
from hashlib import sha256
import json
import os
from pathlib import Path
import shlex
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import failure
from admission import canonical, prefix, require
from payload import cas_hex
from mirror_steps import check_reply, run_step
from step_log import capture_steps, distinct, parse_step, step_candidate, worker_outputs


SOURCE = "epa.ghgrp_hh_tt"
GRANT = "rights:" + SOURCE + "@ry2023"
MARKER = "BD004-OUTPUT"
START, OUTAGE, DRIFT, RECOVERY = (f"2026-12-01T10:00:0{i}Z" for i in range(4))
GOOD = b'[{"TOTALQUERYRESULTS":12}]'
DATA = {"good": GOOD, "outage": b"Bad Gateway", "drift": b'[{"RENAMED":12}]'}


def publication(rows):
    """Compute the two files from the intended source release and the six distinct puts."""
    uses = ["internal_t1_lane", "internal_t3_isolated_lane", "commercial_internal",
            "redistribute_derived_database", "redistribute_produced_work", "external_export",
            "aggregate_external_export"]
    grant = dict(source=SOURCE, release="epa-ghgrp-ry2023", theme=None, licence="public_domain_us_federal",
                 tier="T1", permitted_uses=uses, route="standard_permissive", attributions=[],
                 share_alike_odbl=False, open_geo_1_review_required=False, t3_isolated_lane=False)
    rights = canonical({GRANT: grant})
    selected = ("id", "source", "rights_ref", "parser_version", "valid_from", "known_from",
                "retrieval_time", "status")
    snapshots = [dict({k: r[k] for k in selected}, expired=False,
                      payload_sha256=r["payload_sha256"] if r["status"] == "admitted" else None)
                 for r in rows]
    catalog = dict(format="fwaste-source-v1", as_known_at=RECOVERY, snapshots=snapshots,
                   rights_digest="sha256:" + sha256(rights).hexdigest())
    return catalog, rights


def exercise(call, live):
    urls = failure.refresh.count_urls(failure.refresh.family("ghgrp"))[:2]
    rows, tasks = [], []

    def put(name, page, instant, http=200, state="admitted", explicit=None):
        url = urls[int(page == "good")]
        options = ["--status", explicit] if explicit else []
        result = call(name, "put", "--source", SOURCE, "--url", url, "--file", page,
                      "--tier", "T1", "--rights-ref", GRANT, "--valid-from", START[:10],
                      "--parser", "fixture", "--known-from", instant, "--http-status", str(http), *options)
        data = DATA[page]
        digest = sha256(data).hexdigest()
        fields = ["fwaste", "mirror_snapshot_id", "v1", SOURCE, url, digest, START[:10], instant, "fixture", state, ""]
        identity = "snap:" + sha256("\0".join(fields).encode()).hexdigest()[:24]
        key = cas_hex(data)
        row = dict(id=identity, source=SOURCE, url=url, retrieval_time=instant, http_status=http, headers={},
                   tier="T1", rights_ref=GRANT, parser_version="fixture", valid_from=START[:10], known_from=instant,
                   known_from_secs=int(datetime.fromisoformat(instant).timestamp()), byte_len=len(data),
                   payload_sha256=digest, cas_digest="sha256:" + key, status=state, provenance=None,
                   baseline_immutable=False)
        if row not in rows:
            rows.append(row)
        require(canonical(result) == canonical(dict(snapshot=row, prefix_digest=prefix(rows))),
                "different page or prefix at " + name)
        if live:
            require((Path("store/cas/objects") / key[:2] / key[2:]).read_bytes() == data,
                    "missing or changed raw response at " + name)
        return row

    def read(name, instant, target, refusal=0, *, exact=False):
        selector = ["--snapshot-id", target["id"]] if exact else []
        report = call(name, "read", "--source", SOURCE, "--as-known-at", instant,
                      *selector, "--out", name, refusal=refusal, snapshot=target["id"])
        if refusal:
            require(report is None and (not live or not os.path.lexists(name)), "wrote a refused page")
        else:
            expected = dict(snapshot=target, as_known_at=instant, written_to=name, byte_len=len(GOOD))
            require(canonical(report) == canonical(expected) and (not live or Path(name).read_bytes() == GOOD),
                    "wrong page at " + name)

    baseline = put("baseline", "good", START)
    for at, page, http, status, code in [(OUTAGE, "outage", 502, "fetch_failed", 256),
                                         (DRIFT, "drift", 200, "parser_incompatible", 254)]:
        classified, _ = failure.classify("counts", dict(url=urls[0], status=http, body=DATA[page]))
        require(classified == status, "source classifier missed " + page)
        bad = put("put-" + page, page, at, http, status, classified if http == 200 else None)
        if http == 502:
            repeat = put("relabel-outage", page, at, http, status, "admitted")
            require(repeat == bad, "a caller overrode the observed HTTP failure")
        good = put("sibling-" + page, "good", at)
        report = call("status-" + page, "status", "--source", SOURCE, "--as-known-at", at)
        require(canonical(report) == canonical(dict(source=SOURCE, as_known_at=at, latest_snapshot=bad, expired=None)),
                "wrong source or cut, or a later page masked a failed fetch")
        read("deny-" + page, at, bad, code)
        read("deny-id-" + page, at, bad, code, exact=True)
        read("usable-" + page, at, good, exact=True)
        tasks.append(dict(task_id="qtask:" + bad["id"].removeprefix("snap:"), snapshot_id=bad["id"],
                          source=SOURCE, opened_at=at, opened_at_secs=bad["known_from_secs"], status=status,
                          detail=f'snapshot {bad["id"]} for source "{SOURCE}" ended with status {status}'))
        result = call("tasks-" + page, "quarantine", "--as-known-at", at)
        require(canonical(result) == canonical(dict(as_known_at=at, count=len(tasks), tasks=tasks)),
                "wrong or repeated diagnostic task")
    last = put("recovery", "good", RECOVERY)
    read("earlier", START, baseline)
    read("again-drift", DRIFT, bad, 254)
    read("recovered", RECOVERY, last)
    result = call("publish", "export-catalog", "--as-known-at", RECOVERY, "--out", "catalog")
    catalog, rights = publication(rows)
    encoded = canonical(catalog)
    pin = "sha256:" + sha256(encoded).hexdigest()
    require(canonical(result) == canonical(dict(as_known_at=RECOVERY, format=catalog["format"],
                                                rights_digest=catalog["rights_digest"], catalog_digest=pin)),
            "wrong publication cut, rights or catalog")
    if live:
        require(Path("catalog/catalog.json").read_bytes() == encoded, "wrong published metadata or payload")
        require(Path("catalog/rights.json").read_bytes() == rights, "wrong published release or uses")
    return pin, catalog


def arguments(args):
    return ["fwaste-mirror", *args, "--store", "store"]


def verify_response(reply, verb, refusal, snapshot):
    clock = RECOVERY if verb == "export-catalog" else (
        "2026-12-01T00:00:00Z" if not refusal and verb in ("put", "status", "read") else "2026-12-02T00:00:00Z")
    require(reply["as_of"] == clock, "wrong reply clock for " + verb)
    if not refusal:
        return
    if refusal == 256:
        cause = (f'source "{SOURCE}" latest snapshot has status "fetch_failed"; '
                 'a transport or truncation failure never reads as absence or zero (INV-TWIN-8)')
        repair = "Retry the failed or incomplete fetch before treating this release as complete."
    else:
        require(refusal == 254, "unexpected failure")
        cause = f'source "{SOURCE}" latest snapshot is quarantined (parser_incompatible); inspect quarantine before reading'
        repair = "Inspect the schema and revalidate the parser before reading this release."
    action = dict(kind="human", argv=[], why="Run fwaste-mirror quarantine on the same store and cut. " + repair)
    item = dict(code=f"FWASTE-REF-{refusal}", exit=5 if refusal == 256 else 4, cause=cause, next=action,
                evidence=["snapshot=" + snapshot], retry="after_input_change")
    require(canonical(reply["refusals"]) == canonical([item]) and reply["next_actions"] == [action],
            "wrong failure, page or recovery for " + snapshot)


def verify_agent(run, agent, pin, catalog):
    # A separately installed agent sees only the newly published metadata.
    for label, at, state, code, refusal, latest in [
        ("baseline", START, "admitted", 0, None, START),
        ("outage", OUTAGE, "fetch_failed", 5, 256, START),
        ("drift", DRIFT, "parser_incompatible", 4, 254, START),
        ("recovered", RECOVERY, "admitted", 0, None, RECOVERY),
    ]:
        argv = [agent, "--world", "replay", "--as-of", at, "source", "status", SOURCE,
                "--catalog", "catalog", "--pin", pin]
        env = run_step(run, "agent-" + label, argv, bead="BD-004", expected=code, refusal=refusal,
                       mirror=False, timeout=60)
        row = env["result"]["source"]
        require(env["world"] == "replay" and env["as_of"] == at and env["result"]["catalog_digest"] == pin
                and env["result"]["rights_digest"] == catalog["rights_digest"]
                and canonical(row["latest"]) == canonical(next(s for s in catalog["snapshots"]
                                                               if s["known_from"] == at and s["status"] == state))
                and row["source"] == SOURCE and row["release"] == "epa-ghgrp-ry2023"
                and row["local_use"] == "internal_t1_lane" and row["route"] == "standard_permissive"
                and row["tier"] == "T1" and env["result"]["as_known_at"] == at
                and env["result"]["catalog_as_known_at"] == RECOVERY and env["result"]["valid_at"] == at[:10]
                and row["last_successful_known_from"] == latest
                and (row["latest"]["payload_sha256"] is None) == bool(code),
                "the operator and agent disagree at " + label)


def installed(run, binary, work, relay, agent):
    path = binary.resolve(strict=True)
    agent = agent.resolve(strict=True) if agent else None
    require(path.name == "fwaste-mirror", "select the installed fwaste-mirror")
    os.environ["PATH"] = str(path.parent) + os.pathsep + os.environ["PATH"]
    work.mkdir(mode=0o700, parents=True)
    os.chdir(work)
    for name, data in DATA.items():
        Path(name).write_bytes(data)
    originals = {}

    def invoke(name, *args, refusal=0, snapshot=None):
        report = run_step(run, name, arguments(args), bead="BD-004", expected={0: 0, 254: 4, 256: 5}[refusal],
                          refusal=refusal or None, source=SOURCE, originals=originals, timeout=60)
        verify_response(json.loads(originals[name]), args[0], refusal, snapshot)
        return report
    try:
        pin, catalog = exercise(invoke, True)
        if agent:
            verify_agent(run, agent, pin, catalog)
    except Exception:
        if originals:
            last = originals[next(reversed(originals))]
            print(last.decode(errors="replace"), file=sys.stderr)
        raise
    if relay:
        for name, raw in originals.items():
            print(MARKER, name, raw.hex())


def worker_section(stream):
    lines = list(stream)
    header = "---- cli_end_to_end_bd_004_pages_at_one_cut stdout ----\n"
    require(lines.count(header) == 1, "expected one mixed-release test transcript")
    start = lines.index(header) + 1
    end = next((i for i in range(start, len(lines))
                if lines[i].startswith("---- ") or lines[i] == "successes:\n"), len(lines))
    require(not any(MARKER in s for s in lines[:start] + lines[end:]), "unrelated batch output")
    return lines[start:end]


def check(run, stream):
    lines = list(stream)
    logs = [line.rstrip("\n") for line in lines if step_candidate(line)]
    names = [parse_step(line, "batch")["step"] for line in logs]
    _, originals = worker_outputs(lines, MARKER, set(names))
    require(run.strip() and names == list(originals), "expected ordered original page responses")
    records = iter(logs)

    def inspect(name, *args, refusal=0, snapshot=None):
        log = next(records, None)
        require(log is not None, "missing " + name)
        record = parse_step(log, name)
        raw = originals[name]
        env = json.loads(raw, object_pairs_hook=distinct)
        code = {0: 0, 254: 4, 256: 5}[refusal]
        codes = [f"FWASTE-REF-{refusal}"] if refusal else []
        argv = arguments(args)
        require(record == dict(log="ADR-VER-04", gate="GATE-DATA-02", bead="BD-004", run_id=run,
                               command=shlex.join(argv), step=name, exit_code=code, refusal_codes=codes,
                               next_actions=env["next_actions"], envelope_digest="sha256:" + sha256(raw).hexdigest())
                and [r["code"] for r in env["refusals"]] == codes, "unexpected step " + name)
        verify_response(env, args[0], refusal, snapshot)
        return check_reply(name, argv, env, raw, code, env["next_actions"], refusal, SOURCE, None)

    exercise(inspect, False)
    require(next(records, None) is None, "unregistered extra step")
    return logs, originals


def replay(run, stream):
    logs, originals = check(run, stream)
    capture_steps(logs, originals)
    print(*logs, sep="\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path)
    parser.add_argument("--agent", type=Path, help="also check the exported catalog with the installed fwaste")
    parser.add_argument("--work", type=Path)
    parser.add_argument("--check", metavar="RUN_ID")
    parser.add_argument("--relay", action="store_true", help="pass the original test responses to --check")
    parser.add_argument("--cargo", action="store_true", help="read the full cargo test --show-output transcript")
    options = parser.parse_args()
    if options.agent and (options.check or options.relay):
        parser.error("--agent requires a direct local run")
    try:
        if options.check and not options.binary and not options.work and not options.relay:
            replay(options.check, worker_section(sys.stdin) if options.cargo else sys.stdin)
        elif options.binary and options.work and not options.check and not options.cargo:
            installed(os.environ.get("FWASTE_E2E_RUN_ID", "local"), options.binary, options.work, options.relay,
                      options.agent)
        else:
            parser.error("use --binary PATH --work NEW_DIR or --check RUN_ID")
    except (OSError, ValueError, TypeError, KeyError, AttributeError, IndexError, RecursionError) as exc:
        print(f"BD-004 batch failed ({exc}). Inspect the failed cut before retrying in a new directory.", file=sys.stderr)
        sys.exit(8)

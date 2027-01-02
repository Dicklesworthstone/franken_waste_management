"""Compare the BD-200 commitments with both public archives, without using a mirror or a run log."""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import registered
from proof import BEFORE, COUNTS, CUT, PIN, SOURCE, STAGED, WORK
import admission
from admission import canonical, require
import payload
import refresh
import stage


def digest(raw):
    return hashlib.sha256(raw).hexdigest()


def stage_pin(paths):
    digest = hashlib.sha256()
    count = size = 0
    for row in stage.responses(COUNTS, paths):
        fields = [row[k] for k in ("record_id", "url", "date", "status", "headers", "bytes", "sha256")]
        fields.append(payload.cas_hex(row["body"]))
        digest.update(json.dumps(fields, sort_keys=True, separators=(",", ":")).encode())
        count += 1
        size += len(row["body"])
    return dict(warc_sha256=paths[1], inventory_sha256=digest.hexdigest(), responses=count, bytes=size)


def planted(raw, sec, status):
    identity = hashlib.sha256(b"fwaste\0mirror_snapshot_id\0v1\0")
    for field in (SOURCE, "https://example.invalid/bd-200/count", digest(raw), "2026-12-02",
                  f"2026-12-02T12:00:0{sec}Z", admission.PARSER, status):
        identity.update(field.encode() + b"\0")
    return "snapshot=snap:" + identity.hexdigest()[:24]


def releases(directory):
    series = refresh.series("counts", [(directory, PIN)])
    baseline = series[0][0][COUNTS]
    require(stage_pin(baseline) == STAGED, "wrong original staging inventory")
    rows, citations, bodies = [], [], []
    records = Counter()
    for paths, batches, _ in series:
        rows.extend(batches[COUNTS])
        for item in stage.responses(COUNTS, paths[COUNTS]):
            records[(item["url"], item["record_id"], item["date"], digest(item["body"]))] += 1
            if item["url"].endswith("/hh_landfill_info/COUNT/JSON"):
                snap, = [r for r in batches[COUNTS] if r["url"] == item["url"]]
                citations.append(snap)
                bodies.append(item["body"])
    require(len(rows) == len(records) == 42 and len(citations) == 2 and bodies[0] == bodies[1]
            and citations[0]["id"] != citations[1]["id"] and series[-1][2]["known_from"] == CUT,
            "expected two independent releases with one repeated landfill count")
    proof = dict(as_known_at=CUT, snapshots=len(rows), prefix_digest=admission.prefix(rows),
                 records_sha256=digest(canonical(sorted(records.items()))),
                 cited_snapshots=[r["id"] for r in citations], export_authorized=False,
                 original_prefix=admission.prefix(rows[:21]), observation_sha256=PIN,
                 original_warc_sha256=baseline[1], steps=93)
    return proof, rows, citations, json.loads(bodies[0])[0]["TOTALQUERYRESULTS"]


def failures(later, count):
    outage = planted(b"BD-200 planted outage", 0, "fetch_failed")
    changed = planted(canonical([{"renamed_count": count}]), 2, "parser_incompatible")
    return {
        "outage": (f'source "{SOURCE}" latest snapshot has status "fetch_failed"; a transport or '
                   'truncation failure never reads as absence or zero (INV-TWIN-8)', [outage]),
        "column": (f'source "{SOURCE}" latest snapshot is quarantined (parser_incompatible); '
                   'inspect quarantine before reading', [changed]),
        "expired": ('export lease "bd-200-local" for "drill-only" expired at 2026-12-02T12:00:02Z '
                    '(now 2026-12-02T12:00:02Z); export refused (GATE-DATA-05)', []),
        "early": (f'snapshot "{later}" unavailable for "{SOURCE}" at {BEFORE}', []),
        "no-grant": ("catalog requires matching registered release, source, tier and permitted local use",
                     [f"source={SOURCE}"]),
    }


def answer(spec, proof, rows, citations, problems):
    name, code = spec["step"], spec["exit_code"]
    if name == "drill":
        return (json.dumps(proof, sort_keys=True, allow_nan=False) + "\n").encode()
    clock = "2026-12-02T00:00:00Z"
    result, refs = None, []
    if name in problems:
        cause, evidence = problems[name]
        refs = [dict(code=spec["refusal_codes"][0], exit=code, next=spec["next_actions"][0],
                     retry="after_input_change", cause=cause, evidence=evidence)]
        if name == "no-grant":
            clock = CUT
    elif name in ("previous", "complete"):
        size, at = (21, BEFORE) if name == "previous" else (42, CUT)
        result = dict(kind="report", snapshots=rows[:size], count=size, as_known_at=at)
    else:
        snap = dict(zip(("first", "later"), citations))[name]
        clock = snap["valid_from"] + "T00:00:00Z"
        result = dict(kind="report", snapshot=snap, byte_len=snap["byte_len"],
                      written_to=str(WORK / (name + ".bin")), as_known_at=CUT)
    env = dict(fmt="FMT-ENV-1", world="sim", principal=None, mandate=None, plan_digest=None, receipts=[],
               determinism="bitwise", verb=spec["verb"], ok=code == 0, exit=code, as_of=clock, result=result,
               refusals=refs, next_actions=spec["next_actions"], no_claim=dict.fromkeys(admission.FLAGS, False))
    return canonical(env) + b"\n"


def verify(directory):
    proof, rows, citations, count = releases(directory)
    problems = failures(citations[1]["id"], count)
    lines = []
    for spec in registered.registration()["steps"]:
        payload_bytes = answer(spec, proof, rows, citations, problems)
        lines.append(f"{spec['step']} {digest(payload_bytes)}\n")
    require(len(lines) == 10 and "".join(lines).encode() == (HERE / "answers.sha256").read_bytes(),
            "the reviewed answers disagree with the retained counts or recovery contract")
    return dict(verified_responses=len(lines), snapshots=len(rows), prefix_digest=proof["prefix_digest"],
                export_authorized=False)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("observation", type=Path)
    args = parser.parse_args()
    sys.exit(payload.run(lambda: verify(args.observation)))

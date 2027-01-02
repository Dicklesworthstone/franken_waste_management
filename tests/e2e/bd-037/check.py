"""Check the installed producer before forwarding bytes. Record only a complete pair of runs."""
import calendar
import json
import os
from pathlib import Path
import re
import shlex
import sys

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent)]
from step_log import capture_steps, distinct, parse_step, step_candidate, worker_outputs
import handoff as h


def require(ok, why):
    if not ok:
        raise ValueError(why)


def checked_files(code):
    # Bound both inputs before decoding. The pin belongs to this synthetic
    # six-page example only. Never relay another store or an operator path.
    require(re.fullmatch("[0-9a-f]{4422}:[0-9a-f]{1794}", code), "expected both synthetic files")
    catalog, rights = (bytes.fromhex(part) for part in code.split(":"))
    require(h.digest(catalog) == h.PIN and h.digest(rights) == h.RIGHTS, "different exported bytes")
    return catalog, rights


def lane(transcript, specs, run):
    lines = transcript.splitlines()
    events = [line for line in lines if line.startswith("test ") or re.match(r"running \d+ tests?\b", line)]
    require(len(events) == 3 and events[:2] == ["running 1 test", "test source_catalog_handoff ... ok"]
            and re.fullmatch(r"test result: ok\. 1 passed; 0 failed; 0 ignored; 0 measured; "
                             r"\d+ filtered out; finished in [0-9]+(?:\.[0-9]+)?s", events[2]),
            "each worker must run exactly the handoff test")
    names = [s["step"] for s in specs]
    steps, outputs = worker_outputs([line for line in lines if "-OUTPUT" in line or step_candidate(line)],
                                    "BD037-OUTPUT", names)
    require(len(steps) == len(names) and list(outputs) == names, "missing, extra or reordered steps")
    for index, spec in enumerate(specs):
        raw = steps[index]
        name = spec["step"]
        fields = {k: v for k, v in spec.items() if k not in ("verb", "usage_error")}
        fields.update(log="ADR-VER-04", run_id=run, gate=h.GATE, envelope_digest=h.digest(outputs[name]))
        require(h.encode(parse_step(raw, name)) == h.encode(fields), f"changed command, result pin or remedy at {name}")
    return steps, outputs


def envelope(spec, raw, clock, result):
    """Compare all public fields. Result equality includes omitted fields and array order."""
    env = json.loads(raw, object_pairs_hook=distinct)
    name = spec["step"]
    guards = dict.fromkeys(("billing_entitlement_determination", "capacity_disclosure_claim",
                            "competition_law_clearance_claim", "emissions_report_claim", "engineering_signoff",
                            "execution_authorized", "regulatory_compliance_claim", "waste_acceptance_determination"), False)
    require(env["no_claim"] == guards, f"invalid no-claim flags at {name}")
    code, actions = spec["exit_code"], spec["next_actions"]
    refs = [dict(code=item, exit=code, cause=actions[-1]["why"], retry="after_input_change",
                 next=actions[0], evidence=[]) for item in spec["refusal_codes"]]
    expected = dict(fmt="FMT-ENV-1", world="sim" if spec["verb"].startswith("mirror.") else "replay",
                    principal=None, mandate=None, plan_digest=None, receipts=[], determinism="bitwise",
                    verb=spec["verb"], ok=code == 0, exit=code, as_of=clock, result=result,
                    refusals=refs, next_actions=actions, no_claim=guards)
    require(raw == h.encode(expected) + b"\n", f"wrong release, envelope or claim at {name}")


def check_mirror(outputs, catalog, rights):
    # Rebuild the full CAS address and prefix from the planted page bodies.
    # Only admitted pages can expose a body digest on the offline side.
    prefix = bytearray(b"fwaste\0mirror_prefix\0v1\0")
    bodies = (b"original", b"outage", b"bad schema", b"restored", b"late revision", b"isolated")
    puts = list(h.mirror())
    require(len(catalog["snapshots"]) == len(bodies), "expected all six snapshots")
    for page, body in enumerate(bodies):
        sinfo = catalog["snapshots"][page]
        spec = puts[page]
        argv = shlex.split(spec["command"])
        flags = argv[2::2]
        require(len(argv) % 2 == 0 and len(set(flags)) == len(flags), "expected distinct option pairs")
        options = dict(zip(flags, argv[3::2]))
        day = page + 2
        valid = options["--valid-from"]
        status = options["--status"]
        sha = h.digest(body)[7:]
        readable = status in ("admitted", "valid_but_contradictory")
        require(sinfo["payload_sha256"] == (sha if readable else None), "catalog disclosed the wrong page")
        snapshot = dict(sinfo, byte_len=len(body), cas_digest=h.digest(b"fwaste\0mirror_snapshot\0v1\0" + body),
                        tier=options["--tier"], known_from_secs=calendar.timegm((2026, 1, day, 12, 0, 0)),
                        provenance="private notes", url=h.URL, headers={}, http_status=200,
                        baseline_immutable=False, payload_sha256=sha)
        del snapshot["expired"]
        prefix.extend(h.encode(snapshot) + b"\n")
        receipt = dict(kind="report", snapshot=snapshot, prefix_digest=h.digest(prefix + b"--expiries--\n"))
        envelope(spec, outputs[spec["step"]], valid + "T00:00:00Z", receipt)
    require(catalog["rights_digest"] == h.digest(rights), "rights file detached from catalog")
    envelope(puts[-2], outputs["publish"], h.CUT, dict(kind="report", catalog_digest=h.PIN,
             rights_digest=h.RIGHTS, format="fwaste-source-v1", as_known_at=h.CUT))
    envelope(puts[-1], outputs["refuse-overwrite"], h.CUT,
             dict(kind="report", error="choose a new --out directory: File exists (os error 17)"))


def check_agent(outputs, catalog, rights):
    pages = catalog["snapshots"]

    def report(index, successful):
        row = pages[index]
        grant = rights[row["rights_ref"]]
        return dict(source=row["source"], latest=row, last_successful_known_from=pages[successful]["known_from"],
                    release=grant["release"], tier=grant["tier"], route=grant["route"],
                    local_use=h.T3 if grant["t3_isolated_lane"] else h.T1)

    # Explicit expected pages. In particular the fifth row was backdated
    # before the first one but cannot be read until its publication.
    selected = {"at": 0, "after": 0, "outage": 1, "quarantine": 2, "recovered": 3, "history": 4,
                "released-backdate": 4, "earlier-release": 3, "stale": 4, "at-limit": 4,
                "local": 5, "reopened": 5}
    for spec in h.agent():
        name = spec["step"]
        if spec["verb"] is None:
            continue
        argv = shlex.split(spec["command"])
        cut = argv[argv.index("--as-of") + 1]
        valid = argv[argv.index("--valid-at") + 1] if "--valid-at" in argv else cut[:10]
        result = dict(kind="report", catalog_digest=h.PIN, rights_digest=h.RIGHTS,
                      catalog_as_known_at=h.CUT, as_known_at=cut, valid_at=valid)
        if name == "sentinels":
            result["sources"] = [report(5, 5), report(4, 4)]
        elif name == "checked-preview":
            result = dict(kind="report", plan=dict(verbs=["source.rights"], effects=[], admissions=[],
                          pin=h.PIN, commit_supported=False, ready=True, expected_exit=0, expected_refusals=[]))
        elif name in selected:
            at = selected[name]
            item = report(at, 0 if name in ("outage", "quarantine") else at)
            if spec["refusal_codes"]:
                item["refusal"] = spec["refusal_codes"][0]
            if spec["verb"] == "source.snapshots":
                item["snapshots"] = [pages[4]] if name == "released-backdate" else pages[:at + 1]
            if spec["verb"] == "source.drift":
                fields = ["valid_from", "status"] if name == "quarantine" else [
                    "valid_from", "parser_version", "status", "payload_sha256"]
                item.update(changed=fields, previous=[pages[at - 1]], current=[pages[at]])
            if spec["verb"] == "source.rights":
                item.update(use=h.T3, rights=rights[pages[5]["rights_ref"]])
            result["source"] = item
        else:
            require(spec["exit_code"] != 0, f"no expected output for {name}")
            result = None
        envelope(spec, outputs[name], cut, result)
    require(outputs["local"] == outputs["reopened"], "restoring the pair changed the local response")


def verify(transfer, run, extract):
    require(run.strip(), "supply a nonempty run id")
    parts = transfer.split("\nBD037-READER\n")
    require(len(parts) == (1 if extract else 2), "expected exactly one producer and one reader")
    markers = [line for line in transfer.splitlines() if "BD037-FILES" in line]
    require(len(markers) == 1 and markers[0].startswith("BD037-FILES ") and markers[0] in parts[0].splitlines(),
            "missing, extra or misplaced file handoff")
    pair = markers[0].split(" ", 1)[1]
    a, b = checked_files(pair)
    catalog = json.loads(a, object_pairs_hook=distinct)
    steps, outputs = lane(parts[0], list(h.mirror()), run)
    check_mirror(outputs, catalog, b)
    if extract:
        return pair
    reads, replies = lane(parts[1], list(h.agent()), run)
    require(replies["received-catalog"] == a and replies["received-rights"] == b, "reader received different files")
    check_agent(replies, catalog, json.loads(b, object_pairs_hook=distinct))
    capture_steps(steps + reads, {**outputs, **replies})
    return "\n".join(steps + reads)


if __name__ == "__main__":
    try:
        if sys.argv[1:] == ["--registration"]:
            print(h.encode(h.registration()).decode())
        elif sys.argv[1:] in (["--extract"], ["--relay"]):
            print(verify(sys.stdin.read(), os.environ.get("FWASTE_E2E_RUN_ID", ""), sys.argv[1] == "--extract"))
        else:
            sys.exit("supply --registration, --extract or --relay")
    except (ValueError, KeyError, IndexError, TypeError, AttributeError, OSError) as exc:
        print(f"bd-037: {exc}. Rerun the full synthetic mirror and reader pair.", file=sys.stderr)
        sys.exit(8)

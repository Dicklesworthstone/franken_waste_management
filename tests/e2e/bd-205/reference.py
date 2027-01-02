"""Independent answers for the installed demonstration. No CLI or output files are opened here."""
from datetime import datetime, timezone
from fractions import Fraction
from hashlib import sha256
import json
from math import ceil, floor
from pathlib import Path
import sys
import tomllib

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
LEDGER = "crates/fwaste-ledger/tests/fixtures/"
sys.path[:0] = [str(ROOT / "tools/decision_checks"), str(HERE.parent / "bd-039"), str(ROOT / LEDGER)]
import e124
import golden_journal
import pilot

encode = pilot.encode
digest = pilot.digest
BEAD = "BD-205"
GATE = "GATE-VERIFY-01"
EARLY = "2026-12-20T20:36:24Z"
LATE = "2026-12-20T20:36:25Z"
LOAD_CUT = "2026-01-03T10:00:00Z"
LOAD_PREVIOUS = "2026-01-03T09:59:59Z"
BUNDLE = "sha256:0e2f7af043cf8b565c4af7d622c55803ab35f109631f1111ccea4c6a685284dd"
FILES = {
    "sites": ("bd-043/pilot-index.json", "4762a8755e3b9987eb7c712b724058ab4e7f5fb80e4ae0ddec07f79805f7293a"),
    "state_cards": ("bd-043/pilot-cards.json", "8f2db44c449df0d864b0a092f36ac8f41360a07b644ae7bb419bccd7189a96e9"),
    "network": ("bd-039/network.json", "0255fec536e70d9d3eac17ff6d13181edff958b0f3e2ec1e7eba98b26d18546b"),
    "loads": ("bd-039/loads.json", "3e16c5deaa7f5af46e837ef1adbb9e2a88b4adfb04cd784ec5bc05a9b7f2c898"),
    "e124": ("gate-decide-01-m0-arm/e124.json", "a9eb20968ee7285e2c604250bbfcf3a6071ecbdd1478104afcdda559f6443cb4"),
}
NAME = {key: Path(path).name for key, (path, _) in FILES.items()}
PIN = {key: "sha256:" + pin for key, (_, pin) in FILES.items()}
JOURNAL = "golden_journal.jsonl"
MANIFEST = "MANIFEST.sha256"
REGISTRIES = ["registries/" + key + ".toml" for key in ("gates", "verbs", "refusals", "scope")]
INVENTORY = [*REGISTRIES, "Cargo.lock", "rust-toolchain.toml", "franken-stack.lock",
             LEDGER + JOURNAL, LEDGER + "golden_journal.py", "tools/decision_checks/e124.py",
             "tools/decision_checks/measurement.py", "tests/e2e/step_log.py", "tests/e2e/harness.py",
             "tests/e2e/bd-039/answers.py", "tests/e2e/bd-039/pilot.py", "tests/e2e/bd-039/recount.py",
             *["tests/e2e/" + path for path, _ in FILES.values()],
             "tests/e2e/bd-205/reference.py", "tests/e2e/bd-205/transfer.py", "tests/e2e/bd-205/run.sh"]


def require(ok, why):
    if not ok:
        raise ValueError(why)


def same(found, expected, field):
    # False, 0 and 0.0 compare equal in Python. Here they have different wire types.
    require(encode(found) == encode(expected), field + " differs from the independent answer")


def inputs():
    data = {}
    for key, (path, _) in FILES.items():
        source = HERE.parent / path
        require(not source.is_symlink() and source.is_file(), "expected a regular input for " + key)
        data[key] = source.read_bytes()
        require(digest(data[key]) == PIN[key], "wrong admitted bytes for " + key)
    return data


def ledger():
    bodies = golden_journal.records()
    journal = (ROOT / LEDGER / JOURNAL).read_bytes()
    require(journal == golden_journal.chain(bodies), "the three custody events do not reproduce the journal")
    files = {"journal.jsonl": journal}
    receipts = []
    payloads = [{"net_ug": "12500000000", "ticket": "t-001"},
                {"net_ug": "9000000000", "ticket": "t-002"},
                {"net_ug": "-9000000000", "ticket": "t-004", "reverses": "t-002"}]
    for body, row, ticket in zip(bodies, journal.splitlines(), payloads, strict=True):
        payload = encode(ticket)
        address = golden_journal.digest("effect-payload", payload)
        require(body["payload"]["digest"] == address, "ticket and journal disagree")
        h = address[7:]
        files["cas/objects/" + h[:2] + "/" + h[2:]] = payload
        receipts.append(dict(key=body["occurrence"] + ":" + address, seq=body["seq"], root=json.loads(row)["root"]))
    bundle = {**files, "receipts.jsonl": b"".join(encode(row) + b"\n" for row in receipts)}
    bundle[MANIFEST] = b"".join(sha256(raw).hexdigest().encode() + b"  " + name.encode() + b"\n"
                                 for name, raw in sorted(bundle.items()))
    report = dict(kind="report", files=len(bundle) - 1, folds_complete=0, head=receipts[-1]["root"],
                  journal_entries=len(bodies), payloads_expired=0, payloads_verified=len(payloads),
                  proofs_verified=0, receipts=len(receipts), unattested=[])
    return files, bundle, report


def correction(bundle):
    """Derive the earlier two-row ledger and the exact missing reversal from custody bytes."""
    bodies = golden_journal.records()
    require(bundle["journal.jsonl"] == golden_journal.chain(bodies), "unexpected custody events or roots")
    rows = [json.loads(line) for line in bundle["journal.jsonl"].splitlines()]
    previous = {"journal.jsonl": golden_journal.chain(bodies[:-1])}
    for body in bodies[:-1]:
        address = body["payload"]["digest"]
        name = "cas/objects/" + address[7:9] + "/" + address[9:]
        same(golden_journal.digest("effect-payload", bundle[name]), address, "earlier payload")
        previous[name] = bundle[name]
    old, new = rows[-2], rows[-1]
    first = new["body"]
    same(first["prior"], old["root"], "root before reversal")
    known = [datetime.fromtimestamp(row["body"]["tx_time"], timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
             for row in (old, new)]
    same(first["tx_time"] - old["body"]["tx_time"], 1, "reversal clock")
    agreement = dict(a="earlier", b="receipts", a_bundle_verified=False, b_bundle_verified=True,
                     as_known_at=known[0], determinism="bitwise", entries=2, head=old["root"],
                     kind="report", match=True)
    key = first["occurrence"] + ":" + first["payload"]["digest"]
    next_row = dict(seq=2, prior=old["root"], root=new["root"], key=key, tx_time=first["tx_time"])
    boundary = dict(kind="report", report="common_prefix", match=False, as_known_at=known[1],
                    common=dict(entries=2, head=old["root"]),
                    a=dict(run="earlier", bundle_verified=False, entries=2, head=old["root"],
                           unmatched_entries=0, first_unmatched=None),
                    b=dict(run="receipts", bundle_verified=True, entries=3, head=new["root"],
                           unmatched_entries=1, first_unmatched=next_row),
                    first_difference=dict(seq=2, kind="only_b"))
    flags = {"--a": "earlier", "--b": "receipts", "--as-known-at": known[1], "--common-prefix": None}
    reviewed = dict(verb="replay.diff", args=[], flags=flags, world="sim", principal=None, mandate=None,
                    as_of=None, result=boundary, receipts=[])
    pin = digest(b"fwaste\0read_result\0v1\0" + encode(reviewed))
    return previous, agreement, boundary, pin


def site_result(data, cut):
    index = json.loads(data["sites"])
    cards = json.loads(data["state_cards"])
    facility = index["lmop"]["24"]["ghgrp_id"]
    row = index["hh"][facility]
    card = max((c for c in cards["sites"][facility] if c["known_from"] <= cut), key=lambda c: c["known_from"])
    records = [r for r in card["records"] if r["excluded_for"] is None]
    require(all(r["unit"] == "cy" for r in records), "expected California volume filings")
    volume = sum(Fraction(r["amount"]) for r in records)
    states = [volume * Fraction(d) for d in cards["auf_st_per_cy"]]
    state = [floor(states[0]), ceil(states[1])]
    basis = card["disposed"]
    capacity = int(row["capacity_t"])
    # Compare at the filing's own observation date, not the final cumulative total.
    conversion = Fraction(100_000_000, 90_718_474)
    filed = [(capacity - Fraction(basis[side])) * conversion for side in ("hi_t", "lo_t")]
    federal = [floor(filed[0]), ceil(filed[1])]
    gap = max(0, federal[0] - state[1], state[0] - federal[1])
    # Displayed intervals round outwards. The design adjustment must
    # reconcile the original measurements before that display rounding.
    difference = max(0, filed[0] - states[1], states[0] - filed[1])
    error = ceil(difference * 10000 / (capacity * conversion))
    comparison = dict(federal_st=list(map(str, federal)), state_st=list(map(str, state)), gap_st=str(gap),
                      measured_on=basis["on"], design_error_to_reconcile_bps=str(error),
                      contradiction="empty_intersection" if gap else None,
                      higher=("federal" if federal[0] > state[1] else "state") if gap else None)
    return facility, card["known_from"], row, comparison


def check_site(data, cut, answer):
    facility, known, row, compared = site_result(data, cut)
    site = answer["site"]
    require(answer["scope"] == "synthetic" and answer["index_digest"] == PIN["sites"]
            and answer["state_file"]["digest"] == PIN["state_cards"]
            and site["id"] == "lmop:24" and site["reporter"]["id"] == "hh:" + facility, "wrong pilot release")
    for field in ("decision_grade", "export_authorized", "current_control_claim", "capacity_disclosure_claim"):
        same(answer[field], False, field)
    remaining = site["remaining"]
    same(remaining["physical_capacity"], None, "physical capacity")
    same(remaining["independent_validation"], False, "validation")
    member, = remaining["members"]
    for key, source in (("design_capacity", "capacity_t"), ("cumulative", "cumulative_t"), ("annual_2023", "annual_t")):
        same(member[key], dict(amount=row[source], basis="as_disposed", quantum="1", unit="t"), key)
    state = remaining["state_evidence"]
    same(state["comparison"], compared, "filing comparison")
    require(state["known_from"] == known and state["set_id"] == "remaining:hh:" + facility,
            "wrong filing date or evidence set")
    conflict = bool(compared["contradiction"])
    same(state["status"], "conflict" if conflict else "overlap", "classification")
    same(state["combined"]["result"], "empty" if conflict else "interval", "intersection")
    for method, field in (("federal-design-minus-disposed", "federal_st"), ("state-volume-times-density", "state_st")):
        item, = [m for m in state["set"]["members"] if m["method"] == method]
        for side, amount in zip(("lo", "hi"), compared[field], strict=True):
            same(item[side], dict(amount=amount, basis="as_received", quantum="1", unit="st"), method)
    if not conflict:
        for side, n, bound in (("lo", 0, max), ("hi", 1, min)):
            value = bound(int(compared[field][n]) for field in ("federal_st", "state_st"))
            same(state["combined"][side]["amount"], str(value), "common interval")


def check_gates(result):
    rows, extras = [], []
    for row in tomllib.loads((ROOT / REGISTRIES[0]).read_text(encoding="utf-8"))["gate"]:
        row.pop("group")
        row.setdefault("arm", None)
        point, task = row.pop("also_due", None), row.pop("early_task", None)
        row["gate"] = row.pop("id")
        row["records"] = []
        rows.append(row)
        if point or task:
            require(point and task and row["class"] == "exit", "incomplete early exit")
            extras.append(dict(row, task=task, scheduled_rerun=row["milestone"], milestone=point,
                               fail="Blocks " + point + " under §55.3"))
    same(result["gates"], rows, "all registered gates and cap triggers")
    same(result["early_exits"], extras, "earlier obligations")
    exits = sum(row["class"] == "exit" for row in rows)
    for key, value in dict(rows=len(rows), exit_rows=exits, due_exit_rows=exits + len(extras),
                           exit_rows_with_record=0, due_exit_rows_with_record=0, closable=False,
                           records_checked=False, exit_assessment="inventory", milestone=None,
                           candidates=[], rejected=[]).items():
        same(result[key], value, key)
    scope = tomllib.loads((ROOT / "registries/scope.toml").read_text(encoding="utf-8"))
    mcp, = [r for r in scope["crate"] if r["name"] == "fwaste-mcp"]
    cap, = [row for row in rows if row["gate"] == "GATE-MCP-01"]
    require(cap["class"] == "cap" and cap["milestone"] == mcp["from"] == "M2" and cap["records"] == [],
            "recheck the outstanding BD-036 MCP scope conflict")
    return dict(rows=len(rows), due=exits + len(extras), satisfied=0, mcp=cap, closable=False)


def check_conflict(data, result):
    facility, _, row, compared = site_result(data, EARLY)
    state = result["state_evidence"]
    same(state["comparison"], compared, "conflicting evidence")
    first, _ = json.loads(data["state_cards"])["sites"][facility]
    live, closed = first["records"]
    same(state["excluded_records"], [closed], "excluded closed cell")
    design, disposed, remaining = state["inputs"]
    same(design["value"]["amount"], row["capacity_t"], "original design")
    same(design["source"]["citation"], row["capacity_source"], "original design citation")
    same(disposed["hi"]["amount"], first["disposed"]["hi_t"], "disposal to date")
    same(remaining["value"]["amount"], live["amount"], "reported cell volume")


def check_loads(data, cut, answer):
    source = json.loads(data["loads"])
    inputs = source["mass"]["cell_entries"]
    tickets = {r["id"]: r for r in inputs["tickets"]}
    moves = {r["parcel_id"]: r for r in inputs["movements"]}
    parcels = inputs["parcels"]
    custody = answer["custody"]
    rec = custody["reconciliation"]
    same(answer["decision_grade"], False, "load qualification")
    same(rec["known_at"], cut, "load cut")
    same(rec["valid_on"], max(p["cohort"]["placed_on"] for p in parcels), "last placement")
    same(rec["site"], source["site"], "placed site")
    same(custody["evidence"]["file"], PIN["loads"], "load source")
    same(len(rec["entries"]), inputs["expected_loads"], "visible parcels")
    same(len(parcels), len(rec["entries"]), "parcel count")
    totals = dict(waste=0, adc=0, daily_cover=0)
    by_day = {}
    for p in parcels:
        movement = moves[p["id"]]
        ticket = tickets[movement["basis"]["ticket_id"]]
        mass = int(ticket["gross"]) - int(ticket["tare"])
        require(ticket["net"] == p["measurement"]["amount"] == movement["exact"] == str(mass),
                "ticket, parcel or movement mismatch")
        role = p["cohort"]["role"]
        for change in p.get("role_events", []):
            if change["known_from"] <= cut and change["effective_on"] <= rec["valid_on"]:
                same(change["from_role"], role, "earlier role")
                role = change["to_role"]
        totals[role] += mass
        day = p["cohort"]["placed_on"]
        by_day[day] = by_day.get(day, 0) + mass
        entry, = [r for r in rec["entries"] if r["parcel_id"] == p["id"]]
        for field, value in dict(amount=str(mass), ticket_id=ticket["id"], effective_role=role,
                                 placement=p["cohort"], movement_id=movement["id"]).items():
            same(entry[field], value, "custody " + field)
    same(rec["placed"]["lift_days"], [dict(support=d, mass_ug=str(t)) for d, t in sorted(by_day.items())], "days")
    for key in ("load_total_ug", "lift_day_total_ug", "cohort_year_total_ug"):
        same(rec["placed"][key], str(sum(totals.values())), key)
    same(rec["waste_only"], str(totals["waste"]), "waste")
    same(custody["alternative_cover_ug"], str(totals["adc"]), "alternative cover")
    same(custody["daily_cover_ug"], str(totals["daily_cover"]), "daily cover")
    same(answer["residual_yd3"], dict(lo="0.000000", hi="0.000000"), "survey residual")


def paths(data, case):
    # The earlier pilot derives ordered routes, eligibility and cost bounds
    # from exact fractions. Keep its original answers independent of the CLI.
    cut = pilot.ROADS if case == "before-pricing" else pilot.CUT
    _, _, raw = pilot.step(case, data["network"], "paths", NAME["network"], cut=cut,
                           preview=case == "pricing-preview")
    return json.loads(raw)

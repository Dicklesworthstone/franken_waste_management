"""Inputs and independent expectations for the installed synthetic TX/CA investigation."""
from hashlib import sha256
import json
from pathlib import Path
import shlex

EARLY = "2026-12-01T05:46:55Z"
LATE = "2026-12-20T20:36:25Z"
SITE = "hh:2000004"
SET = "remaining:" + SITE
EDGE = "lmop:24/" + SITE
PEER = "lmop:25/" + SITE
OCC = "38000000000000000000000000000001"
SUBJECT = ["--principal", "reviewer", "--mandate", "grant.json"]
GRANT = dict(id="sim.twin", desk="disposal", world="sim", principal="reviewer",
             allowed_verbs=["twin.link.review", "twin.link.stats", "twin.forecast.register",
                            "forecast.show", "effect.status"], exposure_limits=[],
             expires_at_secs=4102444800, granted_by="charter", policy_id="local",
             policy_quarantined=False)


def encode(obj):
    return json.dumps(obj, sort_keys=True, separators=(",", ":"), ensure_ascii=False, allow_nan=False).encode()


def digest(data):
    return "sha256:" + sha256(data).hexdigest()


def prepare(base):
    index = json.loads((base / "pilot-index.json").read_bytes())
    if index["scope"] != "synthetic" or "25" in index["lmop"]:
        raise ValueError("expected the synthetic pilot with a free second listing")
    index["lmop"]["25"] = dict(index["lmop"]["24"], workbook_row=5)
    index_bytes = encode(index)
    record = dict(estimand="annual_disposal_t", subject=SITE, horizon_start="2099-01-01",
                  horizon_end="2100-01-01", cut=digest(index_bytes), dist=dict(kind="quantiles",
                  points=[dict(level=p, value=v) for p, v in [("0.1", "90"), ("0.5", "120"), ("0.9", "150")]]),
                  rule=dict(kind="crps"), resolution_source="ca.swis", publication_by="2100-07-01",
                  target_vintage=dict(kind="first_release"), model="twin.intake.v1", baseline="last_year",
                  purpose="prospective")
    return {"index.json": index_bytes, "cards.json": (base / "pilot-cards.json").read_bytes(),
            "forecast.json": encode(record), "grant.json": encode(GRANT)}

FILES = prepare(Path(__file__).resolve().parents[1] / "bd-043")
INDEX = json.loads(FILES["index.json"])
CARDS = json.loads(FILES["cards.json"])
PIN = digest(FILES["index.json"])
STATE_PIN = digest(FILES["cards.json"])
RECORD = json.loads(FILES["forecast.json"])
BASE = ["--index", "index.json", "--pin", PIN]
LOCAL = ["--cards", "cards.json", "--cards-pin", STATE_PIN]
PROPOSAL = digest(encode(dict(verb="twin.forecast.register", run="ledger", world="sim", occurrence=OCC, record=RECORD)))
PLAN = digest(encode(dict(proposal=PROPOSAL, principal="reviewer", mandate=GRANT)))
GATE = "GATE-SURF-01"
SOURCES = ["tests/e2e/bd-043/pilot-index.json", "tests/e2e/bd-043/pilot-cards.json",
           "tests/e2e/bd-038/pilot.py", "tests/e2e/bd-038/twin.py", "tests/e2e/bd-038/links.py",
           "tests/e2e/step_log.py", "tests/e2e/harness.py", "tests/e2e/bd-027/cargo_wait.sh",
           "registries/verbs.toml", "registries/refusals.toml"]
OBSERVER = ["cargo", "test", "-j", "1", "--locked", "-p", "fwaste-cli", "--test", "installed_twin",
            "--", "--exact", "investigate_and_reopen", "--nocapture", "--test-threads", "1"]
GUARDS = dict(decision_grade=False, export_authorized=False, current_control_claim=False,
              capacity_disclosure_claim=False)


def tagged(kind, data):
    return digest(b"fwaste\0" + kind.encode() + b"\0v1\0" + data)


KEY = OCC + ":" + tagged("effect-payload", FILES["forecast.json"])


def choice(edge, decision):
    return dict(format="fwaste-link-review-v1", world="sim", scope=INDEX["scope"],
                index_digest=PIN, source_cut=EARLY, mandate_digest=digest(FILES["grant.json"]),
                edge=edge, alternatives=[PEER if edge == EDGE else EDGE], reporter="2000004",
                disposition=decision)


# Withhold the disputed filing or place all 120 t on either of the two listings.
# The one unambiguous link always contributes a separate 120 t.
CASES = {"assign": (EDGE, "assign", 240), "peer": (PEER, "assign", 240), "hold": (EDGE, "withhold", 120)}


def descriptor(name):
    record = choice(*CASES[name][:2])
    return dict(file=name + ".json", digest=digest(encode(record)), scenario=record,
                certified=False, source_records_changed=False)


def tons(n):
    return dict(amount=str(n), quantum="1", unit="t", basis="as_disposed")


def card(cut):
    """Construct the only releasable internal card from the two pinned sources, before running fwaste."""
    filing = INDEX["hh"]["2000004"]
    releases = {name: value for name, value in CARDS["sources"].items()
                if name.startswith("ca.swis.") and name.endswith("@" + cut[:10])}
    fields = ["remaining_capacity", "measured_on", "permit_records", "owner_and_operator_names",
              "comparison_with_federal_filing"]
    state = dict(covered=True, permitted_use=CARDS["use"], visibility="redacted",
                 withheld=[dict(fields=fields, id=key, release=releases[key]) for key in sorted(releases)])
    listings = dict(records=[dict(id="lmop:" + k, record=row) for k, row in sorted(INDEX["lmop"].items())
                             if row["ghgrp_id"] == "2000004"],
                    release=dict(captured_at=INDEX["lmop_at"], source="epa.lmop", vintage="2024-09",
                                 warc_sha256=INDEX["lmop_sha256"], workbook_sha256=INDEX["workbook_sha256"]))
    federal = {k: filing[k] for k in ("balance", "capacity_source", "dimension", "frs_id", "missing_years",
                                     "open_2023", "repeated_rows", "reported_parent")}
    federal.update(annual_2023=tons(filing["annual_t"]), cumulative=tons(filing["cumulative_t"]),
                   design_capacity=tons(filing["capacity_t"]), basis=dict(mass="as_disposed", year="RY2023"),
                   evidence={"class": "derived", "release": INDEX["hh_sha256"], "reporter": SITE},
                   knowledge=dict(availability="reported_inputs", consistency=filing["balance"],
                                  estimation="conditional", freshness="historical", visibility=INDEX["use"]),
                   release=dict(last_page_at=INDEX["hh_at"], source="epa.ghgrp_hh_tt", vintage="RY2023",
                                warc_sha256=INDEX["hh_sha256"]))
    return dict(format="fwaste-card-export-v1", known_at=cut, scope=INDEX["scope"], permitted_use=INDEX["use"],
                site=dict(id=SITE, place=filing["place"]), federal=federal, listings=listings, state=state, **GUARDS)


def export(cut):
    expected = card(cut)
    payload = encode(expected)
    return dict(file="card.json", format=expected["format"], site=SITE, digest=digest(payload),
                bytes=len(payload), replaced=None if cut == EARLY else digest(encode(card(EARLY))),
                withheld=expected["state"]["withheld"])


def action(args, why):
    return dict(kind="cmd", argv=["fwaste", *args], why=why)


def inventory():
    """Describe every argv before any executable or writable data root is needed."""
    rows = []

    def step(name, verb, args, next_action=None, denied=False):
        argv = ["fwaste", *args] if verb else OBSERVER
        rows.append(dict(bead="BD-038", step=name, verb=verb, command=shlex.join(argv),
                         exit_code=7 if denied else 0, refusal_codes=["FWASTE-REF-301"] if denied else [],
                         next_actions=[next_action] if next_action else []))

    def read(name, verb, cut, *args):
        step(name, verb, [*verb.split("."), *args, *BASE, *LOCAL, "--as-of", cut])

    deny = action(["mandate", "show"], "`fwaste mandate show`")
    read("cohort", "twin.bench.plan", EARLY)
    read("observed", "twin.bench", EARLY)
    read("contradictions", "twin.contradictions", EARLY)
    read("queue", "twin.tasks", EARLY)
    read("inspect", "twin.conflict.show", EARLY, SET)
    stats = ["twin", "link", "stats", *BASE]
    step("links", "twin.link.stats", [*stats, "--as-of", EARLY])
    step("empty", "twin.link.stats", [*stats, "--state", "TX", "--as-of", EARLY])
    step("tie", "twin.link.review", ["twin", "link", "review", EDGE, "--relation", *BASE, "--as-of", EARLY])
    for name, (edge, decision, _) in CASES.items():
        item = descriptor(name)
        file, pin = item["file"], item["digest"]
        args = ["twin", "link", "review", edge, "--disposition", decision, "--index", "index.json",
                "--out", file, "--pin", PIN, "--relation"]
        save = [*SUBJECT, *args, "--review-pin", pin, "--as-of", EARLY]
        view = [*stats, "--review", file, "--review-pin", pin, "--as-of", EARLY]
        after = action([*SUBJECT, *view],
                       "Compare the submitted Sim choice with the original review queue and reported mass.")
        step(name + "-plan", "twin.link.review", [*SUBJECT, *args, "--as-of", EARLY, "--plan"],
             action(save, "Save this local Sim choice at a new path or reopen its exact copy. No source records change."))
        if name == "assign":
            step("unapproved", "twin.link.review", save[len(SUBJECT):], deny, denied=True)
        step(name, "twin.link.review", save, after)
        if name == "assign":
            step("repeat", "twin.link.review", save, after)
        step(name + "-stats", "twin.link.stats", [*SUBJECT, *view])
        if name == "assign":
            step("other-reader", "twin.link.stats", ["--world", "replay", *view])

    def publish(name, cut):
        old = export(cut)["replaced"] or "absent"
        args = ["twin", "card", "export", SITE, *LOCAL, "--index", "index.json", "--out", "card.json"]
        write = [*args, "--out-pin", old, "--pin", PIN, "--as-of", cut]
        step(name + "-plan", "twin.card.export", [*args, "--pin", PIN, "--as-of", cut, "--plan"],
             action(write, "Write this redacted card if the inputs and destination still match the preview. "
                           "Compare the digest before sharing."))
        if cut == LATE:
            step("interrupt", None, [])
            read("after-queue", "twin.tasks", LATE)
            read("after-contradictions", "twin.contradictions", LATE)
            step("reopen", "twin.link.stats", ["--world", "replay", *stats, "--review", "assign.json",
                                              "--review-pin", descriptor("assign")["digest"], "--as-of", LATE])
        step(name, "twin.card.export", write,
             action(["twin", "conflict", "show", SET, *BASE, *LOCAL, "--as-of", cut],
                    "read the state evidence that the file leaves out"))

    publish("initial", EARLY)
    read("initial-read", "twin.conflict.show", EARLY, SET)
    read("revised", "twin.bench", LATE)
    read("new-queue", "twin.tasks", LATE)
    read("new-contradictions", "twin.contradictions", LATE)
    publish("replace", LATE)
    read("settled", "twin.conflict.show", LATE, SET)
    read("historical", "twin.tasks", EARLY)
    step("original-links", "twin.link.stats", [*stats, "--as-of", EARLY])
    step("files", None, [])
    args = ["twin", "forecast", "register", *BASE, "--run", "ledger", "--record", "forecast.json",
            "--occurrence", OCC]
    commit = [*SUBJECT, "--commit", PLAN, *args]
    one = [*SUBJECT, "forecast", "show", "ledger", "--forecast", KEY]
    step("no-authority", "twin.forecast.register", ["--plan", *args], deny, denied=True)
    step("offer", "twin.forecast.register", [*SUBJECT, "--plan", *args],
         action(commit, "Commit the reviewed forecast plan after checking the authority and inputs."))
    step("disconnect", None, [])
    step("retry", "twin.forecast.register", commit, action(one, "Inspect the committed forecast registration and its witness."))
    step("witness", "forecast.show", one)
    step("ledger", "forecast.show", [*SUBJECT, "forecast", "show", "ledger"])
    step("status", "effect.status", [*SUBJECT, "effect", "status", KEY, "--run", "ledger"])
    return rows


def registration():
    return dict(id="e2e:bd-038", gate=GATE, milestone="M0", rung="SC", **{"class": "exit"},
                argv=["bash", "tests/e2e/bd-038/run.sh"], timeout_secs=2400, inputs=SOURCES, steps=inventory())

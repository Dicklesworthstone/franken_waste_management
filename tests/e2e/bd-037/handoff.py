"""Independent expected inputs, cuts and actions for the synthetic source handoff."""
from hashlib import sha256
import json
import shlex


GATE = "GATE-SURF-01"
PIN = "sha256:953da497efd5526f3934859d6bfd6648c77ff68d5af36e1969bcee30eb040ca9"
RIGHTS = "sha256:6c161ed22d231cdfd53c62c0e06bf060f1a2e28bf61f3487f518b1f761a08ba9"
PUBLIC = "epa.ghgrp_hh_tt"
ISOLATED = "eip.ghgrp_ry2024"
T1 = "internal_t1_lane"
T3 = "internal_t3_isolated_lane"
URL = "https://example.invalid/private-query?secret=withheld"
CUT = "2026-01-08T12:00:00Z"
FLAGS = ["--catalog", "catalog", "--pin", PIN]
SOURCES = ["tests/e2e/bd-037/check.py", "tests/e2e/bd-037/handoff.py", "tests/e2e/bd-037/fixture.rs",
           "tests/e2e/step_log.py", "tests/e2e/bd-027/cargo_wait.sh",
           "ingest/crates/fwaste-mirror/tests/mirror_cli.rs", "ingest/crates/fwaste-mirror/src/catalog.rs",
           "ingest/crates/fwaste-ingest/src/licence.rs", "crates/fwaste-core/src/rights.rs",
           "crates/fwaste-wire/src/source.rs", "crates/fwaste-cli/src/source_cmd.rs",
           "crates/fwaste-cli/tests/source.rs", "crates/fwaste-cli/tests/support/cli_step.rs",
           "registries/verbs.toml", "registries/refusals.toml"]


def digest(data):
    return "sha256:" + sha256(data).hexdigest()


def encode(obj):
    return json.dumps(obj, ensure_ascii=False, allow_nan=False, sort_keys=True, separators=(",", ":")).encode()


def instant(day):
    return f"2026-01-{day:02}T12:00:00Z"


def step(name, verb, argv, status=0, refusal=None, actions=()):
    spec = dict(bead="BD-037", step=name, verb=verb, command=shlex.join(argv), exit_code=status,
                refusal_codes=[f"FWASTE-REF-{refusal}"] if refusal else [], next_actions=list(actions))
    if status == 2:
        spec["usage_error"] = True
    return spec


def human(why):
    return dict(kind="human", argv=[], why=why)


def mirror():
    for day, (status, parser, valid) in enumerate([
            ("admitted", "v1", 2), ("fetch_failed", "v1", 3), ("parser_incompatible", "v1", 4),
            ("admitted", "v2", 5), ("valid_but_contradictory", "v2", 1), ("admitted", "v1", 7)], 2):
        source, tier, release = ((ISOLATED, "T3", "foia-2026") if day == 7 else (PUBLIC, "T1", "ry2023"))
        yield step(f"put-{day}", "mirror.put",
                   ["fwaste-mirror", "put", "--store", "store", "--source", source, "--url", URL,
                    "--file", "input", "--tier", tier, "--rights-ref", f"rights:{source}@{release}",
                    "--parser", parser, "--status", status, "--valid-from", instant(valid)[:10],
                    "--known-from", instant(day), "--provenance", "private notes"])
    argv = ["fwaste-mirror", "export-catalog", "--store", "store", "--as-known-at", CUT, "--out", "catalog"]
    yield step("publish", "mirror.export-catalog", argv)
    why = "Check the mirror, UTC cut, source and new output directory with fwaste-mirror help."
    yield step("refuse-overwrite", "mirror.export-catalog", argv, 2, actions=[human(why)])


def agent():
    for name in ("catalog", "rights"):
        yield step("received-" + name, None, ["cat", f"catalog/{name}.json"])
    absent = "No snapshot at both cuts. Check the source and obtain a dated mirror catalog."
    broken = "Re-export the catalog and rights together and verify the operator pin."
    remedy = "Use source rights without --use to see the permitted local route."
    local = ["fwaste", "--world", "replay", "source", "rights", ISOLATED, *FLAGS, "--as-of", CUT]
    inspect = dict(kind="cmd", argv=local,
                   why="Inspect the permitted local use and its obligations. The requested use remains denied.")
    preview = dict(kind="cmd", argv=local, why="Recheck the pins and read the same evidence at this cut.")

    def read(name, cut, operation, rc=0, code=None, why=None, command=None):
        words = operation.split()
        actions = [command] if command else []
        if why:
            actions.append(human(why))
        return step(name, "source." + words[0],
                    ["fwaste", "--world", "replay", "--as-of", cut, "source", *words, *FLAGS], rc, code, actions)

    status = "status " + PUBLIC
    history = "snapshots " + PUBLIC
    rights = "rights " + ISOLATED
    yield read("before", "2026-01-02T11:59:59Z", status, 5, 253, absent)
    yield read("at", instant(2), status)
    yield read("after", "2026-01-02T12:00:01Z", status)
    yield read("outage", instant(3), status, 5, 256,
               "Retry the fetch and publish a complete response. Do not infer absence.")
    yield read("quarantine", instant(4), "drift " + PUBLIC, 4, 254,
               "Inspect the quarantined schema and revalidate the parser.")
    yield read("recovered", instant(5), "drift " + PUBLIC)
    yield read("history", CUT, history)
    yield read("sentinels", CUT, "sentinel")
    yield read("valid-only", instant(5), history + " --valid-at 2026-01-01", 5, 253, absent)
    yield read("released-backdate", instant(6), history + " --valid-at 2026-01-01")
    yield read("earlier-release", instant(5), history + " --valid-at 2026-01-05")
    yield read("stale", CUT, status + " --max-age-days 6", 4, 231,
               "Request a more recent release within the freshness limit.")
    yield read("at-limit", CUT, status + " --max-age-days 7")
    yield read("isolated", CUT, rights + " --use " + T1, 7, 252, remedy, inspect)
    yield read("redistribution", CUT, rights + " --use redistribute_derived_database", 7, 250, remedy, inspect)
    yield read("local", CUT, rights)
    yield read("checked-preview", CUT, rights + " --plan", command=preview)
    yield read("replaced", CUT, status, 7, 250, broken)
    yield read("changed-preview", CUT, rights + " --plan", 7, 250, broken)
    yield read("reopened", CUT, rights)


def registration():
    return dict(id="e2e:bd-037", gate=GATE, milestone="M0", rung="SC", **{"class": "exit"},
                argv=["bash", "tests/e2e/bd-037/run.sh"], timeout_secs=4000, inputs=SOURCES,
                steps=[*mirror(), *agent()])

"""Rebuild both original captures. Keep the inner transport log and all HTTP details private."""
import json
import os
from pathlib import Path
import re
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path[:0] = [str(ROOT / "tools/week1_capture"), str(HERE.parent)]
import admission
from admission import COUNTS, require
import harness
import payload
from step_log import distinct, parse_step

WORK = Path("data/retained-outage")
TRIAL = WORK / "trial"
LATER = Path("data/refresh/counts-20261220")
PIN = "76e5213d00bdcecd7aac3e21c9b7f81a6428768119d2c83c6c8b423a132afe1e"
SOURCE = "epa.ghgrp_hh_tt"
CUT = "2026-12-20T20:26:57Z"
BEFORE = "2026-12-20T20:26:56Z"
FIRST = "snap:22932dca1c3775dfa4b87c30"
SECOND = "snap:d456b34b7c26c3141e224fdc"
PREFIX = "sha256:da293a0ad34300b183cdc405a961de67707cf1e6a3f5b96aebeb72bccad10b56"
RECORDS = "f5dff83ee3b18528ff7e0317a008b41099597f72c9a9703d9e5a7bc3c89b740f"
STAGED = dict(warc_sha256="6465d3950dafe93c3b7d93a235ca081bc4c6e08cda987987ef7278eada64d7d6",
              inventory_sha256="8b7f45ce4a35197bedaa47b859fd5a6aee211fbe86e374edffb56fbcb0bdbb38",
              responses=21, bytes=748)


def inventory():
    pre = """stage truncated empty-truncated missing-response empty-missing-response changed-pin nothing-published
        import-@ repeat-@ early-@ reopen-@ original-page backup wrong-manifest restore restored-rows restored-page
        all-records no-release-grant original-after-replay original-count outage reject-outage column reject-column
        no-backdating explain earlier-release outage-at-cut during-outage lease lease-valid lease-expired
        series-original series-interrupted series-withheld series-missing recover-baseline recovered-rows
        recovered-count series-retry series-before series-both series-backup series-restore restored-before
        restored-both series-no-grant""".replace("@", COUNTS).split()
    return [*pre, *(f"series-{i}-read-{j}" for i in (1, 2) for j in range(1, 22)),
            "first-citation", "swapped-citation", "later-citation"]


def check_log(lines, run):
    names = inventory()
    require(isinstance(run, str) and run.strip(), "missing recovery run ID")
    require(len(lines) == len(names), "incomplete two-release drill")
    defects = {"truncated": (8, 531), "missing-response": (8, 531), "changed-pin": (8, 530),
               "early-" + COUNTS: (5, 253), "wrong-manifest": (8, 530), "no-release-grant": (7, 250),
               "reject-outage": (5, 256), "reject-column": (4, 254), "no-backdating": (3, 208),
               "lease-expired": (5, 511), "series-interrupted": (8, 531), "series-missing": (5, 253),
               "series-no-grant": (7, 250), "swapped-citation": (8, 531)}
    for name, line in zip(names, lines):
        code, refusal = defects.get(name, (0, None))
        row = parse_step(line, name)
        if name in ("import-" + COUNTS, "repeat-" + COUNTS):
            require(admission.canonical(row.pop("staged", None)) == admission.canonical(STAGED),
                    f"wrong staged inventory at {name}")
        require(row.keys() == harness.STEP_FIELDS - {"duration_ms"}
                and isinstance(row["command"], str) and row["command"].strip()
                and isinstance(row["envelope_digest"], str)
                and re.fullmatch(r"sha256:[0-9a-f]{64}", row["envelope_digest"]),
                f"missing command or digest at {name}")
        _, actions = harness.evidence(row)
        require(row["log"] == "ADR-VER-04" and row["step"] == name and row["gate"] == "GATE-DATA-05"
                and row["run_id"] == run and row["bead"] == "BD-200" and row["exit_code"] == code
                and row["refusal_codes"] == ([f"FWASTE-REF-{refusal}"] if refusal else [])
                and len(actions) == int(bool(refusal)), f"wrong recovery outcome at {name}")


def prove():
    src = Path(os.environ["FWASTE_WEEK1_SOURCE"])
    binary = os.environ["FWASTE_MIRROR"]
    run = os.environ["FWASTE_E2E_RUN_ID"]
    require(src.is_absolute() and run.strip(), "supply the retained source and the runner ID")
    path = WORK / "steps.jsonl"
    with path.open("x", encoding="utf-8") as log:
        result = subprocess.run([sys.executable, "-I", "-B", "tests/e2e/bd-001/admission.py", TRIAL,
                                 "--binary", binary, "--recovery-drill", "--observation", src / LATER, PIN],
                                stdout=log, timeout=600, check=False)
    lines = path.read_text().splitlines()
    require(result.returncode == 0, f"recovery failed after {len(lines)} steps, see {path}")
    check_log(lines, run)
    report = json.loads((TRIAL / "receipt.json").read_bytes(), object_pairs_hook=distinct)
    require(report["run_id"] == run and report["export_authorized"] is False
            and report["faults_in_separate_store"] is True and report["snapshots"] == 21
            and report["bytes"] == 748 and report["failed_fetches"] == 0,
            "wrong original inventory or fault placement")
    restored = report["restored_series"]
    require(restored == dict(as_known_at=CUT, snapshots=42, prefix_digest=PREFIX,
                             records_sha256=RECORDS, cited_snapshots=[FIRST, SECOND], export_authorized=False),
            "wrong filing keys, responses or restored prefix")
    return dict(restored, original_prefix=report["prefix_digest"], observation_sha256=PIN,
                original_warc_sha256=report["archives"][COUNTS]["warc_sha256"], steps=len(lines))


if __name__ == "__main__":
    if sys.argv[1:]:
        sys.exit("the registered drill takes no arguments")
    sys.exit(payload.run(prove))

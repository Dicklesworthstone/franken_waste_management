"""Exercise the real publisher and two independently pinned private atlas readers offline."""

import json
import os
import re
import subprocess
import sys
from hashlib import sha256
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / "tools/decision_checks"))
import atlas_reader as reader
import atlas_release as atlas
from atlas_release import assets, canonical, capacity_publish, payload, require
from e124 import FLAGS

MISSING = ("Supply the private installation record and the two approved local reader commits. "
           "Keep the installed selection unchanged.")


def setting(key):
    name = "FWASTE_ATLAS_" + key
    value = os.environ.get(name)
    if not value:
        raise payload.Refusal(253, 5, "missing " + name, MISSING)
    return value


def approved():
    """Pins come from the reviewer's installation records, never from the source tree under test."""
    pins = {}
    for key in ("BASE", "OLD_RELEASE", "NEW_RELEASE", "OLD_READER", "NEW_READER"):
        value = setting(key)
        pattern = "[0-9a-f]{40}" if key.endswith("READER") else atlas.HEX
        require(re.fullmatch(pattern, value), "supply the approved FWASTE_ATLAS_" + key)
        pins[key] = value
    require(len(set(pins.values())) == len(pins), "expected a base, two releases and two different commits")
    return pins


def sources():
    path = Path(setting("SOURCE"))
    require(path.is_absolute() and path.resolve(strict=True) == path, "supply an absolute, unlinked source checkout")
    require((path / "data/atlas").resolve(strict=True) == path / "data/atlas", "linked atlas input")
    return path


def captures(source, directory):
    # Only the tabular observations and the inventory's original WARC inputs.
    # Do not copy a user's .mor, an interpreter or any script from that checkout.
    folders = {
        ".mor/run-20261130T2200Z/repro/P02-SB-landfill-identification": (
            "ca_joined.csv", "ca_owner_operator_check.csv", "ca_swis_disposal_activities.csv",
            "frs_tx_programs.csv", "ghgrp_sites_TX_CA.csv", "tx_as187_fy2024_landfills.csv", "tx_joined.csv",
        ),
        "data/week1/week1-20261201/warc": (
            "ca.swis-fetch.warc.gz", "epa.ghgrp_hh_tt-counts.cdx", "epa.ghgrp_hh_tt-counts.warc.gz",
            "epa.ghgrp_hh_tt-rows.cdx", "epa.ghgrp_hh_tt-rows.warc.gz",
        ),
        "evidence/bootstrap/BD-000": ("WARC.sha256", "report.json"),
    }
    for folder, names in folders.items():
        origin = source / folder
        require(origin.resolve(strict=True) == origin, "linked source directory")
        (directory / folder).mkdir(mode=0o700, parents=True)
        for name in names:
            capacity_publish.clone(origin / name, directory / folder / name)


def compare(base, old, new):
    """A software change must change both capacity pages without replacing any observation."""
    require(len(base["views"]) == 14 and len(old["views"]) == 16
            and set(old["views"]) == set(base["views"]) | {"capacity", "intake"},
            "expected the 14-view parent and both capacity studies")
    require(old["views"].keys() == new["views"].keys(), "edition dropped a study")
    pins = {}
    for key, previous in old["views"].items():
        revised = new["views"][key]
        require(previous["pin"] == revised["pin"] and previous["known_from"] == revised["known_from"],
                "changed study input or observation cut")
        pins[key] = previous["pin"]
        if key in base["views"]:
            require(canonical(previous) == canonical(revised) == canonical(base["views"][key]),
                    "changed parent observation")
        else:
            require(previous["model"] != revised["model"] and
                    canonical(dict(previous, model=revised["model"])) == canonical(revised),
                    "expected the capacity evaluator alone to change")
    require(len({item["selection"] for item in (base, old, new)}) == 3, "expected three different tab guards")
    for name in ("intake", "capacity"):
        require(old["files"][name + ".html"] != new["files"][name + ".html"],
                "capacity page did not change")
    return pins


def producer_failure(status, raw):
    # The step runner displays the final envelope. Keep a specific refusal,
    # including a bounded-search timeout, visible to the person retrying it.
    try:
        report = assets.src.debris.decode_json(raw, "producer refusal")
        (failure,), (action,) = report["refusals"], report["next_actions"]
        code, why, remedy = failure["code"], failure["why"], action["why"]
        if ((status, code) in ((5, "FWASTE-REF-253"), (8, "FWASTE-REF-530"), (8, "FWASTE-REF-531"))
                and action["kind"] == "human" and action["argv"] == []
                and all(isinstance(s, str) and s.strip() for s in (why, remedy))):
            return payload.Refusal(int(code[-3:]), status, why, remedy)
    except (payload.Refusal, KeyError, TypeError, ValueError):
        pass
    return payload.Refusal(531, 8, "approved producer refused the operation", reader.RETRY)


def producer(work, revision, args):
    # Use only a fresh export. An earlier trial's code or the data source cannot provide Python imports.
    directory = reader.export_reader(work, revision)
    captures(sources(), directory)
    # Use the same opt-in scheduling policy as decision_replay.py for the
    # actual evaluator process. Its bounded search still has 100 ms.
    prefix = []
    if sys.platform == "darwin" and os.environ.get("FWASTE_REPLAY_TASKPOLICY") == "1":
        prefix = ["/usr/sbin/taskpolicy", "-a"]
    try:
        proc = subprocess.run([*prefix, sys.executable, "-I", "-B", "-S", *args], cwd=directory,
                              timeout=600, check=False, stdout=subprocess.PIPE)
    except (OSError, subprocess.SubprocessError) as exc:
        raise payload.Refusal(531, 8, "could not run the approved producer", reader.RETRY) from exc
    if proc.returncode:
        print(proc.stdout.decode(errors="replace")[-1200:], file=sys.stderr)
        raise producer_failure(proc.returncode, proc.stdout)
    return assets.src.debris.decode_json(proc.stdout, "approved producer")


def build(work, pins, side, target):
    args = ["tools/decision_checks/atlas_release.py", "capacity", "--base-root", str(sources() / "data/atlas"),
            "--base", pins["BASE"], "--root", str(target), "--expect-release", pins[side + "_RELEASE"]]
    report = producer(work, pins[side + "_READER"], args)
    require(report["release"] == pins[side + "_RELEASE"] and report["export_authorized"] is False
            and report["edition"] == atlas.edition_label(target / "current/index.html"), "wrong promotion receipt")
    return report


def prepare(work, pins):
    source, root = sources() / "data/atlas", work / "data/atlas"
    old, new = pins["OLD_RELEASE"], pins["NEW_RELEASE"]
    base = atlas.inspect(source, pins["BASE"])
    installed, _ = atlas.read_receipt(source, source / "installed.receipt")
    require(atlas.current(source) == installed["release"] == old, "installation differs from the approved release")
    original = atlas.check_saved_snapshot(sources(), source, installed)
    prior = build(work, pins, "OLD", root)
    require(canonical(atlas.inspect(root, old)) == canonical(original), "could not reproduce installed release")
    assets.private(root / "installed.receipt", canonical(prior))
    candidate = work / "candidate"
    build(work, pins, "NEW", candidate)
    changed = atlas.inspect(candidate, new)
    study_pins = compare(base, original, changed)
    require(reader.reopen(work, pins["OLD_READER"], old)["views"] == study_pins, "original verification failed")
    return dict(views=study_pins, selections=[x["selection"] for x in (base, original, changed)], **pins)


# The capacity builder extends a 14-view parent. Use the publisher's install
# operation to switch an existing 16-view installation to the audited bytes.
PROMOTE = """
from pathlib import Path
import sys
sys.path.insert(0, str(Path('tools/decision_checks').resolve(strict=True)))
import atlas_release as a
def promote():
    work, old, new = Path(sys.argv[1]), sys.argv[2], sys.argv[3]
    candidate = work / 'candidate'
    saved = a.verify(candidate, new)
    a.require(saved['edition'] == 'CANDIDATE' and saved['export_authorized'] is False, 'wrong candidate')
    folder = candidate / 'releases' / new
    manifest = a.inspect(candidate, new)
    def write(stage):
        for name in manifest['files']:
            a.capacity_publish.clone(folder / name, stage / name)
    return a.install(work / 'data/atlas', (folder / 'manifest.json').read_bytes(), write,
                     expect_current=old, expect_release=new)
raise SystemExit(a.payload.run(promote))
"""


def tested_candidate(raw, digest, expected):
    require("sha256:" + sha256(raw).hexdigest() == digest, "candidate audit bytes changed")
    report = assets.src.debris.decode_json(raw, "candidate audit")
    require(report["edition"] == "CANDIDATE" and report["release"] == expected
            and report["export_authorized"] is False and report["decision_grade"] is False,
            "expected the private audit for the new release")


def select(work, pins):
    old, new = pins["OLD_RELEASE"], pins["NEW_RELEASE"]
    root = work / "data/atlas"
    report = work / "CANDIDATE.json"
    require(report.is_file() and not report.is_symlink(), "missing or linked candidate audit")
    tested_candidate(report.read_bytes(), setting("TESTED_CANDIDATE"), new)
    receipt = producer(work, pins["NEW_READER"], ["-c", PROMOTE, str(work), old, new])
    require(receipt["release"] == atlas.current(root) == new and receipt["edition"] == "CURRENT"
            and receipt["export_authorized"] is False, "wrong selection")
    require(atlas.inspect(root, new) == atlas.inspect(work / "candidate", new), "selected a different candidate")
    assets.private(work / "attempt.receipt", canonical(receipt))
    wrong = dict(receipt, entry="data/atlas/current/intake.html")
    assets.private(work / "wrong-link.receipt", canonical(wrong))
    return {"release": new, "confirmed": atlas.read_receipt(root, root / "installed.receipt")[0]["release"]}


def changed_input(work, pins):
    # Keep both valid snapshots. Damage one separate copy, never a link or the original.
    project = work / "altered"
    release = pins["NEW_RELEASE"]
    folder = work / "data/atlas/releases" / release
    damaged = project / "data/atlas/releases" / release
    damaged.mkdir(mode=0o700, parents=True)
    for file in folder.iterdir():
        if file.name == "intake.json":
            assets.private(damaged / file.name, file.read_bytes() + b" ")
        else:
            capacity_publish.clone(file, damaged / file.name)
    saved, _ = atlas.read_receipt(work / "data/atlas", work / "attempt.receipt")
    copy = project / "attempt.receipt"
    assets.private(copy, canonical(dict(saved, entry="data/atlas/current/index.html")))
    return reader.reopen(project, pins["NEW_READER"], release, copy)


RESTORE = """
from pathlib import Path
import sys
sys.path.insert(0, str(Path('tools/decision_checks').resolve(strict=True)))
import atlas_release as a
work, old = Path(sys.argv[1]), sys.argv[2]
raise SystemExit(a.payload.run(lambda: a.restore_default(work, work / 'attempt.receipt', old)))
"""


def restore(work, pins):
    old, new = pins["OLD_RELEASE"], pins["NEW_RELEASE"]
    root = work / "data/atlas"
    require(atlas.current(root) == new and atlas.read_receipt(root, root / "installed.receipt")[0]["release"] == old,
            "failed confirmation changed the default")
    report = producer(work, pins["OLD_READER"], ["-c", RESTORE, str(work), old])
    require(report["release"] == atlas.current(root) == old and report["edition"] == "CURRENT",
            "did not restore the prior installation")
    question = {"options": {"action": "check"}, "tasks": None}
    original = reader.reopen(work, pins["OLD_READER"], old, capacity=question)
    retained = reader.reopen(work, pins["NEW_READER"], new, work / "attempt.receipt", capacity=question)
    for result, expected in [(original, old), (retained, new)]:
        entry = root / "releases" / expected / "index.html"
        require(result["url"] == entry.as_uri() and result["edition"] == "SNAPSHOT"
                and result["export_authorized"] is False, "wrong retained address, role or permission")
        # The two readers must answer from their own installed studies. Check
        # both halves of each answer against the independently pinned records.
        def study(name):
            raw = payload.verified(entry.parent / (name + ".json"), result["views"][name], atlas.capacity_data.LIMIT)
            return assets.src.debris.decode_json(raw, name)
        state = study("capacity")
        require(canonical(result["result"]) == canonical({
            "summary": study("intake")["summary"], "findings": len(state["inventory"]["findings"]),
            "reporters": len(state["sites"]), "texas": state["texas"]["checked"],
            "california": state["california"]["conditional_airspace"],
        }), "retained answer differs from the saved studies")
    require(original["views"] == retained["views"] and original["selection"] != retained["selection"],
            "restored study mismatch")
    return {"current": old, "retained": new, "views": original["views"], "export_authorized": False,
            "snapshots": [{key: report[key] for key in ("edition", "reader", "release", "selection")}
                          for report in (original, retained)]}


def probe(name, work, pins):
    if name == "rebuild":
        return prepare(work, pins)
    if name == "switch":
        return select(work, pins)
    if name == "reject-confirmation":
        return atlas.confirm(work, work / "attempt.receipt", pins["OLD_RELEASE"], pins["OLD_RELEASE"])
    if name == "changed-link":
        return reader.reopen(work, pins["NEW_READER"], pins["NEW_RELEASE"], work / "wrong-link.receipt")
    if name == "changed-input":
        return changed_input(work, pins)
    if name == "old-on-new":
        return reader.reopen(work, pins["OLD_READER"], pins["NEW_RELEASE"], work / "attempt.receipt")
    if name == "new-on-old":
        return reader.reopen(work, pins["NEW_READER"], pins["OLD_RELEASE"], work / "data/atlas/installed.receipt")
    if name == "restore":
        return restore(work, pins)
    raise ValueError("unknown exercise")


def run(name):
    work = Path(os.environ["FWASTE_ATLAS_TRIAL"])
    require(work.resolve(strict=True) == work and work.parent == REPO / "data"
            and work.name.startswith("approved-reader.") and not (work / "data").is_symlink()
            and (work / "tests/e2e/bd-241/audit.py").is_file() and work != sources(),
            "use a newly exported private rehearsal directory")
    pins = approved()
    base = atlas.inspect(sources() / "data/atlas", pins["BASE"])
    cut = max(view["known_from"] for view in base["views"].values())
    env = {
        "fmt": "FMT-ENV-1", "verb": "atlas.rehearsal", "world": "replay", "as_of": cut,
        "principal": None, "mandate": None, "plan_digest": None, "determinism": "bitwise",
        "no_claim": dict.fromkeys(FLAGS, False), "next_actions": [], "refusals": [], "receipts": [],
    }
    try:
        result = probe(name, work, pins)
    except (payload.Refusal, ValueError, KeyError, OSError) as exc:
        if isinstance(exc, payload.Refusal):
            err = exc
        elif isinstance(exc, FileNotFoundError):
            err = payload.Refusal(253, 5, "missing frozen input or output parent", MISSING)
        else:
            err = payload.Refusal(531, 8, "could not verify the private exercise", reader.RETRY)
        action = {"kind": "cmd" if err.argv else "human", "argv": list(err.argv), "why": err.remedy}
        env.update(ok=False, exit=err.status, result=None, next_actions=[action],
                   refusals=[{"code": f"FWASTE-REF-{err.code:03d}", "exit": err.status, "cause": str(err),
                              "evidence": [], "next": action, "retry": "after_correction"}])
    else:
        env.update(ok=True, exit=0, result=dict(result, kind="report"))
    print(json.dumps(env, sort_keys=True, allow_nan=False), flush=True)
    return env["exit"]


if __name__ == "__main__":
    sys.exit(run(sys.argv[1]))

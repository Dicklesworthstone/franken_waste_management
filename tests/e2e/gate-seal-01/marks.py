"""BD-020 local replay and recovery against new disposable evaluator inputs.

This is the positive replay arm and two fault controls. A deployed agent account
must supply its own denied-read witness and timing evidence.
"""

import argparse
import hashlib
import hmac
import json
import os
import shutil
import sys
import uuid
from pathlib import Path
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import harness


def require(ok, why):
    if not ok:
        raise ValueError(why)


def digest(data):
    return "sha256:" + hashlib.sha256(data).hexdigest()


def canonical(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


def check(work, sealer, verifier):
    run = os.environ.get("FWASTE_E2E_RUN_ID") or "local-" + uuid.uuid4().hex
    os.umask(0o077)
    work.mkdir(mode=0o700)
    store, source = work / "store", work / "table.json"
    bundle = work / "public receipt"
    capture = os.environ.get("FWASTE_E2E_CAPTURE")
    folder = Path(capture) if capture else work / "steps"
    if not capture:
        folder.mkdir()
    empty = work / "empty"
    empty.mkdir()
    os.environ.update(HOME=str(empty), TMPDIR=str(empty))
    os.chdir(empty)

    def step(name, *argv, code=0):
        os.environ["FWASTE_E2E_CAPTURE"] = str(folder)
        args = SimpleNamespace(step=name, command=list(map(str, argv)), expect=code, timeout=60,
                               gate="GATE-SEAL-01", bead="BD-020", run_id=run)
        require(harness.step(args) == 0, f"{name} failed")
        raw = (folder / hashlib.sha256(name.encode()).hexdigest()).read_bytes()
        line, out = raw.split(b"\n", 1)
        require(hmac.compare_digest(json.loads(line)["envelope_digest"], digest(out)),
                "step digest mismatch")
        response = json.loads(out, object_pairs_hook=harness.distinct)
        require(response["ok"] is (code == 0), f"{name} success flag disagrees")
        return response

    step("init", sealer, "init", "--store", store)
    req = digest(b"bd-020 synthetic committed request")
    draw = [sealer, "draw", "--store", store, "--family", "audit", "--request", req]
    first = step("draw", *draw)
    require(step("retry-draw", *draw) == first, "draw changed on retry")
    replay = step("seed", sealer, "replay", "--store", store, "--family", "audit", "--index", "0")
    require(replay["commitment"] == first["receipt"]["commitment"], "seed did not replay")
    doc = {
        "format": "fwaste.terminal_marks.v1", "block": first["receipt"],
        "reference_environment": digest(b"test prices"), "evaluator": digest(b"test evaluator"),
        "objective": {"currency": "USD", "level": {"kind": "real", "base_year": 2026},
                      "price_date": "2026-01-01", "valued_at": "2026-01-01", "curve": "curve-1",
                      "boundary": "enterprise"},
        "rows": [{"state": digest(b"test state"), "belief": digest(b"test belief"),
                  "joint_micros": "9007199254740993",
                  "allocation_micros": {"airspace": "9007199254740993", "book": "500",
                                        "fleet": "250", "liability_tail": "-650",
                                        "other": "-25", "interaction": "-75"}}],
    }
    source.write_text(json.dumps(doc))
    publish = [sealer, "seal-marks", "--store", store, "--input", source, "--out", bundle]
    pin = step("seal", *publish)
    require(step("retry-seal", *publish) == pin, "seal changed on retry")
    receipt = (bundle / "marks.json").read_bytes()
    expected = {"block": "sb-audit-0", "ok": True, "receipt_digest": digest(receipt)}
    require(hmac.compare_digest(canonical(pin), canonical(expected)), "unexpected fields or digest")
    table = store / "marks" / "sb-audit-0.json"
    public = {"format": "fwaste.mark_receipt.v1", "block": first["receipt"],
              "table_digest": digest(table.read_bytes())}
    require(hmac.compare_digest(receipt, canonical(public)), "wrong table commitment or disclosure")
    require({p.name for p in bundle.iterdir()} == {"marks.json", "MANIFEST.sha256"},
            "unexpected public files")
    read = [sealer, "replay-marks", "--store", store, "--bundle", bundle, "--receipt"]
    require(step("replay", *read, pin["receipt_digest"]) == pin, "pin changed on replay")

    def fault(name, expected, public_exit):
        env = step(name, *read, expected, code=8)
        require([r["code"] for r in env["refusals"]] == ["FWASTE-REF-605"]
                and env.get("result") is None, "expected a private-table mismatch")
        action, = env["next_actions"]
        require(action == env["refusals"][0]["next"] and action["kind"] == "cmd"
                and action["argv"] == ["fwaste-verify", "bundle", str(bundle)],
                "wrong public check")
        if verifier:
            checked = step(name + "-follow", verifier, *action["argv"][1:], code=public_exit)
            if public_exit:
                require([r["code"] for r in checked["refusals"]] == ["FWASTE-REF-530"],
                        "expected a broken public digest")

    fault("wrong-pin", digest(b"other receipt"), 0)
    with (bundle / "marks.json").open("ab") as out:
        out.write(b"\n")
    fault("bad-copy", pin["receipt_digest"], 8)
    require(not list(empty.iterdir()), "unexpected side effects in caller's working directory")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("work", type=Path, help="fresh private directory outside the checkout")
    p.add_argument("--sealer", default="fwaste-sealer")
    mode = p.add_mutually_exclusive_group()
    mode.add_argument("--verifier", default="fwaste-verify")
    mode.add_argument("--sealer-only", action="store_true", help="omit the two verifier invocations")
    args = p.parse_args()
    try:
        def binary(command):
            path = shutil.which(command)
            require(path, f"missing binary {command}")
            return Path(path).resolve(strict=True)
        check(args.work.resolve(), binary(args.sealer),
              None if args.sealer_only else binary(args.verifier))
        return 0
    except (OSError, KeyError, TypeError, ValueError) as error:
        print("terminal marks check failed:", error, file=sys.stderr)
        return 8


if __name__ == "__main__":
    sys.exit(main())

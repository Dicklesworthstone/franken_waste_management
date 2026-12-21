"""Withdraw one synthetic grant at a precise point in the real comparison.

Run once per phase through compare.py. The CPython audit events observe real
file and process operations. No reader, clock, permission check or byte source
is replaced. The only write is to a new grant in the synthetic run directory.
"""
import json
import os
from pathlib import Path
import runpy
import sys


def exercise(phase, work, reader, pin):
    owner = Path(__file__).resolve().parents[3] / "tools/operator_sample"
    fixture = owner / "fixtures/synthetic-month"
    manifest = fixture / "package/manifest.json"
    evidence = work / "month-inspect.json"
    previous = work / "month-compare.json"
    authorization = work / f"withdraw-{phase}-grant.json"
    try:
        sample = json.loads(manifest.read_bytes())
        grant = json.loads((fixture / "authorization.json").read_bytes())
    except (UnicodeError, json.JSONDecodeError) as error:
        raise ValueError("malformed synthetic approval or manifest") from error
    if (sample["provenance"] != "synthetic" or grant["tenant_id"] != "synthetic-tenant"
            or grant["revoked"] is not False or phase not in ("load", "inspection", "handoff", "launch", "final-read")):
        raise ValueError("expected the synthetic fixture and a known phase")
    tool = owner / "compare_readers.py"
    compare = runpy.run_path(str(tool))["main"]
    sys.argv = list(map(str, [tool, "--manifest", manifest, "--evidence", evidence, "--authorization",
                              authorization, "--reader", reader, "--reader-sha256", pin, "--replay", previous]))
    initial = json.dumps(grant).encode("ascii")
    withdrawn = json.dumps(dict(grant, revoked=True)).encode("ascii").ljust(len(initial))
    changed = False
    starts = 0
    reader_checks = 0
    opened = []

    with authorization.open("xb") as f:
        f.write(initial)
        f.flush()

        def observe(event, args):
            nonlocal changed, starts, reader_checks
            if event == "subprocess.Popen":
                starts += 1
            # open(..., opener=...) emits one wrapper event and one os.open
            # event. Count only the descriptor acquisition by the opener.
            opening_reader = event == "open" and args[0] == str(reader) and args[1] is None
            if opening_reader:
                reader_checks += 1
            # The strict file reader uses paths relative to directory handles.
            if event == "open" and args[0] in (evidence.name, previous.name):
                opened.append(args[0])
            if changed:
                return
            last_csv = event == "open" and args[0] == sample["files"][-1]["path"]
            if ((phase == "load" and last_csv and not starts)
                    or (phase == "inspection" and event == "open" and args[0] == evidence.name)
                    or (phase == "handoff" and opening_reader)
                    or (phase == "launch" and event == "subprocess.Popen")
                    or (phase == "final-read" and last_csv and starts)):
                changed = True
                f.seek(0)
                f.write(withdrawn)
                f.flush()

        sys.addaudithook(observe)
        code = compare()
    expected = {"load": [], "inspection": [evidence.name]}.get(phase, [evidence.name, previous.name])
    if (not changed or code != 7 or starts != int(phase in ("launch", "final-read"))
            or reader_checks != {"load": 0, "inspection": 0, "handoff": 1, "launch": 1, "final-read": 2}[phase]
            or opened != expected):
        raise ValueError("withdrawal did not stop the next protected operation")
    return code


if __name__ == "__main__":
    os.umask(0o077)
    try:
        sys.exit(exercise(sys.argv[1], Path(sys.argv[2]), Path(sys.argv[3]), sys.argv[4]))
    except (IndexError, KeyError, OSError, ValueError, TypeError):
        print("Could not verify the synthetic withdrawal boundary.", file=sys.stderr)
        sys.exit(8)

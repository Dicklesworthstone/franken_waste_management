"""Load pinned federal observations into a fresh native store. No network calls."""
import argparse
from datetime import datetime, timedelta
import os
from pathlib import Path
import sys
import uuid

ROOT = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(ROOT / "tools/week1_capture"), str(ROOT / "tests/e2e")]
import admission
from admission import canonical, require
from mirror_steps import import_args, run_step
import payload
import refresh
import stage


def replay(scope, work, observations, binary):
    run = os.environ.get("FWASTE_E2E_RUN_ID", "local-" + uuid.uuid4().hex)
    require(run.strip(), "missing run id")
    if work.exists() or work.is_symlink():
        raise FileExistsError(work)
    releases = refresh.series(scope, observations)
    work.mkdir(mode=0o700)
    store = work / "store"
    archives = {f"{i}/{name}": inputs for i, (paths, _, _) in enumerate(releases)
                for name, inputs in paths.items()}
    inventory = stage.materialize(store, archives)

    def call(step, *args, **options):
        return run_step(run, step, [binary, *args, "--store", store], bead="BD-002", **options)

    def read(step, row, cut):
        result = call(step, "read", "--source", row["source"], "--snapshot-id", row["id"],
                      "--as-known-at", cut)
        require(canonical(result) == canonical(dict(as_known_at=cut, byte_len=row["byte_len"],
                                                    written_to=None, snapshot=row)), f"{step} wrong payload")

    expected = []
    checks = []
    for i, (paths, batches, summary) in enumerate(releases):
        cut = summary["known_from"]
        for name, rows in batches.items():
            label = f"{i}-{name}"
            first = rows[0]
            path, digest, _, _ = paths[name]
            staged = inventory["archives"][f"{i}/{name}"]
            require(staged["responses"] == len(rows) and staged["bytes"] == sum(r["byte_len"] for r in rows),
                    f"{label} incomplete stage")
            expected.extend(rows)
            args = import_args(first, path, digest, len(rows))
            report = dict(source=first["source"], warc_path=str(path), warc_sha256=digest,
                          snapshots_imported=len(rows), total_bytes=staged["bytes"],
                          snapshot_ids=[r["id"] for r in rows])
            wanted = dict(imported_count=len(rows), report=report, prefix_digest=admission.prefix(expected))
            for mode in ("import", "repeat"):
                result = call(f"{mode}-{label}", *args, inventory=staged)
                require(canonical(result) == canonical(wanted), f"{label} import or prefix changed")
        checks.append(dict(summary, prefix_digest=admission.prefix(expected), snapshots=len(expected)))
        admission.verify(call(f"open-{i}", "snapshots", "--as-known-at", cut), expected, cut)

    # Exercise all time boundaries after the final observation has landed.
    history = []
    latest = checks[-1]["known_from"]
    for i, (_, batches, summary) in enumerate(releases):
        cut = summary["known_from"]
        if i:
            prior = (datetime.fromisoformat(cut) - timedelta(seconds=1)).strftime("%Y-%m-%dT%H:%M:%SZ")
            admission.verify(call(f"before-{i}", "snapshots", "--as-known-at", prior), history, prior)
        for name, rows in batches.items():
            if i:
                previous = {r["url"]: r["payload_sha256"] for r in releases[i-1][1][name]}
                sample = next((r for r in rows if previous.get(r["url"]) != r["payload_sha256"]), rows[0])
                call(f"early-{i}-{name}", "read", "--source", sample["source"], "--snapshot-id", sample["id"],
                     "--as-known-at", prior, expected=5, refusal=253, source=sample["source"])
            else:
                sample = rows[0]
            read(f"read-{i}-{name}", sample, cut)
            read(f"reopen-{i}-{name}", sample, latest)
            history.extend(rows)
        admission.verify(call(f"history-{i}", "snapshots", "--as-known-at", cut), history, cut)
        require(admission.prefix(history) == checks[i]["prefix_digest"], "prior prefix changed")
    denied = work / "catalog"
    call("no-grant", "export-catalog", "--as-known-at", latest, "--out", denied, expected=7, refusal=250)
    require(not denied.exists(), "unauthorized catalog written")
    receipt = dict(run_id=run, source=refresh.SOURCES[scope], scope=scope, observations=checks,
                   objects=inventory["objects"], object_bytes=inventory["object_bytes"],
                   export_authorized=False, source_only=True)
    with (work / "receipt.json").open("xb") as stream:
        stream.write(canonical(receipt) + b"\n")
        stream.flush()
        os.fsync(stream.fileno())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("scope", choices=refresh.SOURCES)
    parser.add_argument("work", type=Path, help="new private directory")
    parser.add_argument("--observation", nargs=2, metavar=("DIR", "SHA256"), action="append", required=True)
    parser.add_argument("--binary", default="fwaste-mirror")
    options = parser.parse_args()
    try:
        replay(options.scope, options.work, [(Path(d), pin) for d, pin in options.observation], options.binary)
    except payload.Refusal as exc:
        print(f"FWASTE-REF-{exc.code} {exc}. {exc.remedy}", file=sys.stderr)
        sys.exit(exc.status)
    except FileExistsError:
        sys.exit("Use a new work directory.")
    except (ValueError, KeyError, OSError, TypeError, IndexError, ArithmeticError, AttributeError) as exc:
        print(f"FWASTE-REF-531 {exc}. Verify the capture and use a fresh store.", file=sys.stderr)
        sys.exit(8)

"""Rebuild one source from local observations, optionally fetching a new one."""
import argparse
from datetime import datetime, timedelta
import os
from pathlib import Path
import sys
import uuid

ROOT = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(ROOT / "tools/week1_capture"), str(ROOT / "tools/decision_checks"), str(ROOT / "tests/e2e")]
import admission
from admission import canonical, require
import california
from mirror_steps import import_args, run_step
import payload
import refresh
import stage
import swis_refresh


def check_activity(run, binary, store, output, rows, summary, index):
    """Read the exact activity payload and reconcile the native adapter on the private host."""
    activity, = (row for row in rows if row["url"] == california.URL)
    cut = summary["known_from"]
    require(activity["source"] == swis_refresh.SOURCE and activity["tier"] == "T3"
            and activity["known_from"] == cut, "activity source or cut changed")
    result = run_step(run, f"activity-read-{index}", [
        binary, "read", "--store", store, "--source", swis_refresh.SOURCE, "--snapshot-id", activity["id"],
        "--as-known-at", cut, "--out", output,
    ], bead="BD-002", as_of=activity["valid_from"] + "T00:00:00Z")
    require(canonical(result) == canonical(dict(as_known_at=cut, byte_len=activity["byte_len"],
                                               written_to=str(output), snapshot=activity)),
            "activity read returned the wrong snapshot")
    body = payload.verified(output, activity["payload_sha256"], 16 << 20)
    require(len(body) == activity["byte_len"] and "sha256:" + payload.cas_hex(body) == activity["cas_digest"],
            "activity payload changed")
    records, count = california.disposal_rows(body)
    require(count == summary["records"]["SiteActivityExports"]
            and len(records) == summary["disposal_activities"], "activity counts changed")
    parsed = run_step(run, f"activity-parse-{index}", [
        binary, "twin-parse-ca", "--swis", output, "--source-snapshot", activity["id"],
        "--valid-from", activity["valid_from"], "--known-from", cut,
    ], bead="BD-002", as_of=cut)
    payload.verified(output, activity["payload_sha256"], 16 << 20)
    return swis_refresh.compare_native(records, activity, parsed)


def replay(scope, work, observations, binary, fetch=None):
    isolated = scope == swis_refresh.SCOPE
    source = swis_refresh.SOURCE if isolated else refresh.SOURCES[scope]
    run = os.environ.get("FWASTE_E2E_RUN_ID", "local-" + uuid.uuid4().hex)
    require(run.strip(), "missing run id")
    if work.exists() or work.is_symlink():
        raise FileExistsError(work)
    if fetch is not None:
        if fetch.exists() or fetch.is_symlink() or fetch.resolve() == work.resolve():
            raise FileExistsError(fetch)
        tool = swis_refresh if isolated else refresh
        acquired = run_step(run, "capture-" + scope,
                            [sys.executable, "-I", "-B", tool.__file__, scope, fetch, "--fetch"],
                            mirror=False, bead="BD-002", timeout=10900)
        require(acquired["scope"] == scope and acquired["export_authorized"] is False,
                "unexpected acquisition response")
        observations = [*observations, (fetch, acquired["capture_sha256"])]
    releases = swis_refresh.series(observations) if isolated else refresh.series(scope, observations)
    work.mkdir(mode=0o700)
    store = work / "store"
    archives = {f"{i}/{name}": inputs for i, (paths, _, _) in enumerate(releases)
                for name, inputs in paths.items()}
    inventory = None if isolated else stage.materialize(store, archives)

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
            size = sum(r["byte_len"] for r in rows)
            staged = None
            if isolated:
                require(all(r["source"] == source and r["tier"] == "T3" for r in rows),
                        "unexpected source in isolated store")
                raw = payload.verified(path, digest, 16 << 20)
                path = work / str(i) / path.name
                path.parent.mkdir(mode=0o700)
                with path.open("xb") as copy:
                    copy.write(raw)
            else:
                staged = inventory["archives"][f"{i}/{name}"]
                require(staged["responses"] == len(rows) and staged["bytes"] == size, f"{label} incomplete stage")
            expected.extend(rows)
            args = import_args(first, path, digest, len(rows))
            if any(r["valid_from"] != first["valid_from"] for r in rows):
                args.append("--retrieval-days")
            report = dict(source=first["source"], warc_path=str(path), warc_sha256=digest,
                          snapshots_imported=len(rows), total_bytes=size,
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
            if isolated:
                checks[i]["native"] = check_activity(
                    run, binary, store, work / str(i) / "activity.bin", rows, summary, i)
            history.extend(rows)
        admission.verify(call(f"history-{i}", "snapshots", "--as-known-at", cut), history, cut)
        require(admission.prefix(history) == checks[i]["prefix_digest"], "prior prefix changed")
    denied = work / "catalog"
    call("no-grant", "export-catalog", "--as-known-at", latest, "--out", denied, expected=7, refusal=250)
    require(not denied.exists(), "unauthorized catalog written")
    objects = {row["cas_digest"]: row["byte_len"] for row in expected}
    if inventory:
        require(len(objects) == inventory["objects"] and sum(objects.values()) == inventory["object_bytes"],
                "stage and admitted CAS membership disagree")
    receipt = dict(run_id=run, source=source, scope=scope, observations=checks,
                   objects=len(objects), object_bytes=sum(objects.values()),
                   export_authorized=False, source_only=True)
    with (work / "receipt.json").open("xb") as stream:
        stream.write(canonical(receipt) + b"\n")
        stream.flush()
        os.fsync(stream.fileno())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("scope", choices=[*refresh.SOURCES, swis_refresh.SCOPE])
    parser.add_argument("work", type=Path, help="new private directory")
    parser.add_argument("--observation", nargs=2, metavar=("DIR", "SHA256"), action="append", default=[])
    parser.add_argument("--fetch", type=Path, metavar="NEW_DIR", help="also acquire a new observation over HTTPS")
    parser.add_argument("--binary", default="fwaste-mirror")
    options = parser.parse_args()
    try:
        if not options.observation and options.fetch is None:
            parser.error("supply --observation or --fetch")
        replay(options.scope, options.work, [(Path(d), pin) for d, pin in options.observation], options.binary,
               options.fetch)
    except payload.Refusal as exc:
        print(f"FWASTE-REF-{exc.code} {exc}. {exc.remedy}", file=sys.stderr)
        sys.exit(exc.status)
    except FileExistsError:
        print("Use separate new directories for the work and the optional fetch.", file=sys.stderr)
        sys.exit(2)
    except (ValueError, KeyError, OSError, TypeError, IndexError, ArithmeticError, AttributeError) as exc:
        print(f"FWASTE-REF-531 {exc}. Verify the capture and use a fresh store.", file=sys.stderr)
        sys.exit(8)

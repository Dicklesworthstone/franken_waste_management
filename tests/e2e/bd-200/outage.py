"""Offline fault injection on a restored BD-000 GHGRP store. Never modify the replay baseline."""
import hashlib
import json

import admission
from admission import canonical, require
import ghgrp
import report


def count_response(raw):
    try:
        data = json.loads(raw)
    except (ValueError, RecursionError) as error:
        raise ValueError("invalid Envirofacts count JSON") from error
    return data, report.envirofacts_count(data)


def exercise(call, work, rows, manifest, read_page, observation=None):
    source = rows[0]["source"]
    cut = rows[0]["known_from"]
    row, = [r for r in rows if r["url"].endswith("/hh_landfill_info/COUNT/JSON")]
    store = work / "restored"

    def local(step, *args, **opts):
        return call(step, *args, store=store, **opts)

    original = read_page(call, work, "original-count", row)
    changed, count = count_response(original.read_bytes())
    require(count == ghgrp.TOTALS[ghgrp.INFO], "landfill COUNT differs from pinned page coverage")
    changed[0]["renamed_count"] = changed[0].pop("TOTALQUERYRESULTS")
    require(report.envirofacts_count(changed) is None, "renamed column silently parsed as a count")

    # These are deliberately planted observations. Only the earlier WARC is a real release.
    unavailable, drift = "2026-12-02T12:00:00Z", "2026-12-02T12:00:02Z"
    tasks = {}
    for case, time, http, body, status, code, refusal in (
        ("outage", unavailable, 503, b"BD-200 planted outage", "fetch_failed", 5, 256),
        ("column", drift, 200, canonical(changed), "parser_incompatible", 4, 254),
    ):
        path = work / (case + ".bin")
        with path.open("xb") as out:
            out.write(body)
        put = ["put", "--source", source, "--url", "https://example.invalid/bd-200/count",
               "--file", path, "--tier", row["tier"], "--rights-ref", row["rights_ref"],
               "--parser", row["parser_version"], "--valid-from", time[:10], "--http-status", str(http),
               "--status", status, "--provenance", "planted:bd-200:" + case]
        snap = local(case, *put, "--known-from", time)["snapshot"]
        require(snap["status"] == status and snap["known_from"] == time and snap["http_status"] == http
                and snap["payload_sha256"] == hashlib.sha256(body).hexdigest(), "wrong fault stored")
        tasks[snap["id"]] = status
        dest = work / (case + "-denied")
        local("reject-" + case, "read", "--source", source, "--as-known-at", time, "--out", dest,
              expected=code, refusal=refusal, source=source)
        require(not dest.exists(), f"{case} leaked a response")

    local("no-backdating", *put, "--known-from", "2026-12-02T12:00:01Z",
          expected=3, refusal=208, source=source)
    queue = local("explain", "quarantine", "--as-known-at", drift)
    require(queue["count"] == len(queue["tasks"]) == 2
            and {t["snapshot_id"]: t["status"] for t in queue["tasks"] if t["source"] == source} == tasks,
            "withheld observations missing from task queue")
    history = local("earlier-release", "snapshots", "--as-known-at", cut)
    admission.verify(history, rows, cut)
    require(local("outage-at-cut", "status", "--source", source, "--as-known-at", unavailable)
            ["latest_snapshot"]["status"] == "fetch_failed", "later drift replaced the outage")
    read_page(call, work, "during-outage", row, store=store, cut=unavailable)

    lease = ["--lease-id", "bd-200-local"]
    local("lease", "lease-register", *lease, "--scope", "drill-only", "--authority", "planted:bd-200",
          "--expires-at", drift)
    require(local("lease-valid", "lease-check", *lease, "--at", "2026-12-02T12:00:01Z")["admitted"] is True,
            "lease expired too early")
    denied = work / "expired-export"
    local("lease-expired", "backup", *lease, "--at", drift, "--dest", denied, expected=5, refusal=511)
    require(not denied.exists(), "expired lease wrote a backup")

    if observation:
        import repeated
        releases = repeated.interrupt(call, work, rows, observation)

    # Restore the last complete backup while the later observations remain unavailable.
    clean = work / "recovered"
    prefix = admission.prefix(rows)
    restored = call("recover-baseline", "restore-drill", "--backup", work / "backup", "--target", clean,
                    "--expected-prefix", prefix, "--expected-manifest", manifest)
    require(restored["restored_prefix_digest"] == prefix and restored["payloads_verified"] == len(rows),
            "restored a different release")
    admission.verify(call("recovered-rows", "snapshots", "--as-known-at", drift, store=clean), rows, drift)
    page = read_page(call, work, "recovered-count", row, store=clean, cut=drift)
    recovered = page.read_bytes()
    require(recovered == original.read_bytes() and count_response(recovered)[1] == count,
            "count changed across recovery")
    if observation:
        return repeated.finish(call, work, releases, observation)

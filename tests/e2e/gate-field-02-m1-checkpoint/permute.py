"""BD-136. Vary row order, units, corroboration and repeated accounts on synthetic exports."""
import csv
from hashlib import sha256
from hmac import compare_digest
import io
import os
from pathlib import Path
from random import Random
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from compare import FIXTURES, OWNER, TON, Run, check, decoded, encoded, save

SEED = 13620261221
TOTALS = {"month": 165, "billing": 223, "billing-window": 198}


def corroborate(spec, header, lines, rng):
    # The billing samples declare a default, the ticket month a column.
    if "method" not in header:
        default = spec["defaults"].pop("method")
        spec["columns"]["method"] = "method"
        header.append("method")
        for line in lines:
            line.append(default)
    col = header.index("method")
    for line in lines:
        if line[col] != "inferred":
            line[col] = rng.choice(("attested", "direct"))
    # One exact retry and one new evidence ID for the same observed pair.
    first = next(line for line in lines if line[col] != "inferred")
    repeat = first.copy()
    repeat[header.index("id")] += "-also"
    lines.extend([first.copy(), repeat])


def shuffled(dest, fixture, currency, basis, rng, newline):
    src = FIXTURES / ("synthetic-" + fixture)
    grant = decoded((src / "authorization.json").read_bytes())
    manifest = decoded((src / "package/manifest.json").read_bytes())
    check(manifest["provenance"] == "synthetic" and grant["tenant_id"] == "synthetic-tenant", "wrong fixture")
    dest.mkdir(mode=0o700, parents=True)
    manifest["sample_id"] = "synthetic-" + dest.parent.name
    for key in ("files", "controls", "joins"):
        rng.shuffle(manifest[key])
    for c in manifest["controls"]:
        if c["kind"] == "invoice_amount":
            c["unit"] = currency
        else:
            c["basis"] = basis
    # These are the distinct loads in the shipped dispatch table. The
    # fourth stop has no observed match, even if it has candidate links.
    stops = {"S1": {"T1"}, "S2": {"T1", "T2"}, "S3": {"T2"}}
    loads = {}
    for spec in manifest["files"]:
        raw = (src / "package" / spec["path"]).read_bytes()
        check(compare_digest(sha256(raw).hexdigest(), spec["sha256"]), "shipped bytes changed")
        header, *lines = csv.reader(io.StringIO(raw.decode(), newline=""))
        if spec["kind"] == "links":
            corroborate(spec, header, lines, rng)
        elif spec["kind"] == "stops" and fixture == "month":
            for line in lines:
                stop = line[header.index("id")]
                if stop in stops:
                    account = rng.choice(("A", "B", "C"))
                    line[header.index("account_id")] = account
                    loads.setdefault(account, set()).update(stops[stop])
        rng.shuffle(lines)
        stream = io.StringIO(newline="")
        csv.writer(stream, lineterminator=newline).writerows([header, *lines])
        raw = stream.getvalue().encode()
        spec.update(rows=len(lines), sha256=sha256(raw).hexdigest())
        for field, value in (("currency", currency), ("mass_basis", basis)):
            if field in spec.get("defaults", {}):
                spec["defaults"][field] = value
        save(dest / spec["path"], raw)
    raw = encoded(manifest)
    grant.update(sample_id=manifest["sample_id"], manifest_sha256=sha256(raw).hexdigest())
    save(dest / "manifest.json", raw)
    save(dest.parent / "authorization.json", encoded(grant))
    return loads


def verify(receipt, fixture, currency, basis, loads):
    check(receipt["status"] == "agreed" and receipt["controls_reconciled"], "control mismatch")
    check(sum(int(v["amount_micro"]) for v in receipt["invoices"]) == TOTALS[fixture] * 1_000_000
          and {v["currency"] for v in receipt["invoices"]} == {currency}, "incorrect signed invoice total")
    check(receipt["row_accounting"]["links"]["duplicate"] == 1 and
          sum(j["duplicate_evidence"] for j in receipt["joins"]) == 1, "retry or corroboration miscounted")
    if fixture == "month":
        tons = {"T1": 10, "T2": 20}
        expected = [(a, "0", str(sum(tons[t] for t in keys) * TON), basis,
                     [["tickets", t] for t in sorted(keys)]) for a, keys in sorted(loads.items())]
        actual = [(v["account"], v["lo_ug"], v["hi_ug"], v["basis"], v["tickets"])
                  for v in receipt["intervals"]]
        check(expected == actual, "a repeated account multiplied or lost a ticket")
        check({v["mass_basis"] for v in receipt["placements"]} == {basis}, "incorrect placement basis")
    else:
        cases = receipt["billing"]
        check({v["currency"] for v in cases} == {currency}, "wrong billing currency")
        check(sorted(int(v["difference_micro"]) for v in cases if v["difference_micro"] is not None)
              == [-20_000_000, 15_000_000, 20_000_000], "billing cases changed")


def exercise():
    run = Run()
    rng = Random(SEED)
    for i in range(36):
        fixture = tuple(TOTALS)[i % 3]
        currency = ("USD", "CAD", "EUR", "JPY")[(i // 3) % 4]
        basis = ("AsReceived", "Dry", "Carbon")[(i // 3) % 3]
        label = f"perm-{i:02d}"
        dest = run.work / label / "package"
        loads = shuffled(dest, fixture, currency, basis, rng, "\r\n" if i % 2 else "\n")
        run.step(label + "-owner", [OWNER / "inspect_sample.py", "inspect", "--manifest", dest / "manifest.json",
                                   "--authorization", dest.parent / "authorization.json"])
        args = run.compare(dest.parent, run.work / (label + "-owner.json"))
        verify(run.step(label + "-rust", args), fixture, currency, basis, loads)
    run.finish(72, f"36 synthetic variations with seed {SEED}")


if __name__ == "__main__":
    os.umask(0o077)
    try:
        exercise()
    except (KeyError, ValueError, TypeError, OSError, StopIteration, csv.Error, subprocess.SubprocessError) as error:
        print("BD-136 permutation check failed.", error, file=sys.stderr)
        sys.exit(8)

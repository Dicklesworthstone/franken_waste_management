"""Reconcile both retained EPA BR cycles, with an optional raw WR trace. Keep logs private."""
import argparse
from decimal import Decimal
import os
from pathlib import Path
import sys
import uuid

sys.path.insert(0, str(Path(__file__).resolve().parent))
from operations import reader, require


def replay(opts):
    run = os.environ.get("FWASTE_E2E_RUN_ID", "local-" + uuid.uuid4().hex)
    require(run.strip(), "missing run ID")
    data, check = reader("rcra", opts.index, opts.pin, run)
    summary = check("combined", "summary")
    require((summary["us"]["records"], summary["us"]["located"], summary["us"]["landfill_records"])
            == (34267, 33387, 7595) and summary["us"]["sources"]["rcra"] == 487, "national population")
    require(check("ghgrp", "summary", "--year", "2023")["hh"] == 1125, "lost federal filings")
    require(check("power", "search", "--energy-year", "2025")["matches"] == 499, "lost plants")
    check("state", "search", "--source", "ma", code=5)
    check("missing-cycle", "search", "--method", "H132", code=5)
    check("absent-method", "search", "--receipt-year", "2023", "--method", "S132", code=5)
    check("mixed-series", "search", "--receipt-year", "2023", "--source", "eia", code=5)
    check("missing-origin", "search", "--receipt-year", "2025", "--origin", "ZZ", code=5)
    check("no-carry", "show", "rcra:AKR000004184", "--receipt-year", "2025", code=5)
    check("no-backfill", "show", "rcra:AR0000064311", "--receipt-year", "2023", code=5)
    trend = check("change", "compare")
    require((trend["matched"], trend["first_only"], trend["last_only"]) == (374, 76, 37)
            and trend["matched_change"] == "-184162.4002070" and trend["change"] == "54543.9670352",
            "same-ID change concealed a reporting shift")
    trend = check("landfill-change", "compare", "--method", "H132")
    require(trend["matched"] == 26 and trend["change"] == "-30278.1922551"
            and trend["matched_change"] == "-58021.3873999", "landfill change")
    trend = check("new-method", "compare", "--method", "S132")
    require(trend["change"] is None and trend["earlier"] is None and trend["matched_change"] is None,
            "missing method imputed as zero")
    trend = check("subset-change", "compare", "--origin", "PA", "--state", "OK", "--method", "H132")
    require(trend["matched"] == 1 and Decimal(trend["matched_change"]) == Decimal("65940.3630"),
            "selected receipt change")

    events = [e for r in data["records"] for e in r.get("receipt_history", [])]
    require(len(events) == len({(r["id"], r["year"]) for r in events}) == 861, "receiver-year uniqueness")
    for year, accounts, located, included, excluded, gross, landfill, tons, pairs, equal in (
        (2023, 450, 450, 1261102, 108652, "6019807.3539756", 32, "1020770.8632013", 43780, 12601),
        (2025, 411, 410, 1054725, 133714, "6074351.3210108", 30, "990492.6709462", 43359, 12867),
    ):
        key = str(year)
        cycle = ("--receipt-year", key)
        stats = check("summary-"+key, "summary", *cycle)
        records = [e for e in events if e["year"] == year]
        cells = [g for e in records for g in e["receipts"]]
        require(len(records) == stats["receivers"] == accounts and stats["located"] == located
                and stats["included_wr"] == included == sum(g["rows"] for g in cells)
                and stats["excluded_wr"] == excluded and stats["received_tons"] == gross
                and sum(Decimal(g["tons"]) for g in cells) == Decimal(gross)
                and all(Decimal(g["tons"]) >= Decimal(g["wastewater_tons"]) >= 0 for g in cells),
                "receipt population, mass or wastewater subset")
        both = stats["counterparty_pairs"]
        require((both["shared"], both["equal_tons"]) == (pairs, equal), "shipper comparison")
        hits = check("landfill-"+key, "search", *cycle, "--kind", "landfill", "--limit", "1")
        require(hits["matches"] == landfill and len(hits["hits"]) == 1
                and hits["received_tons"] == tons == stats["methods"]["H132"], "landfill method or paging")
        total = check("radius-"+key, "search", *cycle, "--near", "0,0,21000")
        require(total["matches"] == located and total["skipped_missing_points"] == accounts-located,
                "imputed location or missing receiver")
    transfers = check("transfer", "search", "--receipt-year", "2025", "--method", "S132")
    require(transfers["received_tons"] == "236.2651242" and transfers["receipt_rows"] == 305, "transfer split")
    empty = check("no-join", "search", "--receipt-year", "2025", "--kind", "landfill", "--method", "S132")
    require(empty["matches"] == 0 and empty["received_tons"] is None, "transfer mislabeled or empty inferred zero")
    sample = check("subtotal", "search", "--receipt-year", "2025", "--origin", "PA", "--method", "H132",
                   "--state", "OK")
    code = "rcra:OKD065438376"
    require(sample["matches"] == 1 and sample["hits"][0]["id"] == code and sample["received_tons"] == "66576.9975"
            and sample["receipt_rows"] == 58 and sample["wastewater_tons"] == "119.5790", "same-group selection")
    site = check("history", "show", code)
    require(site["record"]["frs"] == "110042003596" and [r["year"] for r in site["record"]["receipt_history"]]
            == [2025, 2023] and set(site["citations"]) == {"br-2023", "br-2025", "counties", "rcra-frs"},
            "lost registry, sources or previous reporting cycle")
    if opts.capture:
        for year, first, count, amount in (("2023", [1, 284272], 43, "636.6345"),
                                           ("2025", [1, 186144], 58, "66576.9975")):
            trace = check("raw-"+year, "show", code, "--receipt-year", year, "--origin", "PA",
                          "--method", "H132", "--capture", str(opts.capture))["trace"]
            require(trace["zip_sha256"] == site["citations"]["br-"+year]["sha256"]
                    and len(trace["lines"]) == count and trace["lines"][0]["record"] == first
                    and all(line["shipper"].startswith("PA") for line in trace["lines"])
                    and sum(Decimal(line["tons"]) for line in trace["lines"]) == Decimal(amount),
                    "raw source trace")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--index", type=Path, required=True)
    parser.add_argument("--pin", required=True)
    parser.add_argument("--capture", type=Path, help="also reopen the retained RCRA archives")
    try:
        replay(parser.parse_args())
    except (ValueError, KeyError, TypeError, OSError, IndexError, ArithmeticError, AttributeError) as error:
        print(f"RCRA replay failed at {error}", file=sys.stderr)
        sys.exit(8)

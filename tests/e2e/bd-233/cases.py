"""Predeclared synthetic BD-233 releases for the two witnessed BD-228 forecasts."""
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "bd-228"))
import archives
import predictions

# Only the separate observed ranks vary between NC cases. Keep the
# prediction positions, geometry, methods and registration unchanged.
RANKS = {
    "matching": list(range(1, 21)),
    "star": [1, 5, 3, 2, 6, 4, 8, 7, *range(9, 21)],
    "ties": [1] * 16 + [17, 18, 19, 20],
    "severe": [19, 20, 17, 18, 15, 16, 13, 14, *range(12, 0, -1)],
    "pass": list(range(1, 21)),
}


def state(case):
    return "MI" if case == "pass" else "NC"


def release(case):
    doc = archives.labels(state(case))
    if case not in ("matching", "pass"):
        doc["source_snapshot"] = predictions.token(case + "/labels")
        doc["lineage"] = predictions.token(case + "/release")
        for row, rank in zip(doc["ranks"], RANKS[case], strict=True):
            row["rank"] = rank
    return doc


def changed_release(field):
    doc = release("matching")
    if field == "date":
        doc["holdout"]["period_end"] = "2025-09-29"
    elif field == "identity":
        doc["ranks"][0]["market_id"] = "01A"
    else:
        raise ValueError("unknown change to the release")
    return doc


# Raw label pins retained separately from the files under test.
PINS = {
    "matching": archives.PINS["NC"][3],
    "pass": archives.PINS["MI"][3],
    "star": "sha256:8adb3c9629fc9759df252706c0a8b1800f01677ac64e724014f0577fc6fd23c3",
    "ties": "sha256:f4e4c61071237aa85255c0c8bb64d81d92d49eafea83888154a1b531497808de",
    "severe": "sha256:e84f7371a9e51ad17114b2398fd0a253677fd4967293e940823a206f040b940f",
    "date": "sha256:53e1b6dc5ce5113e5c09b58d8beb72df158b7b2b4ddd2246d2f14ec886f86250",
    "identity": "sha256:2e8dcb857f8b4b10c59dc5ee2771e41ef2eccb7b00c23eea53b2dec4148d5f13",
}

"""Synthetic archive history for BD-228, kept separate from any submitted prediction."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from predictions import encode, token

ARCHIVE_CUT = "2026-01-04T00:00:00Z"
REVIEW_CUT = "2026-12-02T00:00:00Z"
# The reference construction fixes the raw prediction, semantic commitment,
# archived receipt and label-release digests before any candidate replay.
PINS = {
    "MI": (
        "sha256:8c35cdfc1fd18a42b84813a2a7e6b67caac2982edc2752ada64e84cd028439ea",
        "sha256:ea14c9d9ab9464d289945914d30e26f7118c6c319f676e7b8fd7b883ce6e57e7",
        "sha256:ec891232e4f2835d14a32a0e04933434b946465deadfff6a9e4bf760217003df",
        "sha256:e092a7d31f53cdec30192432a7cf4c297160ea0f28336761a398595273016a51",
    ),
    "NC": (
        "sha256:4bf3cbfda94ee4e668ac42573a18c34fbcfc8bb7257df06181aaf59dfcd67d30",
        "sha256:503750506f94ca54cd3deb6520b2f08648ee41dace656bcdf31264d1fe0c2841",
        "sha256:54c3de4f5b9946836f4fad6ac280b3203bc58f06a739d3cb12cc56a41e81d1f3",
        "sha256:2c9dd76cc28c1c9387fd43cae00640c32b2ff370433ff77989e3b00c92ef8e98",
    ),
}


def receipt(state):
    raw, commitment, _, _ = PINS[state]
    return dict(format="fwaste.f3_receipt.v1", scope="synthetic", commitment=commitment,
                predictions_sha256=raw, author="forecast-team", witness="review-archive",
                strength="synthetic", use="regional_capacity_review", authorized_at="2026-01-02T00:00:00Z",
                witnessed_at="2026-01-03T00:00:00Z", valid_until="2026-12-31T23:59:59Z")


def labels(state):
    holdout = dict(state=state, source={"MI": "mi.rswl", "NC": "nc.swar"}[state],
                   vintage="synthetic-fy25", period_end="2025-09-30")
    return dict(format="fwaste.f3_labels.v1", scope="synthetic", holdout=holdout,
                receipt_sha256=PINS[state][2], source_snapshot=token(state + "/labels"),
                lineage=token(state + "/release"), released_at="2026-03-11T00:00:00Z",
                known_from="2026-03-12T00:00:00Z", fresh_until="2027-01-01T00:00:00Z",
                ranks=[dict(market_id=f"{i:02}", rank=i, locator=f"row-{i:02}") for i in range(1, 21)])


if __name__ == "__main__":
    if len(sys.argv) != 3 or sys.argv[1] not in PINS or sys.argv[2] not in ("receipt", "labels"):
        sys.exit("choose MI or NC, then receipt or labels")
    record = receipt if sys.argv[2] == "receipt" else labels
    sys.stdout.buffer.write(encode(record(sys.argv[1])) + b"\n")

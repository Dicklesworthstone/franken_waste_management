"""Challenge the minimum cover and the stressed optima using a fresh saved comparison."""
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "bd-231"))
from replay import main


def forged_clique(doc):
    # Preserve the entire partition, the cover and both bounds.
    parts = doc["witness"]["cliques"]
    parts[0][0], parts[1][0] = parts[1][0], parts[0][0]


def first(doc, index):
    return doc["cohorts"][index]["alternatives"][0]


if __name__ == "__main__":
    main("BD-232", {
        "forged-clique": forged_clique,
        "missing-endpoint": lambda doc: doc["witness"]["cover"].pop(),
        "duplicate": lambda doc: doc["witness"]["cliques"][0].append(doc["witness"]["cliques"][1][0]),
        "nominal-winner": lambda doc: first(doc, 3)["optimal"].update(ids=first(doc, 0)["optimal"]["ids"]),
        "lost-tie": lambda doc: first(doc, 2).update(co_optimal=1),
        "stale-width": lambda doc: doc["cohorts"][1].update(stress_pct=0),
    })

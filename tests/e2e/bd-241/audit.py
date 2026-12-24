"""Run the full BD-231 audit from the newly exported, private working copy."""
import os
import sys
from pathlib import Path
from types import SimpleNamespace

WORK = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(WORK / "tests/e2e/bd-231"))
import capacity_audit as audit


def run(role):
    audit.require(role in ("CANDIDATE", "CURRENT") and WORK == Path(os.environ["FWASTE_ATLAS_TRIAL"]),
                  "run the browser only in the isolated checkout")
    opts = SimpleNamespace(
        root=WORK / ("candidate" if role == "CANDIDATE" else "data/atlas"),
        expect=os.environ["FWASTE_ATLAS_NEW_RELEASE"], role=role, full=True, before_install=False,
        report=WORK / (role + ".json"),
        candidate_digest=os.environ.get("FWASTE_ATLAS_TESTED_CANDIDATE") if role == "CURRENT" else None,
    )
    return audit.run(opts)


if __name__ == "__main__":
    sys.exit(audit.payload.run(lambda: audit.src.debris.checked(lambda: run(sys.argv[1]))))

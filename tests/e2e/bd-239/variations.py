"""Vary the independent inputs for the native schedule cross-check in paid_stop.rs."""
import json
import sys
from dataclasses import replace
from itertools import product
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from insertion import BASE, HEAVY, quote, response


def days():
    # One reading, one thousandth of a cubic yard or one minute either way.
    for mass, body, closing, detour in product(
        (8849, 8850, 8851), (29999, 30000, 32000), (579, 580, 599), range(17)
    ):
        yield replace(BASE, mandatory=mass, body_milli_cy=body, gate_closes=closing, detour=detour)
    for opening in (529, 530, 531):
        yield replace(HEAVY, detour=15, gate_opens=opening, gate_closes=595, crew_back=615, fee_usd=120)
    yield replace(BASE, fee_usd=0, gate_opens=535)
    yield replace(BASE, crew_usd_hour=348)
    yield replace(BASE, crew_usd_hour=0, transfer_usd_st=1520)
    yield replace(BASE, disposal_usd_st=187, lift=151)
    yield replace(BASE, legal=8849)
    yield replace(BASE, body_milli_cy=29499)
    yield replace(BASE, gate_closes=529)
    yield replace(BASE, crew_back=549)
    yield replace(HEAVY, crew_back=599)


if __name__ == "__main__":
    for day in days():
        print(json.dumps(response(*quote(day, require_lift=True)), default=str, separators=(",", ":")))

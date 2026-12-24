"""Independent checks for the tiny commercial day and its decision boundary."""
from dataclasses import replace
from fractions import Fraction as Q
from statistics import NormalDist
import unittest

from insertion import BASE, CASES, DUMP, HEAVY, START, YARD, compare, orders, quote, schedule


class PaidStop(unittest.TestCase):
    def test_five_distinct_ways_to_end_empty(self):
        self.assertEqual(list(orders()), [
            ("mandatory", DUMP, YARD),
            ("mandatory", "lift", DUMP, YARD),
            ("mandatory", DUMP, "lift", DUMP, YARD),
            ("lift", "mandatory", DUMP, YARD),
            ("lift", DUMP, "mandatory", DUMP, YARD),
        ])
        for bad in (("mandatory", YARD), ("lift", DUMP, YARD), ("mandatory", "lift", "lift", DUMP, YARD),
                    (DUMP, "mandatory", DUMP, YARD), ("mandatory", DUMP, DUMP, YARD)):
            with self.subTest(order=bad), self.assertRaises(ValueError):
                schedule(BASE, bad)

    def test_exact_incremental_cash(self):
        # Only the lift changes the fee and disposal cost. The full mandatory load is in both days.
        for name, extra, cash, decision in (
            ("fit", 5, Q(119, 6), "accept"),
            ("detour", 20, Q(-23, 3), "decline"),
            ("heavy", 50, Q(-188, 3), "decline"),
            ("volume", 50, Q(-188, 3), "decline"),
        ):
            report = compare(CASES[name])
            with self.subTest(case=name):
                self.assertEqual((report["delta_minutes"], report["delta_usd"], report["decision"]),
                                 (extra, cash, decision))
                self.assertEqual(report["display_usd"], {
                    "fit": "19.8333", "detour": "-7.6667", "heavy": "-62.6667", "volume": "-62.6667",
                }[name])
                before, after = report["routes"][0], report["routes"][report["best_insertion"]]
                self.assertEqual((before["lift_fee_usd"], after["lift_fee_usd"]), (0, 38))
                self.assertEqual(after["disposal_usd"] - before["disposal_usd"], 9)
                self.assertEqual(after["crew_usd"] - before["crew_usd"], extra * Q(11, 6))
                self.assertEqual(report["selected"], 1 if decision == "accept" else 0)
        self.assertEqual(compare(CASES["volume"])["binding"], "body")
        self.assertEqual(compare(replace(BASE, body_milli_cy=30000))["binding"], "both")

    def test_inclusive_windows_and_wait(self):
        for i in (2, 4):
            late = compare(CASES["early"])["routes"][i]
            self.assertEqual((late["failed_leg"], late["code"], late["legs"][-1]["finish"]), (4, 815, 580))
            self.assertNotIn("external_usd", late)
            self.assertNotIn("lift_fee_usd", late)
            on_time = compare(HEAVY)["routes"][i]
            self.assertEqual([leg["finish"] for leg in on_time["legs"][-2:]], [580, 600])
            self.assertEqual(compare(replace(HEAVY, crew_back=599))["routes"][i]["code"], 840)
        report, status = quote(CASES["early"], require_lift=True)
        self.assertEqual(status, 7)
        self.assertEqual(report["refusals"][0]["code"], "FWASTE-REF-815")
        self.assertTrue(report["next_actions"][0]["why"])
        self.assertEqual((report["selected"], report["decision"]), (0, "decline"))
        self.assertNotIn("delta_usd", report)
        self.assertEqual(quote(CASES["early"])[1], 0)
        self.assertEqual(quote(HEAVY, require_lift=True)[1], 0)
        # When the gate opens at 08:50, service occupies five minutes previously spent waiting.
        waited = compare(replace(BASE, gate_opens=530))
        self.assertEqual(waited["routes"][0]["legs"][1]["wait"], 5)
        self.assertEqual((waited["delta_minutes"], waited["delta_usd"]), (0, 29))

    def test_one_opening_minute_makes_the_lift_pay_before_the_gate_binds(self):
        # With the lift first the truck reaches the scale at 08:50. An earlier
        # opening saves time only on the mandatory day. Any later misses 09:55.
        day = replace(HEAVY, fee_usd=120, detour=15, gate_closes=595, crew_back=615)
        for opening, minutes, net, selected in ((529, 61, Q(-5, 6), 0), (530, 60, Q(1), 4)):
            with self.subTest(opening=opening):
                result, status = quote(replace(day, gate_opens=opening), require_lift=True)
                self.assertEqual((status, result["best_insertion"], result["selected"]), (0, 4, selected))
                self.assertEqual((result["delta_minutes"], result["delta_usd"]), (minutes, net))
                original, *_, best = result["routes"]
                self.assertEqual(original["legs"][1]["wait"], opening - 525)
                self.assertEqual(result["routes"][2]["code"], 815)
                self.assertEqual(best["order"], ("lift", DUMP, "mandatory", DUMP, YARD))
                self.assertEqual([leg["finish"] for leg in best["legs"][-2:]], [595, 615])
        late, status = quote(replace(day, gate_opens=531), require_lift=True)
        self.assertEqual((status, late["selected"], late["refusals"][0]["code"]), (7, 0, "FWASTE-REF-815"))
        self.assertEqual(late["routes"][4]["legs"][-1]["finish"], 596)
        self.assertNotIn("delta_usd", late)

    def test_replay_every_feasible_day(self):
        for case in CASES.values():
            for route in compare(case)["routes"]:
                if "code" in route:
                    continue
                now, truck, disposed, debit = START, 0, 0, 0
                for leg in route["legs"]:
                    self.assertEqual(leg["arrival"], now + leg["drive"])
                    now = leg["arrival"] + leg["wait"] + leg["service"]
                    self.assertEqual((leg["finish"], leg["before"]), (now, truck))
                    truck += leg.get("pickup", 0)
                    if leg["stop"] == DUMP:
                        ticket = leg["ticket"]
                        self.assertEqual(ticket["gross"] - ticket["tare"], truck)
                        self.assertEqual(ticket["net_ug"], 907_184_740 * truck)
                        self.assertEqual(ticket["cell"], "cell-1")
                        self.assertEqual(ticket["debit_cy"], Q(truck * 2, 1000))
                        disposed += ticket["net_ug"]
                        debit += ticket["debit_cy"]
                        truck = 0
                    self.assertEqual(leg["after"], truck)
                    self.assertLessEqual(truck, case.legal)
                    self.assertLessEqual(Q(truck, 300), Q(case.body_milli_cy, 1000))
                mass = case.mandatory + (case.lift if "lift" in route["order"] else 0)
                self.assertEqual((truck, disposed, debit), (0, mass * 907_184_740, Q(mass, 500)))
                self.assertEqual((route["residual_ug"], route["disposed_ug"]), (0, disposed))
                self.assertEqual(route["minutes"], now - START)

    def test_one_count_one_minute_and_one_milli_yard(self):
        # Independent closed forms for these colocated stops with an always-open morning gate.
        for mass in (8849, 8850, 8851):
            for body in (29999, 30000, 32000):
                for closing in (579, 580, 599):
                    for detour in range(17):
                        day = replace(BASE, mandatory=mass, body_milli_cy=body, gate_closes=closing, detour=detour)
                        result = compare(day)
                        fits = mass + 150 <= 9000 and 10 * (mass + 150) <= 3 * body
                        minutes = 5 + detour + (0 if fits else 45)
                        both = 530 + minutes <= closing and 550 + minutes <= 600
                        with self.subTest(day=day):
                            self.assertEqual("best_insertion" in result, both)
                            for i in (1, 3):
                                self.assertEqual("code" not in result["routes"][i], fits)
                            for i in (2, 4):
                                self.assertEqual("code" not in result["routes"][i], closing >= 580 and detour == 0)
                            if both:
                                margin = 29 - Q(11 * minutes, 6)
                                self.assertEqual(result["delta_usd"], margin)
                                self.assertEqual(result["decision"] == "accept", margin > 0)
                            else:
                                self.assertEqual(result["selected"], 0)
                                self.assertNotIn("delta_usd", result)

    def test_internal_payment_and_tie(self):
        for rate in (1, 99, 10**6):
            changed = compare(replace(BASE, transfer_usd_st=rate))
            self.assertEqual(changed["delta_usd"], Q(119, 6))
            for route in changed["routes"]:
                self.assertEqual(sum(route["transfer_usd"]), 0)
                self.assertGreater(route["transfer_usd"][1], 0)
        tie = compare(replace(BASE, crew_usd_hour=348))
        self.assertEqual((tie["delta_usd"], tie["selected"]), (0, 0))

    def test_mandatory_service_cannot_be_silently_dropped(self):
        for day, code, status in ((replace(BASE, legal=8849), 841, 7),
                                  (replace(BASE, body_milli_cy=29499), 840, 3),
                                  (replace(BASE, gate_closes=529), 815, 7)):
            report, actual = quote(day)
            self.assertEqual(actual, status)
            self.assertEqual(report["refusals"][0]["code"], f"FWASTE-REF-{code}")
            self.assertNotIn("selected", report)
        for bad in (dict(mandatory=8850.5), dict(lift=True), dict(legal=0), dict(detour=-1),
                    dict(crew_usd_hour=-1), dict(gate_opens=581)):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                replace(BASE, **bad)

    def test_dump_step_versus_average(self):
        # KA-WST-24. Normal residual-load sensitivity is separate from the deterministic dispatch.
        cost = Q(45 * 110, 60)
        self.assertEqual(cost * Q(150, 9000), Q(11, 8))
        self.assertEqual(compare(BASE)["delta_usd"] - compare(replace(BASE, mandatory=8900))["delta_usd"], cost)
        for mean, cents in ((8.9, 684), (8.0, 301)):
            load = NormalDist(mean, 0.72)
            self.assertEqual(round(100 * float(cost) * (load.cdf(9) - load.cdf(8.85))), cents)


if __name__ == "__main__":
    unittest.main()

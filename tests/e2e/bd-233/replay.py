"""BD-233. Challenge both policies on synthetic, predeclared regional releases."""
from io import BytesIO
import os
from pathlib import Path
import sys
import tempfile
from types import SimpleNamespace
import uuid

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path[:0] = [str(HERE), str(HERE.parent), str(ROOT / "tools/decision_checks")]
import cases
import harness
import mirror_wire as wire
import ordinal
from predictions import encode, pin, predictions, token
from step_log import capture_steps

CLI = ["python3", "-I", "-B", "tools/decision_checks/f3_review.py"]
MIRROR = ["./fwaste-mirror", "twin-f3-eval", "--compare-policies", "--markets"]
ARCHIVE = cases.archives


def save(path, document, expected=None):
    raw = document if isinstance(document, bytes) else encode(document) + b"\n"
    if expected and pin(raw) != expected:
        raise ValueError("changed synthetic archive input " + path)
    with Path(path).open("xb") as target:
        target.write(raw)
    return raw


class Challenge:
    def __init__(self):
        self.run_id = os.environ.get("FWASTE_E2E_RUN_ID") or "local-" + uuid.uuid4().hex
        self.lines = []
        self.outputs = {}

    def call(self, name, command, code=None):
        if name in self.outputs:
            raise ValueError("duplicate step " + name)
        status = {None: 0, 901: 3, 907: 3, 250: 7, 530: 8, 531: 8}[code]
        capture = BytesIO()
        step = SimpleNamespace(gate="GATE-TWIN-01", bead="BD-233", step=name, command=command,
                               expect=status, timeout=60)
        if harness.execute(step, self.run_id, capture):
            raise ValueError("unexpected exit at " + name)
        line, raw = capture.getvalue().split(b"\n", 1)
        answer = wire.parse(raw)
        actual, actions = harness.evidence(answer)
        verb = "mirror.twin-f3-eval" if command[0] == MIRROR[0] else "reference.f3-" + command[len(CLI)]
        if (answer["verb"] != verb or answer["fmt"] != "FMT-ENV-1" or answer["world"] != "sim"
                or answer["receipts"] or any(flag is not False for flag in answer["no_claim"].values())
                or actual != ([f"FWASTE-REF-{code}"] if code else []) or bool(actions) != bool(code)):
            raise ValueError("unexpected authority, verb or refusal at " + name)
        self.lines.append(line.decode("ascii"))
        self.outputs[name] = raw
        if code:
            if "result" in answer["result"]:
                raise ValueError("refusal disclosed a result at " + name)
            return None
        if command[0] == MIRROR[0]:
            return answer["result"]
        result = answer["result"]["result"]
        if (result.get("publication_authorized") is not False or result.get("execution_authorized") is not False
                or not answer["result"]["diagnostic_only"] or not answer["result"]["claim_withheld"]):
            raise ValueError("expected a diagnostic with both claims withheld at " + name)
        return result

    def challenge(self, case):
        state = cases.state(case)
        raw_pin, commitment, receipt_pin, _ = ARCHIVE.PINS[state]
        save(case + ".predictions", predictions(state), raw_pin)
        save(case + ".receipt", ARCHIVE.receipt(state), receipt_pin)
        save(case + ".labels", cases.release(case), cases.PINS[case])
        inputs = [case + ".predictions", "--receipt", case + ".receipt", "--receipt-pin", receipt_pin,
                  "--registered-by", ARCHIVE.ARCHIVE_CUT, "--labels", case + ".labels",
                  "--labels-pin", cases.PINS[case], "--as-of", ARCHIVE.REVIEW_CUT]
        join = self.call(case + "-join", [*CLI, "join", *inputs])
        if join["commitment"] != commitment or not join["original_prediction_bytes"] or join["scope"] != "synthetic":
            raise ValueError("changed forecast registration for " + case)
        rows = join["markets"]
        raw = save(case + ".markets", encode(rows), join["joined_sha256"])
        reverse = save(case + ".reordered", rows[::-1])
        checks = []
        for suffix, markets in (("", raw), ("-reverse", reverse)):
            tag = case + suffix
            path = case + (".reordered" if suffix else ".markets")
            name = tag + "-mirror"
            report = self.call(name, [*MIRROR, path])
            if report["markets_sha256"] != pin(markets):
                raise ValueError("unbound native reply at " + name)
            reply = save(tag + ".mirror", self.outputs[name])
            args = [*inputs, "--policy-markets", path, "--report", tag + ".mirror"]
            review = self.call(tag + "-review", [*CLI, "review", *args])
            if review["mirror_sha256"] != pin(reply) or review["markets_sha256"] != pin(markets):
                raise ValueError("unbound review for " + tag)
            ordinal.check(case, review)
            checks.append(review)
        archived = save(case + ".review", self.outputs[case + "-review"])
        evidence = [*inputs, "--policy-markets", case + ".markets", "--report", case + ".mirror",
                    "--check-review", case + ".review", "--review-pin", pin(archived)]
        both = [*CLI, "compare", *evidence, "--scope", "synthetic", "--reordered-markets", case + ".reordered",
                "--reordered-report", case + "-reverse.mirror"]
        comparison = self.call(case + "-compare", both)
        gate = checks[0]["report"]["gate_outcome"]
        fallback = gate.get("fallback", {}).get("fallback_digest")
        if (checks[0]["decision_digest"] != checks[1]["decision_digest"]
                or comparison["decision_digest"] != checks[0]["decision_digest"]
                or comparison["fallback_digest"] != fallback or comparison["outcome"] != gate["outcome"]
                or comparison["review_sha256"] != pin(archived) or comparison["receipt_sha256"] != receipt_pin
                or comparison["scope"] != "synthetic"):
            raise ValueError("permutation changed the registered decision for " + case)
        for name, check in zip(("original", "reordered"), checks):
            for key in ("markets_sha256", "mirror_sha256"):
                if comparison[name][key] != check[key] or comparison["original"][key] == comparison["reordered"][key]:
                    raise ValueError("missing raw file identity for " + case)

        def query(name, market, output, refusal=None):
            answer = self.call(case + "-" + name, [*CLI, "query", *evidence, "--market", market, "--output", output],
                               refusal)
            if refusal is None and (answer["market_id"] != market or answer["output"] != output
                                    or answer["outcome"] != gate["outcome"] or answer["fallback_digest"] != fallback
                                    or answer["decision_digest"] != comparison["decision_digest"]
                                    or answer["review_sha256"] != pin(archived) or answer["supported"] is not True):
                raise ValueError("wrong checked query at " + name)

        query("publishing", "02", "scarcity_ranking")
        query("elsewhere", "11", "scarcity_ranking", None if case == "pass" else 907)
        query("baseline", "02", "ghgrp_c_minus_w_scarcity_ranking", None if case == "pass" else 901)
        if case == "matching":
            query("catalogue", "11", "catalogue")
            query("preserved", "11", "state_one_method_sets")
            query("absent", "21", "catalogue", 531)
            self.faults(both, archived)
            query("restored", "02", "scarcity_ranking")
            if self.outputs["matching-publishing"] != self.outputs["matching-restored"]:
                raise ValueError("query changed after recovery")

    def faults(self, compare, archived):
        def alter(argv, *pairs):
            result = argv.copy()
            for option, value in pairs:
                result[result.index(option) + 1] = value
            return result

        # Change each item in isolation. Restoring the original files and
        # externally retained pins must reproduce the prior result exactly.
        missing = ("--labels", "unavailable.labels")
        self.call("pilot-substitution", alter(compare, ("--scope", "pilot"), missing), 250)
        changed = predictions("NC")
        changed["markets"][0]["geometry_digest"] = token("changed-geometry")
        save("geometry.predictions", changed)
        geometry = alter(compare, missing)
        geometry[geometry.index("matching.predictions")] = "geometry.predictions"
        self.call("geometry", geometry, 531)
        for field in ("date", "identity"):
            save(field + ".labels", cases.changed_release(field), cases.PINS[field])
            self.call(field, alter(compare, ("--labels", field + ".labels"),
                                   ("--labels-pin", cases.PINS[field])), 531)
        self.call("stale-pin", alter(compare, ("--review-pin", token("prior-archive"))), 530)
        self.call("same-order", alter(compare, ("--reordered-markets", "matching.markets"),
                                      ("--reordered-report", "matching.mirror")), 531)
        self.call("raw-swap", alter(compare, ("--reordered-report", "matching.mirror")), 531)

        for field in ("schedule", "draw", "fallback", "menu", "verdict"):
            saved = wire.parse(archived)
            review = saved["result"]["result"]
            if field == "schedule":
                review["policy"]["schedule_sha256"] = token("other-schedule")
            elif field == "draw":
                review["draws"][17]["indices"][0] = (review["draws"][17]["indices"][0] + 1) % 20
            elif field == "fallback":
                review["report"]["gate_outcome"]["fallback"]["withdrawn_outputs"].pop()
            elif field == "menu":
                review["supported_outputs"]["11"].append("scarcity_ranking")
            else:
                review["report"]["gate_outcome"] = review["sensitivity_outcome"]
            raw = save(field + ".review", saved)
            # Even a new digest for the edited copy cannot make it agree with the inputs.
            self.call(field, alter(compare, ("--check-review", field + ".review"), ("--review-pin", pin(raw))), 531)
        for field in ("raw-policy", "raw-draw", "raw-menu", "raw-verdict"):
            actual = wire.parse(self.outputs["matching-reverse-mirror"])
            comparison = actual["result"]["comparison"]
            if field == "raw-policy":
                comparison["sensitivity_policy"]["max_wrong_ub95_bps"] += 1
            elif field == "raw-draw":
                comparison["draws"][17][2] += 1
            elif field == "raw-menu":
                comparison["supported_outputs"]["11"].append("scarcity_ranking")
            else:
                comparison["report"]["gate_outcome"] = comparison["sensitivity_outcome"]
            save(field + ".mirror", actual)
            self.call(field, alter(compare, ("--reordered-report", field + ".mirror")), 531)

        self.call("recover", compare)
        if self.outputs["recover"] != self.outputs["matching-compare"]:
            raise ValueError("changed comparison after recovery")


def run():
    mirror = Path(os.environ["FWASTE_MIRROR"])
    if not mirror.is_absolute() or mirror.is_symlink() or not mirror.is_file() or not os.access(mirror, os.X_OK):
        raise ValueError("supply an absolute path to the installed mirror")
    before = pin(mirror.read_bytes())
    exercise = Challenge()
    source = Path.cwd()
    with tempfile.TemporaryDirectory(prefix="bd-233-", dir=os.environ.get("CARGO_TARGET_TMPDIR")) as work:
        try:
            os.chdir(work)
            Path("tools").symlink_to(ROOT / "tools", target_is_directory=True)
            Path("fwaste-mirror").symlink_to(mirror)
            for case in cases.RANKS:
                exercise.challenge(case)
        finally:
            os.chdir(source)
    if before != pin(mirror.read_bytes()):
        raise ValueError("installed mirror changed during the exercise")
    capture_steps(exercise.lines, exercise.outputs)


if __name__ == "__main__":
    if sys.argv[1:] != ["--synthetic"]:
        sys.exit("supply --synthetic for the diagnostic replay")
    try:
        run()
    except (ValueError, KeyError, IndexError, OSError, TypeError, RecursionError) as error:
        print(f"BD-233: {error}. Check the mirror and restore the synthetic inputs.", file=sys.stderr)
        sys.exit(8)

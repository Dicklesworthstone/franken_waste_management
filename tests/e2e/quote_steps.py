"""Relay complete BD-033 and BD-084a CLI runs. The Rust tests check each original response."""
import json
from pathlib import Path
import re
import shlex
import sys
import tomllib

sys.path.insert(0, str(Path(__file__).resolve().parent))
from step_log import parse_step, step_candidate


def card():
    offer = "quote special --profile"
    yield [(f"e124_{case}", f"{offer} e124_{case}.json", 0, None)
           for case in ("indeterminate", "again")]
    yield [(name, f"{offer} {name}.json", 3, code) for name, code in [
        ("unprofiled", 808), ("internalization_rate_objective", 174), ("local_kpi_objective", 185),
        ("mixed_bases", 122), ("unprofiled_next", 808)]]
    yield [("no_profile", "quote special", 2, None),
           ("absent_profile", f"{offer} absent.json", 5, None),
           ("site_at_m0", f"{offer} site_at_m0.json --site lf-01", 2, None)] + [
        (name, f"{offer} {name}.json", 2, None) for name in (
            "inexact_rate", "unknown_field", "wrong_format", "auf_reversed",
            "life_reversed", "no_years", "unknown_basis")]
    yield [(f"e124_{case}", f"{offer} e124_{case}.json", 0, None)
           for case in ("life_20_40", "life_8_13", "auf_035_045", "undiscounted")]
    yield [("quantity-claims", f"{offer} quantity-claims.json --plan", 0, None)]
    annual = "--annual-cy 1000000"
    at = f"{annual} --as-of 2025-12-31T23:59:59Z"
    yield [(name, f"{offer} {name}.json {at}{extra}", 0, None) for name, extra in (
        ("annual-tail", ""), ("annual-tail-plan", " --plan"),
        ("annual-rate", ""), ("annual-no-discount", ""))]
    yield [
        ("annual-corners", f"{offer} annual-corners.json {annual}", 0, None),
        *((f"annual-invalid-{i}", f"{offer} annual-invalid-{i}.json --annual-cy {value} --plan", 2, None)
          for i, value in enumerate(("0", "-1", "1e3", "'1 st'"))),
        ("annual-no-room", f"{offer} annual-no-room.json --annual-cy 100000", 6, 302),
        ("annual-no-room-plan", f"{offer} annual-no-room-plan.json --annual-cy 100000 --plan", 6, 302),
        ("annual-mixed-bases", f"{offer} annual-mixed-bases.json {annual}", 3, 122),
        ("annual-no-approval", f"{offer} annual-no-approval.json {annual}", 3, 808),
    ]


def authorization():
    digest = "sha256:" + "a" * 64
    commit = f"quote special --commit {digest} --profile p.json"
    sim = "--world sim --principal agent-approver"
    docs = "robot-docs units"

    def granted(file, cut="2026-12-03"):
        return f"{sim} --mandate {file}.json --as-of {cut}T00:00:00Z"

    worlds = [(f"read-in-{w}", f"--world {w} --principal auditor-1 {docs}", 0, None)
              for w in ("sim", "replay", "shadow", "reality")]
    worlds += [(f"refuse-simcommit-in-{w}", f"--world {w} --principal agent-1 {commit}", 7, 300)
               for w in ("shadow", "reality", "replay")]
    worlds += [(f"refuse-admin-{w}", f"--world {w} mandate grant", 7, 300) for w in ("shadow", "reality")]
    worlds += [(f"refuse-route-commit-{w}", f"--world {w} route rebalance --commit {digest}", 7, 300)
               for w in ("shadow", "reality")]
    yield worlds + [
        ("refuse-prepare-replay", "--world replay quote special --profile p.json", 7, 300),
        ("refuse-simcommit-no-mandate", f"{sim} {commit}", 7, 301),
        ("refuse-quarantined-mandate", f"{granted('quarantined')} {docs}", 7, 306),
        ("refuse-self-granted-mandate", f"{granted('self_granted')} {commit}", 7, 305),
        ("refuse-expired-mandate", f"{granted('expired')} {commit}", 7, 301),
        ("refuse-expired-mandate-backdated", f"{granted('expired', '2023-01-01')} {commit}", 7, 301),
        ("reject-unknown-world", f"--world mars {docs}", 2, None),
        ("reject-empty-principal", f"--principal '   ' {docs}", 2, None),
        ("reject-plan-and-commit", f"--plan --commit {digest} {docs}", 2, None),
        ("reject-missing-mandate-file", f"--mandate does-not-exist.json {docs}", 5, None),
        ("reject-malformed-mandate-json", f"--mandate malformed.json {docs}", 2, None),
        ("shadow-refusal-does-not-leak-mandate-path", f"--world shadow --mandate does-not-exist.json {commit}", 7, 300),
        ("reject-bad-commit-digest-format", f"{granted('valid_sim')} quote special --commit not-a-sha256 --profile p.json", 2, None),
        ("valid-sim-commit-passes-authz-and-stamps-plan-digest", f"{granted('valid_sim')} {commit}", 2, None),
    ]
    offer = "quote special --profile offer.json"
    yield [("quote-plan-missing", f"{offer} --plan", 5, None),
           ("quote-direct", offer, 0, None),
           ("quote-plan-preview", f"{offer} --plan", 0, None),
           ("quote-plan-unsupported-site", f"{offer} --plan --site unavailable", 2, None)]
    score = f"--commit {digest} forecast score --run missing-run --resolution absent-resolution.json"
    yield [(f"deny-resolution-before-files-{w}", f"--world {w} --mandate absent.json {score}", 7, 300)
           for w in ("replay", "shadow")] + [
        (f"deny-resolution-without-grant-{w}", f"--world {w} {score}", 7, 301) for w in ("sim", "reality")]


SUITES = {"BD-033": ("GATE-AUTH-01", authorization), "BD-084a": ("GATE-DECIDE-01", card)}


def remedies():
    source = Path(__file__).resolve().parents[2] / "registries/refusals.toml"
    with source.open("rb") as stream:
        rows = tomllib.load(stream)["refusal"]
    expected = {r["code"]: dict(kind=r["next"]["kind"], argv=r["next"].get("argv", []),
                                why=r["next"]["text"]) for r in rows}
    # The card cannot approve the profile. The generic screen command is an M1 verb.
    expected[808] = dict(kind="human", argv=[], why=(
        "Ask the authorized waste acceptance reviewer for a determination on this profile. "
        "Only if approved, enter the approval reference in determination and request a new quote. "
        "A quote cannot approve waste."))
    expected[302] = dict(kind="human", argv=[], why=(
        "Check the placed volume, remaining life and delivery dates. The full offer must fit every "
        "requested schedule. Do not price a partial delivery as the whole contract."))
    return expected


def valid_action(a):
    if not isinstance(a, dict) or set(a) != {"kind", "argv", "why"}:
        return False
    args = a["argv"]
    return (isinstance(a["why"], str) and bool(a["why"].strip()) and isinstance(args, list)
            and all(isinstance(s, str) for s in args)
            and (a["kind"] == "human" and not args or a["kind"] == "cmd" and args[:1] == ["fwaste"]))


def argv(command):
    return ["fwaste", *shlex.split(command)]


def checked(lines, bead, run):
    """Allow libtest to reorder tests. Require every call within each test in its original order."""
    if bead not in SUITES or not run.strip():
        raise ValueError("supply the suite and a nonempty run id")
    gate, suite = SUITES[bead]
    expected_actions = remedies()
    blocks = {part[0][0]: part for part in suite()}
    pending = iter(())
    output = []
    direct = None
    for line in lines:
        if not step_candidate(line):
            continue
        line = line.rstrip("\r\n")
        row = parse_step(line, bead)
        step = row.get("step")
        want = next(pending, None)
        if want is None:
            if not isinstance(step, str) or step not in blocks:
                raise ValueError(f"unexpected first step {step!r}")
            pending = iter(blocks.pop(step))
            want = next(pending)
        name, command, status, refusal = want
        digest = row.pop("envelope_digest", None)
        actions = row.pop("next_actions", None)
        if (row != dict(log="ADR-VER-04", bead=bead, gate=gate, run_id=run, step=name,
                        command=shlex.join(argv(command)), exit_code=status,
                        refusal_codes=[f"FWASTE-REF-{refusal}"] if refusal else [])
                or not isinstance(digest, str) or not re.fullmatch("sha256:[0-9a-f]{64}", digest)
                or not isinstance(actions, list) or not all(map(valid_action, actions))
                or (refusal and actions != [expected_actions[refusal]])):
            raise ValueError(f"check {name} command, status, digest and recovery")
        if name == "quote-direct":
            if len(actions) != 2 or any(a["kind"] != "human" for a in actions):
                raise ValueError("expected review and counteroffer")
            direct = actions
        if name == "quote-plan-preview" and actions != direct:
            raise ValueError("preparation changed the quote advice")
        if name.startswith("annual-") and status == 0:
            if actions != [dict(kind="human", argv=[], why=(
                    "Check the delivery dates, incumbent flow and cost coverage against the site records. "
                    "This timing comparison cannot authorize waste or certify a price."))]:
                raise ValueError(f"check the limits of the comparison on {name}")
        output.append(line)
    missing = next(pending, None)
    if missing or blocks:
        raise ValueError(f"missing step {missing[0] if missing else next(iter(blocks))}")
    return output


if __name__ == "__main__":
    try:
        if sys.argv[1:] == ["--calls"]:
            # Let the documentation gate parse every concrete invocation.
            print(json.dumps([(name, argv(command)) for _, suite in SUITES.values()
                              for block in suite() for name, command, _, _ in block]))
            sys.exit(0)
        if len(sys.argv) != 3:
            raise ValueError("expected a suite and its run id")
        print(*checked(sys.stdin, *sys.argv[1:]), sep="\n")
    except ValueError as exc:
        print(exc, file=sys.stderr)
        sys.exit(8)

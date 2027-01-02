"""Run the installed M0 consumer with no checkout or operator data in its working directory."""
import argparse
from datetime import datetime
import json
import os
from pathlib import Path
import shlex
import sys
import tempfile
from time import monotonic_ns
import uuid

sys.path.insert(0, str(Path(__file__).resolve().parent))
from offers import CASES, ROOT, canonical, check_trace, digest, e124, offers, prices, require
from replay import CUT, harness
from step_log import capture_steps

GATE = "GATE-SCOPE-02"
BUNDLE = "sha256:0e2f7af043cf8b565c4af7d622c55803ab35f109631f1111ccea4c6a685284dd"
CHANGED = "sha256:53097e4b1d41af27cad3a7407955d87b9a9a3c2eb4d5bfa071df3cb077cf640e"
GRANT = "density review.json"
PROFILE = "reviewed offer.json"
EXAMPLE = "fwaste:example/e124"
PACK = Path("wastedb/packs/waste-v1/bulk_density_by_state.tsv")
TABLE = "sha256:d91352c5e5790b2b72105fd75b2c1b5ed01cc89acd2cf7222503ecbe3de1135d"
CHECK = ["wastedb", "bundle", "check"]
CONVERT = ["units", "convert"]
SCHEMA = ["robot-docs", "schema", "--verb", "quote.special"]
PREVIEW = ["quote", "special", "--profile", EXAMPLE, "--plan"]
MASS = CONVERT + ["--from", "12.5 st", "--to", "t"]
DENSITY = CONVERT + ["--from", "133.5 kg", "--to", "m3 loose", "--density", "bd.msw.loose"]
CONTEXT = ["--world", "sim", "--principal", "reviewer", "--mandate", GRANT]
AS_OF = ["--as-of", CUT]
REFERENCE = CHECK + ["--reference"]


def action(args, why):
    return dict(kind="cmd" if args else "human", argv=["fwaste", *args] if args else [], why=why)


def reference(cut):
    return action(["--as-of", cut, *REFERENCE],
                  "Verify the packaged W0 reference and compare the configured pins. "
                  "Set FWASTE_WASTEDB_ROOT to the verified directory containing packs and sidecar before retrying.")


def orientation(cut):
    return [reference(cut),
            action(["robot-docs", "units", "--as-of", cut],
                   "Check the supported units and material states before retrying a conversion."),
            action(["robot-docs", "tour", "--as-of", cut],
                   "ProcurementPriority (heuristic): self-guided orientation to worlds, units, refusals, and schemas")]


def pinned():
    return action([*CONTEXT, *CONVERT, "--density", "bd.msw.loose", "--from", "133.5 kg",
                   "--pin", BUNDLE, "--to", "m3 loose", *AS_OF],
                  "Recheck the pins and read the same evidence at this cut.")


def visit(call, profiles):
    """A dry run proposes the inventory. During a live run only checked command vectors can execute."""
    triage = call("bare-triage", "triage", [], actions=orientation)
    commands = triage["next_actions"]
    for a, (name, verb) in zip(commands, (("reference", "wastedb.bundle.check"),
                                        ("units", "robot-docs.units"), ("tour", "robot-docs.tour")), strict=True):
        call(name, verb, a["argv"][1:])
    call("schema", "robot-docs.schema", SCHEMA + AS_OF)
    call("ambiguous", "units.convert", CONVERT + ["--from", "10 ton", "--to", "t"] + AS_OF, 3, 100, [
        action([], "Name the basis, st or t for mass, HHV or LHV for energy. For kt, confirm the basis "
               "and multiply the quantity by 1000 before entering st or t.")])
    call("short-tons", "units.convert", MASS + AS_OF)
    missing = call("missing-pack", "wastedb.bundle.check", AS_OF + CHECK, 8, 205, [reference(CUT)])
    recovery = missing["next_actions"][0]["argv"][1:]
    call("compare", "wastedb.bundle.check", recovery)
    call("extract", "wastedb.bundle.check", recovery + ["--out", "wastedb"])
    call("local", "wastedb.bundle.check", AS_OF + CHECK)
    read = AS_OF + CONTEXT + DENSITY
    preview = call("density-preview", "units.convert", read + ["--plan"], actions=[pinned()])
    saved = preview["next_actions"][0]["argv"][1:]
    call("pinned", "units.convert", saved)
    for name in ("example", "unapproved", "approved", "offer"):
        args = PREVIEW if name == "example" else ["quote", "special", "--profile", PROFILE]
        if name in ("approved", "unapproved"):
            args += ["--plan"]
        status, code = (3, 808) if name == "unapproved" else (0, None)
        call(name, "quote.special", args + AS_OF, status, code, prices.advice(json.loads(profiles[name]), status))
    call("swap", "wastedb.bundle.check", AS_OF + CHECK)
    call("same-answer", "units.convert", read)
    call("stale-pack", "units.convert", saved, 8, 513, [
        action([], "Restore the reviewed W0 bundle and sidecar matching --pin. "
               "Check the installation pins with the release owner before retrying.")])
    call("restored", "units.convert", saved)
    for name in CASES:
        call(name, "quote.special", ["quote", "special", "--profile", name + ".json", *AS_OF],
             actions=prices.advice(json.loads(profiles[name]), 0))


def change_density(path, *, restore):
    """Edit only the extracted table. The checkout need not contain a copy of W0."""
    require(path.is_file() and not path.is_symlink(), "expected a regular installed W0 file")
    before = path.read_bytes()
    old, new = b"\t593.3\tkg/m3\t", b"\t593.4\tkg/m3\t"
    if restore:
        old, new = new, old
    after = before.replace(old, new)
    require(before.count(old) == 1 and len(before) == len(after) and digest(before) != digest(after),
            "expected one same-length OCC substitution")
    require(digest(after if restore else before) == TABLE, "unexpected installed W0 file")
    path.write_bytes(after)


def prepare(name, profiles, replies):
    """Change only test-owned files, never files in an existing installation."""
    if name == "density-preview":
        Path(GRANT).write_bytes(canonical(dict(
            id="grant.w0", desk="disposal", world="sim", principal="reviewer", allowed_verbs=["units.convert"],
            exposure_limits=[], expires_at_secs=9007199254740991, granted_by="test-issuer",
            policy_id="fixture.policy", policy_quarantined=False)))
    elif name == "unapproved":
        Path(PROFILE).write_bytes(profiles[name])
    elif name == "approved":
        # The recovery is human. Restore the *synthetic* fixture's determination only.
        Path(PROFILE).write_bytes(replies["tour"]["result"]["examples"]["e124"]["text"].encode())
    elif name in ("swap", "restored"):
        change_density(PACK, restore=name == "restored")
    elif name in CASES:
        Path(name + ".json").write_bytes(profiles[name])


def check_result(name, env, raw, profiles, replies, duration):
    r = env["result"]
    if name == "bare-triage":
        require(duration <= 1000, "bare fwaste exceeded the one-second triage budget")
        require(r["wastedb"]["status"] == "unavailable_outside_workspace",
                "start in a directory without an installed pack in any ancestor")
        require([a["argv"] for a in r["ranked_next_actions"]] == [a["argv"] for a in env["next_actions"]],
                "triage rankings differ from the executable actions")
    elif name == "units":
        require(MASS in [a[1:] for a in r["examples"]] and DENSITY in [a[1:] for a in r["examples"]]
                and "ton" in r["refused_mass_spellings"], "unit documentation lost a conversion or ambiguity")
    elif name == "tour":
        require(r["topic"] == "tour" and all(["fwaste", *a] in [s["argv"] for s in r["steps"]]
                for a in (MASS, REFERENCE, SCHEMA, PREVIEW)), "the tour cannot find the units, pack or quote")
        example = r["examples"]["e124"]
        require(example == dict(name=EXAMPLE, scope="synthetic", sha256=digest(profiles["example"]),
                                text=profiles["example"].decode()), "unreviewed example in robot-docs")
    elif name == "schema":
        verb, = r["verbs"]
        require(verb["id"] == "quote.special" and verb["built"] is True and "--profile" in verb["command"],
                "quote schema is unavailable")
    elif name == "short-tons":
        require(r["representation"] == dict(kind="point", value=dict(
            amount="11.33980925", basis="as_stated", quantum="0.00000001", unit="t")), "wrong short ton")
    elif name in ("reference", "compare", "extract", "local", "swap"):
        require(r["binding_verified"] is True and r["bundle_digest"] == (CHANGED if name == "swap" else BUNDLE),
                "unexpected W0 release")
        if name in ("reference", "compare", "extract"):
            require(r["active_root_checked"] is False, "reference check claimed a local installation")
        if name == "swap":
            before = replies["local"]["result"]
            require(r["pack_root_digest"] != before["pack_root_digest"]
                    and r["sidecar_root_digest"] == before["sidecar_root_digest"], "wrong pack substitution")
    elif name == "density-preview":
        require(r["plan"] == dict(verbs=["units.convert"], admissions=[], effects=[], commit_supported=False,
                                  ready=True, expected_exit=0, expected_refusals=[], pin=BUNDLE)
                and "representation" not in r, "density preview must be read-only and pinned")
    elif name in ("pinned", "same-answer", "restored"):
        claim = r["density_claim"]
        require(claim["claim_id"] == "bd.msw.loose" and claim["density"]["amount"] == "133.5"
                and claim["bundle_digest"] == (CHANGED if name == "same-answer" else BUNDLE)
                and r["representation"] == dict(kind="point", value=dict(
                    amount="1", basis="loose", quantum="1", unit="m3")), "different prior or density conversion")
        if name != "pinned":
            old = replies["pinned"]["result"]
            require(dict(claim, bundle_digest=BUNDLE) == old["density_claim"]
                    and (name != "restored" or r == old), "the selected material or restored result changed")
    elif name in profiles:
        if name == "unapproved":
            prices.check_review(env)
            return
        e124.analyze(profiles[name], raw)
        require(("plan" in r) == (name in ("example", "approved"))
                and ("example" in r) == (name == "example"), "quote preview or example substitution")
        if name == "approved":
            packaged = replies["example"]["result"]
            require(dict(r, example=packaged["example"]) == packaged,
                    "approved fixture differs from the packaged example")
        if name == "offer":
            preview = replies["approved"]["result"]
            require(dict(r, plan=preview["plan"]) == preview, "file quote differs from the approved preview")
    elif name not in ("ambiguous", "missing-pack", "stale-pack"):
        raise ValueError("unrecognized installation step")


def inventory(run_id, *, binary=None, captured=None):
    """Share one execution order between the proposal, the consumer and the offline checker."""
    replies, lines, outputs, steps = {}, [], {}, []
    profiles = offers()
    live = binary is not None
    dry = not live and captured is None
    cut = "TRIAGE_UTC"

    def call(name, verb, args, status=0, refusal=None, actions=()):
        nonlocal cut
        command = shlex.join(["fwaste", *args])
        if live:
            prepare(name, profiles, replies)
            start = monotonic_ns()
            rc, raw, err, late = harness.run([str(binary), *args], 20, input_bytes=b"")
            duration = (monotonic_ns() - start + 999999) // 1000000
            require(not late and rc == status and not err, f"{name}: expected exit {status}, got {rc}")
        elif not dry:
            raw, duration = captured[name]
        if not dry:
            env, _ = harness.envelope_of(raw)
            require(env and raw == canonical(env) + b"\n", f"{name}: expected one canonical envelope")
            if name == "bare-triage":
                cut = env["as_of"]
                require(datetime.strptime(cut, "%Y-%m-%dT%H:%M:%SZ").isoformat() + "Z" == cut,
                        "triage must return a canonical UTC cut")
        next_actions = actions(cut) if callable(actions) else list(actions)
        codes = [f"FWASTE-REF-{refusal:03}"] if refusal else []
        row = dict(bead="BD-203", step=name, command=command, exit_code=status,
                   refusal_codes=codes, next_actions=next_actions)
        steps.append(dict(row, verb=verb))
        if dry:
            return row
        authorized = "--mandate" in args
        require(env["verb"] == verb and env["fmt"] == "FMT-ENV-1" and env["world"] == "sim"
                and env["determinism"] == "bitwise" and env["as_of"] == (cut if len(steps) <= 4 else CUT)
                and env["receipts"] == [] and env["plan_digest"] is None
                and env["principal"] == ("reviewer" if authorized else None)
                and env["mandate"] == ("grant.w0" if authorized else None)
                and set(env["no_claim"]) == e124.FLAGS and all(v is False for v in env["no_claim"].values())
                and (env["result"] is None) == bool(status) and harness.evidence(env) == (codes, next_actions)
                and not harness.status_error(env, status, codes), f"{name}: changed command outcome or recovery")
        if refusal:
            require(env["refusals"][0]["next"] == next_actions[0], f"{name}: refusal changed its remedy")
        check_result(name, env, raw, profiles, replies, duration)
        replies[name], outputs[name] = env, raw
        lines.append(canonical(dict(row, gate=GATE, log="ADR-VER-04", run_id=run_id,
                                    duration_ms=duration, envelope_digest=digest(raw))).decode())
        return env

    visit(call, profiles)
    return steps, lines, outputs


def installation_parent(preferred):
    # A worker can put TMPDIR below the synced checkout. Bare triage
    # searches its ancestors for either half of an existing W0 installation.
    for parent in (Path(preferred).resolve(), Path("/tmp").resolve()):
        if parent.is_dir() and not any(
                os.path.lexists(directory / "wastedb" / name)
                for directory in (parent, *parent.parents) for name in ("packs", "sidecar")):
            return parent
    raise ValueError("choose a temporary directory outside any W0 installation")


def installed(binary, run_id):
    """No inherited state paths, credentials or ambient W0 pins. Use a new, empty installation."""
    require(run_id.strip(), "empty run id")
    path = binary.resolve(strict=True)
    origin, environ = Path.cwd(), dict(os.environ)
    try:
        parent = installation_parent(tempfile.gettempdir())
        with tempfile.TemporaryDirectory(prefix="fwaste-install-", dir=parent) as root:
            os.chdir(root)
            for key in list(os.environ):
                if key.startswith(("FWASTE_", "XDG_")):
                    del os.environ[key]
            os.environ["HOME"] = root
            try:
                return inventory(run_id, binary=path)
            finally:
                os.chdir(origin)
    finally:
        os.environ.clear()
        os.environ.update(environ)


def registration():
    commands, _, _ = inventory("proposal")
    trace = check_trace.registration((ROOT / check_trace.PATH).read_bytes())
    return dict(id="e2e:bd-203", gate=GATE, milestone="M0", rung="SC", **{"class": "exit"},
                argv=["bash", "tests/e2e/bd-203/run.sh"], timeout_secs=2400,
                inputs=["registries/ka.toml", "registries/ka.lock", "registries/verbs.toml",
                        "tests/e2e/gate-decide-01-m0-arm/e124.json", "tests/e2e/bd-203/tour.py",
                        "tests/e2e/bd-203/offers.py", "tests/e2e/bd-203/relay.py", "tests/e2e/bd-238/replay.py",
                        "tools/decision_checks/e124.py", "tools/decision_checks/measurement.py",
                        "tests/e2e/harness.py", "tests/e2e/step_log.py",
                        "tests/e2e/bd-027/card_check.js", "tests/e2e/bd-027/check_trace.py", *trace["inputs"]],
                steps=commands + trace["steps"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_mutually_exclusive_group(required=True)
    modes.add_argument("--registration", action="store_true")
    modes.add_argument("--binary", type=Path, help="exercise only this installed CLI, without the ledger trace")
    modes.add_argument("--packet", type=Path, help=argparse.SUPPRESS)
    options = parser.parse_args()
    try:
        if options.registration:
            print(json.dumps(registration(), indent=2))
        else:
            _, records, payloads = installed(options.binary or options.packet,
                                            os.environ.get("FWASTE_E2E_RUN_ID", uuid.uuid4().hex))
            if options.packet:
                print(json.dumps(dict(registration=registration(), lines=records,
                                      outputs={k: v.decode() for k, v in payloads.items()})))
            else:
                capture_steps(records, payloads)
                print(*records, sep="\n")
    except (KeyError, IndexError, TypeError, ValueError, AttributeError, OSError) as exc:
        print(f"bd-203: {exc}. Check the installation and pinned examples, then rerun.", file=sys.stderr)
        sys.exit(8)

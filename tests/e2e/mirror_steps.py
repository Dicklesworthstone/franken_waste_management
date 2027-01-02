"""Shared native mirror invocation and checked ADR-VER-04 transcript."""
import hashlib
import json
import shlex
import time

import admission
from admission import canonical, require
import harness


def run_step(run, step, command, *, bead, expected=0, refusal=None, source=None, cause=None,
             mirror=True, inventory=None, timeout=900, evidence=None, originals=None, as_of=None, input_bytes=None):
    argv = list(map(str, command))
    start = time.monotonic()
    code, out, _, expired = harness.run(argv, timeout, input_bytes=input_bytes)
    elapsed = int((time.monotonic() - start) * 1000)
    if originals is not None:
        require(step not in originals, f"duplicate step {step}")
        originals[step] = out
    env, _ = harness.envelope_of(out)
    require(env and not expired and len(out.splitlines()) == 1, f"{step} incomplete output (exit {code})")
    codes, actions = harness.evidence(env)
    # Neither the snapshots envelope nor any HTTP metadata belongs in the transcript.
    gate = {"BD-001": "GATE-DATA-02", "BD-002": "GATE-DATA-02", "BD-004": "GATE-DATA-02",
            "BD-041": "GATE-TWIN-07", "BD-200": "GATE-DATA-05"}[bead]
    line = dict(log="ADR-VER-04", gate=gate, bead=bead, run_id=run, step=step,
                command=shlex.join(argv), exit_code=code, duration_ms=elapsed,
                envelope_digest="sha256:" + hashlib.sha256(out).hexdigest(),
                refusal_codes=codes, next_actions=actions)
    if inventory:
        line["staged"] = {key: inventory[key] for key in ("warc_sha256", "inventory_sha256", "responses", "bytes")}
    if evidence is not None:
        line["evidence"] = evidence
    print(json.dumps(line, separators=(",", ":")), flush=True)
    if not mirror and code != expected and len(codes) == len(actions) == 1:
        from payload import Refusal
        raise Refusal(int(codes[0][-3:]), code, env["refusals"][0]["why"], actions[0]["why"])
    require(code == expected and codes == ([f"FWASTE-REF-{refusal}"] if refusal else []),
            f"{step} unexpected exit {code} or refusals {codes}")
    if not mirror:
        return env
    if as_of is not None:
        require(env.get("as_of") == as_of, f"{step} wrong response clock")
    return check_reply(step, argv, env, out, code, actions, refusal, source, cause)


def check_reply(step, argv, env, out, code, actions, refusal, source, cause):
    """Apply the same operator checks live and to a captured worker response."""
    report = admission.check_context(env)
    verb = "mirror." + argv[1]
    require(env["fmt"] == "FMT-ENV-1" and env["verb"] == verb and env["ok"] is (code == 0)
            and type(env["exit"]) is int and env["exit"] == code and out == canonical(env) + b"\n",
            f"{step} envelope disagrees with command")
    if refusal:
        item = env["refusals"][0]
        rights_check = refusal in (250, 252) and verb in (
            "mirror.check-rights", "mirror.lint-rights", "mirror.export-catalog")
        unavailable = verb == "mirror.read" and refusal in (254, 256, 257)
        human = refusal in (208, 260, 511) or rights_check or unavailable
        require(env["result"] is None and item["exit"] == code and actions == [item["next"]]
                and actions[0]["why"].strip() and actions[0]["kind"] == ("human" if human else "cmd")
                and bool(actions[0]["argv"]) is not human,
                f"{step} refusal lacks recovery details")
        if unavailable:
            require("fwaste-mirror quarantine" in actions[0]["why"] and actions[0]["argv"] == []
                    and len(item["evidence"]) == 1 and item["evidence"][0].startswith("snapshot=snap:"),
                    f"{step} missing recovery for this snapshot")
        if rights_check:
            repair = "lint-rights" if verb == "mirror.export-catalog" else "check-rights"
            require("fwaste-mirror " + repair in actions[0]["why"] and actions[0]["argv"] == [],
                    f"{step} missing operator recovery")
            if verb == "mirror.export-catalog":
                require(len(item["evidence"]) == 1 and item["evidence"][0].startswith("source=")
                        and item["evidence"][0].removeprefix("source=").strip(),
                        f"{step} missing catalog source")
        if source:
            require(source in item["cause"] or any(source in s for s in item["evidence"]),
                    f"{step} refusal does not identify {source}")
        if cause:
            require(cause in item["cause"], f"{step} wrong failure mechanism")
    else:
        require(not actions and env["refusals"] == [], f"{step} unexpected recovery request")
    return report


def import_args(row, path, digest, count):
    # Native staged admission is exclusively T1. The isolated SWIS reader
    # supplies a private, byte-verified WARC and checks the returned digest.
    pins = ["--staged-sha256", digest, "--expected-responses", str(count)]
    if row["tier"] == "T3" and row["source"] == "ca.swis":
        pins = []
    return ["import-warc", "--source", row["source"], "--warc", path, "--tier", row["tier"],
            "--rights-ref", row["rights_ref"], "--parser", row["parser_version"],
            "--valid-from", row["valid_from"], "--known-from", row["known_from"],
            *(["--baseline-immutable"] if row["baseline_immutable"] else []), *pins]

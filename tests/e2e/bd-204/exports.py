"""Private local exports of two retained cards. No publication or ledger writes."""
import hashlib
import json
import os
from pathlib import Path

from owners import same, state
from state import require

FIELDS = ["remaining_capacity", "measured_on", "permit_records", "owner_and_operator_names",
          "comparison_with_federal_filing"]
GUARDS = dict(export_authorized=False, decision_grade=False, capacity_disclosure_claim=False, current_control_claim=False)
VERB = "twin.card.export"
ENVELOPE = {"as_of", "determinism", "exit", "fmt", "mandate", "next_actions", "no_claim", "ok", "plan_digest",
            "principal", "receipts", "refusals", "result", "verb", "world"}
NO_CLAIMS = {"billing_entitlement_determination", "capacity_disclosure_claim", "competition_law_clearance_claim",
             "emissions_report_claim", "engineering_signoff", "execution_authorized", "regulatory_compliance_claim",
             "waste_acceptance_determination"}
encode = state.state_cards.site_index.encode


def digest(raw):
    return "sha256:" + hashlib.sha256(raw).hexdigest()


def tons(s):
    if s is None:
        return None
    places = len(s.partition(".")[2])
    return dict(amount=s, quantum="0." + "0" * (places-1) + "1" if places else "1", unit="t", basis="as_disposed")


def card(index, cards, key, cut):
    """Build the allowlist from the two pinned inputs, with no access to the program's output."""
    known = state.at_cut(cards, cut)[key]
    sources = sorted({r["source"] for r in known["records"] + known["roles"]}) if known else []
    withheld = [dict(id=name, fields=FIELDS, release=cards["sources"][name]) for name in sources]
    require(all(w["release"]["captured_at"] <= cut for w in withheld), "source from a later admission")
    reporter = index["hh"][key]
    federal = {k: reporter[k] for k in ("capacity_source", "missing_years", "repeated_rows", "balance", "open_2023",
                                       "frs_id", "reported_parent", "dimension")}
    federal.update(
        basis=dict(mass="as_disposed", year="RY2023"),
        knowledge=dict(availability="reported_inputs" if reporter["cumulative_t"] is not None else "incomplete",
                       freshness="historical", consistency=reporter["balance"], visibility="internal_t1_lane",
                       estimation="conditional"),
        evidence={"reporter": "hh:" + key, "release": index["hh_sha256"], "class": "derived"},
        design_capacity=tons(reporter["capacity_t"]), cumulative=tons(reporter["cumulative_t"]),
        annual_2023=tons(reporter["annual_t"]),
        release=dict(source="epa.ghgrp_hh_tt", vintage="RY2023", warc_sha256=index["hh_sha256"],
                     last_page_at=index["hh_at"]))
    listings = [dict(id="lmop:" + k, record=v) for k, v in sorted(index["lmop"].items()) if v["ghgrp_id"] == key]
    return dict(format="fwaste-card-export-v1", scope=index["scope"], known_at=cut,
                site=dict(id="hh:" + key, place=reporter["place"]), federal=federal,
                listings=dict(records=listings, release=dict(source="epa.lmop", vintage="2024-09",
                              warc_sha256=index["lmop_sha256"], workbook_sha256=index["workbook_sha256"],
                              captured_at=index["lmop_at"])),
                state=dict(visibility="redacted", covered=reporter["place"]["state"] in cards["states"],
                           permitted_use=cards["use"], withheld=withheld), permitted_use=index["use"], **GUARDS)


def report(index, cards, pin, expected, path, preview):
    raw = encode(expected)
    export = dict(file=str(path), format=expected["format"], bytes=len(raw), digest=digest(raw), replaced=None,
                  site=expected["site"]["id"], withheld=expected["state"]["withheld"])
    data = dict(kind="report", scope=index["scope"], index_digest=state.INDEX_PIN,
                known_from=max(index["hh_at"], index["lmop_at"]), permitted_use=index["use"],
                hh=dict(vintage="RY2023", warc_sha256=index["hh_sha256"], last_page_at=index["hh_at"]),
                lmop=dict(release="2024-09", warc_sha256=index["lmop_sha256"],
                          workbook_sha256=index["workbook_sha256"], captured_at=index["lmop_at"]),
                state_file=dict(digest=pin, tier=cards["tier"], permitted_use=cards["use"], states=cards["states"]),
                **GUARDS)
    if preview:
        data["plan"] = dict(verbs=[VERB], effects=[], admissions=[], commit_supported=False, written=False,
                            out_pin="absent", export=export)
    else:
        data["export"] = export
    return data


def prepare(folder):
    """The local simulation grants cover only the verbs needed to test this read boundary."""
    require(folder.parent.resolve(strict=True) == Path("data").resolve(strict=True)
            and not Path("data").is_symlink(), "choose a new directory immediately under data/")
    folder.mkdir(mode=0o700)
    for label, verb in (("allow", VERB), ("deny", "site.show")):
        grant = dict(id="mandate." + label, desk="disposal", world="sim", principal="reviewer",
                     allowed_verbs=[verb], exposure_limits=[], expires_at_secs=4102444800,
                     granted_by="charter.lead", policy_id="policy.reader", policy_quarantined=False)
        with (folder / (label + ".json")).open("xb") as f:
            f.write(encode(grant))
    note = folder / "private-marker.txt"
    with note.open("xb") as f:
        f.write(b"review-note-do-not-disclose")
    return note


def snapshot(folder):
    found = {}
    for path in folder.iterdir():
        require(path.is_file() and not path.is_symlink(), "unreviewed export path")
        found[path.name] = digest(path.read_bytes())
    return found


def caller(folder, label):
    return ["fwaste", "--world", "sim", "--principal", "reviewer", "--mandate", str(folder / (label + ".json"))]


def reviewed(folder, files, site, dest, cut):
    flags = {**dict(zip(files[::2], files[1::2], strict=True)), "--out": str(dest), "--out-pin": "absent"}
    values = [word for pair in sorted(flags.items()) for word in pair]
    return [*caller(folder, "allow"), "twin", "card", "export", site, *values, "--as-of", cut]


def check_reply(env, label, cut, expected, dest, action=None):
    require(env.keys() == ENVELOPE and env["determinism"] == "bitwise", "unexpected export fields")
    same(env["no_claim"], dict.fromkeys(NO_CLAIMS, False), "unsupported claim")
    require(env["fmt"] == "FMT-ENV-1" and env["verb"] == VERB and env["world"] == "sim"
            and env["principal"] == "reviewer" and env["mandate"] == "mandate." + label
            and env["as_of"] == cut and env["plan_digest"] is None and env["receipts"] == [], "wrong export context")
    same(env["result"], expected, "export response")
    text = json.dumps(env, ensure_ascii=False)
    require("review-note-do-not-disclose" not in text and "private-marker" not in text, "private note in a reply")
    if expected is None:
        require(dest.name not in text, "filename in a refused reply")
    commands = [a["argv"] for a in env["next_actions"] if a["kind"] == "cmd"]
    if label == "allow":
        same(commands, [action] if action else [], "write escaped the preview or the local grant")
        require(not action or env["next_actions"][0]["argv"] == action, "wrong first command")
    else:
        require(all(a == ["fwaste", "mandate", "show"] for a in commands), "unexpected denied command")
    require(all(not a["argv"] for a in env["next_actions"] if a["kind"] == "human"), "hidden arguments")


class DiagnosticChange(ValueError):
    """Report the operation, never a raw response, reporter or destination."""


def check_diagnostics(previous, tag, env):
    # The caller already checked the site-specific file and command arguments.
    # Keep the entire refusal and the order, type and wording of every remedy.
    cues = [env["refusals"], [(a["kind"], a["why"]) for a in env["next_actions"]]]
    try:
        same(cues, previous.setdefault(tag, cues), "site-specific export diagnostic")
    except ValueError:
        raise DiagnosticChange(
            f"Export diagnostics differed at {tag}. Check the refusal and next actions for "
            "reporter or file details before repeating the run in a new private directory."
        ) from None


def exercise(folder, index, cards, files, run, sites, cuts):
    note = prepare(folder)
    pin = files[7]
    initial = snapshot(folder)
    diagnostics = {}
    for key in sites:
        site = "hh:" + key
        for i, cut in enumerate(cuts):
            label = f"export-{key}-{i}"
            expected = card(index, cards, key, cut)
            dest = folder / f"inspector's {key}-{i}.json"
            write = reviewed(folder, files, site, dest, cut)

            def ask(tag, grant, path, code, refusal=None, *, preview=False, follow=False):
                argv = [*caller(folder, grant), "twin", "card", "export", site, "--out", str(path),
                        *files, "--as-of", cut]
                if preview:
                    argv.append("--plan")
                if follow:
                    argv = write
                wanted = None if code else report(index, cards, pin, expected, path, preview)

                def verify(env):
                    check_reply(env, grant, cut, wanted, path, write if preview and code == 0 else None)
                    check_diagnostics(diagnostics, tag, env)

                return run(label + "-" + tag, argv, code, refusal, verify=verify)

            for form, preview in (("plan", True), ("direct", False)):
                ask("denied-" + form, "deny", dest, 7, "301", preview=preview)
                same(snapshot(folder), initial, "denial changed local files")
                ask("note-" + form, "allow", note, 2, preview=preview)
                same(snapshot(folder), initial, "standing note changed")
            _, actions = ask("preview", "allow", dest, 0, preview=True)
            same(snapshot(folder), initial, "preview changed local files")
            # Execute only the verified next action, including its missing-destination pin.
            write = actions[0]["argv"]
            ask("write", "allow", dest, 0, follow=True)
            require(dest.read_bytes() == encode(expected), "noncanonical or unreviewed card fields")
            if os.name == "posix":
                require(dest.stat().st_mode & 0o077 == 0, "site export grants access outside its owner")
            initial[dest.name] = digest(encode(expected))
            same(snapshot(folder), initial, "additional export artifact")
            ask("stale", "allow", dest, 8, "530", follow=True)
            same(snapshot(folder), initial, "repeat of a stale write changed the destination")
    return len(sites) * len(cuts)

"""Exercise the existing release checks in a dedicated checkout. Keep the two outputs."""

import json
import os
import re
import subprocess
import sys
from hashlib import sha256
from pathlib import Path
from uuid import uuid4

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
WEB = REPO / "web"
sys.path[:0] = [str(HERE), str(REPO / "tools/decision_checks")]
from e124 import FLAGS
from kit import DECISION, HEX, MACHINE, Kit, SelectionError, regular, require

CUT = "2026-01-01T00:00:00Z"
NEGATIVE = {
    "missing": (253, "both site engines are missing", "Restore the selected decision and machine files in a fresh checkout."),
    "crossed": (530, "machine script and module do not match", "Restore landfill.js and landfill.wasm from the same approved build."),
    "stale": (530, "decision sources changed", "Rebuild with bun run wasm and check the source revision."),
    "unlisted": (530, "unlisted public data", "Restore only the four reviewed federal files from the extractor."),
}
FEDERAL = ("fleet.json.br", "flown.json.br", "rain.bin.br", "terrain.bin.br")
ELAPSED = rb"\[\d+(?:\.\d+)?(?:ms|s)\]"


def need(key):
    value = os.environ.get(key)
    if not value:
        raise FileNotFoundError(key)
    return value


def selected():
    return Kit(need("FWASTE_SITE_KIT"), need("FWASTE_SITE_MANIFEST_SHA256"))


def read_report(raw):
    def distinct(pairs):
        result = dict(pairs)
        require(len(result) == len(pairs), "Repeated field in a build record.")
        return result

    try:
        return json.loads(raw, object_pairs_hook=distinct)
    except (json.JSONDecodeError, UnicodeError, RecursionError) as exc:
        raise SelectionError("Invalid build record.") from exc


def bun(*args, timeout=180, status=0, cwd=WEB):
    run = subprocess.run(["bun", *args], cwd=cwd, stdin=subprocess.DEVNULL, timeout=timeout,
                         capture_output=True, check=False)
    require(run.returncode == status, "Unexpected Bun exit. Check the frozen installation and the named step.")
    return run.stdout, run.stderr


def git(*args, cwd=REPO):
    env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
    env.update(GIT_ALLOW_PROTOCOL="file", GIT_NO_LAZY_FETCH="1", GIT_TERMINAL_PROMPT="0")
    return subprocess.check_output(["git", "--no-replace-objects", *args], cwd=cwd, env=env,
                                   timeout=180, stderr=subprocess.DEVNULL).strip()


def public_source(repo, work):
    """The runner's full checkout contains tracked .mor research. Never give that tree to Bun."""
    for path in (repo / "data", repo.parent / "frankensim", repo / "web/engine", repo / "web/aerial",
                 repo / "web/media/share/plan", repo / "web/out", repo / "web/node_modules"):
        require(not os.path.lexists(path), "Use a fresh checkout with no sibling or ignored assets.")
    require(not git("status", "--porcelain", cwd=repo) and not git("ls-files", "--others", "-z", cwd=repo),
            "The builder needs a clean checkout without local files.")
    revision = git("rev-parse", "HEAD", cwd=repo)
    dest = work / "source"
    require(not os.path.lexists(dest), "Use a new build directory.")
    git("clone", "--sparse", "--local", "--no-hardlinks", "--no-tags", str(repo), str(dest), cwd=work)
    git("sparse-checkout", "set", "--cone", "web", "crates", "docs", "registries", "tests/e2e",
        "tools/decision_checks", cwd=dest)
    require(git("rev-parse", "HEAD", cwd=dest) == revision == git("rev-parse", "HEAD", cwd=repo)
            and not git("status", "--porcelain", cwd=dest)
            and not git("ls-files", "--others", "-z", cwd=dest), "Public source revision changed.")
    for path in (dest / ".mor", dest / "data", dest.parent / "frankensim"):
        require(not os.path.lexists(path), "Public builds must be isolated from research inputs.")
    # page.test.ts compares the public inventory with both committed descriptions.
    for document in ("README.md", "docs/us-waste-twin.md"):
        require(regular(dest, document), "Missing public inventory documentation.")
    return dest, revision.decode("ascii")


def engine_records(kit):
    """Bind each selected program to its record before the first checkout."""
    source = read_report(kit.read("decision/engine.json"))
    require(source["engine"]["file"] == "engine.wasm"
            and source["engine"]["sha256"] == kit.files["decision/engine.wasm"], "Crossed decision pair.")
    require(re.fullmatch("[a-f0-9]{40}", source["revision"]) and re.fullmatch(HEX, source["build"]["inputs"]),
            "Missing decision revision or build digest.")
    machine = read_report(kit.read("machine/landfill.json"))
    for file in ("landfill.js", "landfill.wasm"):
        require(machine["files"][file] == kit.files[f"machine/{file}"], "Crossed machine pair.")
    return source


def inputs(work):
    kit = selected()
    aerial = need("FWASTE_AERIAL_SHA256")
    require(re.fullmatch(HEX, aerial), "Supply the separate aerial selection.")
    kit.check_aerial(aerial)
    require(not kit.root.is_relative_to(REPO), "Keep the selected kit outside the checkout.")
    source = engine_records(kit)
    kit.check()
    repo, revision = public_source(REPO, work)
    web = repo / "web"
    require({p.name for p in (web / "data").iterdir()} == set(FEDERAL), "Unexpected public inputs.")
    federal = {name: sha256(regular(web, "data/" + name)).hexdigest() for name in FEDERAL}
    packages = {name: sha256(regular(web, name)).hexdigest() for name in ("package.json", "bun.lock")}
    bun("install", "--frozen-lockfile", timeout=600, cwd=web)
    return {
        "revision": revision, "kit": kit.pin, "count": len(kit.files),
        "aerial": aerial, "federal": federal, "packages": packages, "decisionRevision": source["revision"],
        "inputs": source["build"]["inputs"], "engines": {n: kit.files[n] for n in DECISION + MACHINE},
    }


def reject(name, work):
    if name == "missing":
        out, _ = bun("src/engines.ts", status=1)
        require(b"engine/engine.wasm is missing" in out and b"engine/landfill.js and landfill.wasm" in out
                and b"bun run wasm" in out and b"restore-landfill" in out, "Expected both engine remedies.")
        return
    folder = work / name
    folder.mkdir(mode=0o700)
    kit = selected()
    if name == "crossed":
        for path in MACHINE:
            origin = "decision/engine.wasm" if path.endswith(".wasm") else path
            kit.stage(origin, folder / Path(path).name)
        _, err = bun("src/engines.ts", "restore-landfill", str(folder), status=1)
        require(b"landfill.wasm is not what landfill.json records" in err
                and not os.path.lexists(WEB / "engine"), "The crossed pair did not fail before installation.")
    elif name == "stale":
        kit.stage("decision/engine.wasm", folder / "engine.wasm")
        record = read_report(kit.read("decision/engine.json"))
        record["sources"]["Cargo.lock"] = sha256(b"earlier lock").hexdigest()
        with (folder / "engine.json").open("x") as f:
            json.dump(record, f)
        out, _ = bun("-e", 'import {problems} from "./src/engines";'
                     'console.log(JSON.stringify(problems(process.cwd()+"/..", process.argv[1],'
                     '{machine:false,release:true})))', str(folder))
        require(any("built from other sources" in row["what"] and "Cargo.lock" in row["what"]
                    for row in read_report(out)), "Old decision inputs passed.")
    elif name == "unlisted":
        for file in FEDERAL:
            with (folder / file).open("xb") as f:
                f.write(regular(WEB, "data/" + file))
        marker = "DENIED" + uuid4().hex
        with (folder / (marker + ".json")).open("x") as f:
            json.dump({"synthetic": marker}, f)
        out, err = bun("-e", 'import {checkExtract} from "./src/release"; checkExtract(process.argv[1])',
                       str(folder), status=1)
        require(b"Use only the four regular files" in err and marker.encode() not in out + err,
                "The release filter accepted an unknown record or disclosed its name.")
    else:
        raise ValueError("Unexpected negative control.")


def recover(work):
    kit = selected()
    engine = WEB / "engine"
    machine = work / "machine"
    machine.mkdir(mode=0o700)
    for name in MACHINE:
        kit.stage(name, machine / Path(name).name)
    engine.mkdir(mode=0o700)
    for name in DECISION:
        kit.stage(name, engine / Path(name).name)
    raw, _ = bun("src/engines.ts", "restore-landfill", str(machine))
    out, _ = bun("src/engines.ts")
    require(b"Decision sources match the build commit" in out, "Production source check unavailable.")
    return read_report(raw)


def pictures():
    kit = selected()
    kit.check_aerial(need("FWASTE_AERIAL_SHA256"))
    require((WEB / "media/share").resolve(strict=True) == WEB / "media/share", "Linked image parent.")
    (WEB / "aerial").mkdir()
    (WEB / "media/share/plan").mkdir()
    for name in kit.files:
        if name.startswith("illustrated/"):
            kit.stage(name, WEB / name.removeprefix("illustrated/"))
    raw, _ = bun("src/site-proof.ts", "--aerial")
    report = read_report(raw)
    require(report["images"]["sha256"] == need("FWASTE_AERIAL_SHA256"), "Different aerial selection.")
    return report


def suite_passes(lines, test_files):
    """A result belongs to the preceding file. Bun repeats the sole skip in the summary."""
    markers = [i for i, line in enumerate(lines) if line in (b"1 test skipped:", b"1 tests skipped:")]
    require(len(markers) == 1, "Expected one skipped-test summary.")
    summary = markers[0]
    skip = b"(skip) the model stands where FrankenSim's machine puts it"
    timing = re.compile(rb" " + ELAPSED + rb"$")
    files = {}
    current = None
    passed, skipped, repeated = [], [], []
    for i, line in enumerate(lines):
        if line.startswith(b"src/") and line.endswith(b":"):
            current = line[:-1]
            require(i < summary and current in test_files and current not in files, "Unexpected web test file.")
            files[current] = False
        elif line.startswith(b"(fail) "):
            raise SelectionError("The web test log contains a failure.")
        elif line.startswith((b"(pass) ", b"(skip) ")):
            if i > summary:
                repeated.append(line)
                continue
            require(current is not None, "Web test result without a file.")
            files[current] = True
            if line.startswith(b"(skip) "):
                skipped.append(line)
            else:
                passed.append(timing.sub(b"", line[7:].rstrip()).strip())
    require(files and files.keys() == test_files and all(files.values()), "Expected results for each web test file.")
    require(skipped == repeated == [skip], "Unexpected skipped test or summary.")
    require(all(passed) and len(passed) == len(set(passed)), "Empty or repeated web test name.")
    return len(passed)


def suite_counts(raw, test_files):
    """Check a new run. Older captures retain the minimum for their edition in fwaste-verify."""
    report = {}
    for field in ("pass", "skip", "fail"):
        matches = re.findall(rf"^ *(\d+) {field}$".encode(), raw, flags=re.MULTILINE)
        require(len(matches) == 1 and len(matches[0]) <= len(str(len(raw))), "Missing or ambiguous test summary.")
        report[field] = int(matches[0])
    lines = raw.splitlines()
    require(report["pass"] == suite_passes(lines, test_files) and report["pass"] >= 440
            and report["skip"] == 1 and not report["fail"], "Unexpected test coverage.")
    # A truncated log can contain all three counters. Check Bun's final line separately.
    totals = [line for line in lines if line.startswith(b"Ran ")]
    expected = f"Ran {sum(report.values())} tests across {len(test_files)} files. ".encode()
    require(totals == [lines[-1]] and re.fullmatch(re.escape(expected) + ELAPSED, lines[-1]),
            "Missing or inconsistent final test totals.")
    return report


def tests(work):
    with (work / "web-tests.log").open("xb") as log:
        result = subprocess.run(["bun", "run", "test"], cwd=WEB, stdin=subprocess.DEVNULL, stdout=log,
                                stderr=subprocess.STDOUT, timeout=5100, check=False)
    require(result.returncode == 0, "Read web-tests.log for the failing type check or test.")
    raw = (work / "web-tests.log").read_bytes()
    test_files = {p.relative_to(WEB).as_posix().encode() for p in (WEB / "src").rglob("*.test.ts")}
    report = suite_counts(raw, test_files)
    require(not git("status", "--porcelain"), "Source checkout changed during the public rebuild.")
    return dict(report, log_sha256=sha256(raw).hexdigest(), revision=git("rev-parse", "HEAD").decode("ascii"))


def refusal(code, cause, remedy):
    status = 5 if code == 253 else 8
    action = {"kind": "human", "argv": [], "why": remedy}
    reason = {"code": f"FWASTE-REF-{code:03d}", "exit": status, "cause": cause,
              "next": action, "retry": "after_correction", "evidence": []}
    print(json.dumps({
        "fmt": "FMT-ENV-1", "verb": "site.rebuild", "world": "replay", "as_of": CUT, "ok": False, "exit": status,
        "principal": None, "mandate": None, "determinism": "bitwise", "plan_digest": None, "receipts": [],
        "result": None, "refusals": [reason], "next_actions": [action], "no_claim": dict.fromkeys(FLAGS, False),
    }, sort_keys=True, allow_nan=False))
    return status


def step(name):
    try:
        work = Path(need("FWASTE_SITE_WORK"))
        require(work.is_absolute() and work.resolve(strict=True) == work and work.name.startswith("site-check.")
                and not work.is_relative_to(REPO), "Use a dedicated build checkout and a separate output volume.")
        require(os.environ.get("FWASTE_RELEASE") == "1", "The production checks must be enabled.")
        if name in NEGATIVE:
            reject(name, work)
            return refusal(*NEGATIVE[name])
        if name == "inputs":
            result = inputs(work)
        elif name == "recover":
            result = recover(work)
        elif name == "pictures":
            result = pictures()
        elif name == "tests":
            result = tests(work)
        else:
            return 2
    except FileNotFoundError:
        return refusal(253, "missing public build input or tool",
                       "Check the clean checkout, Bun, the selected release kit and both independently supplied digests.")
    except SelectionError as error:
        return refusal(531, str(error), "Check the release inputs and rerun in a new checkout.")
    except (KeyError, TypeError, ValueError, OSError, subprocess.SubprocessError):
        return refusal(531, "failed public rebuild check", "Check the source revision, files and tools in a fresh checkout.")
    print(json.dumps(result, sort_keys=True, allow_nan=False))
    return 0


if __name__ == "__main__":
    sys.exit(step(sys.argv[1]))

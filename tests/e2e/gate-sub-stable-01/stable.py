"""Inspect the locked dependency graphs and Cargo's actual workspace build output."""
from pathlib import Path
import json
import re
import subprocess
import sys
import tomllib

ROOT = Path(__file__).resolve().parents[3]


def call(argv, timeout=180):
    command = subprocess.run(argv, cwd=ROOT, capture_output=True, timeout=timeout)
    if command.returncode:
        sys.stderr.buffer.write(command.stderr[-2000:])
        raise ValueError(f"{' '.join(argv)} returned {command.returncode}")
    return command.stdout


def check_graph(graph, name, pin):
    """A lockfile alone does not show which packages are in the resolved graph."""
    nodes = {n["id"]: n for n in graph["resolve"]["nodes"]}
    packages = {p["id"]: p for p in graph["packages"]}
    if nodes.keys() - packages.keys():
        raise ValueError(f"{name}: missing package identities")
    ids = [ident for ident in nodes if packages[ident]["name"] == "asupersync"]
    if len(ids) != 1:
        raise ValueError(f"{name}: expected one asupersync package id, got {ids}")
    runtime, = ids
    if name == "main":
        users = [ident for ident, node in nodes.items() if runtime in node["dependencies"]]
        if (packages[runtime]["version"] != pin or len(users) != 1
                or users[0] not in graph["workspace_members"]
                or packages[users[0]]["name"] != "fwaste-runtime"):
            raise ValueError(f"main: expected fwaste-runtime alone to depend on asupersync {pin}, got {runtime}, {users}")
    return runtime


def metadata():
    compiler = call(["rustc", "-vV"]).decode("utf-8")
    if not re.search(r"(?m)^release: \d+\.\d+\.\d+$", compiler):
        raise ValueError("the selected compiler is not a stable release")
    scope = tomllib.loads((ROOT / "registries/scope.toml").read_text("utf-8"))
    version, = [p["version"] for p in scope["dependency"] if p["name"] == "asupersync"]
    if not re.fullmatch(r"=\d+\.\d+\.\d+", version):
        raise ValueError("expected one exact asupersync pin")
    result = {}
    for closure in scope["closure"]:
        name, manifest = closure["name"], closure["manifest"]
        if name not in ("main", "ingest") and not (ROOT / manifest).exists():
            continue
        args = ["cargo", "metadata", "--locked", "--format-version", "1", "--manifest-path", manifest]
        try:
            graph = json.loads(call(args + ["--offline"]))
        except ValueError:
            graph = json.loads(call(args))
        if Path(graph["workspace_root"]).resolve() != (ROOT / manifest).parent.resolve():
            raise ValueError(f"{name}: Cargo chose another workspace")
        result[name] = check_graph(graph, name, version[1:])
    if not {"main", "ingest"} <= result.keys():
        raise ValueError("both the main and ingest workspaces are required")
    return {"compiler": compiler.splitlines()[0], "runtime": result}


def artifacts(data):
    outputs = set()
    finished = False
    for line in data.splitlines():
        message = json.loads(line)
        if finished:
            raise ValueError("unexpected build message after build-finished")
        if message["reason"] == "build-finished":
            if message["success"] is not True:
                raise ValueError("the workspace failed to build")
            finished = True
        elif message["reason"] == "compiler-artifact":
            target = message["target"]
            if "bin" in target["kind"] and message["executable"] and not message["profile"]["test"]:
                outputs.add(target["name"])
    expected = {"fwaste", "fwaste-verify", "fwaste-gaterun", "fwaste-sealer", "xtask"}
    if not finished or not expected <= outputs:
        raise ValueError(f"missing build-finished or workspace binaries {sorted(expected - outputs)}")
    return {"binaries": sorted(outputs)}


def main():
    if sys.argv[1:] == ["metadata"]:
        result = metadata()
    elif sys.argv[1:] == ["build"]:
        result = artifacts(call(["cargo", "build", "--locked", "--workspace", "-j", "1",
                                 "--message-format", "json"], timeout=3600))
    else:
        raise ValueError("choose metadata or build")
    print(json.dumps(result, sort_keys=True))


if __name__ == "__main__":
    try:
        main()
    except (KeyError, TypeError, ValueError, OSError, subprocess.TimeoutExpired) as error:
        sys.exit(f"check the stable toolchain and locked Cargo outputs: {error}")

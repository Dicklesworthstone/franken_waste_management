"""Reopen a retained edition with code selected from the trusted local repository."""
import io
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

import atlas_release as atlas

RETRY = ("Withhold this view. Check the approved full reader commit, Python version, saved release "
         "digest and CURRENT receipt against the separate installation record. Keep both editions.")
SOURCE = Path(__file__).resolve().parents[2]
MODULES = ("tools/decision_checks", "tools/week1_capture")


def check(ok, why):
    if not ok:
        raise atlas.payload.Refusal(531, 8, why, RETRY)


def git(*args, data=b""):
    # Do not let a shell setting redirect this lookup to an archive's repository.
    database = SOURCE / ".git"
    if database.is_symlink() or not database.is_dir():
        raise atlas.payload.Refusal(253, 5, "expected the trusted repository's own .git directory", RETRY)
    env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
    env.update(GIT_NO_LAZY_FETCH="1", GIT_ALLOW_PROTOCOL="", GIT_TERMINAL_PROMPT="0")
    try:
        return subprocess.run(
            ["git", "--no-replace-objects", "--git-dir", str(database), *args], cwd=SOURCE, env=env, timeout=30,
            input=data, check=True, stdout=subprocess.PIPE,
        ).stdout
    except (OSError, subprocess.SubprocessError) as exc:
        raise atlas.payload.Refusal(253, 5, "trusted reader unavailable in local Git objects", RETRY) from exc


def read_blobs(oids):
    # Git must read every ID before writing any blobs. With --batch the
    # parent writing IDs and Git writing a large response can both block
    # in write(), outside the subprocess timeout. Flush once, at the end.
    requests = b"".join(b"contents " + oid + b"\n" for oid in oids)
    return git("cat-file", "--batch-command", "--buffer", data=requests + b"flush\n")


def export_reader(parent, revision):
    """Read ordinary blobs directly. No filters, checkout, network, imported cache or archive scripts."""
    check(re.fullmatch("[0-9a-f]{40}", revision), "supply the full reader commit")
    check(git("cat-file", "-t", revision) == b"commit\n", "expected a reader commit")
    records = git("ls-tree", "-rz", revision, "--", *MODULES)
    files = {}
    for row in records.split(b"\0"):
        if not row:
            continue
        info, name = row.split(b"\t", 1)
        mode, kind, oid = info.split()
        path = Path(name.decode("utf-8"))
        check(mode in (b"100644", b"100755") and kind == b"blob"
              and str(path.parent) in MODULES and path.suffix not in (".pyc", ".pyo"),
              "unexpected path or linked object in reader")
        files[path] = oid
    check(Path("tools/decision_checks/atlas_release.py") in files, "missing release reader")
    stream = io.BytesIO(read_blobs(files.values()))
    # Every import root is private and new. A saved edition can never contribute modules.
    directory = Path(tempfile.mkdtemp(prefix="approved-reader.", dir=parent))
    for sub in MODULES:
        (directory / sub).mkdir(mode=0o700, parents=True)
    for path, expected in files.items():
        oid, kind, size = stream.readline().split()
        check(oid == expected and kind == b"blob", "wrong object in reader")
        raw = stream.read(int(size))
        check(len(raw) == int(size) and stream.read(1) == b"\n", "incomplete reader")
        with (directory / path).open("xb") as target:
            target.write(raw)
    check(not stream.read(1), "unexpected reader objects")
    return directory


# Run only the selected reader in a fresh interpreter. Neither this process's
# imported evaluators nor packages installed on the user's machine can leak in.
VERIFY = """
from pathlib import Path
import sys
sys.path.insert(0, str(Path('tools/decision_checks').resolve(strict=True)))
import atlas_release as release
root, expected = Path(sys.argv[1]), sys.argv[2]
def check():
    manifest = release.inspect(root, expected)
    release.verify_software(manifest, root / 'releases' / expected)
    return expected
raise SystemExit(release.payload.run(check))
"""


def verify_reader(directory, root, expected):
    try:
        result = subprocess.run(
            [sys.executable, "-I", "-B", "-S", "-c", VERIFY, str(root), expected],
            cwd=directory, timeout=300, check=False, stdout=subprocess.PIPE,
        )
    except (OSError, subprocess.SubprocessError) as exc:
        raise atlas.payload.Refusal(531, 8, "could not run the recorded reader", RETRY) from exc
    if result.returncode:
        # Preserve the reader's diagnostic without returning any URL on failure.
        print(result.stdout.decode("utf-8", errors="replace").strip(), file=sys.stderr)
    check(result.returncode == 0 and result.stdout == b'"' + expected.encode() + b'"\n',
          "reader did not verify this edition")


def reopen(workspace, revision, expected, receipt=None):
    """Return a digest-specific SNAPSHOT, never an unverified or movable CURRENT URL."""
    root = workspace.resolve() / "data/atlas"
    check(not root.parent.is_symlink() and not root.is_symlink(), "linked atlas store")
    check(re.fullmatch(atlas.HEX, expected), "supply the recorded release digest")
    path = receipt if receipt is not None else root / "installed.receipt"
    saved, raw = atlas.read_receipt(root, path)
    if saved["release"] != expected or (receipt is None and atlas.current(root) != expected):
        raise atlas.payload.Refusal(530, 8, "different saved release", RETRY)
    before = atlas.snapshot_state(root, expected)
    manifest = atlas.check_saved_snapshot(workspace, root, saved)
    directory = export_reader(root.parent, revision)
    verify_reader(directory, root, expected)
    atlas.unchanged(root, expected, before)
    if atlas.read_receipt(root, path)[1] != raw or (receipt is None and atlas.current(root) != expected):
        raise atlas.payload.Refusal(530, 8, "receipt or selection changed while opening the atlas", RETRY)
    entry = root / "releases" / expected / "index.html"
    return {
        "edition": atlas.edition_label(entry), "url": entry.as_uri(), "release": expected,
        "reader": revision, "reader_directory": str(directory), "python": sys.version.split()[0],
        "selection": manifest.get("selection"), "views": {k: v["pin"] for k, v in manifest["views"].items()},
        "export_authorized": False,
    }

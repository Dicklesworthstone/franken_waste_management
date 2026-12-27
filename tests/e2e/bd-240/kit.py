"""Read only reviewed site inputs. Never use the supplied names as a list of shell commands."""

import json
import os
import re
import stat
from hashlib import sha256
from pathlib import Path

DECISION = ("decision/engine.json", "decision/engine.wasm")
MACHINE = ("machine/landfill.json", "machine/landfill.js", "machine/landfill.wasm")
# Match the five identifier forms and the eight shared files in web/src/data.ts.
# The separate aerial pin binds these names to the selected sites and bytes.
AERIAL = (r"illustrated/aerial/(?:(?:[LDT]?[0-9]+|R[A-Z0-9]+)\.(?:ground|webp|trees)"
          r"|nation\.(?:ground|webp|json)|nation-small\.webp|flown-(?:before|after)\.ground|flown\.(?:webp|trees))")
CARD = r"illustrated/media/share/plan/[a-z0-9-]+\.jpg"
HEX = r"[a-f0-9]{64}"


class SelectionError(ValueError):
    """Only fixed diagnostics are safe to repeat outside the builder."""


def require(ok, reason):
    if not ok:
        raise SelectionError(reason)


def inventory(raw, expected):
    """Check an external pin before interpreting even the first relative path."""
    require(re.fullmatch(HEX, expected) and sha256(raw).hexdigest() == expected,
            "The release input manifest differs from the selection.")
    files = {}
    for row in raw.splitlines():
        match = re.fullmatch(rb"([a-f0-9]{64})  ([A-Za-z0-9./-]+)", row)
        require(match, "Invalid release manifest row.")
        digest, name = (field.decode("ascii") for field in match.groups())
        require(name not in files, "Repeated release input.")
        require(name in DECISION + MACHINE or re.fullmatch(AERIAL, name) or re.fullmatch(CARD, name),
                "Unrecognized release input.")
        files[name] = digest
    require(all(name in files for name in DECISION + MACHINE), "Both engines and their records are required.")
    require(sum(name.startswith("illustrated/aerial/") for name in files) == 9868
            and sum(name.startswith("illustrated/media/") for name in files) == 74,
            "The current illustrated release needs 9,868 aerial inputs and 74 plan cards.")
    return files


def regular(root, name):
    """Open relative to the selected directories. Do not follow any symlink."""
    directory = os.O_RDONLY | os.O_NOFOLLOW | os.O_DIRECTORY
    parts = Path(name).parts
    require(parts and not Path(name).is_absolute() and ".." not in parts, "Invalid input path.")
    fd = os.open(root, directory)
    try:
        for part in parts[:-1]:
            child = os.open(part, directory, dir_fd=fd)
            os.close(fd)
            fd = child
        with os.fdopen(os.open(parts[-1], os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK, dir_fd=fd), "rb") as file:
            require(stat.S_ISREG(os.fstat(file.fileno()).st_mode), "Expected a regular file.")
            return file.read()
    finally:
        os.close(fd)


class Kit:
    def __init__(self, root, expected):
        self.root = Path(root)
        require(self.root.is_absolute() and self.root.resolve(strict=True) == self.root,
                "Use the absolute, unlinked path of the selected kit.")
        self.pin = expected
        self.files = inventory(regular(self.root, "MANIFEST.sha256"), expected)

    def check_aerial(self, expected):
        """Match release.ts's sorted [basename, digest] pairs before staging any files."""
        prefix = "illustrated/aerial/"
        rows = [[name.removeprefix(prefix), digest] for name, digest in self.files.items()
                if name.startswith(prefix)]
        encoded = json.dumps(sorted(rows), separators=(",", ":")).encode("ascii")
        require(sha256(encoded).hexdigest() == expected, "Different aerial selection.")

    def read(self, name):
        expected = self.files[name]
        data = regular(self.root, name)
        require(sha256(data).hexdigest() == expected, "A release input changed.")
        return data

    def check(self):
        for name in self.files:
            self.read(name)

    def stage(self, name, dest):
        data = self.read(name)
        with dest.open("xb") as output:
            output.write(data)

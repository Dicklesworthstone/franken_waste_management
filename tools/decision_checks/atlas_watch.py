"""Bind all pages in a dispatch edition to one local selection, including template-only changes."""
from hashlib import sha256
from pathlib import Path
import re

from us_assets import canonical, require


def script():
    return Path(__file__).with_name("atlas_watch.js").read_bytes()


def marker(key):
    require(isinstance(key, str) and re.fullmatch("[0-9a-f]{64}", key), "invalid selection key")
    return b":root{--fwaste-edition:v"+key.encode()+b"}\n"


def insert(page, key):
    if key is None:
        return page
    marker(key)
    policy = b"style-src 'unsafe-inline'"
    end = page.rfind(b"</body>")
    if end < 0:
        end = page.rfind(b"</html>")
    require(end > 0 and policy in page[:1024], "missing edition policy or page end")
    guard = script()
    require(guard.count(b"__SELECTION__") == 1 and b"</script" not in guard.lower(), "invalid selection script")
    html = b"<script>"+guard.replace(b"__SELECTION__", key.encode())+b"</script>\n"
    # Only the marker stylesheet needs a local read. Keep scripts inline and connections disabled.
    return page[:end].replace(policy, policy+b" 'self'", 1)+html+page[end:]


def bind(files):
    """Hash rendered pages before injection so a change to any one invalidates open tabs in every view."""
    require("edition.css" not in files and "index.html" in files, "invalid page set")
    hashes = {k: sha256(v).hexdigest() for k, v in files.items()}
    key = sha256(canonical(hashes)+script()).hexdigest()
    for name in files:
        if name.endswith(".html"):
            files[name] = insert(files[name], key)
    files["edition.css"] = marker(key)
    return key

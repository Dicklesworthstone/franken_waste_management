"""Minimal streaming WARC 1.0/1.1 reader (stdlib only) for verifying a capture from its bytes.

`responses(path)` yields one dict per `response` record: target URL, HTTP status, HTTP headers, the payload's
SHA-256 and length, and the payload bytes when they are small enough to parse (`keep_limit`). Gzip-per-record
files (`.warc.gz`, as wget writes them) are read as one multi-member gzip stream. Chunked transfer encoding is
decoded, so the digest is of the entity body the server sent.
"""
import gzip
import hashlib
import io
from contextlib import nullcontext

CHUNK = 1 << 20


class _Block:
    """Reads exactly `n` bytes of a record block from the underlying stream."""

    def __init__(self, f, n):
        self.f, self.left = f, n

    def read(self, k=-1):
        if self.left <= 0:
            return b''
        k = self.left if k < 0 or k > self.left else k
        b = self.f.read(k)
        self.left -= len(b)
        return b

    def readline(self):
        out = bytearray()
        while self.left > 0:
            c = self.f.read(1)
            if not c:
                break
            self.left -= 1
            out += c
            if c == b'\n':
                break
        return bytes(out)

    def drain(self):
        while self.read(CHUNK):
            pass


def _headers(stream):
    h = {}
    while True:
        line = stream.readline()
        if line in (b'\r\n', b'\n', b''):
            return h
        if b':' in line:
            k, v = line.decode('latin-1').split(':', 1)
            h[k.strip().lower()] = v.strip()


def _dechunk(block):
    while True:
        size_line = block.readline()
        if not size_line:
            return
        size = int(size_line.split(b';')[0].strip() or b'0', 16)
        if size == 0:
            _headers(block)  # trailers
            return
        left = size
        while left:
            b = block.read(min(left, CHUNK))
            if not b:
                return
            left -= len(b)
            yield b
        block.readline()  # CRLF after the chunk


def _raw(block):
    while True:
        b = block.read(CHUNK)
        if not b:
            return
        yield b


def records(path):
    """Read a path or a caller-owned, already decompressed stream. Drain each unread block."""
    opener = gzip.open if str(path).endswith('.gz') else open
    with nullcontext(path) if hasattr(path, 'read') else opener(path, 'rb') as f:
        while True:
            line = f.readline()
            if not line:
                return
            if not line.strip():
                continue
            if not line.startswith(b'WARC/'):
                raise ValueError('%s: expected a WARC record, got %r' % (path, line[:40]))
            h = _headers(f)
            block = _Block(f, int(h['content-length']))
            yield h, block
            block.drain()


def responses(path, keep_limit=64 << 20):
    for h, block in records(path):
        if h.get('warc-type') != 'response':
            continue
        status_line = block.readline().decode('latin-1').strip()
        parts = status_line.split(' ', 2)
        status = int(parts[1]) if len(parts) > 1 and parts[1].isdigit() else None
        http = _headers(block)
        body = _dechunk(block) if 'chunked' in http.get('transfer-encoding', '').lower() else _raw(block)
        # BytesIO can share the immutable result of getvalue() on CPython.
        # Avoid a second full copy of large ECHO downloads at yield time.
        digest, n, kept = hashlib.sha256(), 0, io.BytesIO()
        for piece in body:
            digest.update(piece)
            n += len(piece)
            if n <= keep_limit:
                kept.write(piece)
            elif not kept.closed:
                kept.close()
        yield {
            'url': h.get('warc-target-uri', '').strip('<>'),
            'date': h.get('warc-date', ''),
            'status': status,
            'headers': http,
            'sha256': digest.hexdigest(),
            'bytes': n,
            'body': kept.getvalue() if n <= keep_limit else None,
        }

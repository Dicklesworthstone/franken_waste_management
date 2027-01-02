"""Minimal streaming WARC 1.0/1.1 reader (stdlib only) for verifying a capture from its bytes.

`responses(path)` yields one dict per `response` record: target URL, HTTP status, HTTP headers, the payload's
SHA-256 and length, and the payload bytes when they are small enough to parse (`keep_limit`). Gzip-per-record
files (`.warc.gz`, as wget writes them) are read as one multi-member gzip stream. Chunked transfer encoding is
decoded, so the digest is of the entity body the server sent.
"""
import gzip
import hashlib
import io
import re
from contextlib import nullcontext

CHUNK = 1 << 20


class TruncatedResponse(ValueError):
    """The response ended before the declared length or final chunk."""


class _Block:
    """Reads exactly `n` bytes of a record block from the underlying stream."""

    def __init__(self, f, n):
        self.f, self.left = f, n

    def read(self, k=-1):
        if self.left <= 0:
            return b''
        k = self.left if k < 0 or k > self.left else k
        b = self.f.read(k)
        if k and not b:
            raise TruncatedResponse('truncated WARC block')
        self.left -= len(b)
        return b

    def readline(self):
        out = bytearray()
        while self.left > 0:
            c = self.read(1)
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
        if line in (b'\r\n', b'\n'):
            return h
        if not line:
            raise ValueError('missing header terminator')
        if b':' not in line:
            raise ValueError('malformed header')
        k, v = line.decode('latin-1').split(':', 1)
        key = k.strip().lower()
        if key in ('content-length', 'transfer-encoding') and key in h:
            raise ValueError('duplicate length or transfer encoding')
        h[key] = v.strip()


def _length(headers):
    text = headers.get('content-length', '')
    if not text.isascii() or not text.isdecimal():
        raise ValueError('missing or invalid Content-Length')
    return int(text)


def _dechunk(block):
    while True:
        size_line = block.readline()
        if not size_line:
            raise TruncatedResponse('missing final HTTP chunk')
        if not re.fullmatch(rb'[0-9a-fA-F]+(?:;[^\r\n]*)?\r\n', size_line):
            raise ValueError('missing or malformed HTTP chunk size')
        size = int(size_line.partition(b';')[0], 16)
        if size == 0:
            _headers(block)  # trailers
            if block.left:
                raise ValueError('extra bytes after HTTP chunk trailers')
            return
        if size > block.left:
            raise TruncatedResponse('HTTP chunk exceeds WARC block')
        left = size
        while left:
            b = block.read(min(left, CHUNK))
            left -= len(b)
            yield b
        if block.read(2) != b'\r\n':
            raise ValueError('missing HTTP chunk terminator')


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
            if line.strip() not in (b'WARC/1.0', b'WARC/1.1'):
                raise ValueError('expected WARC 1.0 or 1.1')
            h = _headers(f)
            if 'warc-truncated' in h:
                raise TruncatedResponse('WARC record marked truncated')
            block = _Block(f, _length(h))
            yield h, block
            block.drain()


def responses(path, keep_limit=64 << 20):
    for h, block in records(path):
        if h.get('warc-type') != 'response':
            continue
        status_line = block.readline()
        match = re.match(rb'HTTP/[0-9]+(?:\.[0-9]+)? +([1-5][0-9]{2})(?: |\r?\n)', status_line)
        if not match:
            raise ValueError('invalid HTTP status line')
        status = int(match[1])
        http = _headers(block)
        if 100 <= status < 200 or status in (204, 304):
            # A 304 may declare the representation length but cannot contain it.
            if block.left:
                raise ValueError('unexpected body on a bodyless response')
            body = ()
        elif 'transfer-encoding' in http:
            if http['transfer-encoding'].lower() != 'chunked' or 'content-length' in http:
                raise ValueError('unsupported or ambiguous transfer encoding')
            body = _dechunk(block)
        else:
            if 'content-length' in http:
                length = _length(http)
                if length > block.left:
                    raise TruncatedResponse('HTTP payload length exceeds WARC block')
                if length != block.left:
                    raise ValueError('HTTP payload length differs from WARC block')
            body = _raw(block)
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
            'record_id': h.get('warc-record-id', ''),
            'warc_payload_digest': h.get('warc-payload-digest', ''),
            'url': h.get('warc-target-uri', '').strip('<>'),
            'date': h.get('warc-date', ''),
            'status': status,
            'headers': http,
            'sha256': digest.hexdigest(),
            'bytes': n,
            'body': kept.getvalue() if n <= keep_limit else None,
        }

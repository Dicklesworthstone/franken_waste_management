#!/usr/bin/env python3
"""Writes the journal fixtures for GATE-LEDGER-01 (BD-015) from the record format alone, independently of the Rust crate.

    python3 crates/fwaste-ledger/tests/fixtures/golden_journal.py [--check]

Format (journal v1):
- digest(kind, bytes) = "sha256:" + hex(SHA-256(b"fwaste\\0" + kind + b"\\0v1\\0" + bytes));
- canonical JSON: keys sorted, compact separators, UTF-8;
- each line is {"body":<canonical body>,"root":<digest("state-root", body bytes)>} and a newline; the first record's
  `prior` is digest("state-root", b"genesis"), each later one names the previous root.

Outputs, beside this script:
- golden_journal.jsonl: three valid records. The Rust writer must reproduce it byte for byte.
- planted_tx_backwards.jsonl: the third record's transaction time is before the second's. Every root is re-chained,
  so only the time-order check can catch it.
- planted_empty_valid.jsonl: the second record's valid time is empty (start == end), re-chained the same way.

With --check, the files are compared with what this script would write, and nothing is written. Never edit the
outputs by hand or regenerate them to make a failing test pass: a deliberate format change is a new version.
"""
import hashlib
import json
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
T0 = 1_800_000_000


def digest(kind: str, data: bytes) -> str:
    return "sha256:" + hashlib.sha256(b"fwaste\0" + kind.encode() + b"\0v1\0" + data).hexdigest()


def canonical(v) -> bytes:
    return json.dumps(v, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode()


def records():
    payloads = [
        {"net_ug": "12500000000", "ticket": "t-001"},
        {"net_ug": "9000000000", "ticket": "t-002"},
        {"net_ug": "-9000000000", "reverses": "t-002", "ticket": "t-004"},
    ]
    valid = [("2027-01-03", "2027-01-04"), ("2027-01-17", "2027-01-18"), ("2027-01-31", "2027-02-01")]
    out, keys = [], []
    for i, p in enumerate(payloads):
        pb = canonical(p)
        occ = bytes([i + 1] * 16).hex()
        pd = digest("effect-payload", pb)
        out.append({
            "cell": "site-7",
            "fence": 1,
            "kind": "custody_move",
            "occurrence": occ,
            "parents": [keys[1]] if i == 2 else [],
            "payload": {"digest": pd, "kind": "effect-payload", "len": len(pb)},
            "seq": i,
            "tx_time": T0 + i + 1,
            "valid_end": valid[i][1],
            "valid_start": valid[i][0],
            "world": "sim",
        })
        keys.append(f"{occ}:{pd}")
    return out


def chain(bodies) -> bytes:
    prior, lines = digest("state-root", b"genesis"), []
    for b in bodies:
        body = canonical(dict(b, prior=prior))
        root = digest("state-root", body)
        lines.append(b'{"body":' + body + b',"root":"' + root.encode() + b'"}\n')
        prior = root
    return b"".join(lines)


def outputs():
    golden = records()
    tx_back = records()
    tx_back[2]["tx_time"] = tx_back[1]["tx_time"] - 1
    empty = records()
    empty[1]["valid_end"] = empty[1]["valid_start"]
    return {
        "golden_journal.jsonl": chain(golden),
        "planted_tx_backwards.jsonl": chain(tx_back),
        "planted_empty_valid.jsonl": chain(empty),
    }


def main() -> int:
    check = "--check" in sys.argv[1:]
    bad = 0
    for name, data in outputs().items():
        path = HERE / name
        if check:
            if not path.exists() or path.read_bytes() != data:
                print(f"{name}: differs from what the format specifies", file=sys.stderr)
                bad += 1
        else:
            path.write_bytes(data)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())

//! Streaming WARC 1.0/1.1 reader for `.warc` and multi-member `.warc.gz` captures (BD-000 → BD-001).
//!
//! Matches `tools/week1_capture/warcread.py`: iterates every `WARC-Type: response` record, parses the HTTP status
//! line and response headers, decodes `Transfer-Encoding: chunked` when present, hashes the exact entity body with
//! SHA-256, and hands the entity bytes to the caller without re-fetching anything from the network.

use crate::gzip::MultiGzipDecoder;
use crate::refusals::{IngestError, IngestRefusal, IngestResult};
use sha2::{Digest as _, Sha256};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read};
use std::path::Path;

/// One HTTP `response` record extracted from a WARC archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WarcResponse {
    pub warc_record_id: Option<String>,
    pub target_uri: String,
    pub warc_date: String,
    pub http_status: Option<u16>,
    pub http_headers: BTreeMap<String, String>,
    pub payload_sha256: String,
    pub byte_len: u64,
    pub body: Vec<u8>,
}

/// Read all `response` records from a `.warc` or `.warc.gz` file.
///
/// For very large records (such as multi-GB bulk zips), prefer [`visit_warc_responses`] with a streaming callback or
/// size bound so memory stays bounded.
pub fn read_warc_responses(path: &Path) -> IngestResult<Vec<WarcResponse>> {
    let mut out = Vec::new();
    visit_warc_responses(path, |resp| {
        out.push(resp);
        Ok(())
    })?;
    Ok(out)
}

/// Visit every `WARC-Type: response` record in a `.warc` or `.warc.gz` file in archive order.
pub fn visit_warc_responses<F>(path: &Path, on_response: F) -> IngestResult<()>
where
    F: FnMut(WarcResponse) -> IngestResult<()>,
{
    visit_hashed(path, on_response).map(|_| ())
}

// Hash the exact file bytes that reach the parser, including gzip headers and trailers.
// Reopening the path after parsing could authenticate a different file.
struct Capture {
    file: File,
    hash: Sha256,
}

impl Read for Capture {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.file.read(buf)?;
        self.hash.update(&buf[..n]);
        Ok(n)
    }
}

pub(crate) fn visit_hashed<F>(path: &Path, mut on_response: F) -> IngestResult<String>
where
    F: FnMut(WarcResponse) -> IngestResult<()>,
{
    let file =
        File::open(path).map_err(|e| IngestError::Missing(format!("{}: {e}", path.display())))?;
    let mut capture = Capture {
        file,
        hash: Sha256::new(),
    };
    let is_gz = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("gz"));
    if is_gz {
        let dec = MultiGzipDecoder::new(BufReader::with_capacity(64 * 1024, &mut capture));
        let mut reader = BufReader::with_capacity(64 * 1024, dec);
        parse_stream(path, &mut reader, &mut on_response)?;
    } else {
        let mut reader = BufReader::with_capacity(64 * 1024, &mut capture);
        parse_stream(path, &mut reader, &mut on_response)?;
    }
    Ok(format!("{:x}", capture.hash.finalize()))
}

/// Parse WARC response records from an in-memory byte slice (raw `.warc` or `.warc.gz`).
pub fn read_warc_bytes(bytes: &[u8], gzipped: bool) -> IngestResult<Vec<WarcResponse>> {
    let mut out = Vec::new();
    let label = Path::new("<memory>");
    if gzipped {
        let dec = MultiGzipDecoder::new(io::Cursor::new(bytes));
        let mut reader = BufReader::with_capacity(64 * 1024, dec);
        parse_stream(label, &mut reader, &mut |r| {
            out.push(r);
            Ok(())
        })?;
    } else {
        let mut reader = BufReader::new(io::Cursor::new(bytes));
        parse_stream(label, &mut reader, &mut |r| {
            out.push(r);
            Ok(())
        })?;
    }
    Ok(out)
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

const MAX_HEADERS: u64 = 1 << 20;

fn read_line_bytes(r: &mut impl BufRead, buf: &mut Vec<u8>) -> io::Result<usize> {
    buf.clear();
    let n = r.take(MAX_HEADERS + 1).read_until(b'\n', buf)?;
    if n as u64 > MAX_HEADERS || (n != 0 && !buf.ends_with(b"\n")) {
        return Err(invalid("oversized or incomplete header line"));
    }
    Ok(n)
}

fn parse_headers(r: &mut impl BufRead) -> io::Result<BTreeMap<String, String>> {
    let mut headers = BTreeMap::new();
    let mut line = Vec::new();
    let mut size = 0;
    loop {
        let n = read_line_bytes(r, &mut line)?;
        size += n as u64;
        if n == 0 || size > MAX_HEADERS {
            return Err(invalid("oversized headers or missing header terminator"));
        }
        if line == b"\r\n" || line == b"\n" {
            return Ok(headers);
        }
        let text: String = line.iter().map(|&b| char::from(b)).collect();
        let (key, value) = text
            .split_once(':')
            .ok_or_else(|| invalid("malformed header"))?;
        let key = key.trim().to_ascii_lowercase();
        if key.is_empty() || value.trim_end_matches(['\r', '\n']).contains('\r') {
            return Err(invalid("malformed header"));
        }
        if matches!(
            key.as_str(),
            "content-length"
                | "transfer-encoding"
                | "warc-type"
                | "warc-target-uri"
                | "warc-date"
                | "warc-record-id"
        ) && headers.contains_key(&key)
        {
            return Err(invalid("duplicate framing or WARC identity header"));
        }
        headers.insert(key, value.trim().to_string());
    }
}

fn decimal(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

fn content_length(headers: &BTreeMap<String, String>) -> io::Result<u64> {
    headers
        .get("content-length")
        .filter(|v| decimal(v))
        .and_then(|v| v.parse().ok())
        .ok_or_else(|| invalid("missing or invalid Content-Length"))
}

fn http_status(line: &[u8]) -> io::Result<u16> {
    let bad = || invalid("invalid HTTP status line");
    let text = line.strip_prefix(b"HTTP/").ok_or_else(bad)?;
    let end = text.iter().position(|&b| b == b' ').ok_or_else(bad)?;
    let version = std::str::from_utf8(&text[..end]).map_err(|_| bad())?;
    let valid = match version.split_once('.') {
        Some((major, minor)) => decimal(major) && decimal(minor),
        None => decimal(version),
    };
    let rest = text[end..].trim_ascii_start();
    let [
        a @ b'1'..=b'5',
        b @ b'0'..=b'9',
        c @ b'0'..=b'9',
        b' ' | b'\r' | b'\n',
        ..,
    ] = rest
    else {
        return Err(bad());
    };
    if !valid {
        return Err(bad());
    }
    Ok(u16::from(a - b'0') * 100 + u16::from(b - b'0') * 10 + u16::from(c - b'0'))
}

fn decode_chunked(block: &mut io::Take<impl BufRead>, out: &mut Vec<u8>) -> io::Result<()> {
    let mut line = Vec::new();
    loop {
        read_line_bytes(block, &mut line)?;
        let raw = line
            .strip_suffix(b"\r\n")
            .ok_or_else(|| invalid("missing HTTP chunk size or CRLF"))?;
        let hex = raw.split(|&b| b == b';').next().unwrap_or_default();
        if raw.contains(&b'\r') || hex.is_empty() || !hex.iter().all(u8::is_ascii_hexdigit) {
            return Err(invalid("malformed HTTP chunk size"));
        }
        let size = std::str::from_utf8(hex)
            .ok()
            .and_then(|s| u64::from_str_radix(s, 16).ok())
            .ok_or_else(|| invalid("invalid HTTP chunk size"))?;
        if size == 0 {
            let trailers = parse_headers(block)?;
            if trailers.contains_key("content-length")
                || trailers.contains_key("transfer-encoding")
                || block.limit() != 0
            {
                return Err(invalid(
                    "ambiguous HTTP trailers or extra bytes after trailers",
                ));
            }
            return Ok(());
        }
        if size > block.limit() || block.take(size).read_to_end(out)? as u64 != size {
            return Err(invalid("truncated HTTP chunk"));
        }
        let mut delimiter = [0; 2];
        block.read_exact(&mut delimiter)?;
        if &delimiter != b"\r\n" {
            return Err(invalid("missing CRLF after HTTP chunk"));
        }
    }
}

fn next_response(r: &mut impl BufRead) -> io::Result<Option<WarcResponse>> {
    let mut line = Vec::new();
    loop {
        if read_line_bytes(r, &mut line)? == 0 {
            return Ok(None);
        }
        match line.trim_ascii() {
            b"" => continue,
            b"WARC/1.0" | b"WARC/1.1" => {}
            _ => return Err(invalid("expected WARC 1.0 or 1.1")),
        }
        let mut warc = parse_headers(r)?;
        if warc.contains_key("warc-truncated") {
            return Err(invalid("WARC record marked truncated"));
        }
        let mut block = r.take(content_length(&warc)?);
        let kind = warc
            .get("warc-type")
            .ok_or_else(|| invalid("missing WARC-Type"))?;
        if !kind.eq_ignore_ascii_case("response") {
            io::copy(&mut block, &mut io::sink())?;
            if block.limit() != 0 {
                return Err(invalid("truncated WARC record block"));
            }
            continue;
        }
        read_line_bytes(&mut block, &mut line)?;
        let status = http_status(&line)?;
        let headers = parse_headers(&mut block)?;
        let mut body = Vec::new();
        if matches!(status, 100..=199 | 204 | 304) {
            // A 304 may carry the representation length but never a body.
            if block.limit() != 0 {
                return Err(invalid("payload on a bodyless HTTP response"));
            }
        } else if let Some(encoding) = headers.get("transfer-encoding") {
            if !encoding.eq_ignore_ascii_case("chunked") || headers.contains_key("content-length") {
                return Err(invalid("unsupported or ambiguous transfer encoding"));
            }
            decode_chunked(&mut block, &mut body)?;
        } else {
            if headers.contains_key("content-length") && content_length(&headers)? != block.limit()
            {
                return Err(invalid("HTTP payload length differs from WARC block"));
            }
            block.read_to_end(&mut body)?;
            if block.limit() != 0 {
                return Err(invalid("truncated WARC response"));
            }
        }
        return Ok(Some(WarcResponse {
            warc_record_id: warc.remove("warc-record-id"),
            target_uri: warc
                .get("warc-target-uri")
                .map(|s| s.trim_matches(['<', '>']).to_string())
                .unwrap_or_default(),
            warc_date: warc.remove("warc-date").unwrap_or_default(),
            http_status: Some(status),
            http_headers: headers,
            payload_sha256: format!("{:x}", Sha256::digest(&body)),
            byte_len: body.len() as u64,
            body,
        }));
    }
}

fn parse_stream<R: BufRead, F>(path: &Path, r: &mut R, on_response: &mut F) -> IngestResult<()>
where
    F: FnMut(WarcResponse) -> IngestResult<()>,
{
    while let Some(response) = next_response(r).map_err(|e| {
        IngestRefusal::new(
            531,
            format!(
                "{}: {e}. Restore the pinned capture and retry.",
                path.display()
            ),
        )
    })? {
        on_response(response)?;
    }
    Ok(())
}

/// Build a valid WARC/1.1 `response` record in memory (useful for deterministic fixtures and tests).
pub fn build_warc_response_record(
    url: &str,
    warc_date: &str,
    record_id: &str,
    http_status: u16,
    content_type: &str,
    body: &[u8],
) -> Vec<u8> {
    let mut http = format!(
        "HTTP/1.1 {http_status} OK\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\n\r\n",
        body.len()
    )
    .into_bytes();
    http.extend_from_slice(body);

    let mut out = format!(
        "WARC/1.1\r\n\
         WARC-Type: response\r\n\
         WARC-Target-URI: <{url}>\r\n\
         WARC-Date: {warc_date}\r\n\
         WARC-Record-ID: <{record_id}>\r\n\
         Content-Type: application/http; msgtype=response\r\n\
         Content-Length: {}\r\n\
         \r\n",
        http.len()
    )
    .into_bytes();
    out.extend_from_slice(&http);
    out.extend_from_slice(b"\r\n\r\n");
    out
}

/// Read an entire file into a `Read` stream for hashing without buffering unnecessarily.
pub fn sha256_file(path: &Path) -> IngestResult<String> {
    let mut f =
        File::open(path).map_err(|e| IngestError::Missing(format!("{}: {e}", path.display())))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = f
            .read(&mut buf)
            .map_err(|e| IngestError::Io(format!("{}: {e}", path.display())))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

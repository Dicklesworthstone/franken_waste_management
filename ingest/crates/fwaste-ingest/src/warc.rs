//! Streaming WARC 1.0/1.1 reader for `.warc` and multi-member `.warc.gz` captures (BD-000 → BD-001).
//!
//! Matches `tools/week1_capture/warcread.py`: iterates every `WARC-Type: response` record, parses the HTTP status
//! line and response headers, decodes `Transfer-Encoding: chunked` when present, hashes the exact entity body with
//! SHA-256, and hands the entity bytes to the caller without re-fetching anything from the network.

use crate::gzip::MultiGzipDecoder;
use crate::refusals::{IngestError, IngestResult};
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
pub fn visit_warc_responses<F>(path: &Path, mut on_response: F) -> IngestResult<()>
where
    F: FnMut(WarcResponse) -> IngestResult<()>,
{
    let file =
        File::open(path).map_err(|e| IngestError::Missing(format!("{}: {e}", path.display())))?;
    let is_gz = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("gz"));
    if is_gz {
        let dec = MultiGzipDecoder::new(BufReader::with_capacity(64 * 1024, file));
        let mut reader = BufReader::with_capacity(64 * 1024, dec);
        parse_stream(path, &mut reader, &mut on_response)
    } else {
        let mut reader = BufReader::with_capacity(64 * 1024, file);
        parse_stream(path, &mut reader, &mut on_response)
    }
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

fn read_line_bytes<R: BufRead>(r: &mut R, buf: &mut Vec<u8>) -> io::Result<usize> {
    buf.clear();
    r.read_until(b'\n', buf)
}

fn decode_latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| char::from(b)).collect()
}

fn parse_headers_from<R: BufRead>(r: &mut R) -> io::Result<BTreeMap<String, String>> {
    let mut headers = BTreeMap::new();
    let mut line = Vec::new();
    loop {
        let n = read_line_bytes(r, &mut line)?;
        if n == 0 || line == b"\r\n" || line == b"\n" {
            return Ok(headers);
        }
        let s = decode_latin1(&line);
        if let Some((k, v)) = s.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }
}

/// Bounded reader over exactly `remaining` bytes of a WARC record block.
struct Bounded<'a, R: BufRead> {
    inner: &'a mut R,
    remaining: u64,
}

impl<'a, R: BufRead> Bounded<'a, R> {
    fn new(inner: &'a mut R, len: u64) -> Self {
        Self {
            inner,
            remaining: len,
        }
    }

    fn read_line(&mut self, buf: &mut Vec<u8>) -> io::Result<usize> {
        buf.clear();
        while self.remaining > 0 {
            let avail = self.inner.fill_buf()?;
            if avail.is_empty() {
                break;
            }
            let max = usize::try_from(self.remaining).unwrap_or(usize::MAX);
            let slice = &avail[..avail.len().min(max)];
            if let Some(pos) = slice.iter().position(|&b| b == b'\n') {
                let take = pos + 1;
                buf.extend_from_slice(&slice[..take]);
                self.inner.consume(take);
                self.remaining -= take as u64;
                return Ok(buf.len());
            }
            let take = slice.len();
            buf.extend_from_slice(slice);
            self.inner.consume(take);
            self.remaining -= take as u64;
        }
        Ok(buf.len())
    }

    fn drain(&mut self) -> io::Result<()> {
        while self.remaining > 0 {
            let avail = self.inner.fill_buf()?;
            if avail.is_empty() {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "truncated WARC record block",
                ));
            }
            let max = usize::try_from(self.remaining).unwrap_or(usize::MAX);
            let take = avail.len().min(max);
            self.inner.consume(take);
            self.remaining -= take as u64;
        }
        Ok(())
    }

    fn read_exact_into(
        &mut self,
        mut n: u64,
        out: &mut Vec<u8>,
        hasher: &mut Sha256,
    ) -> io::Result<u64> {
        let mut total = 0u64;
        while n > 0 && self.remaining > 0 {
            let avail = self.inner.fill_buf()?;
            if avail.is_empty() {
                break;
            }
            let max_rem = usize::try_from(self.remaining).unwrap_or(usize::MAX);
            let max_n = usize::try_from(n).unwrap_or(usize::MAX);
            let take = avail.len().min(max_rem).min(max_n);
            let chunk = &avail[..take];
            hasher.update(chunk);
            out.extend_from_slice(chunk);
            self.inner.consume(take);
            self.remaining -= take as u64;
            n -= take as u64;
            total += take as u64;
        }
        Ok(total)
    }

    fn read_all_body(&mut self, out: &mut Vec<u8>, hasher: &mut Sha256) -> io::Result<u64> {
        let rem = self.remaining;
        self.read_exact_into(rem, out, hasher)
    }
}

fn parse_http_headers<R: BufRead>(
    block: &mut Bounded<'_, R>,
) -> io::Result<BTreeMap<String, String>> {
    let mut headers = BTreeMap::new();
    let mut line = Vec::new();
    loop {
        let n = block.read_line(&mut line)?;
        if n == 0 || line == b"\r\n" || line == b"\n" {
            return Ok(headers);
        }
        let s = decode_latin1(&line);
        if let Some((k, v)) = s.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }
}

fn decode_chunked<R: BufRead>(
    block: &mut Bounded<'_, R>,
    out: &mut Vec<u8>,
    hasher: &mut Sha256,
) -> io::Result<u64> {
    let mut line = Vec::new();
    let mut total = 0u64;
    let mut saw_terminator = false;
    loop {
        let n = block.read_line(&mut line)?;
        if n == 0 {
            break;
        }
        let s = decode_latin1(&line);
        let hex_part = s.split(';').next().unwrap_or("").trim();
        let size = u64::from_str_radix(hex_part, 16).map_err(|e| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("invalid HTTP chunk size {hex_part:?}: {e}"),
            )
        })?;
        if size == 0 {
            let _ = parse_http_headers(block)?;
            saw_terminator = true;
            break;
        }
        let got = block.read_exact_into(size, out, hasher)?;
        if got != size {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                format!("truncated HTTP chunk: expected {size} bytes, got {got}"),
            ));
        }
        // Trailing CRLF after chunk payload
        let crlf_n = block.read_line(&mut line)?;
        if crlf_n == 0 || (line != b"\r\n" && line != b"\n") {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "missing CRLF delimiter after HTTP chunk payload",
            ));
        }
        total += got;
    }
    if !saw_terminator {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "truncated HTTP chunked body: missing terminating 0-length chunk",
        ));
    }
    Ok(total)
}

fn parse_stream<R: BufRead, F>(path: &Path, r: &mut R, on_response: &mut F) -> IngestResult<()>
where
    F: FnMut(WarcResponse) -> IngestResult<()>,
{
    let mut line = Vec::new();
    loop {
        let n = read_line_bytes(r, &mut line)
            .map_err(|e| IngestError::Io(format!("{}: {e}", path.display())))?;
        if n == 0 {
            return Ok(());
        }
        if line.iter().all(|b| b.is_ascii_whitespace()) {
            continue;
        }
        if !line.starts_with(b"WARC/") {
            let preview = decode_latin1(&line[..line.len().min(40)]);
            return Err(IngestError::Io(format!(
                "{}: expected WARC/ header, got {preview:?}",
                path.display()
            )));
        }
        let warc_headers = parse_headers_from(r)
            .map_err(|e| IngestError::Io(format!("{}: {e}", path.display())))?;
        let content_length: u64 = warc_headers
            .get("content-length")
            .ok_or_else(|| {
                IngestError::Io(format!(
                    "{}: WARC record missing Content-Length",
                    path.display()
                ))
            })?
            .parse()
            .map_err(|e| {
                IngestError::Io(format!("{}: invalid Content-Length: {e}", path.display()))
            })?;

        let is_response = warc_headers
            .get("warc-type")
            .is_some_and(|v| v.eq_ignore_ascii_case("response"));
        let is_http_response = is_response
            && warc_headers
                .get("content-type")
                .is_none_or(|ct| ct.to_ascii_lowercase().starts_with("application/http"));
        let mut block = Bounded::new(r, content_length);
        if is_http_response {
            let mut status_line = Vec::new();
            let _ = block
                .read_line(&mut status_line)
                .map_err(|e| IngestError::Io(format!("{}: {e}", path.display())))?;
            let status_text = decode_latin1(&status_line);
            if !status_text.starts_with("HTTP/") {
                block
                    .drain()
                    .map_err(|e| IngestError::Io(format!("{}: {e}", path.display())))?;
                continue;
            }
            let http_status = status_text
                .split_whitespace()
                .nth(1)
                .and_then(|s| s.parse::<u16>().ok());
            let http_headers = parse_http_headers(&mut block)
                .map_err(|e| IngestError::Io(format!("{}: {e}", path.display())))?;
            let chunked = http_headers
                .get("transfer-encoding")
                .is_some_and(|v| v.to_ascii_lowercase().contains("chunked"));
            let mut body = Vec::new();
            let mut hasher = Sha256::new();
            let byte_len = if chunked {
                decode_chunked(&mut block, &mut body, &mut hasher)
            } else {
                block.read_all_body(&mut body, &mut hasher)
            }
            .map_err(|e| IngestError::Io(format!("{}: {e}", path.display())))?;
            block
                .drain()
                .map_err(|e| IngestError::Io(format!("{}: {e}", path.display())))?;

            let digest = format!("{:x}", hasher.finalize());
            let target_uri = warc_headers
                .get("warc-target-uri")
                .map(|s| s.trim_matches(|c| c == '<' || c == '>').to_string())
                .unwrap_or_default();
            let warc_date = warc_headers.get("warc-date").cloned().unwrap_or_default();
            let warc_record_id = warc_headers.get("warc-record-id").cloned();

            on_response(WarcResponse {
                warc_record_id,
                target_uri,
                warc_date,
                http_status,
                http_headers,
                payload_sha256: digest,
                byte_len,
                body,
            })?;
        } else {
            block
                .drain()
                .map_err(|e| IngestError::Io(format!("{}: {e}", path.display())))?;
        }
    }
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

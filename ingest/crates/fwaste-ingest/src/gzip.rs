//! Pure-Rust, `#![forbid(unsafe_code)]`, zero-dependency streaming RFC 1952 (multi-member gzip) + RFC 1951 (DEFLATE)
//! decoder.
//!
//! `wget --warc-file` writes gzip-per-record `.warc.gz` archives: a concatenation of independent gzip members, one per
//! WARC record. This reader streams across every concatenated member, verifies each member's IEEE CRC-32 and ISIZE
//! modulo 2^32, and avoids adding any un-allowlisted crate to `registries/scope.toml`.

use std::io::{self, BufRead, Read};

const WINDOW_SIZE: usize = 32_768;
const WINDOW_MASK: usize = WINDOW_SIZE - 1;

const LENGTH_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LENGTH_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];
const CODE_LENGTH_ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

/// IEEE 802.3 CRC-32 lookup table (polynomial 0xEDB8_8320).
const CRC32_TABLE: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut i = 0usize;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            if c & 1 != 0 {
                c = 0xEDB8_8320 ^ (c >> 1);
            } else {
                c >>= 1;
            }
            k += 1;
        }
        table[i] = c;
        i += 1;
    }
    table
};

struct Crc32(u32);

impl Crc32 {
    fn new() -> Self {
        Self(0xFFFF_FFFF)
    }

    fn update(&mut self, bytes: &[u8]) {
        let mut c = self.0;
        for &b in bytes {
            c = CRC32_TABLE[((c ^ u32::from(b)) & 0xFF) as usize] ^ (c >> 8);
        }
        self.0 = c;
    }

    fn finalize(&self) -> u32 {
        !self.0
    }
}

fn invalid_data(msg: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg.into())
}

/// Canonical Huffman table with direct 9-bit lookup + slow path up to 15 bits (RFC 1951 §3.2.2).
struct Huffman {
    counts: [u16; 16],
    symbols: Vec<u16>,
    max_bits: u8,
}

impl Huffman {
    fn from_lengths(lengths: &[u8]) -> io::Result<Self> {
        let mut counts = [0u16; 16];
        let mut max_bits = 0u8;
        for &len in lengths {
            if len > 15 {
                return Err(invalid_data("huffman code length exceeds 15 bits"));
            }
            if len > 0 {
                counts[len as usize] += 1;
                if len > max_bits {
                    max_bits = len;
                }
            }
        }
        if max_bits == 0 {
            return Ok(Self {
                counts,
                symbols: Vec::new(),
                max_bits: 0,
            });
        }
        // Check Kraft inequality: must not be over-subscribed.
        let mut left: i32 = 1;
        for &c in counts.iter().skip(1) {
            left <<= 1;
            left -= i32::from(c);
            if left < 0 {
                return Err(invalid_data("over-subscribed huffman tree"));
            }
        }
        let mut offsets = [0usize; 16];
        let mut total = 0usize;
        for len in 1..=15usize {
            offsets[len] = total;
            total += counts[len] as usize;
        }
        let mut symbols = vec![0u16; total];
        for (sym, &len) in lengths.iter().enumerate() {
            if len > 0 {
                let idx = offsets[len as usize];
                symbols[idx] = u16::try_from(sym).expect("symbol fits u16");
                offsets[len as usize] = idx + 1;
            }
        }
        Ok(Self {
            counts,
            symbols,
            max_bits,
        })
    }

    fn fixed_litlen() -> Self {
        let mut lengths = [0u8; 288];
        lengths[..144].fill(8);
        lengths[144..256].fill(9);
        lengths[256..280].fill(7);
        lengths[280..288].fill(8);
        Self::from_lengths(&lengths).expect("fixed litlen table is valid")
    }

    fn fixed_dist() -> Self {
        let lengths = [5u8; 32];
        Self::from_lengths(&lengths).expect("fixed dist table is valid")
    }

    fn decode<R: BufRead>(&self, bits: &mut BitReader<R>) -> io::Result<u16> {
        if self.max_bits == 0 {
            return Err(invalid_data("decode on empty huffman table"));
        }
        let mut code: i32 = 0;
        let mut first: i32 = 0;
        let mut index: usize = 0;
        for len in 1..=self.max_bits as usize {
            code |= i32::from(bits.read_bit()?);
            let count = i32::from(self.counts[len]);
            if code - count < first {
                return Ok(self.symbols[index + (code - first) as usize]);
            }
            index += count as usize;
            first = (first + count) << 1;
            code <<= 1;
        }
        Err(invalid_data("invalid huffman code"))
    }
}

struct BitReader<R: BufRead> {
    inner: R,
    buf: u64,
    nbits: u8,
}

impl<R: BufRead> BitReader<R> {
    fn new(inner: R) -> Self {
        Self {
            inner,
            buf: 0,
            nbits: 0,
        }
    }

    fn align_byte(&mut self) {
        let drop = self.nbits & 7;
        self.buf >>= drop;
        self.nbits -= drop;
    }

    fn read_byte(&mut self) -> io::Result<Option<u8>> {
        if self.nbits >= 8 {
            let b = (self.buf & 0xFF) as u8;
            self.buf >>= 8;
            self.nbits -= 8;
            return Ok(Some(b));
        }
        self.align_byte();
        let available = self.inner.fill_buf()?;
        if available.is_empty() {
            return Ok(None);
        }
        let b = available[0];
        self.inner.consume(1);
        Ok(Some(b))
    }

    fn read_byte_exact(&mut self) -> io::Result<u8> {
        self.read_byte()?
            .ok_or_else(|| io::Error::new(io::ErrorKind::UnexpectedEof, "unexpected EOF in gzip"))
    }

    fn read_exact_bytes(&mut self, out: &mut [u8]) -> io::Result<()> {
        for slot in out.iter_mut() {
            *slot = self.read_byte_exact()?;
        }
        Ok(())
    }

    fn read_u16_le(&mut self) -> io::Result<u16> {
        let mut b = [0u8; 2];
        self.read_exact_bytes(&mut b)?;
        Ok(u16::from_le_bytes(b))
    }

    fn read_u32_le(&mut self) -> io::Result<u32> {
        let mut b = [0u8; 4];
        self.read_exact_bytes(&mut b)?;
        Ok(u32::from_le_bytes(b))
    }

    #[inline]
    fn ensure_bits(&mut self, n: u8) -> io::Result<()> {
        while self.nbits < n {
            let available = self.inner.fill_buf()?;
            if available.is_empty() {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "unexpected EOF in deflate stream",
                ));
            }
            let take = available.len().min(((64 - self.nbits) / 8) as usize);
            for &b in &available[..take] {
                self.buf |= u64::from(b) << self.nbits;
                self.nbits += 8;
            }
            self.inner.consume(take);
        }
        Ok(())
    }

    #[inline]
    fn read_bit(&mut self) -> io::Result<u16> {
        self.ensure_bits(1)?;
        let bit = (self.buf & 1) as u16;
        self.buf >>= 1;
        self.nbits -= 1;
        Ok(bit)
    }

    #[inline]
    fn read_bits(&mut self, n: u8) -> io::Result<u32> {
        if n == 0 {
            return Ok(0);
        }
        self.ensure_bits(n)?;
        let mask = (1u64 << n) - 1;
        let v = (self.buf & mask) as u32;
        self.buf >>= n;
        self.nbits -= n;
        Ok(v)
    }
}

enum BlockState {
    NeedMember,
    NeedBlockHeader,
    Stored { remaining: usize },
    Huffman { litlen: Huffman, dist: Huffman },
    MemberTrailer,
    Eof,
}

/// Streaming multi-member gzip reader (`Read`).
pub struct MultiGzipDecoder<R: BufRead> {
    bits: BitReader<R>,
    state: BlockState,
    final_block: bool,
    window: Vec<u8>,
    wpos: usize,
    member_bytes_written: u64,
    out_buf: Vec<u8>,
    out_pos: usize,
    crc: Crc32,
    member_len: u32,
    members_decoded: u64,
}

impl<R: BufRead> MultiGzipDecoder<R> {
    pub fn new(reader: R) -> Self {
        Self {
            bits: BitReader::new(reader),
            state: BlockState::NeedMember,
            final_block: false,
            window: vec![0u8; WINDOW_SIZE],
            wpos: 0,
            member_bytes_written: 0,
            out_buf: Vec::with_capacity(65_536),
            out_pos: 0,
            crc: Crc32::new(),
            member_len: 0,
            members_decoded: 0,
        }
    }

    pub fn members_decoded(&self) -> u64 {
        self.members_decoded
    }

    fn push_byte(&mut self, b: u8) {
        self.window[self.wpos] = b;
        self.wpos = (self.wpos + 1) & WINDOW_MASK;
        self.member_bytes_written = self.member_bytes_written.saturating_add(1);
        self.out_buf.push(b);
    }

    fn read_member_header(&mut self) -> io::Result<bool> {
        let Some(id1) = self.bits.read_byte()? else {
            return Ok(false);
        };
        let id2 = self.bits.read_byte_exact()?;
        if id1 != 0x1F || id2 != 0x8B {
            return Err(invalid_data(format!(
                "invalid gzip magic: {id1:#04x} {id2:#04x}"
            )));
        }
        let cm = self.bits.read_byte_exact()?;
        if cm != 8 {
            return Err(invalid_data(format!(
                "unsupported gzip compression method: {cm}"
            )));
        }
        let flg = self.bits.read_byte_exact()?;
        if flg & 0xE0 != 0 {
            return Err(invalid_data(format!(
                "reserved gzip header flags set: {flg:#04x}"
            )));
        }
        // MTIME (4), XFL (1), OS (1)
        let mut skip6 = [0u8; 6];
        self.bits.read_exact_bytes(&mut skip6)?;

        let mut hdr_crc = Crc32::new();
        if flg & 0x02 != 0 {
            hdr_crc.update(&[id1, id2, cm, flg]);
            hdr_crc.update(&skip6);
        }

        // FEXTRA
        if flg & 0x04 != 0 {
            let xlen = self.bits.read_u16_le()?;
            if flg & 0x02 != 0 {
                hdr_crc.update(&xlen.to_le_bytes());
            }
            for _ in 0..usize::from(xlen) {
                let b = self.bits.read_byte_exact()?;
                if flg & 0x02 != 0 {
                    hdr_crc.update(&[b]);
                }
            }
        }
        // FNAME (zero-terminated)
        if flg & 0x08 != 0 {
            loop {
                let b = self.bits.read_byte_exact()?;
                if flg & 0x02 != 0 {
                    hdr_crc.update(&[b]);
                }
                if b == 0 {
                    break;
                }
            }
        }
        // FCOMMENT (zero-terminated)
        if flg & 0x10 != 0 {
            loop {
                let b = self.bits.read_byte_exact()?;
                if flg & 0x02 != 0 {
                    hdr_crc.update(&[b]);
                }
                if b == 0 {
                    break;
                }
            }
        }
        // FHCRC: RFC 1952 low 16 bits of CRC32 over all preceding header bytes.
        if flg & 0x02 != 0 {
            let expected_crc16 = self.bits.read_u16_le()?;
            let actual_crc16 = (hdr_crc.finalize() & 0xFFFF) as u16;
            if actual_crc16 != expected_crc16 {
                return Err(invalid_data(format!(
                    "gzip FHCRC mismatch: expected {expected_crc16:#06x}, got {actual_crc16:#06x}"
                )));
            }
        }

        self.crc = Crc32::new();
        self.member_len = 0;
        self.member_bytes_written = 0;
        self.final_block = false;
        self.wpos = 0;
        self.window.fill(0);
        Ok(true)
    }

    fn read_dynamic_trees(&mut self) -> io::Result<(Huffman, Huffman)> {
        let hlit = self.bits.read_bits(5)? as usize + 257;
        let hdist = self.bits.read_bits(5)? as usize + 1;
        let hclen = self.bits.read_bits(4)? as usize + 4;
        if hlit > 286 || hdist > 30 {
            return Err(invalid_data("invalid dynamic huffman tree sizes"));
        }
        let mut cl_lengths = [0u8; 19];
        for i in 0..hclen {
            cl_lengths[CODE_LENGTH_ORDER[i]] = self.bits.read_bits(3)? as u8;
        }
        let cl_table = Huffman::from_lengths(&cl_lengths)?;
        let total = hlit + hdist;
        let mut lengths = Vec::with_capacity(total);
        while lengths.len() < total {
            let sym = cl_table.decode(&mut self.bits)?;
            match sym {
                0..=15 => lengths.push(sym as u8),
                16 => {
                    let prev = *lengths
                        .last()
                        .ok_or_else(|| invalid_data("repeat code 16 with no previous length"))?;
                    let repeat = self.bits.read_bits(2)? as usize + 3;
                    if lengths.len() + repeat > total {
                        return Err(invalid_data("code length repeat overflows table"));
                    }
                    lengths.resize(lengths.len() + repeat, prev);
                }
                17 => {
                    let repeat = self.bits.read_bits(3)? as usize + 3;
                    if lengths.len() + repeat > total {
                        return Err(invalid_data("zero repeat 17 overflows table"));
                    }
                    lengths.resize(lengths.len() + repeat, 0);
                }
                18 => {
                    let repeat = self.bits.read_bits(7)? as usize + 11;
                    if lengths.len() + repeat > total {
                        return Err(invalid_data("zero repeat 18 overflows table"));
                    }
                    lengths.resize(lengths.len() + repeat, 0);
                }
                _ => return Err(invalid_data("invalid code-length symbol")),
            }
        }
        let litlen = Huffman::from_lengths(&lengths[..hlit])?;
        let dist = Huffman::from_lengths(&lengths[hlit..])?;
        Ok((litlen, dist))
    }

    fn pump(&mut self) -> io::Result<()> {
        self.out_buf.clear();
        self.out_pos = 0;

        while self.out_buf.len() < 32_768 {
            match std::mem::replace(&mut self.state, BlockState::Eof) {
                BlockState::Eof => {
                    self.state = BlockState::Eof;
                    break;
                }
                BlockState::NeedMember => {
                    if self.read_member_header()? {
                        self.state = BlockState::NeedBlockHeader;
                    } else {
                        self.state = BlockState::Eof;
                        break;
                    }
                }
                BlockState::NeedBlockHeader => {
                    self.final_block = self.bits.read_bit()? != 0;
                    let btype = self.bits.read_bits(2)?;
                    match btype {
                        0 => {
                            self.bits.align_byte();
                            let len = self.bits.read_u16_le()?;
                            let nlen = self.bits.read_u16_le()?;
                            if len != !nlen {
                                return Err(invalid_data("stored deflate block LEN/NLEN mismatch"));
                            }
                            self.state = BlockState::Stored {
                                remaining: len as usize,
                            };
                        }
                        1 => {
                            self.state = BlockState::Huffman {
                                litlen: Huffman::fixed_litlen(),
                                dist: Huffman::fixed_dist(),
                            };
                        }
                        2 => {
                            let (litlen, dist) = self.read_dynamic_trees()?;
                            self.state = BlockState::Huffman { litlen, dist };
                        }
                        _ => return Err(invalid_data("reserved deflate block type 3")),
                    }
                }
                BlockState::Stored { mut remaining } => {
                    let start = self.out_buf.len();
                    let chunk = remaining.min(32_768 - start);
                    for _ in 0..chunk {
                        let b = self.bits.read_byte_exact()?;
                        self.push_byte(b);
                    }
                    let produced = &self.out_buf[start..];
                    self.crc.update(produced);
                    self.member_len = self.member_len.wrapping_add(produced.len() as u32);
                    remaining -= chunk;
                    if remaining == 0 {
                        self.state = if self.final_block {
                            BlockState::MemberTrailer
                        } else {
                            BlockState::NeedBlockHeader
                        };
                    } else {
                        self.state = BlockState::Stored { remaining };
                    }
                }
                BlockState::Huffman { litlen, dist } => {
                    let start = self.out_buf.len();
                    let mut finished_block = false;
                    while self.out_buf.len() < 32_768 {
                        let sym = litlen.decode(&mut self.bits)?;
                        match sym {
                            0..=255 => self.push_byte(sym as u8),
                            256 => {
                                finished_block = true;
                                break;
                            }
                            257..=285 => {
                                let li = (sym - 257) as usize;
                                let length = usize::from(LENGTH_BASE[li])
                                    + self.bits.read_bits(LENGTH_EXTRA[li])? as usize;
                                let dsym = dist.decode(&mut self.bits)? as usize;
                                if dsym >= 30 {
                                    return Err(invalid_data("invalid deflate distance code"));
                                }
                                let distance = usize::from(DIST_BASE[dsym])
                                    + self.bits.read_bits(DIST_EXTRA[dsym])? as usize;
                                if distance == 0
                                    || distance > WINDOW_SIZE
                                    || (distance as u64) > self.member_bytes_written
                                {
                                    return Err(invalid_data(format!(
                                        "invalid deflate distance {distance} (available in member: {})",
                                        self.member_bytes_written
                                    )));
                                }
                                for _ in 0..length {
                                    let src = (self.wpos + WINDOW_SIZE - distance) & WINDOW_MASK;
                                    let b = self.window[src];
                                    self.push_byte(b);
                                }
                            }
                            _ => return Err(invalid_data("invalid deflate literal/length symbol")),
                        }
                    }
                    let produced = &self.out_buf[start..];
                    self.crc.update(produced);
                    self.member_len = self.member_len.wrapping_add(produced.len() as u32);
                    if finished_block {
                        self.state = if self.final_block {
                            BlockState::MemberTrailer
                        } else {
                            BlockState::NeedBlockHeader
                        };
                    } else {
                        self.state = BlockState::Huffman { litlen, dist };
                    }
                }
                BlockState::MemberTrailer => {
                    self.bits.align_byte();
                    let expected_crc = self.bits.read_u32_le()?;
                    let expected_len = self.bits.read_u32_le()?;
                    let actual_crc = self.crc.finalize();
                    if actual_crc != expected_crc {
                        return Err(invalid_data(format!(
                            "gzip CRC-32 mismatch: expected {expected_crc:#010x}, got {actual_crc:#010x}"
                        )));
                    }
                    if self.member_len != expected_len {
                        return Err(invalid_data(format!(
                            "gzip ISIZE mismatch: expected {expected_len}, got {}",
                            self.member_len
                        )));
                    }
                    self.members_decoded += 1;
                    self.state = BlockState::NeedMember;
                }
            }
        }
        Ok(())
    }
}

impl<R: BufRead> Read for MultiGzipDecoder<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        while self.out_pos >= self.out_buf.len() {
            if matches!(self.state, BlockState::Eof) {
                return Ok(0);
            }
            self.pump()?;
        }
        let avail = &self.out_buf[self.out_pos..];
        let n = avail.len().min(buf.len());
        buf[..n].copy_from_slice(&avail[..n]);
        self.out_pos += n;
        Ok(n)
    }
}

/// Convenience helper: decompress a multi-member gzip byte slice.
pub fn decompress_gzip_bytes(input: &[u8]) -> io::Result<Vec<u8>> {
    let mut dec = MultiGzipDecoder::new(io::Cursor::new(input));
    let mut out = Vec::new();
    dec.read_to_end(&mut out)?;
    Ok(out)
}

/// Encode `data` as one valid RFC 1952 gzip member using uncompressed DEFLATE stored blocks (BTYPE=00)
/// with exact IEEE CRC-32 and ISIZE trailer. Useful for deterministic, self-contained `.warc.gz` fixtures.
pub fn compress_gzip_stored(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() + 32);
    // Standard 10-byte RFC 1952 gzip header (ID1=0x1f, ID2=0x8b, CM=8 deflate, FLG=0, MTIME=0, XFL=0, OS=255).
    out.extend_from_slice(&[0x1f, 0x8b, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff]);
    if data.is_empty() {
        out.push(0x01); // BFINAL=1, BTYPE=00
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(!0u16).to_le_bytes());
    } else {
        let chunks: Vec<&[u8]> = data.chunks(65_535).collect();
        for (idx, chunk) in chunks.iter().enumerate() {
            let bfinal = u8::from(idx + 1 == chunks.len());
            out.push(bfinal); // BFINAL | (BTYPE=00 << 1)
            let len = chunk.len() as u16;
            out.extend_from_slice(&len.to_le_bytes());
            out.extend_from_slice(&(!len).to_le_bytes());
            out.extend_from_slice(chunk);
        }
    }
    let mut crc = !0u32;
    for &b in data {
        crc = CRC32_TABLE[((crc ^ u32::from(b)) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc = !crc;
    out.extend_from_slice(&crc.to_le_bytes());
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};

    fn system_gzip(data: &[u8]) -> Vec<u8> {
        let mut child = Command::new("gzip")
            .arg("-c")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("gzip binary available");
        io::Write::write_all(child.stdin.as_mut().unwrap(), data).unwrap();
        let out = child.wait_with_output().unwrap();
        assert!(out.status.success());
        out.stdout
    }

    #[test]
    fn decodes_concatenated_multi_member_gzip_identically_to_system_gzip() {
        let part1 = b"WARC/1.1\r\nWARC-Type: response\r\nContent-Length: 5\r\n\r\nhello\r\n\r\n";
        let part2: Vec<u8> = (0..50_000)
            .map(|i| ((i * 31 + (i >> 4)) & 0xFF) as u8)
            .collect();
        let part3 = b"repeated ".repeat(4000);

        let mut combined_gz = Vec::new();
        combined_gz.extend_from_slice(&system_gzip(part1));
        combined_gz.extend_from_slice(&system_gzip(&part2));
        combined_gz.extend_from_slice(&system_gzip(&part3));

        let mut expected = Vec::new();
        expected.extend_from_slice(part1);
        expected.extend_from_slice(&part2);
        expected.extend_from_slice(&part3);

        let mut dec = MultiGzipDecoder::new(io::Cursor::new(&combined_gz));
        let mut got = Vec::new();
        dec.read_to_end(&mut got).unwrap();
        assert_eq!(got, expected);
        assert_eq!(dec.members_decoded(), 3);
    }

    #[test]
    fn detects_crc_corruption() {
        let mut gz = system_gzip(b"landfill capacity 1234567890");
        let n = gz.len();
        gz[n - 8] ^= 0xFF; // flip CRC byte
        let err = decompress_gzip_bytes(&gz).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
        assert!(err.to_string().contains("CRC-32"));
    }
}

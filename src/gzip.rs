//! Gzip decoding (RFC 1952) with an output cap, over flate2's raw deflate decoder. Handles
//! concatenated members, as `gzip -d` does, and names what went wrong when it fails.

use std::fmt;

use flate2::{Crc, Decompress, FlushDecompress, Status};

/// Why gzip data was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GzipError {
    /// A member does not start with the gzip magic bytes.
    BadMagic,
    /// The header or the deflate stream is malformed.
    Corrupt,
    /// The data ends inside a member.
    Truncated,
    /// A member's CRC-32 or length does not match its contents.
    ChecksumMismatch,
    /// The output would be longer than the cap.
    OutputTooLarge,
}

impl fmt::Display for GzipError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The same words blood-cross-references prints.
        let name = match self {
            GzipError::BadMagic => "BadMagic",
            GzipError::Corrupt => "Corrupt",
            GzipError::Truncated => "Truncated",
            GzipError::ChecksumMismatch => "ChecksumMismatch",
            GzipError::OutputTooLarge => "OutputTooLarge",
        };
        write!(f, "Error.{name}")
    }
}

const FHCRC: u8 = 0x02;
const FEXTRA: u8 = 0x04;
const FNAME: u8 = 0x08;
const FCOMMENT: u8 = 0x10;
const RESERVED: u8 = 0xe0;

/// True when `bytes` start with the gzip magic number.
pub fn is_gzip(bytes: &[u8]) -> bool {
    bytes.starts_with(&[0x1f, 0x8b])
}

/// Decompresses every gzip member in `bytes`, refusing output longer than `max` bytes.
pub fn decompress(bytes: &[u8], max: u64) -> Result<Vec<u8>, GzipError> {
    let mut out = Vec::new();
    let mut at = 0;
    loop {
        at += member(&bytes[at..], max, &mut out)?;
        if at == bytes.len() {
            return Ok(out);
        }
    }
}

// Decodes the member at the start of `input` onto `out` and returns its length in bytes.
fn member(input: &[u8], max: u64, out: &mut Vec<u8>) -> Result<usize, GzipError> {
    if input.first().is_some_and(|&b| b != 0x1f) || input.get(1).is_some_and(|&b| b != 0x8b) {
        return Err(GzipError::BadMagic);
    }
    let start = header_len(input)?;
    let begin = out.len();
    let mut inflater = Decompress::new(false);
    loop {
        if out.len() == out.capacity() {
            out.reserve(64 * 1024);
        }
        let before = (inflater.total_in(), out.len());
        let consumed = usize::try_from(before.0).expect("input fits in memory");
        let status = inflater
            .decompress_vec(&input[start + consumed..], out, FlushDecompress::None)
            .map_err(|_| GzipError::Corrupt)?;
        if out.len() as u64 > max {
            return Err(GzipError::OutputTooLarge);
        }
        if status == Status::StreamEnd {
            break;
        }
        // No progress with room left to write means the input ran out mid-stream.
        if (inflater.total_in(), out.len()) == before {
            return Err(GzipError::Truncated);
        }
    }
    let end = start + usize::try_from(inflater.total_in()).expect("input fits in memory");
    let footer = input.get(end..end + 8).ok_or(GzipError::Truncated)?;
    let mut crc = Crc::new();
    crc.update(&out[begin..]);
    let want_crc = u32::from_le_bytes(footer[0..4].try_into().expect("4 bytes"));
    let want_len = u32::from_le_bytes(footer[4..8].try_into().expect("4 bytes"));
    if crc.sum() != want_crc || crc.amount() != want_len {
        return Err(GzipError::ChecksumMismatch);
    }
    Ok(end + 8)
}

// The length of the member header at the start of `input`.
fn header_len(input: &[u8]) -> Result<usize, GzipError> {
    let fixed = input.get(..10).ok_or(GzipError::Truncated)?;
    if fixed[2] != 8 || fixed[3] & RESERVED != 0 {
        return Err(GzipError::Corrupt);
    }
    let flags = fixed[3];
    let mut at = 10;
    if flags & FEXTRA != 0 {
        let len = input.get(at..at + 2).ok_or(GzipError::Truncated)?;
        at += 2 + usize::from(u16::from_le_bytes([len[0], len[1]]));
    }
    for flag in [FNAME, FCOMMENT] {
        if flags & flag != 0 {
            let rest = input.get(at..).ok_or(GzipError::Truncated)?;
            let nul = rest
                .iter()
                .position(|&b| b == 0)
                .ok_or(GzipError::Truncated)?;
            at += nul + 1;
        }
    }
    if flags & FHCRC != 0 {
        at += 2;
    }
    if at > input.len() {
        return Err(GzipError::Truncated);
    }
    Ok(at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::Compression;
    use flate2::write::GzEncoder;
    use std::io::Write;

    fn pack(data: &[u8]) -> Vec<u8> {
        let mut enc = GzEncoder::new(Vec::new(), Compression::default());
        enc.write_all(data).unwrap();
        enc.finish().unwrap()
    }

    #[test]
    fn decodes_one_member_and_concatenated_members() {
        assert_eq!(decompress(&pack(b"hello\n"), 100), Ok(b"hello\n".to_vec()));
        let mut two = pack(b"one\n");
        two.extend(pack(b"two\n"));
        assert_eq!(decompress(&two, 100), Ok(b"one\ntwo\n".to_vec()));
    }

    #[test]
    fn names_each_kind_of_damage() {
        let good = pack(&b"abcdefgh".repeat(1000));
        assert_eq!(
            decompress(&[0x1f, 0x8b, 8, 0, 0, 0], 1 << 20),
            Err(GzipError::Truncated)
        );
        assert_eq!(
            decompress(&good[..good.len() / 2], 1 << 20),
            Err(GzipError::Truncated)
        );
        assert_eq!(
            decompress(&good[..good.len() - 3], 1 << 20),
            Err(GzipError::Truncated)
        );
        let mut trailing = good.clone();
        trailing.extend(b"garbage\n");
        assert_eq!(decompress(&trailing, 1 << 20), Err(GzipError::BadMagic));
        let mut bad_crc = good.clone();
        let n = bad_crc.len();
        bad_crc[n - 8] ^= 1;
        assert_eq!(
            decompress(&bad_crc, 1 << 20),
            Err(GzipError::ChecksumMismatch)
        );
        let mut bad_method = good.clone();
        bad_method[2] = 7;
        assert_eq!(decompress(&bad_method, 1 << 20), Err(GzipError::Corrupt));
        let mut bad_block = good.clone();
        bad_block[10] = 0xff;
        assert_eq!(decompress(&bad_block, 1 << 20), Err(GzipError::Corrupt));
        assert_eq!(decompress(&good, 7999), Err(GzipError::OutputTooLarge));
        assert_eq!(decompress(&good, 8000).map(|v| v.len()), Ok(8000));
    }
}

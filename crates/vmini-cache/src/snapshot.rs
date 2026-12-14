use std::fs;
use std::io::{self, Error, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

use vmini_core::{PANEL_HEIGHT, PANEL_PIXELS, PANEL_WIDTH};

const MAGIC: &[u8; 4] = b"VMS1";

pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &byte in data {
        crc ^= byte as u32;
        let mut bit = 0;
        while bit < 8 {
            let mask = 0u32.wrapping_sub(crc & 1);
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
            bit += 1;
        }
    }
    !crc
}

pub fn encode_rle_y8(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len().saturating_mul(2));
    let mut index = 0;
    while index < raw.len() {
        let value = raw[index];
        let mut count = 1usize;
        while index + count < raw.len() && raw[index + count] == value && count < 255 {
            count += 1;
        }
        out.push(count as u8);
        out.push(value);
        index += count;
    }
    out
}

pub fn decode_rle_y8(rle: &[u8], expected_len: usize) -> io::Result<Vec<u8>> {
    if rle.len() & 1 != 0 {
        return Err(Error::new(ErrorKind::InvalidData, "odd RLE length"));
    }
    let mut out = Vec::with_capacity(expected_len);
    let mut index = 0;
    while index < rle.len() {
        let count = rle[index] as usize;
        if count == 0 || count > expected_len.saturating_sub(out.len()) {
            return Err(Error::new(ErrorKind::InvalidData, "invalid RLE count"));
        }
        let value = rle[index + 1];
        let new_len = out.len() + count;
        out.resize(new_len, value);
        index += 2;
    }
    if out.len() != expected_len {
        return Err(Error::new(ErrorKind::InvalidData, "RLE length mismatch"));
    }
    Ok(out)
}

fn invalid(message: &'static str) -> io::Error {
    Error::new(ErrorKind::InvalidData, message)
}

pub fn save_snapshot_atomic(path: &Path, y8: &[u8]) -> io::Result<usize> {
    if y8.len() != PANEL_PIXELS {
        return Err(invalid("invalid panel size"));
    }
    let rle = encode_rle_y8(y8);
    let mut bytes = Vec::with_capacity(24 + rle.len());
    bytes.extend_from_slice(MAGIC);
    bytes.extend_from_slice(&(PANEL_WIDTH as u32).to_le_bytes());
    bytes.extend_from_slice(&(PANEL_HEIGHT as u32).to_le_bytes());
    bytes.extend_from_slice(&crc32(y8).to_le_bytes());
    bytes.extend_from_slice(&crc32(&rle).to_le_bytes());
    bytes.extend_from_slice(&(rle.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&rle);

    let mut tmp = PathBuf::from(path.as_os_str());
    tmp.as_mut_os_string().push(".tmp");
    let mut file = fs::File::create(&tmp)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&tmp, path)?;
    Ok(bytes.len())
}

pub fn load_snapshot(path: &Path) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    fs::File::open(path)?.read_to_end(&mut bytes)?;
    if bytes.len() < 24 || &bytes[..4] != MAGIC {
        return Err(invalid("invalid snapshot header"));
    }
    let width = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
    let height = u32::from_le_bytes(bytes[8..12].try_into().unwrap());
    if width != PANEL_WIDTH as u32 || height != PANEL_HEIGHT as u32 {
        return Err(invalid("snapshot dimensions mismatch"));
    }
    let crc_raw = u32::from_le_bytes(bytes[12..16].try_into().unwrap());
    let crc_rle = u32::from_le_bytes(bytes[16..20].try_into().unwrap());
    let rle_len = u32::from_le_bytes(bytes[20..24].try_into().unwrap()) as usize;
    if rle_len != bytes.len() - 24 || crc32(&bytes[24..]) != crc_rle {
        return Err(invalid("snapshot RLE checksum mismatch"));
    }
    let raw = decode_rle_y8(&bytes[24..], PANEL_PIXELS)?;
    if crc32(&raw) != crc_raw {
        return Err(invalid("snapshot raw checksum mismatch"));
    }
    Ok(raw)
}

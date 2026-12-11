//! Packets and the file descriptor (PROTOCOL §8), the same formats as Lumen Code's.

use crate::util::crc16;

pub const PKT_HDR: usize = 5;
pub const PKT_OVERHEAD: usize = PKT_HDR + 2;
pub const MAX_SBN: u32 = 127;
pub const MAX_BLOCKS: u64 = MAX_SBN as u64 + 1;
pub const MAX_BLOCK_SYMBOLS: u64 = 16384;
pub const DESC_FIXED: usize = 15;
pub const FLAG_DEFLATE: u8 = 1;

/// Smallest packet payload a receiver accepts.
pub const MIN_T: usize = 16;

pub fn write_packet_header(buf: &mut [u8], tid: u16, sbn: u32, esi: u32, meta: bool) {
    buf[0] = (tid >> 8) as u8;
    buf[1] = tid as u8;
    buf[2] = if meta { 0x80 } else { 0 } | (sbn as u8 & 0x7f);
    buf[3] = (esi >> 8) as u8;
    buf[4] = esi as u8;
}

pub fn seal_packet(msg: &mut [u8]) {
    let n = msg.len();
    let c = crc16(&msg[..n - 2]);
    msg[n - 2] = (c >> 8) as u8;
    msg[n - 1] = c as u8;
}

pub fn packet_intact(msg: &[u8]) -> bool {
    let n = msg.len();
    n >= PKT_OVERHEAD && crc16(&msg[..n - 2]) == ((msg[n - 2] as u16) << 8 | msg[n - 1] as u16)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PacketId {
    pub tid: u16,
    pub meta: bool,
    pub sbn: u32,
    pub esi: u32,
}

pub fn read_packet(buf: &[u8]) -> (PacketId, &[u8]) {
    let id = PacketId {
        tid: (buf[0] as u16) << 8 | buf[1] as u16,
        meta: buf[2] & 0x80 != 0,
        sbn: (buf[2] & 0x7f) as u32,
        esi: (buf[3] as u32) << 8 | buf[4] as u32,
    };
    (id, &buf[PKT_HDR..buf.len() - 2])
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Descriptor {
    pub flags: u8,
    pub payload_length: u32,
    pub file_size: u32,
    pub crc: u32,
    pub name: String,
    /// TLV records (type, value) of a received descriptor, known or not. Version 1 defines
    /// no types, so the encoder writes none.
    pub records: Vec<(u8, Vec<u8>)>,
}

fn utf8_truncate(bytes: &[u8], max: usize) -> &[u8] {
    if bytes.len() <= max {
        return bytes;
    }
    let mut end = max;
    while end > 0 && (bytes[end] & 0xc0) == 0x80 {
        end -= 1;
    }
    &bytes[..end]
}

pub fn encode_descriptor(d: &Descriptor, t: usize) -> Vec<u8> {
    let mut out = vec![0u8; t];
    let name = utf8_truncate(d.name.as_bytes(), 255.min(t.saturating_sub(DESC_FIXED)));
    out[0] = 1;
    out[1] = d.flags;
    out[2..6].copy_from_slice(&d.payload_length.to_be_bytes());
    out[6..10].copy_from_slice(&d.file_size.to_be_bytes());
    out[10..14].copy_from_slice(&d.crc.to_be_bytes());
    out[14] = name.len() as u8;
    out[DESC_FIXED..DESC_FIXED + name.len()].copy_from_slice(name);
    out
}

/// Why a descriptor is not valid (§8.4): the first rule that fails.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DescriptorError {
    Version,
    Flags,
    NameLength,
    NameUtf8,
    Tlv,
    /// L != F without compression
    Length,
    /// more than 128 source blocks
    Blocks,
}

/// Descriptor validity (§8.4). `data` is the T payload bytes of metadata packet 0.
pub fn parse_descriptor(data: &[u8]) -> Result<Descriptor, DescriptorError> {
    let t = data.len();
    if t < DESC_FIXED || data[0] != 1 {
        return Err(DescriptorError::Version);
    }
    let flags = data[1];
    if flags & !FLAG_DEFLATE != 0 {
        return Err(DescriptorError::Flags);
    }
    let nl = data[14] as usize;
    if nl > t - DESC_FIXED {
        return Err(DescriptorError::NameLength);
    }
    let name = std::str::from_utf8(&data[DESC_FIXED..DESC_FIXED + nl]).map_err(|_| DescriptorError::NameUtf8)?.to_string();
    let mut records = Vec::new();
    let mut p = DESC_FIXED + nl;
    while p < t && data[p] != 0 {
        if p + 2 > t || p + 2 + data[p + 1] as usize > t {
            return Err(DescriptorError::Tlv);
        }
        let len = data[p + 1] as usize;
        records.push((data[p], data[p + 2..p + 2 + len].to_vec()));
        p += 2 + len;
    }
    let u32at = |o: usize| u32::from_be_bytes([data[o], data[o + 1], data[o + 2], data[o + 3]]);
    let (payload_length, file_size) = (u32at(2), u32at(6));
    if flags & FLAG_DEFLATE == 0 && payload_length != file_size {
        return Err(DescriptorError::Length);
    }
    let kt = (payload_length as u64).div_ceil(t as u64).max(1);
    if kt.div_ceil(MAX_BLOCK_SYMBOLS) > MAX_BLOCKS {
        return Err(DescriptorError::Blocks);
    }
    Ok(Descriptor { flags, payload_length, file_size, crc: u32at(10), name, records })
}

pub fn decode_descriptor(data: &[u8]) -> Option<Descriptor> {
    parse_descriptor(data).ok()
}

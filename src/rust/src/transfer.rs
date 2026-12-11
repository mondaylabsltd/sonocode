//! Sender (file -> packets -> ggwave messages) and Receiver (messages -> file), PROTOCOL §4–§8.
//!
//! Every message on the air is a standard ggwave message ([`crate::ggwave`]). Two kinds:
//! a short text (at most 140 bytes of UTF-8), as any ggwave app sends it; or a SonoCode packet,
//! the byte 0xF5 (never the first byte of UTF-8 text) and the packet (5 bytes of header,
//! T = 128 bytes, CRC-16), 136 bytes in all. A file goes as fountain-coded packets.

use crate::deflate;
use crate::fountain::{Decoder, Encoder};
use crate::ggwave::{self, MAX_PAYLOAD, PROTOCOL_FASTEST};
use crate::packet::{
    encode_descriptor, packet_intact, parse_descriptor, read_packet, seal_packet, write_packet_header, Descriptor,
    FLAG_DEFLATE, MAX_BLOCKS, MIN_T, PKT_HDR, PKT_OVERHEAD,
};
use crate::util::{crc32, mix32};
use std::collections::HashMap;

pub use crate::ggwave::FS;
pub use crate::packet::MAX_BLOCK_SYMBOLS;

/// Packet payload bytes.
pub const PACKET_T: usize = 128;
/// First byte of a SonoCode packet message.
pub const MARK: u8 = 0xf5;
/// Samples of silence after each message (0.1 s).
pub const GAP: usize = 4800;
/// Name of a received plain message.
pub const MESSAGE_NAME: &str = "message.txt";

/// Whether `bytes` can go as a plain ggwave text message.
pub fn is_plain_message(bytes: &[u8]) -> bool {
    !bytes.is_empty() && bytes.len() <= MAX_PAYLOAD && bytes[0] != MARK && std::str::from_utf8(bytes).is_ok()
}

/// Fountain seed of source block `sbn` of transfer `tid`.
pub fn fountain_seed(tid: u16, sbn: u32) -> u32 {
    mix32((tid as u32).wrapping_mul(0x10001).wrapping_add(0x51ed).wrapping_add(sbn.wrapping_mul(0x9e37_79b9)))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BlockPlan {
    pub kt: u32,
    pub z: u32,
    pub sizes: Vec<u32>,
    pub starts: Vec<u32>,
}

pub fn block_plan(payload_length: u64, t: usize) -> Option<BlockPlan> {
    let kt = (payload_length.div_ceil(t as u64)).max(1);
    let z = kt.div_ceil(MAX_BLOCK_SYMBOLS);
    if z > MAX_BLOCKS {
        return None;
    }
    let (kt, z) = (kt as u32, z as u32);
    let ks = kt / z;
    let zl = kt - ks * z;
    let mut sizes = Vec::new();
    let mut starts = Vec::new();
    let mut at = 0;
    for b in 0..z {
        let k = if b < zl { ks + 1 } else { ks };
        sizes.push(k);
        starts.push(at);
        at += k;
    }
    Some(BlockPlan { kt, z, sizes, starts })
}

pub struct Prepared {
    pub payload: Vec<u8>,
    pub descriptor: Descriptor,
    /// A short text sent as one plain ggwave message (then `payload` is unused).
    pub message: Option<Vec<u8>>,
}

/// Build the payload (optionally DEFLATE-compressed when that helps) and the descriptor.
pub fn prepare(file: &[u8], name: &str, compress: bool) -> Prepared {
    let crc = crc32(file);
    let mut payload = file.to_vec();
    let mut flags = 0u8;
    if compress && file.len() > 64 {
        let z = deflate::deflate(file);
        if (z.len() as f64) < file.len() as f64 * 0.97 {
            payload = z;
            flags |= FLAG_DEFLATE;
        }
    }
    let descriptor = Descriptor { flags, payload_length: payload.len() as u32, file_size: file.len() as u32, crc, name: name.into(), records: Vec::new() };
    Prepared { payload, descriptor, message: None }
}

/// A short text as one plain ggwave message, when it fits (else as a file).
pub fn prepare_message(text: &[u8], name: &str) -> Prepared {
    let mut p = prepare(text, name, true);
    if is_plain_message(text) {
        p.message = Some(text.to_vec());
    }
    p
}

/// Reference speeds: (name, ggwave protocol).
pub const SPEEDS: [(&str, u8); 3] = [("robust", ggwave::PROTOCOL_NORMAL), ("normal", ggwave::PROTOCOL_FAST), ("fast", PROTOCOL_FASTEST)];

/// Samples of one message of `length` bytes, with the gap after it.
pub fn message_samples(protocol: u8, length: usize) -> usize {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static CACHE: OnceLock<Mutex<HashMap<(u8, usize), usize>>> = OnceLock::new();
    let mut c = CACHE.get_or_init(|| Mutex::new(HashMap::new())).lock().unwrap_or_else(|e| e.into_inner());
    *c.entry((protocol, length)).or_insert_with(|| ggwave::encode(&vec![0u8; length.max(1)], protocol).map(|w| w.len()).unwrap_or(0) + GAP)
}

/// Net file bytes per second of a protocol (packets of T bytes).
pub fn payload_rate(protocol: u8) -> f64 {
    PACKET_T as f64 / (message_samples(protocol, 1 + PKT_OVERHEAD + PACKET_T) as f64 / FS as f64)
}

pub struct Sender {
    pub tid: u16,
    pub t: usize,
    pub protocol: u8,
    pub plan: BlockPlan,
    /// a short text sent as one plain message
    pub message: Option<Vec<u8>>,
    encs: Vec<Encoder>,
    desc: Vec<u8>,
    counter: u64,
    /// messages sent
    pub sent: u64,
}

impl Sender {
    pub fn new(prepared: &Prepared, protocol: u8, tid: u16) -> Option<Sender> {
        if protocol > PROTOCOL_FASTEST {
            return None;
        }
        let t = PACKET_T;
        let plan = block_plan(prepared.payload.len() as u64, t)?;
        let mut padded = prepared.payload.clone();
        padded.resize(plan.kt as usize * t, 0);
        let encs = (0..plan.z as usize)
            .map(|b| {
                let s = plan.starts[b] as usize * t;
                Encoder::new(&padded[s..s + plan.sizes[b] as usize * t], t, fountain_seed(tid, b as u32))
            })
            .collect();
        let desc = encode_descriptor(&prepared.descriptor, t);
        Some(Sender { tid, t, protocol, plan, message: prepared.message.clone(), encs, desc, counter: 0, sent: 0 })
    }

    /// Source symbols of the file (0 for a plain message).
    pub fn k(&self) -> u32 {
        if self.message.is_some() {
            0
        } else {
            self.plan.kt
        }
    }

    /// Change the ggwave protocol; receivers keep their progress.
    pub fn set_speed(&mut self, protocol: u8) -> bool {
        if protocol > PROTOCOL_FASTEST {
            return false;
        }
        self.protocol = protocol;
        true
    }

    pub fn bytes_per_second(&self) -> f64 {
        payload_rate(self.protocol)
    }

    /// Seconds of sound for one pass at the current speed, with no message lost.
    pub fn estimate(&self) -> f64 {
        if let Some(m) = &self.message {
            return message_samples(self.protocol, m.len()) as f64 / FS as f64;
        }
        let k = self.k() as usize;
        let n = k + k.div_ceil(8) + 2;
        (n * message_samples(self.protocol, 1 + PKT_OVERHEAD + self.t)) as f64 / FS as f64
    }

    /// The payload of the next message (reference schedule, §6.2): a plain message repeats;
    /// otherwise the descriptor first, then after every 8 data packets (every 2 for a file of a
    /// few packets), and fountain packets in between.
    pub fn next_payload(&mut self) -> Vec<u8> {
        self.sent += 1;
        if let Some(m) = &self.message {
            return m.clone();
        }
        let k = self.t + PKT_OVERHEAD;
        let mut msg = vec![0u8; 1 + k];
        msg[0] = MARK;
        let pkt = &mut msg[1..];
        let every = if self.k() <= 4 { 3 } else { 9 };
        if (self.sent - 1) % every == 0 {
            write_packet_header(pkt, self.tid, 0, 0, true);
            pkt[PKT_HDR..PKT_HDR + self.t].copy_from_slice(&self.desc);
        } else {
            let z = self.plan.z as u64;
            let b = (self.counter % z) as usize;
            let esi = ((self.counter / z) & 0xffff) as u32;
            write_packet_header(pkt, self.tid, b as u32, esi, false);
            self.encs[b].encode(esi, &mut pkt[PKT_HDR..PKT_HDR + self.t]);
            self.counter += 1;
        }
        seal_packet(pkt);
        msg
    }

    /// The next message as sound (48 kHz), with its gap of silence.
    pub fn next_chunk(&mut self) -> Vec<f32> {
        let p = self.next_payload();
        let mut w = ggwave::encode(&p, self.protocol).unwrap_or_default();
        w.resize(w.len() + GAP, 0.0);
        w
    }
}

/// Limits of a receiver (§11.4). The defaults are the reference values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// a transfer with a larger payload or file is refused (bytes)
    pub max_size: u64,
    /// data packets kept for each transfer before its descriptor arrives
    pub max_kept: usize,
    /// transfer keys kept at the same time
    pub max_transfers: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits { max_size: 32 << 20, max_kept: 4096, max_transfers: 4 }
    }
}

/// State of one transfer key (TID, T), §11.2.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Collecting,
    Receiving,
    Refused,
    Complete,
}

/// What the receiver did with a packet (§11.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Discard,
    /// kept until the descriptor arrives
    Keep,
    /// given to a block decoder
    Add,
    /// descriptor accepted
    Accept,
    /// descriptor accepted, transfer over a limit
    Refuse,
}

struct Inbound {
    tid: u16,
    t: usize,
    touched: u64,
    state: State,
    /// the accepted descriptor: all T bytes, and parsed
    desc_bytes: Vec<u8>,
    desc: Option<Descriptor>,
    plan: Option<BlockPlan>,
    /// data packets before the descriptor, by (SBN, ESI)
    kept: HashMap<(u32, u32), Vec<u8>>,
    /// one decoder per block, None once the block is decoded
    decs: Vec<Option<Decoder>>,
    outs: Vec<Option<Vec<u8>>>,
    /// symbol count of the last failed decode of each block
    last_try: Vec<usize>,
}

impl Inbound {
    fn new(tid: u16, t: usize) -> Inbound {
        Inbound {
            tid,
            t,
            touched: 0,
            state: State::Collecting,
            desc_bytes: Vec::new(),
            desc: None,
            plan: None,
            kept: HashMap::new(),
            decs: Vec::new(),
            outs: Vec::new(),
            last_try: Vec::new(),
        }
    }

    /// Discard all state of the key (§11.2).
    fn reset(&mut self) {
        let touched = self.touched;
        *self = Inbound::new(self.tid, self.t);
        self.touched = touched;
    }

    fn received(&self) -> u32 {
        match (self.state, &self.plan) {
            (State::Collecting, _) => self.kept.len() as u32,
            (State::Complete, Some(plan)) => plan.kt,
            (State::Receiving, Some(plan)) => (0..plan.z as usize)
                .map(|b| if self.outs[b].is_some() { plan.sizes[b] } else { self.decs[b].as_ref().map_or(0, |d| d.count() as u32) })
                .sum(),
            _ => 0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Progress {
    pub tid: u16,
    pub t: usize,
    pub state: State,
    pub name: Option<String>,
    pub size: Option<u32>,
    pub payload_length: Option<u32>,
    pub received: u32,
    pub needed: Option<u32>,
    pub blocks: u32,
    pub done: bool,
}

pub enum Finish {
    File { name: String, bytes: Vec<u8> },
    /// A plain ggwave text message.
    Message { bytes: Vec<u8> },
    /// The file check failed (§11.3); the transfer starts again from new packets.
    ChecksumError,
}

#[derive(Default)]
pub struct Receiver {
    limits: Limits,
    transfers: HashMap<(u16, usize), Inbound>,
    active: Option<(u16, usize)>,
    clock: u64,
}

impl Receiver {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_limits(limits: Limits) -> Self {
        Receiver { limits, ..Self::default() }
    }

    /// Give one packet (k bytes, the message of a codeword) to the transfer state machine.
    pub fn push(&mut self, packet: &[u8]) -> Action {
        if packet.len() < PKT_OVERHEAD + MIN_T || !packet_intact(packet) {
            return Action::Discard;
        }
        let (id, data) = read_packet(packet);
        let mut desc = None;
        if id.meta {
            if id.sbn != 0 || id.esi != 0 {
                return Action::Discard; // reserved metadata (§8.3)
            }
            match parse_descriptor(data) {
                Ok(d) => desc = Some(d),
                Err(_) => return Action::Discard,
            }
        }
        let key = (id.tid, data.len());
        if !self.transfers.contains_key(&key) && self.transfers.len() >= self.limits.max_transfers {
            if let Some(old) = self.transfers.iter().min_by_key(|(_, t)| t.touched).map(|(k, _)| *k) {
                self.transfers.remove(&old);
            }
        }
        self.clock += 1;
        let limits = self.limits;
        let tr = self.transfers.entry(key).or_insert_with(|| Inbound::new(id.tid, data.len()));
        tr.touched = self.clock;
        self.active = Some(key);

        if let Some(d) = desc {
            if tr.desc.is_some() {
                if tr.desc_bytes == data {
                    return Action::Discard;
                }
                tr.reset(); // another transfer with the same key, or a wrong descriptor (§11.2)
            }
            return accept(tr, d, data, &limits);
        }
        match tr.state {
            State::Collecting => {
                let k = (id.sbn, id.esi);
                if tr.kept.contains_key(&k) || tr.kept.len() >= limits.max_kept {
                    return Action::Discard;
                }
                tr.kept.insert(k, data.to_vec());
                Action::Keep
            }
            State::Receiving => match tr.decs.get_mut(id.sbn as usize) {
                Some(Some(dec)) => {
                    if dec.add(id.esi, data) {
                        Action::Add
                    } else {
                        Action::Discard
                    }
                }
                _ => Action::Discard,
            },
            State::Refused | State::Complete => Action::Discard,
        }
    }

    pub fn progress(&self) -> Option<Progress> {
        let tr = self.transfers.get(self.active.as_ref()?)?;
        Some(Progress {
            tid: tr.tid,
            t: tr.t,
            state: tr.state,
            name: tr.desc.as_ref().map(|d| d.name.clone()),
            size: tr.desc.as_ref().map(|d| d.file_size),
            payload_length: tr.desc.as_ref().map(|d| d.payload_length),
            received: tr.received(),
            needed: tr.plan.as_ref().map(|p| p.kt),
            blocks: tr.plan.as_ref().map_or(0, |p| p.z),
            done: tr.state == State::Complete,
        })
    }

    /// Decode what can be decoded in the active transfer and, when every block is decoded,
    /// do the file check (§11.3). A failed check resets the transfer.
    pub fn try_finish(&mut self) -> Option<Finish> {
        let key = self.active?;
        let tr = self.transfers.get_mut(&key)?;
        if tr.state != State::Receiving {
            return None;
        }
        let plan = tr.plan.clone()?;
        for b in 0..plan.z as usize {
            let Some(dec) = tr.decs[b].as_mut() else { continue };
            if dec.count() < dec.k() as usize || dec.count() == tr.last_try[b] {
                continue;
            }
            tr.last_try[b] = dec.count();
            if let Some(out) = dec.decode() {
                tr.outs[b] = Some(out);
                tr.decs[b] = None;
            }
        }
        if tr.outs.iter().any(|o| o.is_none()) {
            return None;
        }
        let d = tr.desc.clone()?;
        let mut payload = Vec::with_capacity(plan.kt as usize * tr.t);
        for o in tr.outs.iter() {
            payload.extend_from_slice(o.as_ref().unwrap());
        }
        payload.truncate(d.payload_length as usize);
        let bytes = if d.flags & FLAG_DEFLATE != 0 { deflate::inflate(&payload, d.file_size as usize) } else { Some(payload) };
        match bytes {
            Some(bytes) if bytes.len() == d.file_size as usize && crc32(&bytes) == d.crc => {
                tr.state = State::Complete;
                tr.decs = Vec::new();
                tr.outs = Vec::new();
                Some(Finish::File { name: d.name, bytes })
            }
            _ => {
                tr.reset();
                Some(Finish::ChecksumError)
            }
        }
    }
}

/// Accept a descriptor (§11.2): plan the blocks, refuse a transfer over the limits, or make
/// the decoders and give them the kept packets.
fn accept(tr: &mut Inbound, d: Descriptor, bytes: &[u8], limits: &Limits) -> Action {
    let Some(plan) = block_plan(d.payload_length as u64, tr.t) else { return Action::Discard };
    tr.desc_bytes = bytes.to_vec();
    let too_large = (d.payload_length.max(d.file_size) as u64) > limits.max_size;
    tr.desc = Some(d);
    if too_large {
        tr.plan = Some(plan);
        tr.state = State::Refused;
        tr.kept.clear();
        return Action::Refuse;
    }
    tr.decs = (0..plan.z).map(|b| Some(Decoder::new(plan.sizes[b as usize], tr.t, fountain_seed(tr.tid, b)))).collect();
    tr.outs = vec![None; plan.z as usize];
    tr.last_try = vec![usize::MAX; plan.z as usize];
    for ((sbn, esi), bytes) in tr.kept.drain() {
        if let Some(Some(dec)) = tr.decs.get_mut(sbn as usize) {
            dec.add(esi, &bytes);
        }
    }
    tr.plan = Some(plan);
    tr.state = State::Receiving;
    Action::Accept
}

/// What the receiver has heard.
#[derive(Clone, Debug, Default)]
pub struct Stats {
    /// ggwave messages decoded
    pub messages: u64,
    /// of them SonoCode packets, and those whose CRC checked
    pub packets: u64,
    pub good_packets: u64,
    /// plain text messages
    pub plain: u64,
    /// RMS of the last samples pushed
    pub level: f64,
}

/// Microphone to file: ggwave (sound -> messages) and the transfer state machine.
pub struct AudioReceiver {
    decoder: Option<ggwave::Decoder>,
    pub receiver: Receiver,
    done: Vec<Finish>,
    stats: Stats,
}

impl Default for AudioReceiver {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioReceiver {
    pub fn new() -> Self {
        Self::with_limits(Limits::default())
    }

    pub fn with_limits(limits: Limits) -> Self {
        AudioReceiver { decoder: ggwave::Decoder::new(), receiver: Receiver::with_limits(limits), done: Vec::new(), stats: Stats::default() }
    }

    /// Feed 48 kHz mono samples; returns the payloads of the messages heard.
    pub fn push(&mut self, samples: &[f32]) -> Vec<Vec<u8>> {
        if !samples.is_empty() {
            self.stats.level = (samples.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / samples.len() as f64).sqrt();
        }
        let Some(dec) = self.decoder.as_mut() else { return Vec::new() };
        let heard = dec.push(samples);
        let mut packets = false;
        for p in &heard {
            self.stats.messages += 1;
            if p[0] == MARK && p.len() > 1 + PKT_OVERHEAD {
                self.stats.packets += 1;
                if packet_intact(&p[1..]) {
                    self.stats.good_packets += 1;
                    self.receiver.push(&p[1..]);
                    packets = true;
                }
            } else if is_plain_message(p) {
                self.stats.plain += 1;
                self.done.push(Finish::Message { bytes: p.clone() });
            }
        }
        if packets {
            if let Some(r) = self.receiver.try_finish() {
                self.done.push(r);
            }
        }
        heard
    }

    /// The next finished file or message (or failed file check), once.
    pub fn result(&mut self) -> Option<Finish> {
        if self.done.is_empty() {
            None
        } else {
            Some(self.done.remove(0))
        }
    }

    pub fn progress(&self) -> Option<Progress> {
        self.receiver.progress()
    }

    pub fn stats(&self) -> &Stats {
        &self.stats
    }
}

# SonoCode v1 — Protocol Specification

[中文](PROTOCOL.zh-CN.md)

Status: draft 2, 2026-12-11.

SonoCode sends a message or a file from one device to another with sound. The sender plays a stream of short sounds through a loudspeaker; the receiver listens with a microphone and rebuilds the message or the file. There is no network, no pairing and no return channel: the receiver can start at any time, and it loses nothing when it misses a sound.

Every sound is a standard [ggwave](https://github.com/ggerganov/ggwave) message (ggwave by Georgi Gerganov, MIT licence). A short text is sent as a plain ggwave message, exactly as any ggwave application sends one. A file, or a longer text, is sent as fountain-coded packets, one packet in each ggwave message.

This document specifies the physical layer by reference to ggwave (section 4), the two kinds of message (5), the packets and the file descriptor (6), the fountain code (7), and the rules for senders and receivers (8–10). The JavaScript reference implementation is in [`src/core`](../src/core); [`test/vectors/sonocode-vectors.json`](../test/vectors/sonocode-vectors.json) holds the conformance vectors.

The layers above the physical layer (packets, file descriptor, fountain code, transfer state machine) are those of Lumen Code v1, the screen-to-camera protocol from which SonoCode was derived. Only the packet size is fixed differently (§6.1).

## 1 Scope

This document specifies:

- the ggwave messages that SonoCode uses: protocols, mode, sample rate;
- the two kinds of message: plain text messages and packet messages;
- packets, the file descriptor, the payload and the fountain code;
- what a sender must do and what a receiver must do, including limits and security rules.

It does not specify ggwave itself. The modulation, the sound markers and the Reed–Solomon code of a ggwave message are those of the ggwave version named in §4.1. Section 4.3 summarises them (informative).

## 2 Conventions

### 2.1 Requirement words

MUST, MUST NOT, SHOULD, SHOULD NOT and MAY are as in RFC 2119.

### 2.2 Numbers and operators

`0x` marks a hexadecimal number. `floor`, `ceil`, `mod` (result in 0 … m − 1), `AND`, `OR`, `XOR`, `<<` and `>>` have their usual meaning. "32-bit arithmetic" means modulo 2^32, unsigned. Multi-byte integers are big-endian.

### 2.3 Byte and bit order

Bits of a byte are numbered from the most significant (bit 7).

### 2.4 Terminology

| Term | Meaning |
|---|---|
| message | one ggwave message: a sound that carries 1 to 140 payload bytes (§4) |
| plain message | a message whose payload is a text in UTF-8 (§5.2) |
| packet message | a message whose payload is the byte 0xF5 and a packet (§5.3) |
| packet | 7 + T bytes: header, T payload bytes, CRC-16 (§6) |
| transfer | all packet messages of one file, identified by TID |
| valid UTF-8 | a byte sequence that is well-formed UTF-8 as defined in RFC 3629 |

## 3 Overview (informative)

1. A short text (1 to 140 bytes of UTF-8) is sent as it is: one ggwave message, repeated until the user stops. Any ggwave application can read it.
2. A file, or a longer text, is optionally compressed with DEFLATE and cut into source symbols of T = 128 bytes. A Raptor-style fountain code makes an endless stream of encoding symbols from them.
3. Each encoding symbol becomes a packet: transfer ID, block and symbol numbers, 128 payload bytes, CRC-16. The first byte 0xF5 and the packet make a message of 136 bytes. The file descriptor (name, size, CRC-32) goes in the same way, in the first message and in every 9th after it.
4. ggwave plays each message as a start marker, the length and the Reed–Solomon-protected bytes as runs of six pure tones between 1.9 and 6.3 kHz, and an end marker. The sender leaves 0.1 s of silence between messages. Three ggwave protocols give three speeds: 9.65, 14.06 and 25.9 file bytes per second.
5. The receiver decodes the ggwave messages. It shows a plain message as a received text. It gives the packets to the fountain decoder; the file arrives when enough packets of any messages have arrived (about K + 2 for K source symbols, and one descriptor).

0xF5 never occurs in UTF-8, so the first byte of a message tells the two kinds apart.

## 4 Physical layer: ggwave

### 4.1 Reference

A SonoCode message is a ggwave message as produced and decoded by ggwave at commit `060aec7` (vendored in [`third_party/ggwave`](../third_party/ggwave)), with these parameters:

| Parameter | Value |
|---|---|
| sample rate (input, output and internal) | 48 000 Hz |
| samples per frame | 1024 (ggwave's default) |
| payload length | variable (`payloadLength` = −1): messages with sound markers |
| sound marker threshold | 3.0 (ggwave's default) |
| DSS (direct sequence spread) | off |
| protocol | `GGWAVE_PROTOCOL_AUDIBLE_NORMAL` (0), `_FAST` (1) or `_FASTEST` (2) |
| payload | 1 to 140 bytes |

- A sender MUST send only messages of the three audible protocols above, in variable-length mode, at the parameters above.
- A receiver MUST decode messages of all three audible protocols. It MAY decode other ggwave protocols.
- An implementation MAY use another ggwave build or its own implementation, provided that it produces and decodes the same messages. The C++ library and the official WebAssembly build (npm `ggwave` 0.4.0) produce and decode each other's messages.

### 4.2 Protocols

From ggwave's `Protocols::kDefault()`:

| Protocol | Id | freqStart | framesPerTx | bytesPerTx | extra |
|---|---|---|---|---|---|
| Normal | 0 | 40 | 9 | 3 | 1 |
| Fast | 1 | 40 | 6 | 3 | 1 |
| Fastest | 2 | 40 | 3 | 3 | 1 |

At 48 kHz and 1024 samples per frame, a frame lasts 21.33 ms and one FFT bin is 46.875 Hz, so freqStart 40 is 1875 Hz. A group of 3 bytes sounds for framesPerTx frames: 192 ms (Normal), 128 ms (Fast), 64 ms (Fastest). All three protocols use the same tones and the same markers; they differ only in the duration of each group.

### 4.3 The sound of a message (informative)

This summarises ggwave; the code of §4.1 is normative.

- **Tones.** Tone k (k = 0 … 95) has the frequency (40 + k) · 46.875 Hz: 1875 to 6328.125 Hz.
- **Start marker.** 16 frames. For i = 0 … 15 it plays tone `2i` if i is even and tone `2i + 1` if i is odd (16 tones between 1875 and 3328 Hz).
- **Data.** The first byte is the payload length n, protected by 2 Reed–Solomon parity bytes (3 bytes). Then come the n payload bytes and `E(n)` Reed–Solomon parity bytes, where `E(n) = 2` if n < 4, else `max(4, 2 · floor(n / 5))`. These bytes are sent 3 at a time. Each byte gives two 4-bit values (low, then high); value d of the j-th 4-bit value of a group (j = 0 … 5) is tone `16 · j + d`. So each group sounds as six simultaneous pure tones.
- **End marker.** 16 frames, the other tone of each pair: tone `2i + 1` if i is even and `2i` if i is odd.
- **Level.** Each frame is divided by the number of its tones and multiplied by the volume. The reference implementations use volume 50 (of 100), an RMS of about 0.12 before the player's volume. The volume is the sender's choice; a receiver MUST NOT depend on it.

The duration of a message of n bytes is

```
frames(n)  = 2 · 16 + framesPerTx · ceil((3 + n + E(n)) / 3)
seconds(n) = 1024 · frames(n) / 48000
```

| Message | Normal | Fast | Fastest |
|---|---|---|---|
| 30 bytes (a short text) | 3.563 s | 2.603 s | 1.643 s |
| 136 bytes (a packet message) | 13.163 s | 9.003 s | 4.843 s |
| 140 bytes (the maximum) | 13.547 s | 9.259 s | 4.971 s |

### 4.4 Sample rate

Senders and receivers MUST run ggwave at 48 kHz for input and output. A device that plays or records at another rate MUST convert the samples itself (the reference platforms do). ggwave's own resampler, used when its input or output rate differs from 48 kHz, was found unreliable at other rates and is not used.

## 5 Messages

### 5.1 Two kinds

Let `m` be the payload of a decoded message (1 to 140 bytes).

| Condition | Kind |
|---|---|
| `m[0] = 0xF5` | packet message (§5.3) |
| `m[0] ≠ 0xF5` and m is valid UTF-8 | plain message (§5.2) |
| otherwise | not a SonoCode message: a receiver MUST ignore it |

The byte 0xF5 never occurs in valid UTF-8 (RFC 3629), so a plain message can never be mistaken for a packet message.

### 5.2 Plain messages

A plain message is a text: its payload is the text in UTF-8, with no prefix, no terminator and no checksum of SonoCode. It is the message any ggwave application sends for a text, and any ggwave application can show it.

- A sender MAY send a text of 1 to 140 bytes of valid UTF-8 as a plain message. A text that is longer, or that the sender does not send as a plain message, goes as a file named `message.txt` (§6.4).
- The sender SHOULD repeat the plain message until the user stops it.
- A receiver delivers a plain message as a received text, named `message.txt`. A plain message has no transfer ID: a receiver cannot tell a repetition from a new message with the same text. It MAY deliver repetitions once.
- A plain message is protected only by ggwave's Reed–Solomon code. The text a receiver delivers is valid UTF-8, but nothing else checks it.

A byte order mark (EF BB BF) at the start is part of the text. Texts from other ggwave applications are plain messages too, if they are valid UTF-8.

### 5.3 Packet messages

A packet message is the byte 0xF5 followed by one packet (§6): `1 + 7 + T` bytes.

- In version 1, T is 128, so a packet message has 136 bytes.
- A receiver MUST accept T = 128. It MAY accept other values of T from 16 to 132 (the largest that fits in 140 bytes); the reference receiver does.
- A receiver MUST discard a packet message with fewer than 1 + 7 + 16 bytes.

## 6 Packets

### 6.1 Format

A packet is the 7 + T bytes of a packet message after the byte 0xF5. With T = 128:

| Bytes | Field |
|---|---|
| 0–1 | transfer ID (TID) |
| 2 | bit 7: M (metadata flag); bits 6–0: SBN (source block number) |
| 3–4 | ESI (encoding symbol ID) |
| 5 … 132 | payload, T = 128 bytes |
| 133–134 | CRC-16/CCITT-FALSE of bytes 0 … 132 (Appendix A.3) |

- In version 1, T is 128 at every speed.
- A receiver identifies a transfer by the pair (TID, T).
- A receiver MUST discard a packet with a wrong CRC.

### 6.2 Data packets

If M is 0, the packet is a data packet. The payload is fountain symbol ESI of source block SBN (§7). A sender MUST use only `SBN < Z` (§7.2).

### 6.3 Metadata packets

If M is 1, the packet is a metadata packet. ESI is the metadata index. The sender MUST set SBN to 0. A receiver MUST discard a metadata packet with SBN ≠ 0.

- Index 0 is the file descriptor (§6.4).
- Other indexes are reserved (§11). A receiver MUST discard metadata packets with other indexes.

### 6.4 File descriptor

The file descriptor fills the T payload bytes of metadata packet 0:

| Bytes | Field |
|---|---|
| 0 | descriptor version = 1 |
| 1 | flags; bit 0 = payload is raw DEFLATE; bits 1–7 = 0 |
| 2–5 | payload length L |
| 6–9 | file size F |
| 10–13 | CRC-32 of the file (Appendix A.3) |
| 14 | name length N |
| 15 … 14 + N | file name, UTF-8 |
| after the name | list of TLV records |
| remainder | 0 |

**The name.** The name is for display and for a suggested file name. N can be 0. N MUST NOT be more than `min(255, T − 15)`, which is 113 for T = 128. If the name is longer, the sender MUST cut it at a UTF-8 character boundary (to at most 113 bytes). A text that is not sent as a plain message (§5.2) is sent as a file named `message.txt`, UTF-8.

**The TLV list.** A TLV record has a type byte, a length byte `ℓ` and `ℓ` value bytes. Parse the list from the byte after the name:

```
p = 15 + N
while p < T:
    type = byte[p]
    if type = 0: stop                          end of the list
    if p + 2 > T: the descriptor is malformed
    ℓ = byte[p + 1]
    if p + 2 + ℓ > T: the descriptor is malformed
    the record is (type, bytes p + 2 … p + 1 + ℓ)
    p = p + 2 + ℓ
```

Version 1 defines no TLV types. A receiver MUST ignore records with unknown types. The sender MUST fill the bytes after the list with 0.

**Validity.** A descriptor is valid only if: the version is 1; flags bits 1–7 are 0; `N ≤ T − 15`; the name is valid UTF-8; the TLV list is not malformed; if flags bit 0 is 0, then `L = F`; and the number of source blocks Z (§7.2) is not more than 128. A receiver MUST discard a descriptor that is not valid. The descriptor MUST NOT change during a transfer.

## 7 Payload, source blocks and fountain code

### 7.1 Payload

If flags bit 0 is 1, the payload is the file compressed with raw DEFLATE (RFC 1951). Otherwise the payload is the file. A sender MAY compress. A receiver MUST be able to decompress. A compressed payload is exactly one raw DEFLATE stream; it ends with the block that has BFINAL = 1, and no byte follows that block.

### 7.2 Source symbols and source blocks

```
Kt = max(1, ceil(L / T))           total source symbols
Z  = ceil(Kt / 16384)              number of source blocks
KS = floor(Kt / Z)
ZL = Kt − KS · Z
K[b]     = KS + 1 if b < ZL, else KS
start[b] = K[0] + … + K[b − 1]
```

Global source symbol `i` is payload bytes `i · T` to `i · T + T − 1`; use zero bytes after the end of the payload. Block `b` has the source symbols `start[b]` to `start[b] + K[b] − 1`. Z MUST NOT be more than 128, so with T = 128 a payload has at most 2^21 symbols (256 MiB).

Examples with T = 128:

| L | Kt | Z | K[0], K[Z − 1] |
|---|---|---|---|
| 1 | 1 | 1 | 1, 1 |
| 600 | 5 | 1 | 5, 5 |
| 2 097 153 (= 128 · 16 384 + 1) | 16 385 | 2 | 8193, 8192 |
| 33 554 432 (32 MiB) | 262 144 | 16 | 16 384, 16 384 |

### 7.3 Seed

```
seed[b] = mix32(TID · 65537 + 0x51ED + b · 0x9E3779B9)          32-bit arithmetic
```

### 7.4 Parameters

For a block with K source symbols (in §7.4 to §7.7, X and L are local names):

```
X  = the smallest integer ≥ 2 with X · (X − 1) ≥ 2 · K
S  = max(3, ceil(K / 100) + X); then increase S by 1 until K + S is a prime
W  = K + S
P  = 12 + bitlen(K)
P1 = the smallest prime > P
L  = W + P
```

### 7.5 Intermediate symbols

The encoder makes L intermediate symbols `C[0] … C[L − 1]` of T bytes each. `⊕` is the bytewise XOR.

1. For `i = 0 … K − 1`: `C[i]` = source symbol `i` of the block.
2. For `h = 0 … P − 1`: `C[W + h]` = ⊕ of `C[i]` for all `i` in `PI(h)`.
3. For `s = 0 … S − 1`: `C[K + s]` = ⊕ of `C[i]` for all `i` in `LDPC(s)`, ⊕ `C[W + (s mod P)]` ⊕ `C[W + ((s + 1) mod P)]`.

Do step 2 before step 3.

```
PI(h):
    rng = Rng(mix32(seed XOR ((h + 1) · 0x5BD1E995)))
    for i = 0, 32, 64, … while i < K:
        bits = rng.next()
        for t = 0 … min(32, K − i) − 1:
            if (bits >> t) AND 1 = 1: put i + t in PI(h)

LDPC(s):
    for i = 0 … K − 1:
        a = 1 + (floor(i / S) mod (S − 1))
        if (2 · a) mod S = 0: a = 1
        b = i mod S
        put i in LDPC(b), LDPC((b + a) mod S) and LDPC((b + 2 · a) mod S)
```

### 7.6 Encoding symbols

Encoding symbol ESI `x` is the ⊕ of `C[j]` for each `j` in LT, and of `C[W + p]` for each `p` in PI:

```
rng = Rng(mix32(seed XOR ((x + 1) · 0x9E3779B1)))
v = rng.next() AND 0xFFFFF
d = the smallest d ≥ 1 with v < DEG[d]
d = max(1, min(d, W − 2))
a = 1 + (rng.next() mod (W − 1))
b = rng.next() mod W
LT = [b]; then d − 1 times: b = (b + a) mod W; append b to LT
if d < 4: d1 = 2 + (rng.next() AND 1)   else: d1 = 2
a1 = 1 + (rng.next() mod (P1 − 1))
b1 = rng.next() mod P1
PI = []; d1 times:
    while b1 ≥ P: b1 = (b1 + a1) mod P1
    append b1 to PI
    b1 = (b1 + a1) mod P1
```

Do the `rng.next()` calls exactly in this sequence. `DEG` (index 0 to 30):

```
0, 5243, 529531, 704294, 791675, 844104, 879057, 904023, 922747, 937311, 948962,
958494, 966438, 973160, 978921, 983914, 988283, 992138, 995565, 998631, 1001391,
1003887, 1006157, 1008229, 1010129, 1011876, 1013490, 1014983, 1016370, 1017662, 1048576
```

### 7.7 Decoding

Each received symbol ESI `x` gives one linear equation over GF(2) in the intermediate symbols. The S rows of step 3 and the P rows of step 2 of §7.5 give `S + P` more equations with the value zero. The block is decodable when these equations determine `C[0] … C[K − 1]`. A receiver MAY use any algorithm that solves them. (About K + 2 symbols decode a block on average; Appendix C.3.)

## 8 Sender

### 8.1 Requirements

A sender of a file:

- MUST choose a TID at random for each transfer;
- MUST send each packet as one packet message (§5.3), and the messages one after the other, without overlap;
- MUST send the descriptor in the first message of the transfer, and then at least once in any 9 consecutive messages;
- MUST send, for each block, encoding symbols with ESIs that it has not sent before in the transfer, until it has sent 65 536 symbols of the block (then it MAY start again from ESI 0);
- MUST NOT change T, the TID or the descriptor during a transfer; it MAY change the ggwave protocol at any message;
- SHOULD warn the user that the transfer can be heard and decoded by anyone nearby (§10).

A sender of a plain message follows §5.2.

### 8.2 Reference schedule (informative)

Message number s (s = 1, 2, …) of a file is the descriptor if `(s − 1) mod 9 = 0`, or `(s − 1) mod 3 = 0` when `Kt ≤ 4`; otherwise it is the next data packet. Data packet number i (counted over the transfer, from 0) belongs to block `i mod Z` with ESI `floor(i / Z) mod 65536`. A plain message is repeated. After each message the sender plays 0.1 s (4800 samples) of silence. It plays until the user stops it.

So a file of K source symbols needs, with no message lost, at least K data packets and `1 + floor((K − 1) / 8)` descriptors (for K > 4): a file of 600 bytes (K = 5), at least 6 messages.

### 8.3 Reference speeds (informative)

| Speed | ggwave protocol | One packet message, with the gap | File bytes per second |
|---|---|---|---|
| Robust | Normal (0) | 13.263 s | 9.65 |
| Normal | Fast (1) | 9.103 s | 14.06 |
| Fast (default) | Fastest (2) | 4.943 s | 25.9 |

The rate is `T / (seconds(136) + 0.1)` (§4.3): payload bytes per second of data packets. Descriptors take one message in nine, and the fountain code needs about two symbols more than K (Appendix C.3). Compression can make the file rate higher.

A short text as a plain message of 30 bytes arrives in about 1.7 s at Fast, 2.7 s at Normal and 3.7 s at Robust (one message and its gap).

## 9 Receiver

### 9.1 Messages and packets

A receiver decodes the ggwave messages (§4) in the microphone signal and sorts each one by §5.1. It delivers a plain message as a received text (§5.2). It gives each packet with a correct CRC (§6.1) to the transfer state machine of §9.2, in any order. §9.6 describes the reference receiver.

### 9.2 Transfer state machine

A receiver keeps a state for each transfer key (TID, T). Two descriptors are "different" if one of their T bytes is different.

| State | Meaning |
|---|---|
| NEW | The receiver has no state for this key. |
| COLLECTING | No descriptor is accepted. The receiver keeps data packets for later. |
| RECEIVING | A descriptor is accepted. Each source block has a decoder. |
| REFUSED | A descriptor is accepted, but the transfer is more than a limit of the receiver (§9.4). |
| COMPLETE | The file is delivered. |

"Accept D" is: store D; calculate the source blocks (§7.2); if the transfer is more than a limit of the receiver, go to REFUSED; otherwise make one decoder for each block, give it the kept data packets of its block, discard the kept data packets with `SBN ≥ Z`, and go to RECEIVING. "Reset" is: discard all state of the key.

| State | Data packet | Valid descriptor, same as stored | Valid descriptor, different or none stored |
|---|---|---|---|
| NEW | go to COLLECTING, then as COLLECTING | — | accept D |
| COLLECTING | keep it, unless a packet with the same (SBN, ESI) is kept or the limit of §9.4 is reached | — | accept D |
| RECEIVING | if `SBN < Z`, the block is not decoded and the ESI is new for the block: give it to the decoder of the block; otherwise discard it | discard it | reset, then accept D |
| REFUSED | discard it | discard it | reset, then accept D |
| COMPLETE | discard it | discard it | reset, then accept D |

In all states a receiver MUST discard a descriptor that is not valid (§6.4) and any other metadata packet (§6.3). In RECEIVING, the receiver tries to decode a block when it has at least K different symbols of the block. When all blocks are decoded, it does the file check (§9.3).

### 9.3 File check

1. Join the blocks and keep the first L bytes. This is the payload.
2. If flags bit 0 is 1, decompress the payload. Stop with a failure if the output becomes longer than F bytes, or if the payload is not exactly one correct raw DEFLATE stream.
3. The check is a success if the result has F bytes and its CRC-32 is the CRC-32 of the descriptor.

If the check is a success, the receiver delivers the file and goes to COMPLETE. It MUST NOT deliver a file that does not pass the check. If the check fails, the receiver MUST reset the key; it SHOULD tell the user, and it continues to receive.

### 9.4 Limits

A receiver MUST limit the memory and time that one sender can make it use:

- **Size.** A receiver MUST have a maximum size. If L or F of an accepted descriptor is more than this maximum, the receiver goes to REFUSED and SHOULD tell the user. It MUST NOT allocate memory in proportion to L or F before this check.
- **Kept packets.** A receiver MUST limit the number of data packets that it keeps in COLLECTING.
- **Transfers.** A receiver MUST limit the number of keys that it keeps; to make space, it resets the key that received a packet least recently.
- **Decompression.** The output of DEFLATE MUST NOT be more than F bytes.
- **Decoding.** A receiver SHOULD NOT try to decode a block again until it has more symbols of that block than at the last failed try.

The reference receiver uses: maximum size 32 MiB, 4096 kept packets for each key, 4 keys. (At 25.9 B/s, 32 MiB would take about 15 days: the size limit protects memory, not the user's time.)

### 9.5 Errors

The channel is one way; no error goes back to the sender.

| Error | Action of the receiver | Recovery |
|---|---|---|
| A message is not heard, or ggwave cannot decode it | Nothing is delivered. | Plain message: the next repetition. Packet message: fountain code, other packets replace it. |
| Message neither a packet message nor valid UTF-8 | Ignore it. | — |
| Packet message too short; packet CRC wrong | Discard the packet. | Fountain code. |
| Descriptor not valid; other metadata packet | Discard it. | The sender repeats the descriptor. |
| Transfer more than a limit | Go to REFUSED. Tell the user. | None for this receiver. |
| File check fails | Reset the key. Tell the user. | Automatic: the transfer starts again. |

### 9.6 Reference receiver (informative)

The reference receiver (`AudioReceiver` in `src/core/transfer.js`, and in `src/rust/src/transfer.rs`) takes 48 kHz mono samples in blocks of any size. It feeds them to one ggwave decoder instance in frames of 1024 samples. For each decoded message it applies §5.1: a packet message whose packet has a correct CRC goes to the state machine (`Receiver`), and the receiver then tries to finish the active transfer; a plain message becomes a result named `message.txt`. It reports every copy of a repeated plain message; the applications stop at the first. It also counts the messages heard and measures the input level, for display.

## 10 Security considerations

**Model.** Anyone who can play sound near the microphone can send messages to the receiver. Anyone who can hear the loudspeaker, or record it, can decode the messages. Sound goes through walls and doors better than light.

**Standard messages.** Every SonoCode message is a standard, audible ggwave message. Any ggwave application nearby decodes it. A plain message, in particular, is shown as text by any ggwave receiver. A packet message is decoded as bytes by any ggwave receiver, and the file by any SonoCode receiver.

**No confidentiality.** The sound is not encrypted. An application that needs confidentiality MUST encrypt the file before it gives it to the sender, and MUST NOT send secrets as plain messages.

**No authentication.** The CRCs find accidental errors only. An application that needs to know the origin of a file MUST sign or authenticate the file itself. Any ggwave application can send a plain message that a SonoCode receiver will show as a received text.

**Integrity of plain messages.** A plain message has no checksum of SonoCode (§5.2). A wrong decoding that ggwave's Reed–Solomon code does not catch, and that is still valid UTF-8, is delivered as it is.

**Interference.** A second sender nearby can send packets with the same key. §9.2 then resets the transfer. This can stop a transfer, but it cannot make the receiver deliver a file that does not pass the check of §9.3.

**Resource exhaustion.** A malicious descriptor can ask for 2^21 · T bytes, and a small DEFLATE payload can expand by a factor of more than 1000. The limits of §9.4 are mandatory for this reason.

**The file name.** The name comes from the sender. A receiver MUST NOT use it as a path. A receiver that stores the file MUST remove path separators and the names `.` and `..`, and SHOULD remove control characters and bidirectional-override characters.

**The content.** The content of a file or a plain message comes from the sender. A receiver MUST treat it as coming from an unknown source: a text viewer must escape markup, and links must not run scripts or open by themselves.

**Hearing.** The sender plays a repeated sound until it is stopped. Implementations SHOULD NOT play above the level the user has chosen.

## 11 Extensibility and versions

There is no negotiation. A receiver ignores a format that it does not know.

| Point | Rule for a receiver of this version | Use |
|---|---|---|
| First byte of a message 0xF6 … 0xFF | Not valid UTF-8, not 0xF5: ignore the message (§5.1). | New kinds of message. |
| T other than 128 | A different transfer key (§6.1); MAY be accepted for 16 ≤ T ≤ 132. | A new packet size. |
| Other ggwave protocols | MAY be decoded (§4.1). | Other sounds. |
| Metadata indexes 1 … 65535 | Discard the packet. | More information about the transfer. |
| Descriptor version | Version ≠ 1: discard the descriptor. | A new descriptor format. |
| Descriptor flags bits 1–7 | Bit set: discard the descriptor. | Changes to the meaning of the payload, for example encryption. |
| TLV types 1 … 255 | Unknown type: ignore the record. | Optional information about the file. |

The bytes 0xF5 to 0xFF never occur in valid UTF-8. 0xF5 marks a packet message of this version. A future version MAY use another of these bytes, 0xF6 to 0xFF, as the first byte of a new kind of message: receivers of this version ignore such messages, and they can never be mistaken for a text.

## 12 Conformance

**Messages.** The sound of a message is ggwave's (§4); the vectors hold no samples. A conforming implementation uses ggwave at the version of §4.1, or produces and decodes the same messages. `node test/test-rust.js` checks that the C++ library and the WebAssembly build understand each other.

**Encoder.** For the same inputs, a conforming encoder MUST produce the same bytes as the vectors: packets, descriptors, fountain symbols, block plans, CRCs, mix32 and Rng. A sender that follows the reference schedule (§8.2) MUST produce the same message payloads as the `messages` vectors.

**Receiver.** A conforming receiver MUST sort messages as §5.1 does for the `plainMessage` vectors, reject every descriptor of `invalidDescriptors`, decode the fountain `sets` marked decodable, and obey §9.2 to §9.4 and §10.

| Vector | Section |
|---|---|
| `algorithms` (mix32, Rng, CRC-32, CRC-16) | Appendix A |
| `descriptor`, `invalidDescriptors` | §6.4 |
| `packet` | §6.1 |
| `fountain` (symbols; sets of ESIs, decodable or not) | §7.3–§7.7 |
| `blockPlans` | §7.2 |
| `messages` (the payloads of a plain message, and of the first 6 messages of a 300-byte file, TID 0x2B2B) | §5, §8.2 |
| `plainMessage` (which payloads are plain messages) | §5.1, §5.2 |

`node test/vectors.js --check` verifies the JavaScript implementation against [`test/vectors/sonocode-vectors.json`](../test/vectors/sonocode-vectors.json); `cargo test --release` in `src/rust` verifies the Rust implementation against the same file.

---

## Appendix A — Algorithms

### A.1 mix32

```
mix32(x):                                    32-bit arithmetic
    x = (x XOR (x >> 16)) · 0x7FEB352D
    x = (x XOR (x >> 15)) · 0x846CA68B
    return x XOR (x >> 16)
```

Check values: `mix32(1) = 1753845952`, `mix32(0x51ED) = 1153879395`.

### A.2 Rng

```
Rng(seed): state = seed
next():    state = state + 0x9E3779B9        32-bit arithmetic
           return mix32(state)
```

### A.3 Checksums

| Name | Polynomial | Init | Reflect | XOR out | Check |
|---|---|---|---|---|---|
| CRC-32 | 0x04C11DB7 | 0xFFFFFFFF | yes | 0xFFFFFFFF | "123456789" → 0xCBF43926 |
| CRC-16/CCITT-FALSE | 0x1021 | 0xFFFF | no | 0x0000 | "123456789" → 0x29B1 |

## Appendix B — Design notes (informative)

- **Why ggwave.** Draft 1 of SonoCode was coded OFDM: 640 carriers, differential phase shift keying, convolutional and Reed–Solomon codes, up to 1.8 KB/s. The author also tried shaping its carriers into melodies and into beeps. Broadband hiss and sharp tones were unpleasant to listen to. ggwave plays six pure tones at a time, below 6.4 kHz, and is comfortable to hear. The price is speed: about 26 B/s instead of kilobytes per second, which suits messages, links, passwords and small files.
- **Standard messages.** Because every sound is a standard ggwave message, a short text sent by SonoCode reaches any ggwave application, and SonoCode receives theirs.
- **One mark byte.** 0xF5 never occurs in UTF-8, so one byte separates packets from texts, and texts need no prefix.
- **Long messages.** A ggwave message has a fixed cost: two markers of 16 frames (0.68 s) and 3 bytes of length. Its Reed–Solomon parity is 40 % of the payload. Long messages spread the fixed cost: at Fastest, a 136-byte packet message nets 25.9 file bytes per second after SonoCode's own 8 bytes and 0.1 s gap. ggwave's README states 8–16 B/s for ggwave alone. T = 128 keeps the message under ggwave's limit of 140 bytes; T = 132 would gain less than 1 %.
- **Fountain code.** Every packet is new. A missed message is replaced by any later one, the receiver can start at any time, and the sender can change speed during a transfer. Without it, a file longer than one message would need ordering and retransmission.
- **One packet size.** T is the same at every speed, so a speed change does not change the transfer.

## Appendix C — Measured performance (informative)

### C.1 Simulation

The acoustic channel simulator (`test/channel.js`) models the clock offset between the devices, the band-pass of a loudspeaker and a microphone, a room (direct path, early reflections, exponential tail), and pink noise measured in the band.

- **Single messages.** ggwave decoded every 136-byte message at all three protocols with in-band pink noise at SNR 20, 10, 5 and 0 dB; in rooms with RT60 0.25 s and a direct-to-reverberant ratio (DRR) of 8 dB, 0.4 s and 3 dB, and 0.5 s and 0 dB; and with a clock offset of 200 ppm (3 seeds each).
- **Transfers** (`node test/test-transfer.js`): a short text through a room in 1.9 s at Fast; 1 KB at Normal with SNR 6 dB; 2 KB at Fast in a room with RT60 0.4 s and DRR 3 dB; 500 B at Robust with SNR 0 dB. All complete.
- **Interoperability** (`node test/test-rust.js`): JavaScript to Rust and Rust to JavaScript, files and plain texts, all speeds, through noise and rooms.

### C.2 Over the air

A MacBook, its own loudspeaker to its own microphone (`test/air-file.js`): a 41-byte text was decoded from the first message, 1.8 s into the recording; a 600-byte file at Fast arrived complete after 30.1 s of recording (6 messages: the descriptor and 5 data packets, K = 5).

### C.3 Fountain overhead

The fountain code is that of Lumen Code v1. Measured with its reference decoder, the probability that a block of K symbols is not decodable from K + e different symbols is about 0.71, 0.42, 0.23, 0.12, 0.06 for e = 0 … 4 up to K = 1000 (each extra symbol halves it), with a mean of 1.6 extra symbols; for K = 16 384 the mean is 2.4.

### C.4 Wrong packets

A wrong packet reaches the state machine only if ggwave's Reed–Solomon decoder accepts a wrong message and the CRC-16 of the packet then matches by chance (one case in 65 536). A wrong packet makes the file check fail, and the transfer starts again.

## Appendix D — History (informative)

- 2026-12-11, draft 1: coded OFDM (640 carriers between 1.5 and 9 kHz, differential PSK, convolutional and Reed–Solomon codes, musical sound styles), T = 168. Replaced by draft 2.
- 2026-12-11, draft 2: every sound a standard ggwave message; plain messages for short texts; packets of T = 128 in packet messages marked 0xF5. The packet, descriptor and fountain layers are unchanged except for T.

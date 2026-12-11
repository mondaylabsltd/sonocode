# SonoCode v1 — Protocol Specification

Status: draft 1, 2026-12-11.

SonoCode sends a file from one device to another with sound. The sender plays the file through a loudspeaker as a stream of frames; the receiver listens with a microphone and rebuilds the file. There is no network, no pairing and no return channel: the receiver can start at any time, and it loses nothing when it misses a frame.

This document specifies the signal (sections 4–6), the coding of a frame (7), the packets and the file descriptor (8), the fountain code (9), and the rules for senders and receivers (10–12). The JavaScript reference implementation is in [`src/core`](../src/core); [`test/vectors/sonocode-vectors.json`](../test/vectors/sonocode-vectors.json) holds the conformance vectors.

The layers above the physical layer (packets, file descriptor, fountain code, transfer state machine) are those of Lumen Code v1, the screen-to-camera protocol from which SonoCode was derived. Only the packet size is fixed differently (§8.1).

## 1 Scope

This document specifies:

- the sound of a frame: sample rate, carriers, symbols, preamble, header and data symbols;
- the coding of the data symbols: convolutional code, interleaving, Reed–Solomon code;
- packets, the file descriptor, the payload and the fountain code;
- what a sender must do and what a receiver must do, including limits and security rules.

Detection, synchronisation and demodulation methods of a receiver are informative: a receiver can use any method that reads the specified signal. Section 11.6 describes the reference method.

## 2 Conventions

### 2.1 Requirement words

MUST, MUST NOT, SHOULD, SHOULD NOT and MAY are as in RFC 2119.

### 2.2 Numbers and operators

`0x` marks a hexadecimal number. `floor`, `ceil`, `mod` (result in 0 … m − 1), `AND`, `OR`, `XOR`, `<<` and `>>` have their usual meaning. "32-bit arithmetic" means modulo 2^32, unsigned. Multi-byte integers are big-endian.

### 2.3 Byte and bit order

Bits of a byte are numbered from the most significant (bit 7). Where a byte sequence becomes a bit sequence, the most significant bit of each byte comes first.

### 2.4 Terminology

| Term | Meaning |
|---|---|
| carrier | one frequency of the OFDM signal, an FFT bin `k` of an N-point FFT at 48 kHz |
| symbol | N samples of the sum of all carriers, preceded by a cyclic prefix of CP samples |
| frame | preamble, header symbol and D data symbols: the unit that a receiver finds and decodes |
| codeword | a Reed–Solomon codeword of n bytes |
| packet | the k = n − nsym message bytes of a codeword (§8) |
| transfer | all frames of one file, identified by TID |

## 3 Overview (informative)

1. The file is optionally compressed with DEFLATE and cut into source symbols of T = 168 bytes. A Raptor-style fountain code makes an endless stream of encoding symbols from them.
2. Each encoding symbol becomes a packet: transfer ID, block and symbol numbers, 168 payload bytes, CRC-16.
3. A frame carries m packets. Each packet becomes a Reed–Solomon codeword. The codewords are interleaved byte by byte, encoded with a K = 7 convolutional code (rate 1/2, 2/3, 3/4 or 5/6), and the coded bits are interleaved over the whole frame and whitened.
4. The coded bits modulate 640 carriers between 1.5 and 9 kHz by differential phase shift keying in time (1 to 4 bits per carrier and symbol). Each symbol lasts 85.3 ms plus a 21.3 ms cyclic prefix that absorbs echoes.
5. A frame starts with a preamble (the same symbol twice) for detection and timing, and a header symbol that gives the modulation and the code rate. A frame lasts 2.005 s.
6. The receiver finds preambles, follows the timing and the clock offset of the sender, decodes the frames, and gives the packets to the fountain decoder. The file arrives when enough packets of any frames have arrived.

Because the data is in the phase change of each carrier from one symbol to the next, the receiver needs no estimate of the room, the loudspeaker or the microphone: they rotate and scale each carrier, and that cancels between neighbouring symbols. For the same reason the loudness of each carrier is free: the sender uses it to make the sound pleasant (§6.5, §6.6).

## 4 Signal

### 4.1 Parameters

| Symbol | Value | Meaning |
|---|---|---|
| FS | 48 000 Hz | sample rate |
| N | 4096 | FFT size (85.33 ms); carrier spacing FS / N = 11.71875 Hz |
| CP | 1024 | cyclic prefix (21.33 ms) |
| NS | N + CP = 5120 | samples per symbol |
| K0 | 128 | first carrier (1500 Hz) |
| C | 640 | number of carriers: k = K0 … K0 + C − 1 (1500 … 8988.3 Hz) |
| D | 16 | data symbols per frame |
| PRE_LEN | CP + 2N = 9216 | preamble samples |
| FRAME_LEN | PRE_LEN + (1 + D) · NS = 96 256 | frame samples (2.0053 s) |

Carrier index `q` = 0 … C − 1 is FFT bin `K0 + q`.

### 4.2 Symbols

A symbol is described by a phase `φ[q]` and an amplitude `a[q] > 0` for each carrier. Its body is

```
body[n] = Σ_q a[q] · cos(2π · (K0 + q) · n / N + φ[q]),     n = 0 … N − 1
```

A segment of `len` samples made from a body starts CP samples before the body: sample `i` of the segment is `body[(i − CP) mod N]`, for `i = 0 … len − 1`. Thus the first CP samples are a copy of the end of the body (the cyclic prefix).

### 4.3 Frame

| Samples from the frame start | Segment | Length |
|---|---|---|
| 0 | preamble: segment of body P | PRE_LEN (CP + P + P) |
| PRE_LEN | header symbol H | NS |
| PRE_LEN + (1 + s) · NS | data symbol s, s = 0 … D − 1 | NS |

Frames follow each other without a gap: the next frame starts FRAME_LEN samples after the start of a frame. A sender MAY leave silence between frames.

The phases are:

- **Preamble P.** `φ_P[q] = PRE[q] · π/2`, where `PRE[q]` is the q-th value of `Rng(0x50C0DE01).next() AND 3` (Appendix A.2), q = 0 … C − 1.
- **Header H.** `φ_H[q] = φ_P[q] + π · h[q]`, where `h[q]` is the header bit of carrier q (§5).
- **Data symbol s.** `φ_s[q] = φ_prev[q] + 2π · p / M`, where `φ_prev` is the phase of the previous symbol (H for s = 0), `M = 2^b`, `b` = bits per carrier of the modulation, and `p` is the phase step of the carrier's bits (§4.4).

The phases accumulate: each symbol continues from the previous one. Only the phase *differences* carry information.

### 4.4 Modulations and bit mapping

| Modulation value | Name | b (bits per carrier and symbol) |
|---|---|---|
| 1 | DBPSK | 1 |
| 2 | DQPSK | 2 |
| 3 | D8PSK | 3 |
| 4 | D16PSK | 4 |

A frame carries `Bc = D · C · b` coded bits `c[0 … Bc − 1]` (§7). Carrier q of data symbol s carries the b bits `c[(s · C + q) · b + j]`, j = 0 … b − 1, the first bit as the most significant bit of the value `v`. The phase step `p` is the number with `gray(p) = v`, where `gray(p) = p XOR (p >> 1)` (Gray code: neighbouring phases differ in one bit).

### 4.5 Edges (informative)

The reference sender multiplies the first 320 samples of each segment by a rising raised-cosine window, continues each segment for 320 samples after its end (the body continues periodically) with a falling window, and adds that tail to the first samples of the next segment: neighbouring symbols cross-fade over 6.7 ms. These samples lie in the first 320 samples of the next cyclic prefix, so a receiver that places its FFT window as in §11.6 does not see them. The cross-fade removes the clicks and the grain of the phase changes between symbols.

## 5 Header

The header is 2 bytes:

| Byte | Bits | Field |
|---|---|---|
| 0 | 7–6 | version = 0 |
| 0 | 5–3 | modulation (1 … 4, §4.4) |
| 0 | 2–1 | code rate (0 = 1/2, 1 = 2/3, 2 = 3/4, 3 = 5/6, §7.3) |
| 0 | 0 | reserved = 0 |
| 1 | 7–0 | CRC-8 of byte 0 (Appendix A.3) |

Header bit `i` (i = 0 … 15) is bit `7 − (i mod 8)` of byte `floor(i / 8)`. Carrier q carries header bit `i = q mod 16`, whitened: `h[q] = bit_i XOR HW[q]`, where `HW[q]` is the q-th value of `Rng(0x50C0DE02).next() AND 1`. Each header bit is thus on 40 carriers spread over the band.

**Validity.** A receiver MUST discard a frame whose header has a wrong CRC-8, a version other than 0, a modulation outside 1 … 4, or a reserved bit that is not 0.

Example: DQPSK, rate 2/3 → byte 0 = 0x12, byte 1 = 0x7E.

## 6 Amplitudes and level

### 6.1 Freedom of the sender

The amplitudes `a[q]` of each symbol are chosen by the sender. A receiver MUST NOT depend on them, except that it MAY use the reference preamble amplitudes of §6.2 as a matched-filter template. The amplitudes MAY change from symbol to symbol.

### 6.2 Reference amplitudes (comfort gains)

The preamble and header symbols of the reference sender use the comfort gains

```
g(f) = (1500 / f) · 10^(−dip(f) / 20),     dip(f) = 7 · exp(−(log2(f / 3200))² / (2 · 0.55²))
```

at the carrier frequency f: a warm tilt (−6 dB per octave) and a dip of 7 dB around 3.2 kHz, where the ear is most sensitive. A sender SHOULD use these amplitudes for the preamble.

### 6.3 Level (informative)

The reference sender scales each frame to an RMS of 0.25 (full scale 1) and clips the rare peaks above full scale. The player's volume then sets the loudness.

### 6.4 Data symbols: plain style (informative)

In the plain style the data symbols use the comfort gains, like the preamble.

### 6.5 Data symbols: musical styles (informative)

In the musical styles the energy of the data symbols is gathered on the notes of a chord, and a melody note at a time is lifted above them. The signal then sounds like music rather than noise, and every carrier still carries data. The reference shaping (`src/core/music.js`) has two themes:

| | Genie | Chimes |
|---|---|---|
| Chords, frame f mod 4 | Am(add9), Fmaj7, C(add9), G6 | A, E, F♯m, D (I–V–vi–IV in A) |
| Melody notes | A minor pentatonic, 1.5–3.6 kHz | the chord's notes, 1.6–5 kHz |
| Melody | steps 0 2 4 3 5 4 2 1 through the notes | up the chord and down again |
| A note lasts | 2 symbols, the second 7 dB softer (4.7 notes a second) | 1 symbol (9.4 notes a second) |

- Bed: each carrier gets `max(floor, exp(−d² / (2 · 0.3²)))`, where d is its distance in semitones to the nearest chord note in any octave, times the comfort gains. The bed is `bed` dB below the lifted note.
- The lifted note gets the comfort gains with 3/8 of their tilt undone (`· (f / low)^0.375`), so that its higher notes still stand out.
- Depth by modulation, because the fastest modulation needs strong carriers everywhere: DBPSK, DQPSK and D8PSK floor −10 dB, bed −7 dB; D16PSK floor −7 dB, bed −5 dB, and a quarter of the comfort tilt undone (−4.5 dB per octave).
- Each shape is scaled to the same total power as the comfort gains.

The cost is signal-to-noise ratio on the quieter carriers (Appendix C.1).

### 6.6 Data symbols: signal style (informative, the reference default)

The sound of data, like the tones of an acoustic pairing: each data symbol (107 ms, 9.4 a second) carries one or two nearly pure beeps that hop over a scale, over a soft drone, and every frame opens with the same rising call, the sound mark of SonoCode. The beeps are amplitude shapes like those of §6.5; every carrier still carries data.

- Notes, in semitones n from A4 (f = 440 · 2^(n/12)): low register 24, 26, 28, 31 (A6 B6 C♯7 E7, 1.76–2.64 kHz), high register 33, 36, 38, 40 (F♯7 A7 B7 C♯8, 2.96–4.43 kHz), all in A major pentatonic.
- Drone: the pitch classes A and E (an open fifth), shaped like the bed of §6.5 (width 0.3 semitones).
- Shape of a symbol with beeps n₁ (, n₂): each carrier gets `max(base · bed · max(floor, drone), base · (f / 1760)^0.375 · exp(−(s − nᵢ)² / (2 · 0.2²)))` for every beep, where s is the carrier's pitch in semitones from A4 and `base` the comfort gain (with the D16PSK brightening of §6.5). Depths: DBPSK–D8PSK floor −8 dB below the drone and the drone −9 dB below a beep; D16PSK −6 dB and −6 dB. The shape is scaled to the power of the comfort gains.
- Script of frame f: symbols 0–2 are the call 24, 31, 36. The rest are drawn with a 32-bit generator: x₀ = f · 2654435761 + 0x50C0DE30, x ← x · 1664525 + 1013904223 (mod 2³²), and pick(n) = (x >> 16) mod n after each step. A note from a set: i = pick(size), and if that note equals the previous beep, the next one in the set (cyclically). Until 16 symbols are filled (the last word cut): w = pick(8); w < 3: a chirp, two notes from both registers; w < 5: a gurgle, i = pick(3), then low[i], low[i+1], low[i], low[i+1]; w < 7: a leap, two notes from the high register; else a two-tone beep, one low and one high note in the same symbol.

Against the genie style it needs the same signal or up to 0.8 dB less (Appendix C.1), and makes fewer false starts of the detector.

## 7 Coding of a frame

### 7.1 Frame layout

For a modulation (b bits per carrier) and a code rate:

```
Bc     = D · C · b                                coded bits of the frame
bytes  = floor(infoCapacity(Bc, rate) / 8)        information bytes (§7.3)
k      = T + 7 = 175                              packet length (§8.1)
m      = floor(bytes / (k + 16))                  packets per frame
if floor(bytes / m) > 255: m = ceil(bytes / 255)
n      = floor(bytes / m)                         codeword length
nsym   = n − k                                    Reed–Solomon parity bytes (≥ 16)
I      = m · n · 8                                information bits used
```

The resulting layouts (payload rate = m · 168 bytes per frame):

| Modulation | Rate | Bc | Information bytes | m | n | nsym | Payload B/s |
|---|---|---|---|---|---|---|---|
| DBPSK | 1/2 | 10240 | 639 | 3 | 213 | 38 | 251 |
| DBPSK | 2/3 | 10240 | 852 | 4 | 213 | 38 | 335 |
| DBPSK | 3/4 | 10240 | 959 | 5 | 191 | 16 | 419 |
| DBPSK | 5/6 | 10240 | 1065 | 5 | 213 | 38 | 419 |
| DQPSK | 1/2 | 20480 | 1279 | 6 | 213 | 38 | 503 |
| DQPSK | 2/3 | 20480 | 1705 | 8 | 213 | 38 | 670 |
| DQPSK | 3/4 | 20480 | 1919 | 10 | 191 | 16 | 838 |
| DQPSK | 5/6 | 20480 | 2132 | 11 | 193 | 18 | 922 |
| D8PSK | 1/2 | 30720 | 1919 | 10 | 191 | 16 | 838 |
| D8PSK | 2/3 | 30720 | 2559 | 13 | 196 | 21 | 1089 |
| D8PSK | 3/4 | 30720 | 2879 | 15 | 191 | 16 | 1257 |
| D8PSK | 5/6 | 30720 | 3199 | 16 | 199 | 24 | 1340 |
| D16PSK | 1/2 | 40960 | 2559 | 13 | 196 | 21 | 1089 |
| D16PSK | 2/3 | 40960 | 3412 | 17 | 200 | 25 | 1424 |
| D16PSK | 3/4 | 40960 | 3839 | 20 | 191 | 16 | 1676 |
| D16PSK | 5/6 | 40960 | 4265 | 22 | 193 | 18 | 1843 |

Because T is the same in every layout, a sender can change the modulation and the code rate from one frame to the next without changing the transfer (§8.1).

### 7.2 Reed–Solomon codewords and byte interleaving

Each of the m packets (k bytes) is encoded as a systematic Reed–Solomon codeword RS(n, k) over GF(256) with the primitive polynomial 0x11D and the generator `Π (x − α^i)`, i = 0 … nsym − 1 (α = 2). The codeword is the k packet bytes followed by the nsym parity bytes. (A codeword with n < 255 is a shortened code.)

The information bytes are interleaved over the codewords: information byte `j · m + c` is byte j of codeword c (j = 0 … n − 1, c = 0 … m − 1). The I information bits are these m · n bytes, most significant bit first.

### 7.3 Convolutional code

The code has constraint length 7 and the generators 0o171 and 0o133.

```
state = 0                                  the last 6 input bits; the newest in bit 5
for each input bit x (the I information bits, then 6 zero tail bits):
    reg  = (x << 6) OR state
    out0 = parity(reg AND 0o171)           parity: XOR of all bits
    out1 = parity(reg AND 0o133)
    state = (state >> 1) OR (x << 5)
```

For input bit number i (tail bits included), the encoder emits out0 if `P0[i mod p] = 1`, then out1 if `P1[i mod p] = 1`:

| Rate | p | P0 | P1 |
|---|---|---|---|
| 1/2 | 1 | 1 | 1 |
| 2/3 | 2 | 1 0 | 1 1 |
| 3/4 | 3 | 1 0 1 | 1 1 0 |
| 5/6 | 5 | 1 0 1 0 1 | 1 1 0 1 0 |

`codedLength(I, rate)` is the number of emitted bits for I information bits. `infoCapacity(Bc, rate)` is the largest I with `codedLength(I, rate) ≤ Bc`.

### 7.4 Bit interleaving and whitening

Let `e[0 … Lc − 1]` be the coded bits (Lc = codedLength(I, rate) ≤ Bc). The permutation `perm` of 0 … Bc − 1:

```
perm = [0, 1, …, Bc − 1]
rng = Rng(0x50C0DE10 + 4 · modulation + rate)
for i = Bc − 1 down to 1:
    j = rng.next() mod (i + 1)
    swap perm[i] and perm[j]
```

Then `c[perm[i]] = e[i]` for i < Lc, and the other bits of c are 0. Finally c is whitened: with `w = Rng(0x50C0DE20)`, for each `i0 = 0, 32, 64, …`: `v = w.next()`; `c[i0 + t] = c[i0 + t] XOR ((v >> t) AND 1)` for t = 0 … 31 (while i0 + t < Bc).

c modulates the data symbols as in §4.4.

## 8 Packets

### 8.1 Format

A packet is the k = 175 message bytes of one codeword:

| Bytes | Field |
|---|---|
| 0–1 | transfer ID (TID) |
| 2 | bit 7: M (metadata flag); bits 6–0: SBN (source block number) |
| 3–4 | ESI (encoding symbol ID) |
| 5 … 172 | payload, T = 168 bytes |
| 173–174 | CRC-16/CCITT-FALSE of bytes 0 … 172 (Appendix A.3) |

- In version 1, T is 168 for every modulation and code rate.
- A receiver identifies a transfer by the pair (TID, T).
- A receiver MUST discard a packet with a wrong CRC.

### 8.2 Data packets

If M is 0, the packet is a data packet. The payload is fountain symbol ESI of source block SBN (§9). A sender MUST use only `SBN < Z` (§9.2).

### 8.3 Metadata packets

If M is 1, the packet is a metadata packet. ESI is the metadata index. The sender MUST set SBN to 0. A receiver MUST discard a metadata packet with SBN ≠ 0.

- Index 0 is the file descriptor (§8.4).
- Other indexes are reserved (§13). A receiver MUST discard metadata packets with other indexes.

### 8.4 File descriptor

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

**The name.** The name is for display and for a suggested file name. N can be 0. N MUST NOT be more than `min(255, T − 15)`. If the name is longer, the sender MUST cut it at a UTF-8 character boundary. A text message is sent as a file named `message.txt`, UTF-8.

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

**Validity.** A descriptor is valid only if: the version is 1; flags bits 1–7 are 0; `N ≤ T − 15`; the name is valid UTF-8; the TLV list is not malformed; if flags bit 0 is 0, then `L = F`; and the number of source blocks Z (§9.2) is not more than 128. A receiver MUST discard a descriptor that is not valid. The descriptor MUST NOT change during a transfer.

## 9 Payload, source blocks and fountain code

### 9.1 Payload

If flags bit 0 is 1, the payload is the file compressed with raw DEFLATE (RFC 1951). Otherwise the payload is the file. A sender MAY compress. A receiver MUST be able to decompress. A compressed payload is exactly one raw DEFLATE stream; it ends with the block that has BFINAL = 1, and no byte follows that block.

### 9.2 Source symbols and source blocks

```
Kt = max(1, ceil(L / T))           total source symbols
Z  = ceil(Kt / 16384)              number of source blocks
KS = floor(Kt / Z)
ZL = Kt − KS · Z
K[b]     = KS + 1 if b < ZL, else KS
start[b] = K[0] + … + K[b − 1]
```

Global source symbol `i` is payload bytes `i · T` to `i · T + T − 1`; use zero bytes after the end of the payload. Block `b` has the source symbols `start[b]` to `start[b] + K[b] − 1`. Z MUST NOT be more than 128.

### 9.3 Seed

```
seed[b] = mix32(TID · 65537 + 0x51ED + b · 0x9E3779B9)          32-bit arithmetic
```

### 9.4 Parameters

For a block with K source symbols (in §9.4 to §9.7, X and L are local names):

```
X  = the smallest integer ≥ 2 with X · (X − 1) ≥ 2 · K
S  = max(3, ceil(K / 100) + X); then increase S by 1 until K + S is a prime
W  = K + S
P  = 12 + bitlen(K)
P1 = the smallest prime > P
L  = W + P
```

### 9.5 Intermediate symbols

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

### 9.6 Encoding symbols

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

### 9.7 Decoding

Each received symbol ESI `x` gives one linear equation over GF(2) in the intermediate symbols. The S rows of step 3 and the P rows of step 2 of §9.5 give `S + P` more equations with the value zero. The block is decodable when these equations determine `C[0] … C[K − 1]`. A receiver MAY use any algorithm that solves them. (About K + 2 symbols decode a block on average; Appendix C.3.)

## 10 Sender

### 10.1 Requirements

A sender:

- MUST choose a TID at random for each transfer;
- MUST put m packets in each frame (§7.1), each a data packet or the descriptor;
- MUST send the descriptor at least once in every 4 frames, and in the first frame;
- MUST send, for each block, encoding symbols with ESIs that it has not sent before in the transfer, until it has sent 65 536 symbols of the block (then it MAY start again from ESI 0);
- MUST NOT change T, the TID or the descriptor during a transfer; it MAY change the modulation and the code rate at any frame;
- SHOULD warn the user that the transfer can be heard and decoded by anyone nearby (§12).

### 10.2 Reference schedule (informative)

Data packet number i (counted over the transfer) belongs to block `i mod Z` with ESI `floor(i / Z)`. The descriptor goes into every frame when `Kt ≤ 2m`, otherwise into every second frame, in the slot `mix32(frame) mod m`. The sender plays frames without a gap until the user stops it.

### 10.3 Reference speeds (informative)

| Speed | Modulation | Rate | Payload |
|---|---|---|---|
| Robust | DBPSK | 1/2 | 251 B/s |
| Normal | DQPSK | 2/3 | 670 B/s |
| Fast (default) | D8PSK | 2/3 | 1089 B/s |
| Fastest | D16PSK | 3/4 | 1676 B/s |
| Max | D16PSK | 5/6 | 1843 B/s |

## 11 Receiver

### 11.1 Frames and packets

A receiver finds frames, reads their header, demodulates the data symbols into soft values of the coded bits, reverses §7.4, decodes the convolutional code, separates the codewords (§7.2) and decodes each one. It gives each packet with a correct CRC (§8.1) to the transfer state machine of §11.2, in any order. §11.6 describes the reference method.

### 11.2 Transfer state machine

A receiver keeps a state for each transfer key (TID, T). Two descriptors are "different" if one of their T bytes is different.

| State | Meaning |
|---|---|
| NEW | The receiver has no state for this key. |
| COLLECTING | No descriptor is accepted. The receiver keeps data packets for later. |
| RECEIVING | A descriptor is accepted. Each source block has a decoder. |
| REFUSED | A descriptor is accepted, but the transfer is more than a limit of the receiver (§11.4). |
| COMPLETE | The file is delivered. |

"Accept D" is: store D; calculate the source blocks (§9.2); if the transfer is more than a limit of the receiver, go to REFUSED; otherwise make one decoder for each block, give it the kept data packets of its block, discard the kept data packets with `SBN ≥ Z`, and go to RECEIVING. "Reset" is: discard all state of the key.

| State | Data packet | Valid descriptor, same as stored | Valid descriptor, different or none stored |
|---|---|---|---|
| NEW | go to COLLECTING, then as COLLECTING | — | accept D |
| COLLECTING | keep it, unless a packet with the same (SBN, ESI) is kept or the limit of §11.4 is reached | — | accept D |
| RECEIVING | if `SBN < Z`, the block is not decoded and the ESI is new for the block: give it to the decoder of the block; otherwise discard it | discard it | reset, then accept D |
| REFUSED | discard it | discard it | reset, then accept D |
| COMPLETE | discard it | discard it | reset, then accept D |

In all states a receiver MUST discard a descriptor that is not valid (§8.4) and any other metadata packet (§8.3). In RECEIVING, the receiver tries to decode a block when it has at least K different symbols of the block. When all blocks are decoded, it does the file check (§11.3).

### 11.3 File check

1. Join the blocks and keep the first L bytes. This is the payload.
2. If flags bit 0 is 1, decompress the payload. Stop with a failure if the output becomes longer than F bytes, or if the payload is not exactly one correct raw DEFLATE stream.
3. The check is a success if the result has F bytes and its CRC-32 is the CRC-32 of the descriptor.

If the check is a success, the receiver delivers the file and goes to COMPLETE. It MUST NOT deliver a file that does not pass the check. If the check fails, the receiver MUST reset the key; it SHOULD tell the user, and it continues to receive.

### 11.4 Limits

A receiver MUST limit the memory and time that one sender can make it use:

- **Size.** A receiver MUST have a maximum size. If L or F of an accepted descriptor is more than this maximum, the receiver goes to REFUSED and SHOULD tell the user. It MUST NOT allocate memory in proportion to L or F before this check.
- **Kept packets.** A receiver MUST limit the number of data packets that it keeps in COLLECTING.
- **Transfers.** A receiver MUST limit the number of keys that it keeps; to make space, it resets the key that received a packet least recently.
- **Decompression.** The output of DEFLATE MUST NOT be more than F bytes.
- **Decoding.** A receiver SHOULD NOT try to decode a block again until it has more symbols of that block than at the last failed try.

The reference receiver uses: maximum size 32 MiB, 4096 kept packets for each key, 4 keys. (At 1 KB/s, 32 MiB take about 9 hours.)

### 11.5 Errors

The channel is one way; no error goes back to the sender.

| Error | Action of the receiver | Recovery |
|---|---|---|
| Header CRC wrong or header not valid | Discard the frame. | Next frame. |
| Reed–Solomon decoding fails | Discard the codeword. | Fountain code: other packets replace it. |
| Packet CRC wrong | Discard the packet. | As above. |
| Descriptor not valid; other metadata packet | Discard it. | The sender repeats the descriptor. |
| Transfer more than a limit | Go to REFUSED. Tell the user. | None for this receiver. |
| File check fails | Reset the key. Tell the user. | Automatic: the transfer starts again. |

### 11.6 Reference receiver (informative)

The reference receiver (`src/core/listen.js`, `src/core/phy.js`) works on a stream of 48 kHz samples. A microphone at another rate is converted first.

1. **Detection.** The preamble is the same N samples twice, and it stays periodic after any echo shorter than CP. The receiver computes `M(t) = 2 Σ x[t+i] x[t+i+N] / Σ (x[t+i]² + x[t+i+N]²)` over i = 0 … N − 1, with running sums. M is close to 1 on a preamble, about CP / N on data, and close to 0 on other sound. A stretch with M ≥ 0.4 marks a preamble; the best point of the stretch lies on the plateau.
2. **Timing.** Near that point a matched filter with P | P (comfort gains) gives the preamble start p: the strongest path. Each FFT window starts CP/2 = 512 samples before the nominal body, which tolerates echoes up to 512 samples after the strongest path and earlier paths up to 192 samples (CP/2 minus the 320-sample cross-fade of §4.5).
3. **Clock offset.** The phase change of each carrier from P1 to P2 gives the clock offset (a phase slope over frequency). If it is more than 3 ppm, the receiver resamples the frame to the sender's rate and starts again; the offset measured on earlier frames is the first guess. This removes the leakage between carriers that a clock offset causes over an 85 ms window.
4. **Header.** The products `Y_H[q] · conj(Y_P2[q])` vote for the header bits (sum over the 40 carriers of each bit). The receiver checks the CRC.
5. **Data symbols.** For each symbol, the differential products `z[q] = Y_s[q] · conj(Y_{s−1}[q])` carry the phase steps. A timing error appears as a phase slope over the carriers. The receiver estimates it twice: blindly (z^M has no data left; the phase step of z^M between carriers 1, 4, 16 and 64 apart, each step unwrapped with the last), and around the predicted timing; it keeps the estimate whose decisions fit better, corrects the symbol, and adapts its prediction (a second-order loop). This follows a hand that moves the phone.
6. **Soft bits.** For each carrier the receiver measures, over the frame, the mean amplitude A and the variance v of the error from the nearest constellation point, and weights the soft values of that carrier by A / v. Carriers in a notch of the room, under an echo, or quiet in a musical style (§6.5), weigh little. The soft value of a bit is the max-log difference between the best constellation point with the bit 0 and the best with the bit 1.
7. **Decoding.** Undo the whitening and the interleaving, Viterbi decoding, byte deinterleaving, Reed–Solomon decoding (errors only), packet CRC.
8. **Flywheel.** After a frame, the next one is expected FRAME_LEN later (stretched by the clock offset); the matched filter is run there directly, so a frame whose preamble is masked by a noise is still read.

The receiver also reports a signal-to-noise ratio, measured on the header symbol once its bits are known, and advises the user on speed with the thresholds of Appendix C.

## 12 Security considerations

**Model.** Anyone who can play sound near the microphone can send frames to the receiver. Anyone who can hear the loudspeaker, or record it, can decode the file. Sound goes through walls and doors better than light.

**No confidentiality.** The sound is not encrypted. An application that needs confidentiality MUST encrypt the file before it gives it to the sender.

**No authentication.** The CRCs find accidental errors only. An application that needs to know the origin of a file MUST sign or authenticate the file itself.

**Interference.** A second sender nearby can send packets with the same key. §11.2 then resets the transfer. This can stop a transfer, but it cannot make the receiver deliver a file that does not pass the check of §11.3.

**Resource exhaustion.** A malicious descriptor can ask for 2^21 · T bytes, and a small DEFLATE payload can expand by a factor of more than 1000. The limits of §11.4 are mandatory for this reason.

**The file name.** The name comes from the sender. A receiver MUST NOT use it as a path. A receiver that stores the file MUST remove path separators and the names `.` and `..`, and SHOULD remove control characters and bidirectional-override characters.

**The file content.** The content comes from the sender. A receiver MUST treat it as a file from an unknown source: a text viewer must escape markup, and links must not run scripts.

**Hearing.** The sender plays a continuous sound. Implementations SHOULD start and stop it with a fade, and SHOULD NOT play above the level the user has chosen.

## 13 Extensibility and versions

There is no negotiation. A receiver discards a format that it does not know.

| Point | Rule for a receiver of this version | Use |
|---|---|---|
| Header version (2 bits) | Version ≠ 0: discard the frame. | A new frame format. |
| Header reserved bit | Set: discard the frame. | A frame option. |
| Modulation 0, 5 … 7 | Discard the frame. | New modulations. |
| Metadata indexes 1 … 65535 | Discard the packet. | More information about the transfer. |
| Descriptor version | Version ≠ 1: discard the descriptor. | A new descriptor format. |
| Descriptor flags bits 1–7 | Bit set: discard the descriptor. | Changes to the meaning of the payload, for example encryption. |
| TLV types 1 … 255 | Unknown type: ignore the record. | Optional information about the file. |

The amplitudes of the carriers (§6) are free, so new sound styles need no new version.

## 14 Conformance

**Encoder.** For the same inputs, a conforming encoder MUST produce the same bits as the vectors: header bits, the preamble phases, frame layouts, coded and interleaved frame bits from packets, packets, descriptors, fountain symbols, CRCs, mix32 and Rng. Sample values depend on floating-point arithmetic and on the amplitudes; the vectors give samples of one frame with the comfort gains, to be matched within 1e-4.

**Receiver.** A conforming receiver MUST decode the frames of the vectors, obey §11.2 to §11.4 and §12, and discard every header that the vectors mark as not valid.

`node test/vectors.js --check` verifies the reference implementation against [`test/vectors/sonocode-vectors.json`](../test/vectors/sonocode-vectors.json).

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
| CRC-8 (header) | 0x07 | 0x00 | no | 0x00 | 0x1A → 0x46 |

## Appendix B — Design notes (informative)

- **OFDM with a long symbol.** Rooms echo. A 21 ms cyclic prefix absorbs the strong early echoes, and an 85 ms body keeps the prefix at 20 % of the time. Simulations of rooms with RT60 up to 0.5 s chose N = 4096 and CP = 1024 over shorter symbols.
- **Differential detection in time.** No channel estimate, no pilots, any loudspeaker and microphone, any loudness per carrier.
- **Coded OFDM.** A soft-decision convolutional code over the whole frame, after a random bit interleaver, turns the many weak carriers of a real room (notches, echoes, the quiet carriers of the musical styles) into a small loss instead of errors. The short Reed–Solomon code removes the rare error bursts that the Viterbi decoder leaves.
- **A preamble that survives echoes.** P | P stays periodic after any echo shorter than CP, so detection does not depend on the room.
- **Clock offset.** Two devices differ by tens of ppm; over 85 ms that leaks each carrier into its neighbours. The receiver measures the offset and resamples.
- **One packet size.** T is the same for every modulation and rate, so the sender can change speed during a transfer.
- **Fountain code.** Every packet is new; a missed frame is replaced by any later frame.
- **Musical amplitudes.** Data needs phases; the ear hears amplitudes. Giving the amplitudes to music, and a warm tilt, costs a few dB and nothing else.

## Appendix C — Measured performance (informative)

### C.1 Thresholds

Lowest signal-to-noise ratio (pink noise, in the band) at which a speed delivers 95 % of its packets, without a room, in 0.5 dB steps (`ROOM=0 STEP=0.5 STYLE=… node test/thresholds.js`). "Receiver" is the SNR that the reference receiver measures on the header at that point.

| Speed | Payload | Channel SNR, signal / genie | Receiver measures, signal / genie |
|---|---|---|---|
| Robust (DBPSK 1/2) | 251 B/s | 8.5 / 8.5 dB | 1.7 / 1.9 dB |
| Normal (DQPSK 2/3) | 670 B/s | 12 / 12.5 dB | 5.3 / 6.1 dB |
| Fast (D8PSK 2/3) | 1089 B/s | 16 / 16.5 dB | 9.4 / 10.1 dB |
| Fastest (D16PSK 3/4) | 1676 B/s | 19 / 19.5 dB | 13.0 / 13.7 dB |
| Max (D16PSK 5/6) | 1843 B/s | 21 / 21 dB | 14.9 / 15.1 dB |

The plain style needs up to 3 dB less (measured with the earlier −3 dB per octave comfort gains: Normal 10.5 dB, Fast 12 dB, Fastest and Max 19.5 dB, at the 1.5 dB steps of the test). In reverberant rooms it also goes further: with RT60 0.3 s and a direct-to-reverberant ratio of 6 dB, the reference receiver decodes D8PSK in the plain style and DQPSK in the genie style.

### C.2 Over the air

A laptop, its own loudspeaker to its own microphone (`test/air.js`, `test/air-file.js`), quiet room, chime style with the earlier comfort gains (−3 dB per octave, 1.3 ms edges): all five speeds delivered every packet at a measured SNR of 22–25 dB; a 50 000-byte random file at Max arrived after 14 frames, 28 s (1.79 KB/s), with all 308 packets correct. With speech and typing nearby (measured SNR 8–21 dB), Robust, Normal and Fast still delivered every packet. The web sender (Chromium) to the same microphone delivered a message in its first frame at 22 dB.

### C.3 Fountain overhead

The fountain code is that of Lumen Code v1. Measured with its reference decoder, the probability that a block of K symbols is not decodable from K + e different symbols is about 0.71, 0.42, 0.23, 0.12, 0.06 for e = 0 … 4 up to K = 1000 (each extra symbol halves it), with a mean of 1.6 extra symbols; for K = 16 384 the mean is 2.4.

### C.4 Wrong packets

A wrong packet passes only if Reed–Solomon decoding (errors only, up to nsym/2) accepts a wrong codeword and the CRC-16 is then correct by chance. For a codeword of garbage the first probability is about 2 · 10^−6 for RS(191, 175), 2 · 10^−7 for RS(193, 175) and 10^−19 for RS(213, 175); with the CRC-16, 3 · 10^−11 or less. A wrong packet makes the file check fail, and the transfer starts again.

## Appendix D — History (informative)

- 2026-12-11: draft 1.

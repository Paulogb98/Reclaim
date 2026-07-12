// Baseline-JPEG entropy codec for the MCU repair engine: decode the scan into
// per-MCU coefficient blocks (preserving file order, tolerating corruption and
// resyncing on restart markers) and re-encode edited coefficients back into a
// valid baseline scan. Ported from JPEGVisualRepairTool's getbit / putbit /
// decodeHvalDC / decodeHvalAC / decodeBlock / decodeJpeg / saveFile (GPLv3 —
// see mcu/mod.rs). Coefficients stay in file (zigzag) order throughout, so a
// clean file round-trips losslessly with no IDCT.

use super::jpeg::{Comp, HuffTable, JpegInfo};

#[derive(Clone)]
pub struct Block {
    pub kind: Comp,
    pub coeff: Vec<i32>, // 64 entries, file/zigzag order; coeff[0] = DC difference
    pub errors: String,
    pub dc: i32, // effective (accumulated) DC, filled by the repair pass
}

impl Block {
    fn new(kind: Comp) -> Self {
        Block { kind, coeff: Vec::with_capacity(64), errors: String::new(), dc: 0 }
    }
    fn zero(kind: Comp, err: &str) -> Self {
        Block { kind, coeff: vec![0; 64], errors: err.to_string(), dc: 0 }
    }
}

#[derive(Clone)]
pub struct Mcu {
    pub blocks: Vec<Block>,
    pub restart: i32, // -1 or the RST marker number (0-7) that precedes this MCU
    pub row: u32,
    pub col: u32,
    pub has_error: bool,
}

// ── Bit reader ──────────────────────────────────────────────────────────────

#[derive(Clone, Copy)]
enum Bit {
    B(u8),
    Eof,
    Eoi,
    Rst(u8),
}

struct BitReader<'a> {
    buf: &'a [u8],
    ptr: usize,
    numbit: u8,
    rdbyte: u8,
    stuffing: bool,
    restart_enabled: bool,
}

#[derive(Clone, Copy)]
struct RState {
    ptr: usize,
    numbit: u8,
    rdbyte: u8,
    stuffing: bool,
}

impl<'a> BitReader<'a> {
    fn new(buf: &'a [u8], scan_offset: usize, restart_enabled: bool) -> Self {
        BitReader { buf, ptr: scan_offset, numbit: 0, rdbyte: 0, stuffing: false, restart_enabled }
    }
    fn save(&self) -> RState {
        RState { ptr: self.ptr, numbit: self.numbit, rdbyte: self.rdbyte, stuffing: self.stuffing }
    }
    fn restore(&mut self, s: RState) {
        self.ptr = s.ptr;
        self.numbit = s.numbit;
        self.rdbyte = s.rdbyte;
        self.stuffing = s.stuffing;
    }
    fn at_end(&self) -> bool {
        self.ptr >= self.buf.len()
    }
    fn getbit(&mut self) -> Bit {
        if self.numbit == 0 {
            if self.ptr >= self.buf.len() {
                return Bit::Eof;
            }
            self.rdbyte = self.buf[self.ptr];
            self.ptr += 1;
            if self.rdbyte == 0xFF {
                let r2 = if self.ptr < self.buf.len() { self.buf[self.ptr] } else { 0 };
                self.ptr += 1;
                if r2 == 0xD9 {
                    return Bit::Eoi;
                }
                if self.restart_enabled && (0xD0..=0xD7).contains(&r2) {
                    return Bit::Rst(r2 - 0xD0);
                }
                // stuffed 0x00: the extra byte is consumed; count it on byte advance
                self.stuffing = true;
            }
        }
        let bit = (self.rdbyte & 0x80 != 0) as u8;
        self.rdbyte <<= 1;
        self.numbit += 1;
        if self.numbit == 8 {
            self.numbit = 0;
            self.stuffing = false;
        }
        Bit::B(bit)
    }
}

fn decode_int(x: i32, n: u8) -> i32 {
    if x >= (1 << (n - 1)) {
        x
    } else {
        x - (1 << n) + 1
    }
}

enum Sym {
    Val(u16),
    Eof,
    Eoi,
    Rst(u8),
    Htab,
}

// Read one Huffman symbol; rewind to the start on a table miss (HTAB_ERR).
fn read_symbol(r: &mut BitReader, table: &HuffTable) -> Sym {
    let start = r.save();
    let mut x: u32 = 0;
    for n in 1..=16u8 {
        match r.getbit() {
            Bit::B(b) => x = (x << 1) | (b as u32),
            Bit::Eof => return Sym::Eof,
            Bit::Eoi => return Sym::Eoi,
            Bit::Rst(m) => return Sym::Rst(m),
        }
        for e in table.iter() {
            if e.len == n && e.code == x {
                return Sym::Val(e.value);
            }
            if e.len > n {
                break;
            }
        }
    }
    r.restore(start);
    Sym::Htab
}

// Read `n` raw magnitude bits (used after a DC/AC size symbol).
enum Bits {
    V(i32),
    Eof,
    Eoi,
    Rst(u8),
}
fn read_bits(r: &mut BitReader, n: u8) -> Bits {
    let mut y: i32 = 0;
    for _ in 0..n {
        match r.getbit() {
            Bit::B(b) => y = (y << 1) | (b as i32),
            Bit::Eof => return Bits::Eof,
            Bit::Eoi => return Bits::Eoi,
            Bit::Rst(m) => return Bits::Rst(m),
        }
    }
    Bits::V(y)
}

enum DecodeResult {
    Ok,
    Err,
    Eoi,
    Eof,
    Restart(u8),        // marker hit at block start
    PartialRestart(u8), // marker hit mid-block
}

fn decode_block(
    r: &mut BitReader,
    dc_tab: &HuffTable,
    ac_tab: &HuffTable,
    block: &mut Block,
) -> DecodeResult {
    // DC
    match read_symbol(r, dc_tab) {
        Sym::Val(size) => {
            let diff = if size == 0 {
                0
            } else {
                match read_bits(r, size as u8) {
                    Bits::V(y) => decode_int(y, size as u8),
                    Bits::Eof => return DecodeResult::Eof,
                    Bits::Eoi => return DecodeResult::Eoi,
                    Bits::Rst(m) => return DecodeResult::Restart(m),
                }
            };
            block.coeff.push(diff);
        }
        Sym::Htab => {
            block.errors.push_str("Huffman error (DC)");
            return DecodeResult::Err;
        }
        Sym::Eoi => return DecodeResult::Eoi,
        Sym::Eof => return DecodeResult::Eof,
        Sym::Rst(m) => return DecodeResult::Restart(m),
    }

    // AC
    let mut ncoeff = 1;
    while ncoeff < 64 {
        match read_symbol(r, ac_tab) {
            Sym::Val(0x00) => break, // EOB
            Sym::Val(0xF0) => {
                for _ in 0..16 {
                    block.coeff.push(0);
                }
                ncoeff += 16;
            }
            Sym::Val(v) => {
                let nz = (v >> 4) as usize;
                let size = (v & 0xF) as u8;
                let coeff = match read_bits(r, size) {
                    Bits::V(y) => decode_int(y, size),
                    Bits::Eof => return DecodeResult::Eof,
                    Bits::Eoi => return DecodeResult::Eoi,
                    Bits::Rst(m) => return DecodeResult::PartialRestart(m),
                };
                for _ in 0..nz {
                    block.coeff.push(0);
                }
                block.coeff.push(coeff);
                ncoeff += nz + 1;
            }
            Sym::Htab => {
                block.errors.push_str("Huffman error (AC)");
                return DecodeResult::Err;
            }
            Sym::Eoi => return DecodeResult::Eoi,
            Sym::Eof => return DecodeResult::Eof,
            Sym::Rst(m) => return DecodeResult::PartialRestart(m),
        }
    }

    // normalize to exactly 64 coefficients
    if block.coeff.len() > 64 {
        block.errors.push_str("too many AC");
        block.coeff.truncate(64);
    }
    while block.coeff.len() < 64 {
        block.coeff.push(0);
    }
    DecodeResult::Ok
}

/// Decode the whole scan into MCUs, tolerating corruption. Mirrors JVRT's
/// decodeJpeg loop: on a Huffman error, advance one bit and retry (bit-level
/// resync); flag the MCU; restart markers reset the MCU boundary.
pub fn decode_scan(buf: &[u8], info: &JpegInfo) -> Vec<Mcu> {
    let restart_enabled = info.restart_interval >= 0;
    let mut r = BitReader::new(buf, info.scan_offset, restart_enabled);
    let mcudef = &info.mcudef;
    let ncomp = mcudef.len();
    let mut mcus: Vec<Mcu> = Vec::new();
    let mut row = 0u32;
    let mut col = 0u32;
    let mut pending_restart: i32 = -1;
    let max_mcus = (info.mx as usize).saturating_mul(info.my as usize).saturating_add(64);

    'outer: loop {
        if r.at_end() || mcus.len() >= max_mcus {
            break;
        }
        let mut blocks: Vec<Block> = Vec::with_capacity(ncomp);
        let mut mcu_error = false;
        let mut ended = false;
        let mut ib = 0usize;
        let mut guard = 0u32;

        while ib < ncomp {
            guard += 1;
            if guard > 4_000_000 {
                ended = true;
                break;
            }
            let kind = mcudef[ib];
            let (dc_tab, ac_tab) = if kind == Comp::Y {
                (&info.ydc, &info.yac)
            } else {
                (&info.cdc, &info.cac)
            };
            let mut block = Block::new(kind);
            match decode_block(&mut r, dc_tab, ac_tab, &mut block) {
                DecodeResult::Ok => {
                    blocks.push(block);
                    ib += 1;
                }
                DecodeResult::Err => {
                    // Huffman desync: skip a single bit and retry this block.
                    mcu_error = true;
                    let _ = r.getbit();
                    if r.at_end() {
                        ended = true;
                        break;
                    }
                    // retry same ib (do not push the failed block)
                }
                DecodeResult::Restart(m) => {
                    if ib == 0 {
                        // marker exactly at MCU start: remember and retry after it
                        pending_restart = m as i32;
                    } else {
                        // marker mid-MCU: keep what we have, pad the rest
                        block.errors.push_str("missing component");
                        mcu_error = true;
                        blocks.push(block);
                        while blocks.len() < ncomp {
                            blocks.push(Block::zero(mcudef[blocks.len()], "missing component"));
                        }
                        pending_restart = m as i32;
                        break;
                    }
                }
                DecodeResult::PartialRestart(m) => {
                    block.errors.push_str("missing component");
                    mcu_error = true;
                    blocks.push(block);
                    while blocks.len() < ncomp {
                        blocks.push(Block::zero(mcudef[blocks.len()], "missing component"));
                    }
                    pending_restart = m as i32;
                    break;
                }
                DecodeResult::Eoi | DecodeResult::Eof => {
                    ended = true;
                    if !blocks.is_empty() {
                        while blocks.len() < ncomp {
                            blocks.push(Block::zero(mcudef[blocks.len()], "EOI"));
                        }
                    }
                    break;
                }
            }
        }

        if blocks.is_empty() {
            if ended {
                break 'outer;
            }
            continue; // an at-start restart with nothing decoded yet
        }
        while blocks.len() < ncomp {
            blocks.push(Block::zero(mcudef[blocks.len()], "missing component"));
        }

        let mut mcu = Mcu {
            blocks,
            restart: -1,
            row,
            col,
            has_error: mcu_error,
        };
        if pending_restart > -1 {
            mcu.restart = pending_restart;
            pending_restart = -1;
        }
        mcus.push(mcu);

        col += 1;
        if col == info.mx {
            col = 0;
            row += 1;
        }
        if ended {
            break;
        }
    }

    mcus
}

// ── Bit writer + re-encode ──────────────────────────────────────────────────

struct BitWriter {
    out: Vec<u8>,
    cur: u8,
    numbit: u8,
}

impl BitWriter {
    fn new(header: &[u8]) -> Self {
        BitWriter { out: header.to_vec(), cur: 0, numbit: 0 }
    }
    fn put(&mut self, bit: u8) {
        self.cur = (self.cur << 1) | (bit & 1);
        self.numbit += 1;
        if self.numbit == 8 {
            self.out.push(self.cur);
            if self.cur == 0xFF {
                self.out.push(0x00); // bit stuffing
            }
            self.cur = 0;
            self.numbit = 0;
        }
    }
    fn put_code(&mut self, code: u32, nbits: u8) {
        let mut k = 1u32 << (nbits.saturating_sub(1));
        while k != 0 {
            self.put((code & k != 0) as u8);
            k >>= 1;
        }
    }
    // Flush partial byte, filling remaining bits with 1s (per JPEG).
    fn flush(&mut self) {
        if self.numbit != 0 {
            let fill = 8 - self.numbit;
            self.cur <<= fill;
            self.cur |= ((1u16 << fill) - 1) as u8;
            self.out.push(self.cur);
            if self.cur == 0xFF {
                self.out.push(0x00);
            }
            self.cur = 0;
            self.numbit = 0;
        }
    }
    fn marker(&mut self, m: u8) {
        self.out.push(0xFF);
        self.out.push(m);
    }
}

// magnitude bit-length of |x|
fn magnitude(x: i32) -> u8 {
    let mut v = x.unsigned_abs();
    let mut n = 0u8;
    while v != 0 {
        n += 1;
        v >>= 1;
    }
    n
}

// find (code, total_bits) for a symbol byte in the table
fn find(table: &HuffTable, value: u16) -> Option<(u32, u8)> {
    table.iter().find(|e| e.value == value).map(|e| (e.code, e.len))
}

fn encode_dc(w: &mut BitWriter, table: &HuffTable, x: i32) {
    // A DC difference must fit in <=11 magnitude bits. An automatic re-baseline
    // can push it past that; clamp so the encoder ALWAYS emits a valid symbol
    // (a silent skip would desync the whole scan and break restart alignment).
    let mut x = x.clamp(-2047, 2047);
    let mut n = magnitude(x);
    loop {
        if let Some((code, len)) = find(table, n as u16) {
            w.put_code(code, len);
            if n > 0 {
                let val = if x < 0 { x + (1 << n) - 1 } else { x };
                w.put_code((val & ((1 << n) - 1)) as u32, n);
            }
            return;
        }
        if n == 0 {
            return; // size-0 code should always exist; nothing to emit otherwise
        }
        n -= 1; // this table lacks size n; fall back to a smaller magnitude
        let lim = (1 << n) - 1;
        x = x.clamp(-lim, lim);
    }
}

fn encode_ac(w: &mut BitWriter, table: &HuffTable, run: u8, x: i32) {
    let n = magnitude(x);
    if n > 10 || run > 15 {
        return;
    }
    let sym = ((run as u16) << 4) | (n as u16);
    if let Some((code, len)) = find(table, sym) {
        w.put_code(code, len);
        if n > 0 {
            let val = if x < 0 { x + (1 << n) - 1 } else { x };
            w.put_code((val & ((1 << n) - 1)) as u32, n);
        }
    }
}

/// Re-encode edited MCUs into a valid baseline JPEG: header verbatim, then the
/// scan with restart markers and bit-stuffing, then EOI. Mirrors saveFile.
pub fn encode_scan(buf: &[u8], info: &JpegInfo, mcus: &[Mcu]) -> Vec<u8> {
    let mut w = BitWriter::new(&buf[..info.scan_offset]);

    for mcu in mcus {
        if mcu.restart > -1 {
            w.flush();
            w.marker(0xD0 + (mcu.restart as u8 & 7));
        }
        for block in &mcu.blocks {
            if block.coeff.len() < 64 {
                continue;
            }
            let (dc_tab, ac_tab) = if block.kind == Comp::Y {
                (&info.ydc, &info.yac)
            } else {
                (&info.cdc, &info.cac)
            };
            encode_dc(&mut w, dc_tab, block.coeff[0]);
            // AC run-length (ITU T.81 figure F.2)
            let mut run = 0u8;
            let mut k = 1usize;
            while k < 64 {
                if block.coeff[k] == 0 {
                    if k == 63 {
                        encode_ac(&mut w, ac_tab, 0, 0); // EOB
                    } else {
                        run += 1;
                    }
                } else {
                    while run > 15 {
                        encode_ac(&mut w, ac_tab, 15, 0); // ZRL (F/0)... value 0xF0
                        run -= 16;
                    }
                    encode_ac(&mut w, ac_tab, run, block.coeff[k]);
                    run = 0;
                }
                k += 1;
            }
        }
    }

    w.flush();
    w.marker(0xD9); // EOI
    w.out
}

// JPEG structure parsing for the MCU repair engine: markers, quantization
// tables (only the DC term is needed), Huffman tables, frame geometry, and
// the scan byte range. Ported from JPEGVisualRepairTool's `decodeJpeg`
// marker walk (GPLv3 — see mcu/mod.rs header). Baseline sequential only.

use crate::errors::{RecoveryError, Result};

/// A single Huffman table entry: (code bit-length, code value, symbol byte).
/// For DC tables the symbol byte is the magnitude size; for AC it is the
/// packed `RRRRSSSS` (run/size) byte, with 0x00 = EOB and 0xF0 = ZRL.
#[derive(Clone, Copy, Debug)]
pub struct HuffEntry {
    pub len: u8,
    pub code: u32,
    pub value: u16,
}

pub type HuffTable = Vec<HuffEntry>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Comp {
    Y,
    C,  // first chroma (Cb)
    C2, // second chroma (Cr)
}

pub struct JpegInfo {
    pub baseline: bool,
    pub unsupported_reason: Option<String>,
    pub width: u32,
    pub height: u32,
    /// MCU composition, e.g. [Y,Y,Y,Y,C,C2] for 4:2:0.
    pub mcudef: Vec<Comp>,
    pub mcu_px_x: u32,
    pub mcu_px_y: u32,
    pub mx: u32, // MCUs per row
    pub my: u32, // MCU rows
    pub restart_interval: i32, // -1 if none
    pub scan_offset: usize,    // first byte of entropy-coded data
    pub end_offset: usize,     // byte offset of EOI (or file end)
    pub ydc: HuffTable,
    pub yac: HuffTable,
    pub cdc: HuffTable,
    pub cac: HuffTable,
    pub q_dc_y: i32, // DC quantization step for luma
    pub q_dc_c: i32, // DC quantization step for chroma
}

fn be16(b: &[u8], i: usize) -> usize {
    ((b[i] as usize) << 8) | (b[i + 1] as usize)
}

/// Builds a decode table from a DHT segment's 16 BITS counts + HUFFVAL bytes,
/// following the canonical code assignment in ITU T.81 Annex C (figure C.2).
fn build_huff_table(counts: &[u8; 16], symbols: &[u8]) -> HuffTable {
    let mut table = HuffTable::new();
    let mut code: u32 = 0;
    let mut k = 0usize;
    for len in 1..=16u8 {
        for _ in 0..counts[(len - 1) as usize] {
            table.push(HuffEntry { len, code, value: symbols[k] as u16 });
            code += 1;
            k += 1;
        }
        code <<= 1;
    }
    table
}

pub fn parse(buf: &[u8]) -> Result<JpegInfo> {
    let err = |m: &str| RecoveryError::InvalidFile { reason: m.to_string() };
    if buf.len() < 4 || buf[0] != 0xFF || buf[1] != 0xD8 {
        return Err(err("not a JPEG (missing SOI)"));
    }

    let mut scan_offset = 0usize;
    let mut end_offset = 0usize;
    let mut restart_interval: i32 = -1;
    let mut width = 0u32;
    let mut height = 0u32;
    let mut mcudef: Vec<Comp> = Vec::new();
    let mut mcu_h = 0u32; // max horizontal sampling
    let mut mcu_v = 0u32;
    let mut sof_marker: Option<u8> = None;

    // Huffman tables by (class<<4 | dest): class 0 = DC, 1 = AC; dest 0 = Y, 1 = C.
    let (mut ydc, mut yac, mut cdc, mut cac) = (None, None, None, None);
    let mut q_dc = [1i32; 4]; // per quant-table-id DC step

    let mut i = 2usize;
    while i + 1 < buf.len() {
        if buf[i] != 0xFF {
            i += 1;
            continue;
        }
        let mut m = buf[i + 1];
        // skip fill bytes
        while m == 0xFF && i + 2 < buf.len() {
            i += 1;
            m = buf[i + 1];
        }
        let marker_at = i;
        i += 2;
        match m {
            0xD8 | 0xD9 => {
                if m == 0xD9 && scan_offset != 0 && end_offset == 0 {
                    end_offset = marker_at;
                }
                continue;
            }
            0x01 | 0xD0..=0xD7 => continue, // standalone markers
            0xDA => {
                // SOS — segment header, then entropy data begins
                let len = be16(buf, i);
                scan_offset = i + len;
                // scan forward to EOI (respecting stuffing / RST markers)
                let mut j = scan_offset;
                while j + 1 < buf.len() {
                    if buf[j] == 0xFF {
                        let n = buf[j + 1];
                        if n == 0xD9 {
                            end_offset = j;
                            break;
                        }
                        if n == 0x00 || (0xD0..=0xD7).contains(&n) {
                            j += 2;
                            continue;
                        }
                    }
                    j += 1;
                }
                if end_offset == 0 {
                    end_offset = buf.len();
                }
                break; // structure fully parsed
            }
            0xC0 | 0xC1 => {
                sof_marker = Some(m);
                let p = i + 2; // skip length
                height = be16(buf, p + 1) as u32;
                width = be16(buf, p + 3) as u32;
                let ncomp = buf[p + 5] as usize;
                let mut c = p + 6;
                for k in 0..ncomp {
                    let sfact = buf[c + 1];
                    let h = (sfact >> 4) as u32;
                    let v = (sfact & 0xF) as u32;
                    let kind = if k == 0 { Comp::Y } else if k == 1 { Comp::C } else { Comp::C2 };
                    for _ in 0..(h * v) {
                        mcudef.push(kind);
                    }
                    if h > mcu_h {
                        mcu_h = h;
                    }
                    if v > mcu_v {
                        mcu_v = v;
                    }
                    c += 3;
                }
                let len = be16(buf, i);
                i += len;
            }
            0xC2 | 0xC3 | 0xC5..=0xCF => {
                // progressive / lossless / arithmetic — unsupported
                sof_marker = Some(m);
                let len = be16(buf, i);
                i += len;
            }
            0xC4 => {
                // DHT — may hold several tables
                let len = be16(buf, i);
                let seg_end = i + len;
                let mut z = i + 2;
                while z < seg_end {
                    let tc_th = buf[z];
                    let class = tc_th >> 4;
                    let dest = tc_th & 0xF;
                    z += 1;
                    let mut counts = [0u8; 16];
                    let mut total = 0usize;
                    for b in 0..16 {
                        counts[b] = buf[z + b];
                        total += counts[b] as usize;
                    }
                    z += 16;
                    let symbols = &buf[z..z + total];
                    let table = build_huff_table(&counts, symbols);
                    z += total;
                    match (class, dest) {
                        (0, 0) => ydc = Some(table),
                        (1, 0) => yac = Some(table),
                        (0, _) => cdc = Some(table),
                        (1, _) => cac = Some(table),
                        _ => {}
                    }
                }
                i = seg_end;
            }
            0xDB => {
                // DQT — capture only the DC step (zigzag index 0)
                let len = be16(buf, i);
                let seg_end = i + len;
                let mut z = i + 2;
                while z < seg_end {
                    let pq_tq = buf[z];
                    let pq = pq_tq >> 4; // 0 = 8-bit, 1 = 16-bit
                    let tq = (pq_tq & 0xF) as usize;
                    z += 1;
                    if tq < 4 {
                        q_dc[tq] = if pq == 0 { buf[z] as i32 } else { be16(buf, z) as i32 };
                    }
                    z += if pq == 0 { 64 } else { 128 };
                }
                i = seg_end;
            }
            0xDD => {
                restart_interval = be16(buf, i + 2) as i32;
                i += be16(buf, i);
            }
            _ => {
                // any other marker with a length field
                if i + 1 < buf.len() {
                    let len = be16(buf, i);
                    i += len.max(2);
                } else {
                    break;
                }
            }
        }
    }

    let baseline = matches!(sof_marker, Some(0xC0) | Some(0xC1));
    let unsupported_reason = match sof_marker {
        Some(0xC2) => Some("progressive JPEG".to_string()),
        Some(0xC3) => Some("lossless JPEG".to_string()),
        Some(m) if (0xC5..=0xCF).contains(&m) => Some("arithmetic/differential JPEG".to_string()),
        None => Some("no supported frame header found".to_string()),
        _ => None,
    };

    if mcudef.is_empty() && baseline {
        return Err(err("baseline frame had no components"));
    }

    let mcu_px_x = mcu_h * 8;
    let mcu_px_y = mcu_v * 8;
    let (mx, my) = if mcu_px_x > 0 && mcu_px_y > 0 {
        (
            (width + mcu_px_x - 1) / mcu_px_x,
            (height + mcu_px_y - 1) / mcu_px_y,
        )
    } else {
        (0, 0)
    };

    Ok(JpegInfo {
        baseline,
        unsupported_reason,
        width,
        height,
        mcudef,
        mcu_px_x,
        mcu_px_y,
        mx,
        my,
        restart_interval,
        scan_offset,
        end_offset,
        ydc: ydc.unwrap_or_default(),
        yac: yac.unwrap_or_default(),
        cdc: cdc.unwrap_or_default(),
        cac: cac.unwrap_or_default(),
        q_dc_y: q_dc[0].max(1),
        q_dc_c: q_dc[1].max(1),
    })
}

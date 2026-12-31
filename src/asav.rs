// SPDX-License-Identifier: GPL-3.0-only
//! GTA VI save container: ASAV v2 (AES-256-CTR + LZ4 + JSAV) and the 296-byte index file `1`.
use aes::cipher::{generic_array::GenericArray, BlockEncrypt, KeyInit};
use aes::Aes256;

pub const HDR_SIZE: usize = 0x170;
pub const TAG_SIZE: usize = 32;
const JOAAT_SEED: u32 = 0x4BF6_72ED;
const ASAV_ENCRYPTED: u32 = 0x80;
const ASAV_INTEGRITY: u32 = 0x100;
const OFF_CLEAR: usize = 0x18;
const OFF_DECODED: usize = 0x1C;
const OFF_CHECKSUM: usize = 0x160;
const OFF_STORED: usize = 0x168;
const BODY_MAGIC: &[u8] = b"{\"CodeSaveBlocks\":[";

const SAVE_KEY: [u8; 32] = [
    0x76, 0xa1, 0x50, 0x74, 0xd1, 0xda, 0xee, 0xa8, 0x7a, 0x1d, 0x19, 0xef, 0xac, 0x61, 0xe8, 0xba,
    0xb3, 0xcc, 0xe5, 0xa1, 0x96, 0x58, 0xc5, 0xf5, 0xcb, 0x99, 0x8d, 0x22, 0x61, 0x91, 0x9e, 0xb2,
];
const INITIAL_COUNTER: [u8; 16] = [
    0x63, 0x70, 0xed, 0xc3, 0xc5, 0x8a, 0xa5, 0x6e, 0xaa, 0xc4, 0x55, 0x0b, 0x68, 0x55, 0x6e, 0x06,
];
const INNER_STATE: [u32; 8] = [
    0x4710EAAA, 0x037CCC2C, 0x6F0951E4, 0xF47E5CAB, 0x4336B48A, 0xD406CCBD, 0xFFB06142, 0x3AB12B69,
];
const OUTER_STATE: [u32; 8] = [
    0x249F1D72, 0x38AF7FB4, 0xFB751A8B, 0x18CC9974, 0x1983CA88, 0x9600194A, 0x1F423665, 0x81B17751,
];
const K256: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

fn u32le(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes(b[o..o + 4].try_into().unwrap())
}
fn put32(b: &mut [u8], o: usize, v: u32) {
    b[o..o + 4].copy_from_slice(&v.to_le_bytes());
}

/// Jenkins one-at-a-time over signed bytes, with finalizer.
pub fn joaat(data: &[u8], seed: u32) -> u32 {
    let mut x = seed;
    for &c in data {
        x = x.wrapping_add(c as i8 as i32 as u32);
        x = x.wrapping_add(x << 10);
        x ^= x >> 6;
    }
    x = x.wrapping_add(x << 3);
    x ^= x >> 11;
    x.wrapping_add(x << 15)
}

fn ctr_crypt(data: &[u8]) -> Vec<u8> {
    let cipher = Aes256::new(GenericArray::from_slice(&SAVE_KEY));
    let mut ctr = u128::from_be_bytes(INITIAL_COUNTER);
    let mut out = data.to_vec();
    for chunk in out.chunks_mut(16) {
        let mut ks = GenericArray::clone_from_slice(&ctr.to_be_bytes());
        cipher.encrypt_block(&mut ks);
        for (b, k) in chunk.iter_mut().zip(ks.iter()) {
            *b ^= k;
        }
        ctr = ctr.wrapping_add(1);
    }
    out
}

fn sha256_compress(s: &mut [u32; 8], block: &[u8]) {
    let mut w = [0u32; 64];
    for i in 0..16 {
        w[i] = u32::from_be_bytes(block[i * 4..i * 4 + 4].try_into().unwrap());
    }
    for i in 16..64 {
        let (x, y) = (w[i - 15], w[i - 2]);
        let s0 = x.rotate_right(7) ^ x.rotate_right(18) ^ (x >> 3);
        let s1 = y.rotate_right(17) ^ y.rotate_right(19) ^ (y >> 10);
        w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
    }
    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *s;
    for i in 0..64 {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let ch = (e & f) ^ (!e & g);
        let t1 = h.wrapping_add(s1).wrapping_add(ch).wrapping_add(K256[i]).wrapping_add(w[i]);
        let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let maj = (a & b) ^ (a & c) ^ (b & c);
        h = g;
        g = f;
        f = e;
        e = d.wrapping_add(t1);
        d = c;
        c = b;
        b = a;
        a = t1.wrapping_add(s0).wrapping_add(maj);
    }
    for (x, y) in s.iter_mut().zip([a, b, c, d, e, f, g, h]) {
        *x = x.wrapping_add(y);
    }
}

/// SHA-256 continued from a state that has already absorbed one 64-byte block.
fn sha256_resume(init: [u32; 8], msg: &[u8]) -> [u8; 32] {
    sha256_from(init, 64, msg)
}

/// Plain SHA-256.
pub fn sha256(msg: &[u8]) -> [u8; 32] {
    sha256_from([0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19], 0, msg)
}

fn sha256_from(init: [u32; 8], absorbed: u64, msg: &[u8]) -> [u8; 32] {
    let mut s = init;
    let total = absorbed + msg.len() as u64;
    let mut padded = msg.to_vec();
    padded.push(0x80);
    while (padded.len() + 64) % 64 != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&(total * 8).to_be_bytes());
    for blk in padded.chunks(64) {
        sha256_compress(&mut s, blk);
    }
    let mut out = [0u8; 32];
    for (i, v) in s.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&v.to_be_bytes());
    }
    out
}

fn save_tag(covered: &[u8]) -> [u8; 32] {
    sha256_resume(OUTER_STATE, &sha256_resume(INNER_STATE, covered))
}

fn header_checksum(raw: &[u8]) -> u32 {
    let mut h = raw[..HDR_SIZE].to_vec();
    h[OFF_CHECKSUM..OFF_CHECKSUM + 4].fill(0);
    joaat(&h, JOAAT_SEED)
}

#[derive(Clone, Debug)]
pub struct Header {
    pub flags: u32,
    pub clear: u32,
    pub decoded: u32,
    pub stored: u32,
    pub title: String,
    pub checksum_ok: bool,
}

pub fn parse_header(raw: &[u8]) -> Result<Header, String> {
    if raw.len() < HDR_SIZE || &raw[..4] != b"ASAV" {
        return Err("not an ASAV save (bad magic)".into());
    }
    if u32le(raw, 0x14) as usize != HDR_SIZE {
        return Err("unexpected ASAV header size".into());
    }
    let units: Vec<u16> = raw[0x28..0x128]
        .chunks(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .take_while(|&u| u != 0)
        .collect();
    Ok(Header {
        flags: u32le(raw, 0x10),
        clear: u32le(raw, OFF_CLEAR),
        decoded: u32le(raw, OFF_DECODED),
        stored: u32le(raw, OFF_STORED),
        title: String::from_utf16_lossy(&units),
        checksum_ok: u32le(raw, OFF_CHECKSUM) == header_checksum(raw),
    })
}

fn trailer_size(flags: u32) -> usize {
    if flags & (ASAV_ENCRYPTED | ASAV_INTEGRITY) != 0 { TAG_SIZE } else { 0 }
}

fn pkcs7_unpad(d: &[u8]) -> Option<&[u8]> {
    let n = *d.last()? as usize;
    if d.is_empty() || d.len() % 16 != 0 || n == 0 || n > 16 || d[d.len() - n..].iter().any(|&b| b as usize != n) {
        return None;
    }
    Some(&d[..d.len() - n])
}

/// Header, integrity and decryption. Returns (header, LZ4 block, trailer ok).
fn open_payload(raw: &[u8]) -> Result<(Header, Vec<u8>, bool), String> {
    let hdr = parse_header(raw)?;
    let trailer = trailer_size(hdr.flags);
    let end = hdr.stored as usize;
    if end > raw.len() || end < HDR_SIZE + trailer {
        return Err("stored length does not fit the file".into());
    }
    let ct = &raw[HDR_SIZE..end - trailer];
    if hdr.flags & ASAV_ENCRYPTED != 0 && (ct.is_empty() || ct.len() % 16 != 0) {
        return Err("encrypted payload is not a positive multiple of 16".into());
    }
    let tag_ok = hdr.flags & ASAV_INTEGRITY == 0 || save_tag(&raw[..end - TAG_SIZE])[..] == raw[end - TAG_SIZE..end];
    let comp = if hdr.flags & ASAV_ENCRYPTED != 0 {
        let plain = ctr_crypt(ct);
        pkcs7_unpad(&plain).ok_or("invalid PKCS#7 padding")?.to_vec()
    } else {
        ct.to_vec()
    };
    Ok((hdr, comp, tag_ok))
}

pub struct Decoded {
    pub header: Header,
    pub jsav: Vec<u8>,
    pub body: Vec<u8>,
    pub tag_ok: bool,
}

pub fn decrypt_save(raw: &[u8]) -> Result<Decoded, String> {
    let (header, comp, tag_ok) = open_payload(raw)?;
    if HDR_SIZE + comp.len() != header.clear as usize {
        return Err("clear size does not match the LZ4 block".into());
    }
    let size = (header.decoded as usize).checked_sub(HDR_SIZE).ok_or("bad decoded size")?;
    let jsav = lz4_flex::block::decompress(&comp, size).map_err(|e| format!("LZ4: {e}"))?;
    let body = parse_jsav(&jsav)?;
    let ok = header.checksum_ok && tag_ok;
    if !ok {
        return Err(format!("header checksum ok: {}, integrity trailer ok: {}", header.checksum_ok, tag_ok));
    }
    Ok(Decoded { header, jsav, body, tag_ok })
}

/// Validates a JSAV v3 blob and returns its JSON body.
pub fn parse_jsav(jsav: &[u8]) -> Result<Vec<u8>, String> {
    if jsav.len() < 16 || &jsav[..4] != b"JSAV" || u32le(jsav, 4) != 3 {
        return Err("not a JSAV v3 blob".into());
    }
    let n = (u32le(jsav, 8) + u32le(jsav, 12)) as usize;
    for k in 0..n {
        let o = 16 + 20 * k;
        if o + 20 > jsav.len() {
            return Err("JSAV index truncated".into());
        }
        let (h, off, sz) = (u32le(jsav, o), u32le(jsav, o + 12) as usize, u32le(jsav, o + 16) as usize);
        let blk = jsav.get(off..off + sz).ok_or("JSAV block out of range")?;
        let key = format!("\"$0x{h:08x}\"");
        if find(blk, key.as_bytes(), 0).is_none() {
            return Err(format!("JSAV block {k} does not carry key {key}"));
        }
    }
    let bs = find(jsav, BODY_MAGIC, 0).ok_or("JSON body not found in JSAV")?;
    let mut end = jsav.len();
    while end > bs && jsav[end - 1] == 0 {
        end -= 1;
    }
    let body = jsav[bs..end].to_vec();
    serde_json::from_slice::<serde_json::Value>(&body).map_err(|e| format!("body JSON: {e}"))?;
    Ok(body)
}

fn find(h: &[u8], n: &[u8], from: usize) -> Option<usize> {
    h.get(from..)?.windows(n.len()).position(|w| w == n).map(|p| p + from)
}

/// For `{"K":{"$0xHASH":...}}` returns the first key of the inner object.
fn first_inner_key(blk: &[u8]) -> Option<&str> {
    let ws = |mut i: usize| {
        while matches!(blk.get(i), Some(b' ' | b'\t' | b'\r' | b'\n')) {
            i += 1;
        }
        i
    };
    let string_end = |i: usize| -> Option<usize> {
        let mut j = i + 1;
        while *blk.get(j)? != b'"' {
            j += if blk[j] == b'\\' { 2 } else { 1 };
        }
        Some(j)
    };
    let mut i = ws(1);
    i = string_end(i)? + 1; // outer key
    i = ws(i);
    if *blk.get(i)? != b':' {
        return None;
    }
    i = ws(i + 1);
    if *blk.get(i)? != b'{' {
        return None;
    }
    i = ws(i + 1);
    let e = string_end(i)?;
    std::str::from_utf8(&blk[i + 1..e]).ok()
}

/// Byte spans (start, end, hash) of the blocks in one top-level array of the body.
fn spans(s: &[u8], key: &str) -> Result<Vec<(usize, usize, u32)>, String> {
    let k = find(s, format!("\"{key}\"").as_bytes(), 0).ok_or(format!("missing {key}"))?;
    let mut i = s[k..].iter().position(|&c| c == b'[').ok_or("no array")? + k + 1;
    let mut out = Vec::new();
    loop {
        while matches!(s.get(i), Some(b' ' | b'\t' | b'\r' | b'\n' | b',')) {
            i += 1;
        }
        match s.get(i) {
            Some(b']') => return Ok(out),
            Some(b'{') => {}
            _ => return Err(format!("unexpected byte at {i}")),
        }
        let (mut depth, mut j, mut in_str, mut esc) = (0i32, i, false, false);
        loop {
            let c = *s.get(j).ok_or("unterminated block")?;
            j += 1;
            if in_str {
                if esc { esc = false } else if c == b'\\' { esc = true } else if c == b'"' { in_str = false }
            } else if c == b'"' {
                in_str = true;
            } else if c == b'{' {
                depth += 1;
            } else if c == b'}' {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
        }
        let hash_key = first_inner_key(&s[i..j]).ok_or("block without inner $0x key")?;
        let hex = hash_key.strip_prefix("$0x").ok_or("block key is not $0x")?;
        out.push((i, j, u32::from_str_radix(hex, 16).map_err(|e| e.to_string())?));
        i = j;
    }
}

/// Rebuilds a JSAV v3 blob (header + index + body) from the JSON body.
pub fn build_jsav(body: &[u8]) -> Result<Vec<u8>, String> {
    let mut b = body;
    while let Some((0, rest)) = b.split_last() {
        b = rest;
    }
    if b.starts_with(&[0xEF, 0xBB, 0xBF]) {
        b = &b[3..];
    }
    serde_json::from_slice::<serde_json::Value>(b).map_err(|e| format!("body JSON: {e}"))?;
    let code = spans(b, "CodeSaveBlocks")?;
    let script = spans(b, "ScriptSaveBlocks")?;
    let body_off = (16 + 20 * (code.len() + script.len()) + 15) & !15;
    let mut out = Vec::new();
    out.extend_from_slice(b"JSAV");
    out.extend_from_slice(&3u32.to_le_bytes());
    out.extend_from_slice(&(code.len() as u32).to_le_bytes());
    out.extend_from_slice(&(script.len() as u32).to_le_bytes());
    for &(a, e, h) in code.iter().chain(script.iter()) {
        for v in [h, 1, 0, (body_off + a) as u32, (e - a) as u32] {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
    out.resize(body_off, 0);
    out.extend_from_slice(b);
    // The game writes a NUL plus zeros up to a 16-byte boundary: 2 to 17 bytes in all.
    out.resize(out.len() + 2 + (16 - (out.len() + 2) % 16) % 16, 0);
    Ok(out)
}

/// New save file from an edited JSON body (or JSAV), using the original file as template.
pub fn encrypt_save(src: &[u8], template: &[u8]) -> Result<Vec<u8>, String> {
    let hdr = parse_header(template)?;
    let flags = hdr.flags;
    let jsav = if src.starts_with(b"JSAV") { src.to_vec() } else { build_jsav(src)? };
    parse_jsav(&jsav)?;
    // Reuse the original LZ4 block when the data is unchanged.
    let reused = open_payload(template).ok().and_then(|(h, comp, _)| {
        let n = (h.decoded as usize).checked_sub(HDR_SIZE)?;
        (lz4_flex::block::decompress(&comp, n).ok()? == jsav).then_some(comp)
    });
    let comp = reused.unwrap_or_else(|| lz4_flex::block::compress(&jsav));
    if lz4_flex::block::decompress(&comp, jsav.len()).map_err(|e| e.to_string())? != jsav {
        return Err("LZ4 self-check failed".into());
    }
    let trailer = trailer_size(flags);
    let ct = if flags & ASAV_ENCRYPTED != 0 {
        let pad = 16 - comp.len() % 16;
        let mut p = comp.clone();
        p.resize(comp.len() + pad, pad as u8);
        ctr_crypt(&p)
    } else {
        comp.clone()
    };
    let new_end = HDR_SIZE + ct.len() + trailer;
    let old_end = hdr.stored as usize;
    let out_size = if template.len() > old_end && template.len() > new_end { template.len() } else { new_end };
    let mut out = template[..out_size.min(template.len())].to_vec();
    out.resize(out_size, 0);
    out[HDR_SIZE..HDR_SIZE + ct.len()].copy_from_slice(&ct);
    put32(&mut out, OFF_CLEAR, (HDR_SIZE + comp.len()) as u32);
    if flags & ASAV_ENCRYPTED != 0 {
        put32(&mut out, OFF_DECODED, (HDR_SIZE + jsav.len()) as u32);
    }
    put32(&mut out, OFF_STORED, new_end as u32);
    let c = header_checksum(&out);
    put32(&mut out, OFF_CHECKSUM, c);
    if flags & ASAV_INTEGRITY != 0 {
        let t = save_tag(&out[..new_end - TAG_SIZE]);
        out[new_end - TAG_SIZE..new_end].copy_from_slice(&t);
    }
    let back = decrypt_save(&out).map_err(|e| format!("round-trip failed: {e}"))?;
    if back.jsav != jsav {
        return Err("round-trip mismatch".into());
    }
    Ok(out)
}

/// Chained checksum stored at offset 12 of the 296-byte index file.
pub fn index_checksum(index: &[u8]) -> u32 {
    [(16, 8), (36, 256), (24, 4), (28, 4), (32, 4), (8, 4)]
        .iter()
        .fold(0, |s, &(o, n)| joaat(&index[o..o + n], s))
}

/// Updates index file `1` after file `0` changed from `old` to `new`.
pub fn patch_index(index: &[u8], old: &[u8], new: &[u8]) -> Result<Vec<u8>, String> {
    let (oh, nh) = (parse_header(old)?, parse_header(new)?);
    if index.len() != 296
        || u32le(index, 0) != 6
        || u32le(index, 4) as usize != old.len()
        || u32le(index, 28) != oh.clear
        || u32le(index, 32) != oh.decoded
    {
        return Err("index file '1' does not have the expected layout".into());
    }
    if u32le(index, 8) != joaat(old, 0) {
        return Err("checksum in file '1' does not match '0'; restore the original save first".into());
    }
    let mut out = index.to_vec();
    put32(&mut out, 8, joaat(new, 0));
    put32(&mut out, 4, new.len() as u32);
    put32(&mut out, 28, nh.clear);
    put32(&mut out, 32, nh.decoded);
    let c = index_checksum(&out);
    put32(&mut out, 12, c);
    Ok(out)
}

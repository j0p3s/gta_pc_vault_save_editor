// SPDX-License-Identifier: GPL-3.0-only
//! JSAV container seen as sections (one JSON text per index entry), so edits patch bytes in place.
use crate::asav::joaat;

pub struct Jsav {
    head: Vec<u8>,
    ents: Vec<[u32; 5]>,
    pub secs: Vec<Vec<u8>>,
    gaps: Vec<Vec<u8>>,
    tail: Vec<u8>,
    min_len: usize,
}

fn u32le(b: &[u8], o: usize) -> Result<u32, String> {
    Ok(u32::from_le_bytes(b.get(o..o + 4).ok_or("JSAV truncated")?.try_into().unwrap()))
}

impl Jsav {
    pub fn load(b: &[u8]) -> Result<Jsav, String> {
        if b.len() < 16 || &b[..4] != b"JSAV" {
            return Err("not a JSAV blob".into());
        }
        let n = (u32le(b, 8)? + u32le(b, 12)?) as usize;
        if n == 0 {
            return Err("JSAV without sections".into());
        }
        let mut ents = Vec::new();
        for i in 0..n {
            let mut e = [0u32; 5];
            for (k, v) in e.iter_mut().enumerate() {
                *v = u32le(b, 16 + 20 * i + 4 * k)?;
            }
            ents.push(e);
        }
        let sl = |a: u32, z: u32| b.get(a as usize..(a + z) as usize).map(|s| s.to_vec()).ok_or("section out of range".to_string());
        let secs = ents.iter().map(|e| sl(e[3], e[4])).collect::<Result<Vec<_>, _>>()?;
        let gaps = (0..n - 1).map(|i| sl(ents[i][3] + ents[i][4], ents[i + 1][3] - ents[i][3] - ents[i][4])).collect::<Result<Vec<_>, _>>()?;
        let end = ents[n - 1][3] + ents[n - 1][4];
        Ok(Jsav { head: b[..ents[0][3] as usize].to_vec(), ents, secs, gaps, tail: sl(end, 4)?, min_len: b.len() })
    }

    /// Section index for an entry hash.
    pub fn sec(&self, hash: u32) -> Result<usize, String> {
        self.ents.iter().position(|e| e[0] == hash).ok_or_else(|| format!("section 0x{hash:08x} not found"))
    }

    /// Entry hash of section `i`.
    pub fn ent(&self, i: usize) -> u32 {
        self.ents[i][0]
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, String> {
        let mut ents = self.ents.clone();
        let mut out = self.head.clone();
        for (i, s) in self.secs.iter().enumerate() {
            serde_json::from_slice::<serde_json::Value>(s).map_err(|e| format!("section {i} is not JSON: {e}"))?;
            ents[i][3] = out.len() as u32;
            ents[i][4] = s.len() as u32;
            out.extend_from_slice(s);
            if i < self.secs.len() - 1 {
                out.extend_from_slice(&self.gaps[i]);
            }
        }
        out.extend_from_slice(&self.tail);
        for (i, e) in ents.iter().enumerate() {
            for (k, v) in e.iter().enumerate() {
                out[16 + 20 * i + 4 * k..][..4].copy_from_slice(&v.to_le_bytes());
            }
        }
        out.resize(out.len() + 2 + (16 - (out.len() + 2) % 16) % 16, 0);
        if out.len() < self.min_len {
            out.resize(self.min_len, 0);
        }
        Ok(out)
    }
}

pub fn name_hash(name: &str) -> u32 {
    joaat(name.as_bytes(), 0)
}

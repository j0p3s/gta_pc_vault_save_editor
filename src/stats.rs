// SPDX-License-Identifier: GPL-3.0-only
//! Raw stats editor: every row of the stats section, named from Save Garage's `statnames.py` (statnames.json).
use crate::checklist::{fmt, put, Table};
use crate::jsav::{name_hash, Jsav};
use crate::money::SEC_STAT;
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Clone, Debug)]
pub struct Stat {
    /// (group, row) in the stats table
    pub at: (usize, usize),
    /// "base.qualifier", hashes shown as 0x.. where the name is unknown
    pub name: String,
    pub owner: String,
    /// "bool", "float", "u8", ...
    pub kind: &'static str,
    pub value: String,
}

fn label(hash: u32) -> String {
    static N: OnceLock<HashMap<u32, String>> = OnceLock::new();
    let names = N.get_or_init(|| {
        let v: Vec<String> = serde_json::from_str(include_str!("statnames.json")).expect("statnames.json");
        v.into_iter().map(|s| (name_hash(&s), s)).collect()
    });
    names.get(&hash).cloned().unwrap_or_else(|| format!("0x{hash:08x}"))
}

fn kind(group: &str) -> &'static str {
    match group {
        "$0x085ee24c" => "int",
        "$0x0d49085d" => "float",
        "$0x77096582" | "$0x21b27639" => "bool",
        "$0x456ae73c" => "u8",
        "$0xa17a2c2b" => "i16",
        "$0x40ee3695" => "u32",
        _ => "i64",
    }
}

pub fn scan_stats(j: &Jsav) -> Result<Vec<Stat>, String> {
    let t = Table::load(&j.secs[j.sec(SEC_STAT)?])?;
    let mut out = vec![];
    for (gi, g) in t.groups.iter().enumerate() {
        for row in 0..g.vals.len() {
            let pick = |table: &[u32], i: i64| usize::try_from(i).ok().and_then(|i| table.get(i)).map(|&h| label(h));
            let base = pick(&t.base, g.base[row]).unwrap_or_else(|| "?".into());
            // some rows point at an empty qualifier (hash 0): they have none
            let qual = usize::try_from(g.qual[row]).ok().filter(|&i| t.qual.get(i) != Some(&0));
            let name = match qual.and_then(|i| t.qual.get(i)).map(|&h| label(h)) {
                Some(q) => format!("{base}.{q}"),
                None => base,
            };
            let owner = pick(&t.owner, g.owner[row]).unwrap_or_default();
            out.push(Stat { at: (gi, row), name, owner, kind: kind(g.key), value: g.vals[row].to_string() });
        }
    }
    Ok(out)
}

/// The token to write for `text` in a value of this kind, or why it doesn't fit.
pub fn token(kind: &str, text: &str) -> Result<String, String> {
    let text = text.trim();
    let int = |lo: i64, hi: i64| match text.parse::<i64>() {
        Ok(v) if (lo..=hi).contains(&v) => Ok(v.to_string()),
        _ => Err(format!("'{text}' is not a whole number in {lo}..{hi}")),
    };
    match kind {
        "bool" => matches!(text, "true" | "false").then(|| text.to_string()).ok_or_else(|| format!("'{text}' is not true or false")),
        "float" => text.parse::<f64>().ok().filter(|v| v.is_finite()).map(|v| fmt(true, v)).ok_or_else(|| format!("'{text}' is not a number")),
        "u8" => int(0, 255),
        "i16" => int(i16::MIN.into(), i16::MAX.into()),
        "u32" => int(0, u32::MAX.into()),
        "int" => int(i32::MIN.into(), i32::MAX.into()),
        _ => int(i64::MIN, i64::MAX),
    }
}

pub fn set_stat(j: &mut Jsav, at: (usize, usize), text: &str) -> Result<(), String> {
    let i = j.sec(SEC_STAT)?;
    let t = Table::load(&j.secs[i])?;
    let g = t.groups.get(at.0).filter(|g| at.1 < g.vals.len()).ok_or("stat row missing")?;
    j.secs[i] = put(&j.secs[i], &t, at, &token(kind(g.key), text)?)?;
    Ok(())
}

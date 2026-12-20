// SPDX-License-Identifier: GPL-3.0-only
//! Lucia's and Jason's attributes (ported from Save Garage's `player.py` and `growth.py`, GPL v3).
//!
//! Section 0x22a87829 (PlayerCharacter) holds one 37-value int array per character. Slots 0-3 are the four capacity
//! bars (health, stamina, melee stamina, focus), repeated at 30-33 and in the stats table as `points` and `rank` rows
//! (qualifier = capacity name, owner = `charlucia` / `charjason`). Slot 24 is the special meter, and slots 9, 10, 13,
//! 15, 19, 20 and 35 are skill levels (raise only).
use crate::checklist::{stat_get, stat_set};
use crate::jsav::{name_hash, Jsav};
use crate::money::find;

const SEC_CHAR: u32 = 0x22a87829;
const K_NAME: &str = "$0xacec22be";
const K_ATTRS: &str = "$0x749dbb9e";
const N_ATTRS: usize = 37;
const METER_SLOT: usize = 24;
pub const BAR_MAX: i64 = 100;
const SKILL_SLOTS: [usize; 7] = [9, 10, 13, 15, 19, 20, 35];
pub const SKILL_MAX: i64 = 99;

/// (who, display name, stats owner)
pub const CHARS: [(&str, &str, &str); 2] = [("lucia", "Lucia", "charlucia"), ("jason", "Jason", "charjason")];
/// (stats qualifier, label); the index is the attribute slot.
pub const BARS: [(&str, &str); 4] = [
    ("healthmax", "Health capacity"),
    ("staminamax", "Stamina capacity"),
    ("meleestaminamax", "Melee stamina capacity"),
    ("specialabilitymax", "Focus capacity"),
];

#[derive(Clone, Debug)]
pub struct Attrs {
    pub name: &'static str,
    pub bars: [i64; 4],
    pub meter: i64,
    /// Lowest skill value; raising sets every skill to at least the chosen level.
    pub skill_min: i64,
    pub skill_max: i64,
}

fn attr_span(txt: &[u8], who: &str) -> Result<(usize, usize), String> {
    let name = format!("\"{K_NAME}\":{{\"$data\":\"0x{:08x}\"}}", name_hash(who));
    let p = find(txt, name.as_bytes(), 0)?;
    let k = find(txt, format!("\"{K_ATTRS}\":").as_bytes(), p)?;
    let s = find(txt, b"[", k)? + 1;
    Ok((s, find(txt, b"]", s)?))
}

pub(crate) fn read_attrs(j: &Jsav, who: &str) -> Result<Vec<i64>, String> {
    let txt = &j.secs[j.sec(SEC_CHAR)?];
    let (s, e) = attr_span(txt, who)?;
    let v: Vec<i64> = std::str::from_utf8(&txt[s..e])
        .map_err(|e| e.to_string())?
        .split(',')
        .map(|x| x.trim().parse::<i64>().map_err(|e| e.to_string()))
        .collect::<Result<_, _>>()?;
    if v.len() != N_ATTRS {
        return Err("attribute layout changed".into());
    }
    Ok(v)
}

pub(crate) fn write_attrs(j: &mut Jsav, who: &str, v: &[i64]) -> Result<(), String> {
    let i = j.sec(SEC_CHAR)?;
    let (s, e) = attr_span(&j.secs[i], who)?;
    let new = v.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
    j.secs[i] = [&j.secs[i][..s], new.as_bytes(), &j.secs[i][e..]].concat();
    Ok(())
}

pub fn scan_attrs(j: &Jsav) -> Result<Vec<Attrs>, String> {
    CHARS
        .iter()
        .map(|&(who, name, _)| {
            let v = read_attrs(j, who)?;
            let sk: Vec<i64> = SKILL_SLOTS.iter().map(|&i| v[i]).collect();
            Ok(Attrs {
                name,
                bars: [v[0], v[1], v[2], v[3]],
                meter: v[METER_SLOT],
                skill_min: *sk.iter().min().unwrap(),
                skill_max: *sk.iter().max().unwrap(),
            })
        })
        .collect()
}

/// Sets capacity bar `bar` (0..4) of character `who` (0 lucia, 1 jason) to `v` in all four places the game keeps it.
pub fn set_bar(j: &mut Jsav, who: usize, bar: usize, v: i64) -> Result<i64, String> {
    let (id, _, owner) = *CHARS.get(who).ok_or("unknown character")?;
    let (qual, _) = *BARS.get(bar).ok_or("unknown capacity")?;
    let v = v.clamp(0, BAR_MAX);
    let mut a = read_attrs(j, id)?;
    a[bar] = v;
    a[bar + 30] = v;
    write_attrs(j, id, &a)?;
    for base in ["points", "rank"] {
        stat_set(j, base, qual, owner, v as f64)?;
    }
    Ok(v)
}

/// Raises every skill of `who` to at least `v` (never lowers one).
pub fn raise_skills(j: &mut Jsav, who: usize, v: i64) -> Result<(), String> {
    let (id, _, _) = *CHARS.get(who).ok_or("unknown character")?;
    let v = v.clamp(1, SKILL_MAX);
    let mut a = read_attrs(j, id)?;
    for &i in &SKILL_SLOTS {
        a[i] = a[i].max(v);
    }
    write_attrs(j, id, &a)
}

/// Fills the special meter (the game rewrites it when it saves).
pub fn fill_meter(j: &mut Jsav, who: usize) -> Result<(), String> {
    let (id, _, _) = *CHARS.get(who).ok_or("unknown character")?;
    let mut a = read_attrs(j, id)?;
    a[METER_SLOT] = 100;
    write_attrs(j, id, &a)
}

/// Stats-table copy of a capacity (points row), for display and tests.
pub fn bar_points(j: &Jsav, who: usize, bar: usize) -> Result<Option<f64>, String> {
    let (_, _, owner) = *CHARS.get(who).ok_or("unknown character")?;
    let (qual, _) = *BARS.get(bar).ok_or("unknown capacity")?;
    stat_get(j, "points", qual, owner)
}

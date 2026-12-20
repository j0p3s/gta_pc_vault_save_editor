// SPDX-License-Identifier: GPL-3.0-only
//! Strength / cardio / focus levels and the body-armour vest (ported from Save Garage's `levels.py` and `player.py`,
//! GPL v3).
//!
//! Each level is kept twice: in ScriptCharacterPhysique (section 0x46f14889, which the game loads) and in the stats as
//! `currentlevel.*`. Strength also drives the body value (4 x strength + weight) and two look slots in the attributes.
//! The vest is worn when its wardrobe row is equipped and the outfit worn now lists it; its armour sits with the outfit.
use crate::attrs::{read_attrs, write_attrs, CHARS};
use crate::checklist::{stat_get, stat_set};
use crate::jsav::{name_hash, Jsav};
use serde_json::{value::RawValue, Value};
use std::collections::HashMap;

const SEC_PHYSIQUE: u32 = 0x46f14889;
pub(crate) const SEC_LOOKS: u32 = 0x9653b39d;
pub(crate) const SEC_INV: u32 = 0xd3f59a5e;

const RECORD: [&str; 2] = ["$0x149f1b42", "$0x6e3c5198"];
/// (stats qualifier, label, level key, points key, sessions counter key)
const LEVELS: [(&str, &str, &str, &str, Option<&str>); 3] = [
    ("muscle", "Strength", "$0x2c4379f2", "$0x6d5fdcac", Some("$0x9e5680ec")),
    ("cardio", "Cardio", "$0x381bd0ae", "$0xbbacaf36", Some("$0x62d12a89")),
    ("focus", "Focus", "$0xd3de8c6b", "$0x168792d9", None),
];
pub const LEVEL_LABELS: [&str; 3] = ["Strength", "Cardio", "Focus"];
const BODY_VALUE: &str = "$0x98a91935";
const WEIGHT_LEVEL: &str = "$0x1f03ac22";
const WEIGHT_POINTS: &str = "$0x08afad69";
const SLOT_WEIGHT: usize = 14;
const SLOT_MUSCLE: usize = 29;
const MUSCLE_LOOK: [i64; 5] = [40, 60, 80, 90, 100];
const MUSCLE_LOOK_JASON: [i64; 4] = [40, 60, 80, 100];
const WEIGHT_LOOK: [i64; 4] = [40, 60, 80, 100];

/// Highest level (counted from 0). Jason's strength stops at 3: 4 gets stuck in the game.
pub fn level_max(who: usize, level: usize) -> i64 {
    match (who, level) {
        (0, 0) => 4,
        _ => 3,
    }
}

// ---------------------------------------------------------------- byte spans inside a section's JSON

/// Span of the value at `path` (object keys, or array indexes written as numbers).
pub(crate) fn span(txt: &[u8], path: &[&str]) -> Result<(usize, usize), String> {
    let all = std::str::from_utf8(txt).map_err(|e| e.to_string())?;
    let mut cur: &str = all;
    for seg in path {
        let next: Option<&RawValue> = if cur.trim_start().starts_with('[') {
            let v: Vec<&RawValue> = serde_json::from_str(cur).map_err(|e| e.to_string())?;
            seg.parse::<usize>().ok().and_then(|i| v.get(i).copied())
        } else {
            let m: HashMap<String, &RawValue> = serde_json::from_str(cur).map_err(|e| e.to_string())?;
            m.get(*seg).copied()
        };
        cur = next.ok_or_else(|| format!("{seg} missing in this save"))?.get();
    }
    let s = cur.as_ptr() as usize - all.as_ptr() as usize;
    Ok((s, s + cur.len()))
}

pub(crate) fn value(txt: &[u8], path: &[&str]) -> Result<Value, String> {
    let (s, e) = span(txt, path)?;
    serde_json::from_slice(&txt[s..e]).map_err(|e| e.to_string())
}

/// Replaces several non-overlapping spans.
pub(crate) fn splice(txt: &[u8], mut edits: Vec<((usize, usize), String)>) -> Vec<u8> {
    edits.sort_by_key(|e| std::cmp::Reverse(e.0 .0));
    let mut out = txt.to_vec();
    for ((s, e), new) in edits {
        out.splice(s..e, new.into_bytes());
    }
    out
}

/// A name hash written as "0x..", {"$data":"0x.."} or a number.
pub(crate) fn hash(v: &Value) -> Option<u32> {
    match v {
        Value::Object(o) => hash(o.get("$data")?),
        Value::String(s) => u32::from_str_radix(s.strip_prefix("0x")?, 16).ok(),
        Value::Number(n) => n.as_i64().map(|x| x as u32),
        _ => None,
    }
}

pub(crate) fn list(v: &Value) -> Vec<Value> {
    v.get("$data").unwrap_or(v).as_array().cloned().unwrap_or_default()
}

// ---------------------------------------------------------------- levels

fn rec<'a>(who: usize, key: &'a str) -> [&'a str; 5] {
    ["$0x24d043f2", "$0x46f14889", "$0x45a134ec", RECORD[who], key]
}

fn int_at(txt: &[u8], who: usize, key: &str) -> Result<i64, String> {
    value(txt, &rec(who, key))?.as_i64().ok_or_else(|| "level layout changed".into())
}

/// [strength, cardio, focus] of Lucia (0) and Jason (1), counted from 0.
pub fn scan_levels(j: &Jsav) -> Result<[[i64; 3]; 2], String> {
    let txt = &j.secs[j.sec(SEC_PHYSIQUE)?];
    let mut out = [[0; 3]; 2];
    for (who, o) in out.iter_mut().enumerate() {
        for (i, l) in LEVELS.iter().enumerate() {
            o[i] = int_at(txt, who, l.2)?;
        }
    }
    Ok(out)
}

/// currentlevel = numlevelups - numleveldowns, both only growing.
fn count(j: &mut Jsav, qual: &str, owner: &str, v: i64) -> Result<(), String> {
    let (Some(ups), Some(downs)) = (stat_get(j, "numlevelups", qual, owner)?, stat_get(j, "numleveldowns", qual, owner)?) else { return Ok(()) };
    let (ups, downs) = (ups as i64, downs as i64);
    if ups - downs < v {
        stat_set(j, "numlevelups", qual, owner, (v + downs) as f64)?;
    } else if ups - downs > v {
        stat_set(j, "numleveldowns", qual, owner, (ups - v) as f64)?;
    }
    Ok(())
}

/// Sets level `level` (0 strength, 1 cardio, 2 focus) of character `who` in every place the game keeps it.
pub fn set_level(j: &mut Jsav, who: usize, level: usize, v: i64) -> Result<i64, String> {
    let (id, _, owner) = *CHARS.get(who).ok_or("unknown character")?;
    let (qual, _, level_key, points_key, meter) = *LEVELS.get(level).ok_or("unknown level")?;
    let v = v.clamp(0, level_max(who, level));
    let i = j.sec(SEC_PHYSIQUE)?;
    let txt = &j.secs[i];
    let moved = int_at(txt, who, level_key)? != v;
    let mut edits = vec![(span(txt, &rec(who, level_key))?, v.to_string())];
    if moved {
        edits.push((span(txt, &rec(who, points_key))?, "0".into()));
        if let Some(s) = meter.and_then(|k| span(txt, &rec(who, k)).ok()) {
            edits.push((s, "0".into()));
        }
    }
    // strength carries the body value; a save that keeps the weight also gets it written beside it
    let mut weight = None;
    if level == 0 {
        let mut w = 0;
        if let Ok(raw) = int_at(txt, who, WEIGHT_LEVEL) {
            w = if v >= level_max(who, 0) { 0 } else { raw.clamp(0, 3) };
            edits.push((span(txt, &rec(who, WEIGHT_LEVEL))?, w.to_string()));
            edits.push((span(txt, &rec(who, WEIGHT_POINTS))?, "0".into()));
            weight = Some(w);
        }
        edits.push((span(txt, &rec(who, BODY_VALUE))?, (4 * v + w).to_string()));
    }
    j.secs[i] = splice(&j.secs[i], edits);
    stat_set(j, "currentlevel", qual, owner, v as f64)?;
    if level != 0 {
        count(j, qual, owner, v)?;
    } else if let Some(w) = weight {
        stat_set(j, "currentlevel", "weight", owner, w as f64)?;
        count(j, "weight", owner, w)?;
        let mut a = read_attrs(j, id)?;
        a[SLOT_MUSCLE] = if who == 0 { MUSCLE_LOOK[v as usize] } else { MUSCLE_LOOK_JASON[v as usize] };
        a[SLOT_WEIGHT] = WEIGHT_LOOK[w as usize];
        write_attrs(j, id, &a)?;
    }
    Ok(v)
}

/// Weight level (0..=3) of Lucia and Jason; None for a save whose physique record keeps no weight.
pub fn scan_weights(j: &Jsav) -> Option<[i64; 2]> {
    let txt = &j.secs[j.sec(SEC_PHYSIQUE).ok()?];
    let w = |who| int_at(txt, who, WEIGHT_LEVEL).ok().map(|v| v.clamp(0, 3));
    Some([w(0)?, w(1)?])
}

/// Sets the weight level of `who`: the physique record, the body value (4 x strength + weight), the stats and the weight
/// look. At the top strength the game keeps weight 0, so that is what gets written there.
pub fn set_weight(j: &mut Jsav, who: usize, w: i64) -> Result<i64, String> {
    let (id, _, owner) = *CHARS.get(who).ok_or("unknown character")?;
    let i = j.sec(SEC_PHYSIQUE)?;
    let txt = &j.secs[i];
    let strength = int_at(txt, who, LEVELS[0].2)?;
    int_at(txt, who, WEIGHT_LEVEL).map_err(|_| "this save keeps no weight level".to_string())?;
    let w = if strength >= level_max(who, 0) { 0 } else { w.clamp(0, 3) };
    let edits = vec![
        (span(txt, &rec(who, WEIGHT_LEVEL))?, w.to_string()),
        (span(txt, &rec(who, WEIGHT_POINTS))?, "0".into()),
        (span(txt, &rec(who, BODY_VALUE))?, (4 * strength + w).to_string()),
    ];
    j.secs[i] = splice(&j.secs[i], edits);
    stat_set(j, "currentlevel", "weight", owner, w as f64)?;
    count(j, "weight", owner, w)?;
    let mut a = read_attrs(j, id)?;
    a[SLOT_WEIGHT] = WEIGHT_LOOK[w as usize];
    write_attrs(j, id, &a)?;
    Ok(w)
}

// ---------------------------------------------------------------- vest

pub(crate) const OUTFIT_KEY: [&str; 2] = ["player_lucia", "player_jason"];
pub(crate) const INVENTORY_ID: [u32; 2] = [0xc0000002, 0xc0000003];
const BODY: [&str; 2] = ["fr1", "mr1"];
const K_ARMOUR: &str = "$0x45b925e3";
const K_MAX: &str = "$0x9f8e2fa0";
const VEST_PART: usize = 1;
const VEST_ARMOUR: f64 = 150.0;
const KIT_BASE: u32 = 0x44e21c90;

#[derive(Clone, Debug)]
pub struct Vest {
    pub owned: bool,
    pub worn: bool,
    /// Armour and its maximum, summed over the six parts.
    pub armour: f64,
    pub max: f64,
    /// (inventory index, wardrobe row, garment) when the vest has a wardrobe row to equip.
    row: Option<(usize, usize, u32)>,
}

impl Vest {
    pub fn can_wear(&self) -> bool {
        !self.worn && self.row.is_some()
    }
}

fn vest_garments(who: usize) -> Vec<u32> {
    (1..=4).map(|n| name_hash(&format!("garment_s01_armortorsomilitary_{}_000_{n:03}", BODY[who]))).collect()
}

pub(crate) const INVS: [&str; 3] = ["$0x7a47cb05", "$0xd3f59a5e", "$0x789bdd41"];
pub(crate) const OUTFITS: [&str; 3] = ["$0x7a47cb05", "$0x9653b39d", "$0x32fe6867"];

/// Index of `who`'s entry among the saved outfits, and the entry.
pub(crate) fn outfit_entry(txt: &[u8], outfit_key: &str) -> Result<(String, Value), String> {
    let all = value(txt, &OUTFITS)?;
    let key = name_hash(outfit_key);
    all.as_array()
        .and_then(|a| a.iter().enumerate().find(|(_, e)| e.get("$key").and_then(hash) == Some(key)))
        .map(|(n, e)| (n.to_string(), e.clone()))
        .ok_or_else(|| "outfit record missing".into())
}

/// (path to the IncludedKits array of the outfit worn now, whether a vest is already in it)
fn active_kits(txt: &[u8], who: usize) -> Result<(Vec<String>, bool), String> {
    let (n, e) = outfit_entry(txt, OUTFIT_KEY[who])?;
    let active = e.get("$0x6a7e136d").and_then(hash).ok_or("no outfit worn")?;
    let saved = e.get("$0x05d6ce7c").and_then(Value::as_array).ok_or("saved outfits layout changed")?;
    let (m, rec) = saved.iter().enumerate().find(|(_, r)| r.get("$key").and_then(hash) == Some(active)).ok_or("worn outfit missing")?;
    let kits = rec.get("$0xfb5bb20d").and_then(Value::as_array).ok_or("kits layout changed")?;
    let vests = vest_garments(who);
    let present = kits.iter().any(|k| k.get("$0x65121749").and_then(hash).is_some_and(|h| vests.contains(&h)));
    let path = OUTFITS.iter().map(|s| s.to_string()).chain([n, "$0x05d6ce7c".into(), m.to_string(), "$0xfb5bb20d".into()]).collect();
    Ok((path, present))
}

fn vest(j: &Jsav, who: usize) -> Result<Vest, String> {
    let inv = value(&j.secs[j.sec(SEC_INV)?], &INVS)?;
    let looks = &j.secs[j.sec(SEC_LOOKS)?];
    let vests = vest_garments(who);
    let slot = name_hash("slotid_wardrobe_armor_torso");
    let (mut owned, mut row, mut on) = (false, None, false);
    for (nth, inv) in inv.as_array().into_iter().flatten().enumerate() {
        if inv.get("$0x3e226822").and_then(Value::as_i64).map(|x| x as u32) != Some(INVENTORY_ID[who]) {
            continue;
        }
        let w = &inv["$0x9098d12e"];
        let (items, slots, flags) = (list(&w["$0xbe8e255c"]), list(&w["$0x12ae4287"]), list(&w["$0x63b44f39"]));
        for (i, item) in items.iter().enumerate() {
            let Some(g) = hash(item).filter(|g| vests.contains(g)) else { continue };
            owned = true;
            if slots.get(i).and_then(hash) == Some(slot) {
                if let Some(f) = flags.get(i).and_then(Value::as_bool) {
                    (row, on) = (Some((nth, i, g)), f);
                }
            }
        }
    }
    let (_, e) = outfit_entry(looks, OUTFIT_KEY[who])?;
    let parts = e.get("$0x5e8a4ee1").and_then(Value::as_array).ok_or("armour layout changed")?;
    let sum = |k: &str| parts.iter().filter_map(|p| p.get(k).and_then(Value::as_f64)).sum::<f64>();
    let worn = on && active_kits(looks, who).is_ok_and(|(_, present)| present);
    Ok(Vest { owned, worn, armour: sum(K_ARMOUR), max: sum(K_MAX), row })
}

pub fn scan_vests(j: &Jsav) -> Result<[Vest; 2], String> {
    Ok([vest(j, 0)?, vest(j, 1)?])
}

/// Full armour: tops up every part that has a maximum, or gives an owned, bare vest the game's 150.
pub fn fill_armour(j: &mut Jsav, who: usize) -> Result<(), String> {
    let v = vest(j, who)?;
    let i = j.sec(SEC_LOOKS)?;
    let txt = &j.secs[i];
    let (n, e) = outfit_entry(txt, OUTFIT_KEY[who])?;
    let parts = e.get("$0x5e8a4ee1").and_then(Value::as_array).ok_or("armour layout changed")?;
    let at = |p: usize, k: &str| {
        let p = p.to_string();
        span(txt, &[OUTFITS[0], OUTFITS[1], OUTFITS[2], &n, "$0x5e8a4ee1", &p, k])
    };
    let mut edits = vec![];
    if v.max > 0.0 {
        for (p, part) in parts.iter().enumerate() {
            let max = part.get(K_MAX).and_then(Value::as_f64).unwrap_or(0.0);
            if max > 0.0 {
                edits.push((at(p, K_ARMOUR)?, format!("{max:.6}")));
            }
        }
    } else if v.owned && parts.len() == 6 {
        edits.push((at(VEST_PART, K_ARMOUR)?, format!("{VEST_ARMOUR:.6}")));
        edits.push((at(VEST_PART, K_MAX)?, format!("{VEST_ARMOUR:.6}")));
        edits.push((span(txt, &[OUTFITS[0], OUTFITS[1], OUTFITS[2], &n, "$0x65be54f8"])?, "true".into()));
    } else {
        return Err("no vest owned".into());
    }
    j.secs[i] = splice(&j.secs[i], edits);
    Ok(())
}

/// Puts the owned vest on (and gives a bare one its armour).
pub fn wear_vest(j: &mut Jsav, who: usize) -> Result<(), String> {
    let v = vest(j, who)?;
    let (nth, row, garment) = v.row.ok_or("no vest in the wardrobe to put on")?;
    if v.max == 0.0 {
        fill_armour(j, who)?;
    }
    let i = j.sec(SEC_LOOKS)?;
    let (path, present) = active_kits(&j.secs[i], who)?;
    if !present {
        let path: Vec<&str> = path.iter().map(String::as_str).collect();
        let (s, e) = span(&j.secs[i], &path)?;
        let empty = j.secs[i][s + 1..e - 1].iter().all(u8::is_ascii_whitespace);
        let kit = format!(
            "{}{{\"$0x65121749\":{{\"$data\":\"0x{garment:08x}\"}},\"$0x3eaddcd7\":{{\"$data\":\"0x{KIT_BASE:08x}\"}}}}",
            if empty { "" } else { "," }
        );
        j.secs[i] = splice(&j.secs[i], vec![((e - 1, e - 1), kit)]);
    }
    let i = j.sec(SEC_INV)?;
    let (nth, row) = (nth.to_string(), row.to_string());
    // the flags are a typed {"$data": [..]} array in some saves and a plain one in others
    let at = [INVS[0], INVS[1], INVS[2], &nth, "$0x9098d12e", "$0x63b44f39"];
    let s = span(&j.secs[i], &[&at[..], &["$data", &row]].concat()).or_else(|_| span(&j.secs[i], &[&at[..], &[&row]].concat()))?;
    j.secs[i] = splice(&j.secs[i], vec![(s, "true".into())]);
    Ok(())
}

/// Takes the body armour away: every vest row out of the wardrobe and locker, the vest out of the outfit worn now, and the
/// armour back to 0. Leaves the character as in a save from before the first vest, so a new one can be bought.
pub fn remove_vest(j: &mut Jsav, who: usize) -> Result<usize, String> {
    let mut ids = [vest_garments(0), vest_garments(1)].concat();
    ids.extend([0xc07229a3, 0x6ef3077f]);
    let rows = crate::wardrobe::drop_wardrobe_rows(j, who, &ids, name_hash("container_locker"))?;
    let i = j.sec(SEC_LOOKS)?;
    // the vest kit of the outfit worn now
    let (path, present) = active_kits(&j.secs[i], who)?;
    if present {
        let p: Vec<&str> = path.iter().map(String::as_str).collect();
        let (s, e) = span(&j.secs[i], &p)?;
        let vests = ids.clone();
        let kept: Vec<&str> = serde_json::from_slice::<Vec<&RawValue>>(&j.secs[i][s..e])
            .map_err(|e| e.to_string())?
            .into_iter()
            .filter(|k| !serde_json::from_str::<Value>(k.get()).ok().and_then(|v| v.get("$0x65121749").and_then(hash)).is_some_and(|h| vests.contains(&h)))
            .map(|k| k.get())
            .collect();
        let text = format!("[{}]", kept.join(","));
        j.secs[i] = splice(&j.secs[i], vec![((s, e), text)]);
    }
    // the armour
    let txt = &j.secs[i];
    let (n, e) = outfit_entry(txt, OUTFIT_KEY[who])?;
    let parts = e.get("$0x5e8a4ee1").and_then(Value::as_array).ok_or("armour layout changed")?;
    if parts.iter().any(|p| p.get("$0x8034969a").and_then(Value::as_bool) != Some(false)) {
        return Err("armour layout changed".into());
    }
    let mut edits = vec![];
    for (p, part) in parts.iter().enumerate() {
        let p = p.to_string();
        for k in [K_ARMOUR, K_MAX] {
            if part.get(k).and_then(Value::as_f64).is_some_and(|x| x != 0.0) {
                edits.push((span(txt, &[OUTFITS[0], OUTFITS[1], OUTFITS[2], &n, "$0x5e8a4ee1", &p, k])?, "0.000000".to_string()));
            }
        }
    }
    if e.get("$0x65be54f8").and_then(Value::as_bool) == Some(true) {
        edits.push((span(txt, &[OUTFITS[0], OUTFITS[1], OUTFITS[2], &n, "$0x65be54f8"])?, "false".into()));
    }
    if !edits.is_empty() {
        j.secs[i] = splice(&j.secs[i], edits);
    }
    Ok(rows)
}

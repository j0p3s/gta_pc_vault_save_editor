// SPDX-License-Identifier: GPL-3.0-only
//! Collectibles of the checklist: magazines, books and comics, and luxury watches (the "styles" line).
//! Ported from Save Garage's collectibles2.py (GPL v3). Entries live in the UniqueCollectibles table of section
//! e4fcc5fa as three parallel columns (key, timestamp, stateFlags); found = stateFlags 5 (7 = returned to Kenton).
use crate::checklist::{line_count, set_line_count, stat_get, stat_set};
use crate::jsav::{name_hash, Jsav};
use crate::money::find;
use serde_json::Value;

const SEC: u32 = 0xe4fcc5fa;
const SEC_SPAWN: u32 = 0xec2a7ce9;
const K_UNIQUE: &str = "$0xbc515b02";
const K_KEYS: &str = "$0x2c99b768";
const K_TIME: &str = "$0xa7cc5745";
const K_FLAGS: &str = "$0xcab27d5f";
const K_INFINITE: &str = "$0xa474d047";
const K_COUNT: &str = "$0x69e24cfe";
const DONE: i64 = 5;
const RETURNED: i64 = 7;

const MAGAZINE_TOPICS: [&str; 11] = ["cars", "conspiracy", "fishing", "fitness", "guns", "prepper", "superrich", "wealth", "maleporno", "femaleporno", "spanishgossip"];
/// Books and comics whose names are not cracked, plus the first one found (bddb04f2).
const BOOKS: [u32; 13] = [0xbddb04f2, 0x01832c64, 0x224543af, 0x366ba856, 0x4354f2a1, 0x6e69f5f0, 0x71722012, 0x970debe3, 0xb472752c, 0xb62aeacf, 0xdcda07aa, 0xf117fc1a, 0xf23c4e7e];
const WATCH_BRANDS: [(&str, u32); 3] = [("blancgiroux", 12), ("crowex", 13), ("novak", 9)];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Set {
    /// 11 magazines, 13 books and comics: timestamp 1, flags 5 (the shape the game writes); checklist line "magazines".
    Magazines,
    /// 34 luxury watches: timestamp = save time, flags 5; checklist line "styles". No inventory item is added.
    Watches,
    /// 7 library book swaps: the magazine shape, EXPERIMENTAL in the reference (no book swap was ever read in a save);
    /// raises the same checklist line as the magazines.
    BookSwaps,
}

impl Set {
    fn keys(self) -> Vec<u32> {
        match self {
            Set::Magazines => MAGAZINE_TOPICS.iter().map(|t| name_hash(&format!("collectiblemagazine{t}"))).chain(BOOKS).collect(),
            Set::BookSwaps => (1..=7).map(|n| name_hash(&format!("collectiblelibrarybook{n:03}"))).collect(),
            Set::Watches => WATCH_BRANDS.iter().flat_map(|&(b, n)| (1..=n).map(move |i| name_hash(&format!("watch{b}{i:03}")))).collect(),
        }
    }
    fn line(self) -> &'static str {
        match self {
            Set::Magazines | Set::BookSwaps => "magazines",
            Set::Watches => "styles",
        }
    }
}

pub(crate) struct Table {
    pub(crate) keys: Vec<u32>,
    pub(crate) flags: Vec<i64>,
}

pub(crate) fn load(j: &Jsav) -> Result<Table, String> {
    let v: Value = serde_json::from_slice(&j.secs[j.sec(SEC)?]).map_err(|e| e.to_string())?;
    let u = &v["$0x7a47cb05"]["$0xe4fcc5fa"][K_UNIQUE];
    let col = |k: &str| u[k]["$data"].as_array().ok_or("collectibles layout changed".to_string());
    let keys: Vec<u32> = col(K_KEYS)?.iter().map(|x| x.as_i64().unwrap_or(0) as u32).collect();
    let flags: Vec<i64> = col(K_FLAGS)?.iter().map(|x| x.as_i64().unwrap_or(0)).collect();
    if flags.len() != keys.len() || col(K_TIME)?.len() != keys.len() {
        return Err("collectibles layout changed".into());
    }
    Ok(Table { keys, flags })
}

/// (found, total) of a set; entries missing from the save are not counted in the total.
pub fn status(j: &Jsav, set: Set) -> Result<(usize, usize), String> {
    let t = load(j)?;
    let (mut found, mut total) = (0, 0);
    for k in set.keys() {
        if let Some(i) = t.keys.iter().position(|&x| x == k) {
            total += 1;
            found += matches!(t.flags[i], DONE | RETURNED) as usize;
        }
    }
    Ok((found, total))
}

fn save_time(j: &Jsav) -> Result<i64, String> {
    let v: Value = serde_json::from_slice(&j.secs[j.sec(SEC_SPAWN)?]).map_err(|e| e.to_string())?;
    v["$0x24d043f2"]["$0xec2a7ce9"]["$0x45a134ec"]["$0xdee94c27"]["$0xebeb1c7f"].as_i64().ok_or_else(|| "save time not found".to_string())
}

/// Replaces entries of one column of the UniqueCollectibles table, keeping the text layout.
fn patch(txt: &[u8], table: &str, col: &str, edits: &[(usize, i64)]) -> Result<Vec<u8>, String> {
    let p = find(txt, format!("\"{table}\":").as_bytes(), 0)?;
    let k = find(txt, format!("\"{col}\":").as_bytes(), p)?;
    let s = find(txt, b"[", k)? + 1;
    let e = find(txt, b"]", s)?;
    let mut it: Vec<Vec<u8>> = txt[s..e].split(|&c| c == b',').map(|x| x.to_vec()).collect();
    for &(i, v) in edits {
        *it.get_mut(i).ok_or("collectibles layout changed")? = v.to_string().into_bytes();
    }
    Ok([&txt[..s], &it.join(&b','), &txt[e..]].concat())
}

/// Sets every still-untouched entry (stateFlags 0) among `keys` to (now, 5). Returns how many were written.
pub(crate) fn write_entries(j: &mut Jsav, t: &Table, keys: &[u32], now: i64) -> Result<usize, String> {
    let idx: Vec<usize> = keys.iter().filter_map(|k| t.keys.iter().position(|x| x == k)).filter(|&i| t.flags[i] == 0).collect();
    if idx.is_empty() {
        return Ok(0);
    }
    let i = j.sec(SEC)?;
    let times: Vec<(usize, i64)> = idx.iter().map(|&x| (x, now)).collect();
    let flags: Vec<(usize, i64)> = idx.iter().map(|&x| (x, DONE)).collect();
    let txt = patch(&j.secs[i], K_UNIQUE, K_TIME, &times)?;
    j.secs[i] = patch(&txt, K_UNIQUE, K_FLAGS, &flags)?;
    Ok(idx.len())
}

/// Marks every untouched entry of the set found. Returns how many were newly marked. Raises the checklist line by that
/// many (and, for watches, numcollected.collectibles), like the game does for a pickup.
pub fn mark_found(j: &mut Jsav, set: Set) -> Result<usize, String> {
    let t = load(j)?;
    let now = if set == Set::Watches { save_time(j)? } else { 1 };
    let n = write_entries(j, &t, &set.keys(), now)? as i64;
    if n == 0 {
        return Ok(0);
    }
    let have = line_count(j, set.line()).ok_or("checklist line missing in this save")?;
    set_line_count(j, set.line(), have + n)?;
    // only the watches raise numcollected.collectibles; magazines and book swaps have no counter (reference)
    if set == Set::Watches {
        if let Some(c) = stat_get(j, "numcollected", "collectibles", "story000")? {
            stat_set(j, "numcollected", "collectibles", "story000", c + n as f64)?;
        }
    }
    Ok(n as usize)
}

/// joaat of prefix + suffix from the prefix's internal state (no finalisation), for the unnamed key families.
fn from_state(state: u32, suffix: &str) -> u32 {
    let mut x = state;
    for c in suffix.bytes() {
        x = x.wrapping_add(c as u32);
        x = x.wrapping_add(x << 10);
        x ^= x >> 6;
    }
    x = x.wrapping_add(x << 3);
    x ^= x >> 11;
    x.wrapping_add(x << 15)
}

fn gold_doubloon_keys() -> Vec<u32> {
    (1..100).map(|n| name_hash(&format!("golddoubloonlocation{n:03}"))).collect()
}

/// The 303 meteorites (one key is listed twice in the table; the second listing stays empty).
fn meteorite_keys() -> Vec<u32> {
    let mut v: Vec<u32> = (1..304).map(|n| from_state(0xd693c97f, &format!("{n:03}"))).collect();
    v.sort_unstable();
    v.dedup();
    v
}

struct Inf {
    keys: Vec<u32>,
    flags: Vec<Value>,
    times: Vec<Value>,
    counts: Vec<Value>,
}

fn load_inf(j: &Jsav) -> Result<Inf, String> {
    let v: Value = serde_json::from_slice(&j.secs[j.sec(SEC)?]).map_err(|e| e.to_string())?;
    let u = &v["$0x7a47cb05"]["$0xe4fcc5fa"][K_INFINITE];
    let col = |k: &str| u[k]["$data"].as_array().cloned().ok_or("collectibles layout changed".to_string());
    let keys: Vec<u32> = col(K_KEYS)?.iter().map(|x| x.as_i64().unwrap_or(0) as u32).collect();
    let t = Inf { keys, flags: col(K_FLAGS)?, times: col(K_TIME)?, counts: col(K_COUNT)? };
    if [t.flags.len(), t.times.len(), t.counts.len()].iter().any(|&n| n != t.keys.len()) {
        return Err("collectibles layout changed".into());
    }
    Ok(t)
}

fn inf_status(j: &Jsav, keys: &[u32]) -> Result<(usize, usize), String> {
    let t = load_inf(j)?;
    let (mut f, mut n) = (0, 0);
    for k in keys {
        if let Some(i) = t.keys.iter().position(|x| x == k) {
            n += 1;
            f += matches!(t.flags[i].as_i64(), Some(DONE | RETURNED)) as usize;
        }
    }
    Ok((f, n))
}

/// Marks every untouched pickup among `keys` as the game writes one: (save time, 5, foundCount 1), and raises
/// numcollected.collectibles by that many. The items are not added to the pockets.
fn mark_inf(j: &mut Jsav, keys: &[u32]) -> Result<usize, String> {
    let t = load_inf(j)?;
    let zero = |a: &[Value], i: usize| a[i].as_i64() == Some(0);
    let idx: Vec<usize> = keys
        .iter()
        .filter_map(|k| t.keys.iter().position(|x| x == k))
        .filter(|&i| zero(&t.flags, i) && zero(&t.times, i) && zero(&t.counts, i))
        .collect();
    if idx.is_empty() {
        return Ok(0);
    }
    let now = save_time(j)?;
    let i = j.sec(SEC)?;
    let with = |v: i64| idx.iter().map(|&x| (x, v)).collect::<Vec<_>>();
    let txt = patch(&j.secs[i], K_INFINITE, K_TIME, &with(now))?;
    let txt = patch(&txt, K_INFINITE, K_FLAGS, &with(DONE))?;
    j.secs[i] = patch(&txt, K_INFINITE, K_COUNT, &with(1))?;
    if let Some(c) = stat_get(j, "numcollected", "collectibles", "story000")? {
        stat_set(j, "numcollected", "collectibles", "story000", c + idx.len() as f64)?;
    }
    Ok(idx.len())
}

/// The 99 gold doubloon pickups (InfiniteCollectibles). EXPERIMENTAL in the reference: no game-written save with all
/// 99 has been read back. Returns how many were newly marked.
pub fn mark_gold_doubloons(j: &mut Jsav) -> Result<usize, String> {
    mark_inf(j, &gold_doubloon_keys())
}

/// (found, total) of the gold doubloon pickups present in the save.
pub fn gold_doubloon_status(j: &Jsav) -> Result<(usize, usize), String> {
    inf_status(j, &gold_doubloon_keys())
}

/// The 303 meteorites, written like the doubloons (same experimental status).
pub fn mark_meteorites(j: &mut Jsav) -> Result<usize, String> {
    mark_inf(j, &meteorite_keys())
}

/// (found, total) of the meteorites present in the save.
pub fn meteorite_status(j: &Jsav) -> Result<(usize, usize), String> {
    inf_status(j, &meteorite_keys())
}

/// The 480 collectible cards (InfiniteCollectibles), written as the game writes a pickup: (save time, 5, foundCount 1).
/// Raises numcollected.collectiblecards and .collectibles by the cards newly marked, and, once every card is found,
/// the card sets line to 15 of 15. The card items are not added to the pockets (the reference can add them; not ported).
pub fn mark_cards(j: &mut Jsav) -> Result<usize, String> {
    let n = mark_inf(j, &crate::carddata::CARD_KEYS)?;
    if n > 0 {
        if let Some(c) = stat_get(j, "numcollected", "collectiblecards", "story000")? {
            stat_set(j, "numcollected", "collectiblecards", "story000", c + n as f64)?;
        }
    }
    let (found, total) = card_status(j)?;
    if found == total {
        set_line_count(j, "cardsets", 15)?;
    }
    Ok(n)
}

/// (found, total) of the cards present in the save.
pub fn card_status(j: &Jsav) -> Result<(usize, usize), String> {
    inf_status(j, &crate::carddata::CARD_KEYS)
}
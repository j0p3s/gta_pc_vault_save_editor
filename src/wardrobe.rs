// SPDX-License-Identifier: GPL-3.0-only
//! Adds clothes to a character's wardrobe (ported from the wardrobe-row part of Save Garage's `items.py`, GPL v3;
//! garments.json generated from its `itemcatalog.py`: item -> (wardrobe slot, "L"/"J"/"LJ")).
//!
//! A garment is one row in the wardrobe list (list 4): seven parallel columns, plus one entry in the inventory's Items
//! list, `(row number << 4) | 4`. Its parent is the wardrobe container, shared with the rows already there.
use crate::jsav::{name_hash, Jsav};
use crate::physique::{hash, list, span, splice, value, INVENTORY_ID, INVS, SEC_INV};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

const LISTS: [&str; 5] = ["$0xfc8f2620", "$0x6ebbccb1", "$0xc500ddf4", "$0x9098d12e", "$0x1085013f"];
const WARDROBE_LIST: &str = LISTS[3];

const K_ITEMS: &str = "$0xabb1e011";
const K_PARENTS: &str = "$0xd558e4da";
const K_GUID: &str = "$0xb4bfeab1";
/// parent, item, slot, quantity, equipped, and one more the game leaves 0 for clothes
const COLUMNS: [&str; 7] = [K_GUID, "$0xc5730137", "$0xbe8e255c", "$0x12ae4287", "$0xe3fead7a", "$0x63b44f39", "$0x9dac6294"];

fn catalog() -> &'static HashMap<u32, (u32, String)> {
    static C: OnceLock<HashMap<u32, (u32, String)>> = OnceLock::new();
    C.get_or_init(|| {
        let m: HashMap<String, (u32, String)> = serde_json::from_str(include_str!("garments.json")).expect("garments.json");
        m.into_iter().map(|(k, v)| (k.parse().expect("garment id"), v)).collect()
    })
}

/// Whether `who` (0 Lucia, 1 Jason) can own this garment as a wardrobe item.
pub fn can_grant(who: usize, garment: u32) -> bool {
    catalog().get(&garment).is_some_and(|(_, c)| c.contains(['L', 'J'][who]))
}

/// Adds every grantable garment of `garments` that `who` doesn't own yet. Returns how many were added.
pub fn grant(j: &mut Jsav, who: usize, garments: &[u32]) -> Result<usize, String> {
    let i = j.sec(SEC_INV)?;
    let invs = value(&j.secs[i], &INVS)?;
    let invs = invs.as_array().ok_or("inventory layout changed")?;
    let nth = invs
        .iter()
        .position(|v| v.get("$0x3e226822").and_then(Value::as_i64).map(|x| x as u32) == Some(INVENTORY_ID[who]))
        .ok_or("inventory missing")?;
    let inv = &invs[nth];
    let wl = &inv[WARDROBE_LIST];
    if wl.as_object().is_none_or(|o| o.len() != COLUMNS.len()) {
        return Err("wardrobe layout changed".into());
    }
    let owned: HashSet<u32> = list(&wl["$0xbe8e255c"]).iter().filter_map(hash).collect();
    let mut seen = HashSet::new();
    let add: Vec<u32> = garments.iter().copied().filter(|&g| can_grant(who, g) && !owned.contains(&g) && seen.insert(g)).collect();
    if add.is_empty() {
        return Ok(0);
    }

    // the parent is the wardrobe container, as for the rows already there
    let (main_guid, main_item) = (list(&inv[LISTS[0]][K_GUID]), list(&inv[LISTS[0]]["$0xbe8e255c"]));
    let container = main_item.iter().position(|v| hash(v) == Some(name_hash("wardrobe"))).and_then(|p| main_guid[p].as_i64()).ok_or("no wardrobe container")?;
    let new: Vec<(u32, u32, i64)> = add.iter().map(|&g| (g, catalog()[&g].0, 1)).collect();
    add_rows(j, nth, 4, container, &new)?;
    Ok(add.len())
}

/// Appends rows (item, slot, quantity) under `parent` to inventory `nth`: list 1 is the main list, 4 the wardrobe.
pub(crate) fn add_rows(j: &mut Jsav, nth: usize, li: usize, parent: i64, rows: &[(u32, u32, i64)]) -> Result<(), String> {
    let i = j.sec(SEC_INV)?;
    let invs = value(&j.secs[i], &INVS)?;
    let invs = invs.as_array().ok_or("inventory layout changed")?;
    let inv = invs.get(nth).ok_or("inventory missing")?;
    let lk = LISTS[li - 1];
    let cols = inv[lk].as_object().ok_or("inventory list missing")?;
    // the main list has the first six columns, the wardrobe all seven
    if cols.len() != if li == 4 { 7 } else { 6 } || COLUMNS[..cols.len()].iter().any(|k| !cols.contains_key(*k)) {
        return Err("inventory layout changed".into());
    }
    let have = list(&cols[K_GUID]).len();
    if have == 0 || cols.values().any(|c| list(c).len() != have) {
        return Err("inventory layout changed".into());
    }

    let parents = list(&inv[K_PARENTS]);
    let known = parents.iter().position(|g| g.as_i64() == Some(parent));
    let at = known.unwrap_or(parents.len());

    // new row ids: above every id in use that shares the console's high half
    let main = &inv[LISTS[0]];
    let root = list(&main["$0xbe8e255c"]).iter().position(|v| hash(v) == Some(name_hash("sp_player"))).ok_or("no player root")?;
    let high = list(&main[K_GUID])[root].as_i64().ok_or("bad root id")? as u64 >> 32;
    let top = invs
        .iter()
        .flat_map(|v| LISTS.iter().flat_map(move |l| list(&v[*l][K_GUID])))
        .filter_map(|g| g.as_i64())
        .map(|g| g as u64)
        .filter(|g| g >> 32 == high)
        .map(|g| g & 0xffff_ffff)
        .max()
        .unwrap_or(0);
    if top + rows.len() as u64 > 0xffff_ffff {
        return Err("no free row ids".into());
    }

    let n = rows.len();
    let new: [Vec<String>; 7] = [
        (1..=n as u64).map(|k| (((high << 32) | (top + k)) as i64).to_string()).collect(),
        vec![at.to_string(); n],
        rows.iter().map(|r| r.0.to_string()).collect(),
        rows.iter().map(|r| r.1.to_string()).collect(),
        rows.iter().map(|r| r.2.to_string()).collect(),
        vec!["false".into(); n],
        vec!["0".into(); n],
    ];
    let nth = nth.to_string();
    let txt = &j.secs[i];
    let mut edits = vec![];
    let mut append = |path: &[&str], values: &[String]| -> Result<(), String> {
        // typed arrays are {"$content":.., "$data":[..]}, plain ones just [..]
        let (_, e) = span(txt, &[path, &["$data"]].concat()).or_else(|_| span(txt, path))?;
        edits.push(((e - 1, e - 1), format!(",{}", values.join(","))));
        Ok(())
    };
    for (k, values) in COLUMNS.iter().zip(&new).take(cols.len()) {
        append(&[INVS[0], INVS[1], INVS[2], &nth, lk, k], values)?;
    }
    let entries: Vec<String> = (have..have + n).map(|r| ((r << 4) | li).to_string()).collect();
    append(&[INVS[0], INVS[1], INVS[2], &nth, K_ITEMS], &entries)?;
    if known.is_none() {
        append(&[INVS[0], INVS[1], INVS[2], &nth, K_PARENTS], &[parent.to_string()])?;
    }
    j.secs[i] = splice(txt, edits);
    Ok(())
}

/// Takes the wardrobe rows of `items` out of `who`'s inventory: each column of the wardrobe list loses them, Items loses
/// their entries and renumbers the rest, and a ParentGuids entry left with nothing under it (only the locker may be)
/// goes, with every list's parent indexes above it moving down. Returns how many rows went.
pub(crate) fn drop_wardrobe_rows(j: &mut Jsav, who: usize, items: &[u32], locker: u32) -> Result<usize, String> {
    let i = j.sec(SEC_INV)?;
    let invs = value(&j.secs[i], &INVS)?;
    let invs = invs.as_array().ok_or("inventory layout changed")?;
    let nth = invs.iter().position(|v| v.get("$0x3e226822").and_then(Value::as_i64).map(|x| x as u32) == Some(INVENTORY_ID[who])).ok_or("inventory missing")?;
    let inv = &invs[nth];
    let w = &inv[WARDROBE_LIST];
    let cols: Vec<Vec<Value>> = COLUMNS.iter().map(|k| list(&w[*k])).collect();
    let have = cols[0].len();
    if cols.iter().any(|c| c.len() != have) {
        return Err("inventory layout changed".into());
    }
    let drop: HashSet<usize> = (0..have).filter(|&r| hash(&cols[2][r]).is_some_and(|h| items.contains(&h))).collect();
    if drop.is_empty() {
        return Ok(0);
    }
    if drop.len() >= have {
        return Err("the wardrobe would be left empty".into());
    }
    let parents = list(&inv[K_PARENTS]);
    for &r in &drop {
        if parents.contains(&cols[0][r]) {
            return Err("a vest has rows under it".into());
        }
    }
    // parent indexes still in use once the vests are gone
    let mut used = HashSet::new();
    for (li, l) in LISTS.iter().enumerate() {
        for (r, p) in list(&inv[*l]["$0xc5730137"]).iter().enumerate() {
            if li == 3 && drop.contains(&r) {
                continue;
            }
            used.insert(p.as_i64().ok_or("parent index")? as usize);
        }
    }
    let freed: Vec<usize> = (0..parents.len()).filter(|p| !used.contains(p)).collect();
    let main = &inv[LISTS[0]];
    let (mg, mi) = (list(&main[K_GUID]), list(&main["$0xbe8e255c"]));
    for &p in &freed {
        let row = mg.iter().position(|g| *g == parents[p]).ok_or("parent row missing")?;
        if hash(&mi[row]) != Some(locker) {
            return Err("a vest leaves an unexpected container empty".into());
        }
    }
    let below = |set: &dyn Fn(usize) -> bool, x: usize| (0..x).filter(|&k| set(k)).count();
    let in_drop = |k: usize| drop.contains(&k);
    let in_freed = |k: usize| freed.contains(&k);

    let nth_s = nth.to_string();
    let txt = &j.secs[i];
    let mut edits = vec![];
    let mut put = |path: &[&str], vals: Vec<String>| -> Result<(), String> {
        let (s, e) = span(txt, &[path, &["$data"]].concat()).or_else(|_| span(txt, path))?;
        edits.push(((s, e), format!("[{}]", vals.join(","))));
        Ok(())
    };
    let ser = |v: &Value| v.to_string();
    for (c, k) in COLUMNS.iter().enumerate() {
        let vals: Vec<String> = cols[c]
            .iter()
            .enumerate()
            .filter(|(r, _)| !drop.contains(r))
            .map(|(_, v)| {
                if c == 1 && !freed.is_empty() {
                    let x = v.as_i64().unwrap_or(0) as usize;
                    (x - below(&in_freed, x)).to_string()
                } else {
                    ser(v)
                }
            })
            .collect();
        put(&[INVS[0], INVS[1], INVS[2], &nth_s, WARDROBE_LIST, k], vals)?;
    }
    if !freed.is_empty() {
        for (li, l) in LISTS.iter().enumerate() {
            if li == 3 {
                continue;
            }
            let col = list(&inv[*l]["$0xc5730137"]);
            if col.is_empty() {
                continue;
            }
            let vals = col.iter().map(|v| { let x = v.as_i64().unwrap_or(0) as usize; (x - below(&in_freed, x)).to_string() }).collect();
            put(&[INVS[0], INVS[1], INVS[2], &nth_s, l, "$0xc5730137"], vals)?;
        }
        let vals = parents.iter().enumerate().filter(|(p, _)| !freed.contains(p)).map(|(_, v)| ser(v)).collect();
        put(&[INVS[0], INVS[1], INVS[2], &nth_s, K_PARENTS], vals)?;
    }
    let items_col: Vec<String> = list(&inv[K_ITEMS])
        .iter()
        .filter_map(|e| {
            let e = e.as_i64()? as usize;
            let (row, li) = (e >> 4, e & 15);
            if li == 4 {
                if drop.contains(&row) {
                    return None;
                }
                return Some((((row - below(&in_drop, row)) << 4) | 4).to_string());
            }
            Some(e.to_string())
        })
        .collect();
    put(&[INVS[0], INVS[1], INVS[2], &nth_s, K_ITEMS], items_col)?;
    j.secs[i] = splice(txt, edits);
    Ok(drop.len())
}

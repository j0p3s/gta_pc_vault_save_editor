// SPDX-License-Identifier: GPL-3.0-only
//! Story-mode cheats. A cheat is unlocked when bit 2 of its state in the save's unlock lists is set, and its tracker
//! in challenge set 0xd6d53427 is complete. Data and method from EizoVoid's GTA-VI-61-CheatCodes-Unlocker (GPL-3.0)
//! via Save Garage; the unlock was tested on a real PS5 by its author.
use crate::jsav::{name_hash, Jsav};
use crate::physique::{hash, span, splice, value};
use std::collections::HashMap;
use std::sync::OnceLock;

const CODE: &str = "$0x7a47cb05";
const SEC: u32 = 0x3000010d;
const CHEAT_SET: u32 = 0xd6d53427;
const MARKER: u32 = 0xca39875f;
const UNLOCKED: i64 = 2;
const IDS: &str = "$0xc17a88eb";
const STATES: &str = "$0xd681b464";
const EMPTY_PARAM: &str = r#"{"$type":"0x209f39e2"}"#;

pub struct Cheat {
    pub name: &'static str,
    pub unlock: u32,
    pub tracker: u32,
    pub buttons: &'static str,
}

pub struct Row {
    pub cheat: &'static Cheat,
    pub unlocked: bool,
    pub done: bool,
}

fn table() -> &'static Vec<Cheat> {
    static T: OnceLock<Vec<Cheat>> = OnceLock::new();
    T.get_or_init(|| {
        let raw: Vec<(String, u32, u32, String)> = serde_json::from_str(include_str!("cheats.json")).expect("cheats.json");
        raw.into_iter()
            .map(|(n, u, t, b)| Cheat { name: Box::leak(n.into_boxed_str()), unlock: u, tracker: t, buttons: Box::leak(b.into_boxed_str()) })
            .collect()
    })
}

fn key(name: &str) -> String {
    format!("$0x{:08x}", name_hash(name))
}

/// Where each id sits in the unlock lists: id -> (section index, position, state).
fn unlock_lists(j: &Jsav) -> Result<HashMap<u32, (usize, usize, i64)>, String> {
    let mut found = HashMap::new();
    for (n, txt) in j.secs.iter().enumerate() {
        let s = std::str::from_utf8(txt).map_err(|e| e.to_string())?;
        if !s.contains(IDS) || !s.contains(STATES) {
            continue;
        }
        let ent = format!("$0x{:08x}", j.ent(n));
        let ids = crate::physique::list(&value(txt, &[CODE, &ent, IDS])?);
        let states = crate::physique::list(&value(txt, &[CODE, &ent, STATES])?);
        let (ids, states) = (&ids, &states);
        if ids.len() != states.len() {
            return Err("unlock lists differ in length".into());
        }
        for (p, (i, st)) in ids.iter().zip(states).enumerate() {
            let id = i.as_i64().ok_or("unlock id")? as u32;
            found.insert(id, (n, p, st.as_i64().ok_or("unlock state")?));
        }
    }
    Ok(found)
}

/// Tracker id -> (record index, complete) in the cheat set, plus that set's index.
fn trackers(j: &Jsav) -> Result<(usize, HashMap<u32, (usize, bool)>), String> {
    let n = j.sec(SEC)?;
    let txt = &j.secs[n];
    let sec = format!("$0x{SEC:08x}");
    let sets = value(txt, &[CODE, &sec, &key("savedChallengeSets")])?;
    let sets = crate::physique::list(&sets);
    let si = sets
        .iter()
        .position(|s| s.get(key("challengeSetId")).and_then(hash) == Some(CHEAT_SET))
        .ok_or("cheat tracker set not found")?;
    let mut out = HashMap::new();
    let recs = crate::physique::list(&sets[si][key("savedChallenges")]);
    for (ri, r) in recs.iter().enumerate() {
        let id = r.get(key("challengeId")).and_then(hash).ok_or("tracker id")?;
        let done = r.get(key("isComplete")).and_then(|v| v.as_bool()).ok_or("tracker flag")?;
        out.insert(id, (ri, done));
    }
    Ok((si, out))
}

/// The 62 cheats with their state, and whether the "usable before the story ends" marker is set.
pub fn scan(j: &Jsav) -> Result<(Vec<Row>, bool), String> {
    let found = unlock_lists(j)?;
    let (_, tr) = trackers(j)?;
    let mut rows = Vec::new();
    for c in table() {
        let st = found.get(&c.unlock).ok_or_else(|| format!("cheat {} missing from the unlock lists", c.name))?.2;
        let done = tr.get(&c.tracker).ok_or_else(|| format!("cheat {} has no tracker", c.name))?.1;
        rows.push(Row { cheat: c, unlocked: st & UNLOCKED != 0, done });
    }
    let story = found.get(&MARKER).ok_or("story marker missing")?.2 & UNLOCKED != 0;
    Ok((rows, story))
}

/// Unlocks the cheats whose unlock ids are in `want` (and, with `story`, lets them work before the story ends).
/// Raise only. Returns how many cheats changed.
pub fn unlock(j: &mut Jsav, want: &[u32], story: bool) -> Result<usize, String> {
    let found = unlock_lists(j)?;
    let (si, tr) = trackers(j)?;
    let chosen: Vec<&Cheat> = table().iter().filter(|c| want.contains(&c.unlock)).collect();
    // unlock states, per section
    let mut per: HashMap<usize, Vec<(usize, i64)>> = HashMap::new();
    let mut changed = 0;
    let mut ids: Vec<u32> = chosen.iter().map(|c| c.unlock).collect();
    if story {
        ids.push(MARKER);
    }
    for u in ids {
        let &(n, p, st) = found.get(&u).ok_or("unlock id missing")?;
        if st & UNLOCKED == 0 {
            per.entry(n).or_default().push((p, st | UNLOCKED));
            if u != MARKER {
                changed += 1;
            }
        }
    }
    // tracker records
    let mut edits = Vec::new();
    let n = j.sec(SEC)?;
    let sec = format!("$0x{SEC:08x}");
    let si_s = si.to_string();
    for c in &chosen {
        let (ri, done) = tr[&c.tracker];
        if done {
            continue;
        }
        let ri = ri.to_string();
        let base = [CODE, &sec, &key("savedChallengeSets"), &si_s, &key("savedChallenges"), &ri];
        let mut p = base.to_vec();
        let kd = key("isComplete");
        p.push(&kd);
        edits.push((span(&j.secs[n], &p)?, "true".to_string()));
        let mut p = base.to_vec();
        let kp = key("pSaveParam");
        p.push(&kp);
        edits.push((span(&j.secs[n], &p)?, EMPTY_PARAM.to_string()));
    }
    if !edits.is_empty() {
        j.secs[n] = splice(&j.secs[n], edits);
    }
    for (n, list) in per {
        let ent = format!("$0x{:08x}", j.ent(n));
        // a typed array keeps its values under "$data", a plain one is the array itself
        let typed = value(&j.secs[n], &[CODE, ent.as_str(), STATES])?.get("$data").is_some();
        let path: Vec<&str> = if typed { vec![CODE, ent.as_str(), STATES, "$data"] } else { vec![CODE, ent.as_str(), STATES] };
        let mut states: Vec<i64> = crate::physique::list(&value(&j.secs[n], &path)?).iter().map(|v| v.as_i64().unwrap_or(0)).collect();
        for (p, new) in list {
            states[p] = new;
        }
        let text = format!("[{}]", states.iter().map(|s| s.to_string()).collect::<Vec<_>>().join(","));
        let sp = span(&j.secs[n], &path)?;
        j.secs[n] = splice(&j.secs[n], vec![(sp, text)]);
    }
    Ok(changed)
}

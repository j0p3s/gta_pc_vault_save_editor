// SPDX-License-Identifier: GPL-3.0-only
//! Saved-outfit slots (ported from Save Garage's `outfits.py`, GPL v3; outfit list generated from its `outfitdata.py`).
//!
//! PlayerAppearance keeps 31 outfit records per character; the game's wardrobe lists 10 of them. A record is rewritten
//! whole. Clothes are not added to the wardrobe: the editor only reports the pieces a character doesn't own.
use crate::jsav::Jsav;
use crate::physique::{hash, list, outfit_entry, span, splice, value, INVENTORY_ID, INVS, OUTFITS, OUTFIT_KEY, SEC_INV, SEC_LOOKS};
use serde_json::Value;
use std::collections::HashSet;
use std::sync::OnceLock;

/// The listed slots, in the save's order (the game hides an eleventh, a1205245).
const SLOTS: [u32; 10] = [0x563e915a, 0x6d89bedc, 0x880274e1, 0x9c0b9d3b, 0x9dc7a0b3, 0xb8a05664, 0xca6379ea, 0xe251a9c6, 0xfd375f91, 0xfefd631d];

type Row = (String, String, u32, i64, Vec<(u32, u32)>);

/// The bundled outfits: (character, name, label, flag, [(garment, state)]).
pub fn bundled() -> &'static [Row] {
    static B: OnceLock<Vec<Row>> = OnceLock::new();
    B.get_or_init(|| serde_json::from_str(include_str!("outfits.json")).expect("outfits.json"))
}

fn who_name(who: usize) -> &'static str {
    ["lucia", "jason"][who]
}

/// Indexes into `bundled()` of `who`'s outfits, the ones needing the fewest new pieces first.
pub fn choices(who: usize, owned: &HashSet<u32>) -> Vec<(usize, usize)> {
    let mut v: Vec<(usize, usize)> = bundled()
        .iter()
        .enumerate()
        .filter(|(_, r)| r.0 == who_name(who))
        .map(|(i, r)| (i, r.4.iter().filter(|(g, _)| !owned.contains(g)).count()))
        .collect();
    v.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| bundled()[a.0].1.cmp(&bundled()[b.0].1)));
    v
}

/// Garments in `who`'s wardrobe.
pub fn owned(j: &Jsav, who: usize) -> Result<HashSet<u32>, String> {
    let inv = value(&j.secs[j.sec(SEC_INV)?], &INVS)?;
    Ok(inv
        .as_array()
        .into_iter()
        .flatten()
        .filter(|i| i.get("$0x3e226822").and_then(Value::as_i64).map(|x| x as u32) == Some(INVENTORY_ID[who]))
        .flat_map(|i| list(&i["$0x9098d12e"]["$0xbe8e255c"]))
        .filter_map(|g| hash(&g))
        .collect())
}

/// What each of the 10 listed slots of `who` holds: "empty", a bundled name, or "saved outfit".
pub fn scan_slots(j: &Jsav, who: usize) -> Result<Vec<String>, String> {
    let (_, e) = outfit_entry(&j.secs[j.sec(SEC_LOOKS)?], OUTFIT_KEY[who])?;
    let records = e.get("$0x05d6ce7c").and_then(Value::as_array).ok_or("saved outfits layout changed")?;
    SLOTS
        .iter()
        .map(|&slot| {
            let r = records.iter().find(|r| r.get("$key").and_then(hash) == Some(slot)).ok_or("outfit slot missing")?;
            let kits: Vec<(u32, u32)> = list(&r["$0xfb5bb20d"])
                .iter()
                .filter_map(|k| Some((hash(k.get("$0x65121749")?)?, hash(k.get("$0x3eaddcd7")?)?)))
                .collect();
            Ok(if kits.is_empty() {
                "empty".into()
            } else {
                bundled().iter().find(|b| b.0 == who_name(who) && b.4 == kits).map_or_else(|| format!("saved outfit ({} pieces)", kits.len()), |b| b.1.clone())
            })
        })
        .collect()
}

/// Writes bundled outfit `pick` into listed slot `n` of `who`, or empties the slot (None).
pub fn set_slot(j: &mut Jsav, who: usize, n: usize, pick: Option<usize>) -> Result<(), String> {
    let slot = *SLOTS.get(n).ok_or("no such outfit slot")?;
    let (kits, label, flag) = match pick {
        None => (&[][..], 0, 0),
        Some(i) => {
            let r = bundled().get(i).filter(|r| r.0 == who_name(who)).ok_or("not an outfit for this character")?;
            (&r.4[..], r.2, r.3)
        }
    };
    let kits = kits
        .iter()
        .map(|(g, s)| format!("{{\"$0x65121749\":{{\"$data\":\"0x{g:08x}\"}},\"$0x3eaddcd7\":{{\"$data\":\"0x{s:08x}\"}}}}"))
        .collect::<Vec<_>>()
        .join(",");
    let text = format!("{{\"$key\":\"0x{slot:08x}\",\"$0xfb5bb20d\":[{kits}],\"$0x890aca98\":[],\"$0xce95106e\":{{\"$data\":\"0x{label:08x}\"}},\"$0xd690d968\":{flag}}}");
    let i = j.sec(SEC_LOOKS)?;
    let (entry, e) = outfit_entry(&j.secs[i], OUTFIT_KEY[who])?;
    let records = e.get("$0x05d6ce7c").and_then(Value::as_array).ok_or("saved outfits layout changed")?;
    let m = records.iter().position(|r| r.get("$key").and_then(hash) == Some(slot)).ok_or("outfit slot missing")?.to_string();
    let at = span(&j.secs[i], &[OUTFITS[0], OUTFITS[1], OUTFITS[2], &entry, "$0x05d6ce7c", &m])?;
    j.secs[i] = splice(&j.secs[i], vec![(at, text)]);
    Ok(())
}

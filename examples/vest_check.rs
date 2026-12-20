// SPDX-License-Identifier: GPL-3.0-only
use gta6_editor::{asav, jsav::Jsav, physique, slots};
use serde_json::Value;

fn arr(v: &Value) -> Vec<Value> {
    v.get("$data").unwrap_or(v).as_array().cloned().unwrap_or_default()
}

/// Every list's columns equal length, Items entries match the rows, parent indexes in range.
fn integrity(j: &Jsav) -> Result<(), String> {
    let t: Value = serde_json::from_slice(&j.secs[j.sec(0xd3f59a5e)?]).map_err(|e| e.to_string())?;
    let invs = arr(&t["$0x7a47cb05"]["$0xd3f59a5e"]["$0x789bdd41"]);
    for inv in &invs {
        let lists = ["$0xfc8f2620", "$0x6ebbccb1", "$0xc500ddf4", "$0x9098d12e", "$0x1085013f"];
        let parents = arr(&inv["$0xd558e4da"]).len();
        let mut rows = [0usize; 5];
        for (li, l) in lists.iter().enumerate() {
            let cols = inv[*l].as_object().ok_or("list")?;
            let lens: Vec<usize> = cols.values().map(|c| arr(c).len()).collect();
            if lens.iter().any(|&n| n != lens[0]) {
                return Err(format!("list {li} columns differ: {lens:?}"));
            }
            rows[li] = lens[0];
            if arr(&inv[*l]["$0xc5730137"]).iter().any(|p| p.as_i64().unwrap_or(-1) as usize >= parents) {
                return Err(format!("list {li} parent index out of range"));
            }
        }
        let mut seen = [std::collections::HashSet::new(), std::collections::HashSet::new(), std::collections::HashSet::new(), std::collections::HashSet::new(), std::collections::HashSet::new()];
        for e in arr(&inv["$0xabb1e011"]) {
            let e = e.as_u64().ok_or("entry")? as usize;
            let (r, l) = (e >> 4, e & 15);
            if !(1..=5).contains(&l) || r >= rows[l - 1] || !seen[l - 1].insert(r) {
                return Err(format!("Items entry {e} bad"));
            }
        }
        if seen.iter().map(|s| s.len()).sum::<usize>() != rows.iter().sum::<usize>() {
            return Err("Items count differs from rows".into());
        }
    }
    Ok(())
}

fn main() {
    for slot in slots::find_slots(&slots::saves_dir()) {
        let raw = std::fs::read(slot.folder.join("0")).unwrap();
        let mut j = Jsav::load(&asav::decrypt_save(&raw).unwrap().jsav).unwrap();
        println!("{}: integrity before {:?}", slot.name, integrity(&j));
        for who in 0..2 {
            let _ = physique::wear_vest(&mut j, who);
            let v = physique::scan_vests(&j).unwrap();
            println!("  who {who} worn: owned {} worn {} armour {}/{}", v[who].owned, v[who].worn, v[who].armour, v[who].max);
            let n = physique::remove_vest(&mut j, who).unwrap();
            let new0 = asav::encrypt_save(&j.to_bytes().unwrap(), &raw).unwrap();
            let back = Jsav::load(&asav::decrypt_save(&new0).unwrap().jsav).unwrap();
            let v = physique::scan_vests(&back).unwrap();
            println!("  removed {n} rows; after: owned {} worn {} armour {}/{}; integrity {:?}", v[who].owned, v[who].worn, v[who].armour, v[who].max, integrity(&back));
        }
    }
}

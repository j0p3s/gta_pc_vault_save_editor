// SPDX-License-Identifier: GPL-3.0-only
use gta6_editor::{asav, jsav::Jsav, money, outfits, slots, wardrobe};
use serde_json::Value;

/// Every column of the wardrobe list has the same length, and Items lists each row exactly once.
fn check(j: &Jsav) {
    let v: Value = serde_json::from_slice(&j.secs[j.sec(0xd3f59a5e).unwrap()]).unwrap();
    let list = |x: &Value| x.get("$data").unwrap_or(x).as_array().cloned().unwrap_or_default();
    for inv in v["$0x7a47cb05"]["$0xd3f59a5e"]["$0x789bdd41"].as_array().unwrap().iter().take(2) {
        let w = inv["$0x9098d12e"].as_object().unwrap();
        let n = list(&w["$0xb4bfeab1"]).len();
        assert!(w.values().all(|c| list(c).len() == n), "column lengths differ");
        let entries: Vec<i64> = list(&inv["$0xabb1e011"]).iter().filter_map(Value::as_i64).filter(|e| e & 15 == 4).map(|e| e >> 4).collect();
        let mut sorted = entries.clone();
        sorted.sort();
        assert_eq!(sorted, (0..n as i64).collect::<Vec<_>>(), "Items entries don't match the wardrobe rows");
    }
}

fn main() {
    for slot in slots::find_slots(&slots::saves_dir()) {
        let raw = std::fs::read(slot.folder.join("0")).unwrap();
        let mut j = Jsav::load(&asav::decrypt_save(&raw).unwrap().jsav).unwrap();
        check(&j);
        for who in 0..2 {
            let own = outfits::owned(&j, who).unwrap();
            let pick = outfits::choices(who, &own).into_iter().map(|c| c.0)
                .max_by_key(|&i| outfits::bundled()[i].4.iter().filter(|k| !own.contains(&k.0) && wardrobe::can_grant(who, k.0)).count()).unwrap();
            let pieces: Vec<u32> = outfits::bundled()[pick].4.iter().map(|k| k.0).collect();
            let added = wardrobe::grant(&mut j, who, &pieces).unwrap();
            println!("{} who {who}: {:?} added {added}, owned {} -> {}, again {}", slot.name, outfits::bundled()[pick].1, own.len(),
                outfits::owned(&j, who).unwrap().len(), wardrobe::grant(&mut j, who, &pieces).unwrap());
        }
        check(&j);
        let new0 = asav::encrypt_save(&j.to_bytes().unwrap(), &raw).unwrap();
        let j2 = Jsav::load(&asav::decrypt_save(&new0).unwrap().jsav).unwrap();
        check(&j2);
        println!("  round trip ok, cash rows {}", money::scan_cash(&j2).unwrap().len());
    }
}

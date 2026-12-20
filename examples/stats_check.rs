// SPDX-License-Identifier: GPL-3.0-only
use gta6_editor::{asav, jsav::Jsav, slots, stats};

fn main() {
    for slot in slots::find_slots(&slots::saves_dir()) {
        let raw = std::fs::read(slot.folder.join("0")).unwrap();
        let mut j = Jsav::load(&asav::decrypt_save(&raw).unwrap().jsav).unwrap();
        let all = stats::scan_stats(&j).unwrap();
        let named = all.iter().filter(|s| !s.name.starts_with("0x")).count();
        // rewrite one row of every kind with a new value
        let mut kinds = std::collections::BTreeMap::new();
        for s in &all {
            kinds.entry(s.kind).or_insert_with(|| s.clone());
        }
        let want: Vec<_> = kinds.values().map(|s| (s.clone(), match s.kind { "bool" => (s.value != "true").to_string(), "float" => "7.5".into(), _ => "7".into() })).collect();
        for (s, v) in &want {
            stats::set_stat(&mut j, s.at, v).unwrap();
        }
        let new0 = asav::encrypt_save(&j.to_bytes().unwrap(), &raw).unwrap();
        let back = stats::scan_stats(&Jsav::load(&asav::decrypt_save(&new0).unwrap().jsav).unwrap()).unwrap();
        let changed = back.iter().zip(&all).filter(|(a, b)| a.value != b.value).count();
        let ok = want.iter().all(|(s, v)| back.iter().find(|b| b.at == s.at).is_some_and(|b| b.value.parse::<f64>().ok() == v.parse::<f64>().ok() && (s.kind != "bool" || &b.value == v)));
        println!("{}: {} stats, {named} named, kinds {:?}, wrote {}, rows changed {changed}, all read back: {ok}", slot.name, all.len(), kinds.keys().collect::<Vec<_>>(), want.len());
        println!("  bad input refused: {} {}", stats::token("u8", "300").is_err(), stats::token("bool", "1").is_err());
        for s in all.iter().filter(|s| s.name.starts_with("moneyownednow")).take(3) {
            println!("  {} {} = {}", s.name, s.owner, s.value);
        }
    }
}

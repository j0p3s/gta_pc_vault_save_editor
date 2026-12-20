// SPDX-License-Identifier: GPL-3.0-only
use gta6_editor::{asav, jsav::Jsav, physique, slots};

fn main() {
    for slot in slots::find_slots(&slots::saves_dir()) {
        let raw = std::fs::read(slot.folder.join("0")).unwrap();
        let d = asav::decrypt_save(&raw).unwrap();
        let mut j = Jsav::load(&d.jsav).unwrap();
        println!("{} levels {:?}\n  vests {:?}", slot.name, physique::scan_levels(&j), physique::scan_vests(&j));
        for who in 0..2 {
            for level in 0..3 {
                println!("  set {who}.{level} -> {:?}", physique::set_level(&mut j, who, level, 2));
            }
            println!("  wear {:?} fill {:?}", physique::wear_vest(&mut j, who), physique::fill_armour(&mut j, who));
        }
        let new0 = asav::encrypt_save(&j.to_bytes().unwrap(), &raw).unwrap();
        let j2 = Jsav::load(&asav::decrypt_save(&new0).unwrap().jsav).unwrap();
        for s in &j2.secs {
            serde_json::from_slice::<serde_json::Value>(s).expect("section is not JSON");
        }
        println!("  after levels {:?}\n  vests {:?}", physique::scan_levels(&j2), physique::scan_vests(&j2));
    }
}

// SPDX-License-Identifier: GPL-3.0-only
use gta6_editor::{asav, jsav::Jsav, physique, slots};

fn main() {
    for slot in slots::find_slots(&slots::saves_dir()) {
        let raw = std::fs::read(slot.folder.join("0")).unwrap();
        let mut j = Jsav::load(&asav::decrypt_save(&raw).unwrap().jsav).unwrap();
        let before = physique::scan_weights(&j);
        let lv = physique::scan_levels(&j).unwrap();
        println!("{}: weights {before:?}, strength {:?}/{:?}", slot.name, lv[0][0], lv[1][0]);
        for who in 0..2 {
            for w in [2, 3, 0] {
                let got = physique::set_weight(&mut j, who, w).unwrap();
                let new0 = asav::encrypt_save(&j.to_bytes().unwrap(), &raw).unwrap();
                let back = Jsav::load(&asav::decrypt_save(&new0).unwrap().jsav).unwrap();
                println!("  who {who} want {w} wrote {got} read {:?}", physique::scan_weights(&back));
            }
        }
    }
}

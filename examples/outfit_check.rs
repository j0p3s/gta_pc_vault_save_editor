// SPDX-License-Identifier: GPL-3.0-only
use gta6_editor::{asav, jsav::Jsav, outfits, slots};

fn main() {
    for slot in slots::find_slots(&slots::saves_dir()) {
        let raw = std::fs::read(slot.folder.join("0")).unwrap();
        let mut j = Jsav::load(&asav::decrypt_save(&raw).unwrap().jsav).unwrap();
        let mut picked = vec![];
        for who in 0..2 {
            let own = outfits::owned(&j, who).unwrap();
            let c = outfits::choices(who, &own);
            println!("{} who {who}: owned {} fully-owned outfits {} slots {:?}", slot.name, own.len(), c.iter().filter(|x| x.1 == 0).count(), outfits::scan_slots(&j, who).unwrap());
            outfits::set_slot(&mut j, who, 0, Some(c[0].0)).unwrap();
            picked.push(c[0].0);
        }
        let new0 = asav::encrypt_save(&j.to_bytes().unwrap(), &raw).unwrap();
        let mut j2 = Jsav::load(&asav::decrypt_save(&new0).unwrap().jsav).unwrap();
        for who in 0..2 {
            println!("  wrote {:?} -> slot0 {:?}", outfits::bundled()[picked[who]].1, outfits::scan_slots(&j2, who).unwrap()[0]);
            outfits::set_slot(&mut j2, who, 0, None).unwrap();
            println!("  cleared -> {:?}", outfits::scan_slots(&j2, who).unwrap()[0]);
        }
    }
}

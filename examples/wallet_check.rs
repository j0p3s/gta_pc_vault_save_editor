// SPDX-License-Identifier: GPL-3.0-only
use gta6_editor::{asav, jsav::Jsav, money, slots};

fn main() {
    for slot in slots::find_slots(&slots::saves_dir()) {
        let raw = std::fs::read(slot.folder.join("0")).unwrap();
        let mut j = Jsav::load(&asav::decrypt_save(&raw).unwrap().jsav).unwrap();
        let show = |j: &Jsav| money::scan_cash(j).unwrap().iter().map(|c| (c.inv, c.value, c.idx == money::NO_ROW)).collect::<Vec<_>>();
        println!("{} before (inv, value, no row): {:?}", slot.name, show(&j));
        for c in money::scan_cash(&j).unwrap() {
            let c2 = money::scan_cash(&j).unwrap().into_iter().find(|x| x.inv == c.inv).unwrap();
            money::set_cash(&mut j, &c2, 20000).unwrap();
        }
        let new0 = asav::encrypt_save(&j.to_bytes().unwrap(), &raw).unwrap();
        let j2 = Jsav::load(&asav::decrypt_save(&new0).unwrap().jsav).unwrap();
        println!("  after round trip: {:?}, stash {}, bank {:?}", show(&j2), money::scan_stash(&j2).unwrap().len(), money::scan_bank(&j2).unwrap().iter().map(|b| b.value).collect::<Vec<_>>());
    }
}

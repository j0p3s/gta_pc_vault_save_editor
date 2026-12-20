// SPDX-License-Identifier: GPL-3.0-only
use gta6_editor::{asav, attrs, jsav::Jsav, slots};

fn main() {
    let slot = slots::find_slots(&slots::saves_dir()).into_iter().last().expect("no slot");
    let raw = std::fs::read(slot.folder.join("0")).unwrap();
    let d = asav::decrypt_save(&raw).unwrap();
    let mut j = Jsav::load(&d.jsav).unwrap();
    println!("slot {} before: {:?}", slot.name, attrs::scan_attrs(&j).unwrap());
    for who in 0..2 {
        for bar in 0..4 {
            attrs::set_bar(&mut j, who, bar, 90).unwrap();
        }
        attrs::raise_skills(&mut j, who, 70).unwrap();
        attrs::fill_meter(&mut j, who).unwrap();
    }
    let new0 = asav::encrypt_save(&j.to_bytes().unwrap(), &raw).unwrap();
    let d2 = asav::decrypt_save(&new0).unwrap();
    let j2 = Jsav::load(&d2.jsav).unwrap();
    println!("after: {:?}", attrs::scan_attrs(&j2).unwrap());
    println!("points health lucia/jason: {:?} {:?}", attrs::bar_points(&j2, 0, 0).unwrap(), attrs::bar_points(&j2, 1, 0).unwrap());
}

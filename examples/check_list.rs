// SPDX-License-Identifier: GPL-3.0-only
use gta6_editor::{asav, checklist, jsav::Jsav};
fn main() {
    let raw = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let d = asav::decrypt_save(&raw).unwrap();
    let mut j = Jsav::load(&d.jsav).unwrap();
    let c = checklist::scan_checklist(&j).unwrap();
    println!("overall {:?}", c.overall);
    for (l, t) in checklist::read_only(&j) { println!("RO {l}: {t}"); }
    for i in &c.items {
        println!("{:<26} w{} pct {:?} cnt {:?}/{:?} edit {}", i.key, i.weight, i.percent, i.counter, i.total, i.editable);
    }
    let before = c.overall;
    let r = checklist::refresh_overall(&mut j).unwrap();
    println!("recomputed {r} stored {before:?}");
    for it in c.items.iter().filter(|i| i.editable) {
        checklist::set_counter(&mut j, it.key, it.max.unwrap()).unwrap();
    }
    let new0 = asav::encrypt_save(&j.to_bytes().unwrap(), &raw).unwrap();
    let j2 = Jsav::load(&asav::decrypt_save(&new0).unwrap().jsav).unwrap();
    let c2 = checklist::scan_checklist(&j2).unwrap();
    println!("after all-complete overall {:?}", c2.overall);
    for i in c2.items.iter().filter(|i| i.editable) {
        println!("{:<20} pct {:?} cnt {:?}", i.key, i.percent, i.counter);
    }
}

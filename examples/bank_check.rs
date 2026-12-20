// SPDX-License-Identifier: GPL-3.0-only
use gta6_editor::{asav, jsav::Jsav, money};
fn main() {
    let raw = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let d = asav::decrypt_save(&raw).unwrap();
    let mut j = Jsav::load(&d.jsav).unwrap();
    let bank = money::scan_bank(&j).unwrap();
    println!("before {bank:?}");
    for b in &bank {
        money::set_bank(&mut j, b, b.value + 1000).unwrap();
    }
    let new0 = asav::encrypt_save(&j.to_bytes().unwrap(), &raw).unwrap();
    let d2 = asav::decrypt_save(&new0).unwrap();
    let j2 = Jsav::load(&d2.jsav).unwrap();
    println!("after  {:?}", money::scan_bank(&j2).unwrap());
}

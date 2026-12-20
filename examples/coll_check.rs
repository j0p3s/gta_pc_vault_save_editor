// SPDX-License-Identifier: GPL-3.0-only
use gta6_editor::{asav, checklist, collectibles::{self, Set}, jsav::Jsav};
fn main() {
    let raw = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let mut j = Jsav::load(&asav::decrypt_save(&raw).unwrap().jsav).unwrap();
    for s in [Set::Magazines, Set::Watches] { println!("{s:?} before {:?}", collectibles::status(&j, s)); }
    let pc = |j: &Jsav| { let c = checklist::scan_checklist(j).unwrap(); (c.overall, c.items.iter().filter(|i| i.key == "magazines" || i.key == "styles").map(|i| i.percent).collect::<Vec<_>>()) };
    println!("before {:?}", pc(&j));
    for s in [Set::Magazines, Set::Watches] { println!("{s:?} marked {:?}", collectibles::mark_found(&mut j, s)); }
    let enc = asav::encrypt_save(&j.to_bytes().unwrap(), &raw).unwrap();
    let j2 = Jsav::load(&asav::decrypt_save(&enc).unwrap().jsav).unwrap();
    for s in [Set::Magazines, Set::Watches] { println!("{s:?} after {:?}", collectibles::status(&j2, s)); }
    println!("after {:?}", pc(&j2));
}

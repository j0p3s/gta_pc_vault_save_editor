// SPDX-License-Identifier: GPL-3.0-only
use gta6_editor::{asav, cheats, jsav::Jsav, slots};

fn main() {
    for slot in slots::find_slots(&slots::saves_dir()) {
        let raw = std::fs::read(slot.folder.join("0")).unwrap();
        let mut j = Jsav::load(&asav::decrypt_save(&raw).unwrap().jsav).unwrap();
        let (rows, story) = cheats::scan(&j).unwrap();
        let unl = rows.iter().filter(|r| r.unlocked).count();
        let done = rows.iter().filter(|r| r.done).count();
        println!("{}: {} cheats, {unl} unlocked, {done} complete, story marker {story}", slot.name, rows.len());
        let want: Vec<u32> = rows.iter().map(|r| r.cheat.unlock).collect();
        let n = cheats::unlock(&mut j, &want, true).unwrap();
        let new0 = asav::encrypt_save(&j.to_bytes().unwrap(), &raw).unwrap();
        let (r2, s2) = cheats::scan(&Jsav::load(&asav::decrypt_save(&new0).unwrap().jsav).unwrap()).unwrap();
        println!("  changed {n}; after: {} unlocked, {} complete, marker {s2}", r2.iter().filter(|r| r.unlocked).count(), r2.iter().filter(|r| r.done).count());
        let n2 = cheats::unlock(&mut Jsav::load(&asav::decrypt_save(&new0).unwrap().jsav).unwrap(), &want, true).unwrap();
        println!("  second run changes {n2}");
    }
}

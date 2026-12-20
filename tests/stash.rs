// SPDX-License-Identifier: GPL-3.0-only
use gta6_editor::{jsav::Jsav, money::*};
use std::fs;

const SP: &str = "fixtures";

fn check(src: &str, exp: &str, new: i64) {
    let mut j = Jsav::load(&fs::read(format!("{SP}/{src}")).unwrap()).unwrap();
    let it = scan_stash(&j).unwrap().remove(0);
    set_stash(&mut j, &it, new).unwrap();
    let want = fs::read(format!("{SP}/{exp}")).unwrap();
    let got = j.to_bytes().unwrap();
    if got != want {
        let p = got.iter().zip(want.iter()).position(|(a, b)| a != b);
        panic!("{exp}: len {} vs {}, first diff {:?}", got.len(), want.len(), p);
    }
}

#[test]
fn stash_matches_save_lab_engine() {
    check("cur/SARC0001.bin", "exp_stash_cur.jsav", 150000);
    check("cur/SARC0001.bin", "exp_stash_cur_down.jsav", 5000);
    check("pairs/888b775/jsav.bin", "exp_stash_888.jsav", 50000);
}

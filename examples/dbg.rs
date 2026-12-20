// SPDX-License-Identifier: GPL-3.0-only
use gta6_editor::asav::*;
use std::fs;
fn main() {
    let raw = fs::read(std::env::args().nth(1).unwrap()).unwrap();
    let d = decrypt_save(&raw).unwrap();
    let r = build_jsav(&d.body).unwrap();
    println!("orig {} rebuilt {}", d.jsav.len(), r.len());
    match d.jsav.iter().zip(r.iter()).position(|(a, b)| a != b) {
        Some(p) => println!("first diff at {p}: orig {:?} rebuilt {:?}", &d.jsav[p.saturating_sub(4)..p + 12], &r[p.saturating_sub(4)..p + 12]),
        None => println!("same prefix"),
    }
}

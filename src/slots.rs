// SPDX-License-Identifier: GPL-3.0-only
//! Finding the game's save slots, backing them up and installing an edited slot.
use crate::asav::patch_index;
use std::path::{Path, PathBuf};
use std::{fs, io};

pub fn saves_dir() -> PathBuf {
    PathBuf::from(std::env::var("APPDATA").unwrap_or_default()).join("app.skuza.vodka/data/7952987A/saves")
}

pub fn backups_dir() -> PathBuf {
    PathBuf::from(std::env::var("USERPROFILE").unwrap_or_default()).join("Documents/gta6-save-backups")
}

#[derive(Clone, Debug)]
pub struct Slot {
    pub name: String,
    pub folder: PathBuf,
    pub version: u32,
}

fn dirs(p: &Path) -> Vec<PathBuf> {
    fs::read_dir(p).map(|r| r.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default()
}

/// Highest version folder of every SARC slot under `saves`.
pub fn find_slots(saves: &Path) -> Vec<Slot> {
    let mut best: Vec<Slot> = vec![];
    for a in dirs(saves) {
        for b in dirs(&a) {
            for slot in dirs(&b) {
                let sname = slot.file_name().unwrap().to_string_lossy().to_string();
                if !sname.starts_with("SARC") {
                    continue;
                }
                let name = sname.split('~').next().unwrap().to_string();
                for v in dirs(&slot) {
                    let Some(n) = v.file_name().unwrap().to_string_lossy().strip_prefix('v').and_then(|n| n.parse::<u32>().ok()) else { continue };
                    if !v.join("0").is_file() {
                        continue;
                    }
                    match best.iter_mut().find(|s| s.name == name) {
                        Some(s) if s.version >= n => {}
                        Some(s) => *s = Slot { name: name.clone(), folder: v.clone(), version: n },
                        None => best.push(Slot { name: name.clone(), folder: v.clone(), version: n }),
                    }
                }
            }
        }
    }
    best.sort_by(|a, b| a.name.cmp(&b.name));
    best
}

fn copy_dir(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for e in fs::read_dir(from)? {
        let e = e?;
        let t = to.join(e.file_name());
        if e.path().is_dir() { copy_dir(&e.path(), &t)? } else { fs::copy(e.path(), t)?; }
    }
    Ok(())
}

/// True while the game or launcher is running (they rewrite the slot on their own).
pub fn game_running() -> bool {
    let out = std::process::Command::new("tasklist").args(["/FO", "CSV", "/NH"]).output();
    let text = out.map(|o| String::from_utf8_lossy(&o.stdout).to_lowercase()).unwrap_or_default();
    ["game_scarlett_master.exe", "vodka-launcher.exe"].iter().any(|n| text.contains(n))
}

/// Writes `new0` (and the matching index) into the slot after backing it up. `loaded0` is the file `0`
/// the edit started from: refuses when the game has saved the slot again since.
pub fn install(slot: &Slot, loaded0: &[u8], new0: &[u8]) -> Result<PathBuf, String> {
    let cur = fs::read(slot.folder.join("0")).map_err(|e| e.to_string())?;
    if cur != loaded0 {
        return Err("the game saved this slot again since you loaded it; load it again".into());
    }
    let index = patch_index(&fs::read(slot.folder.join("1")).map_err(|e| e.to_string())?, loaded0, new0)?;
    let backup = backup_slot(slot)?;
    fs::write(slot.folder.join("0"), new0).map_err(|e| e.to_string())?;
    fs::write(slot.folder.join("1"), index).map_err(|e| e.to_string())?;
    Ok(backup)
}

/// Copies the slot's current version folder into the backups folder.
pub fn backup_slot(slot: &Slot) -> Result<PathBuf, String> {
    let stamp = std::process::Command::new("cmd")
        .args(["/C", "echo %date:~-4%%date:~3,2%%date:~0,2%-%time:~0,2%%time:~3,2%%time:~6,2%"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().replace(' ', "0"))
        .unwrap_or_else(|_| "backup".into());
    let backup = backups_dir().join(format!("{}-{stamp}", slot.name));
    copy_dir(&slot.folder, &backup).map_err(|e| format!("backup failed: {e}"))?;
    Ok(backup)
}

#[derive(Clone, Debug)]
pub struct Backup {
    pub name: String,
    pub path: PathBuf,
}

/// Backups of a slot, newest first.
pub fn list_backups(slot_name: &str) -> Vec<Backup> {
    let mut v: Vec<Backup> = dirs(&backups_dir())
        .into_iter()
        .filter(|p| p.join("0").is_file() && p.join("1").is_file())
        .map(|p| Backup { name: p.file_name().unwrap().to_string_lossy().to_string(), path: p })
        .filter(|b| b.name.starts_with(&format!("{slot_name}-")))
        .collect();
    v.sort_by(|a, b| b.name.cmp(&a.name));
    v
}

/// Puts a backup's `0` and `1` back into the slot (the current state is backed up first).
pub fn restore(slot: &Slot, b: &Backup) -> Result<PathBuf, String> {
    let safety = backup_slot(slot)?;
    for f in ["0", "1"] {
        fs::copy(b.path.join(f), slot.folder.join(f)).map_err(|e| e.to_string())?;
    }
    Ok(safety)
}

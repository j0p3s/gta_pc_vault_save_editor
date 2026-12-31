// SPDX-License-Identifier: GPL-3.0-only
//! In-app updater: asks GitHub for the latest release, downloads the new exe with Windows' own
//! curl, checks it against the release's SHA-256 file and swaps it in place of the running exe.
//! The checksum catches a damaged download. It does not protect against a taken-over account,
//! since both files come from the same release.
use std::path::{Path, PathBuf};
use std::process::Command;

const REPO: &str = "j0p3s/gta_pc_vault_save_editor";
pub const ASSET: &str = "VaultSaveEditor-windows-x64.exe";

/// "v3.1.0" or "3.1.0" as numbers. Anything else is rejected, so a tag can safely go into a URL.
fn parse(v: &str) -> Option<[u32; 3]> {
    let mut it = v.strip_prefix('v').unwrap_or(v).split('.').map(|p| p.parse::<u32>().ok());
    let out = [it.next()??, it.next()??, it.next()??];
    it.next().is_none().then_some(out)
}

fn curl(url: &str) -> Result<Vec<u8>, String> {
    // full path: a curl.exe lying next to the editor must not be picked up
    let exe = PathBuf::from(std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into())).join("System32\\curl.exe");
    let mut c = Command::new(exe);
    c.args(["-fsSL", "--proto", "=https", "--proto-redir", "=https", "--max-time", "300", "-A", "vault-save-editor", url]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // no console window
    }
    let out = c.output().map_err(|e| format!("cannot run curl: {e}"))?;
    if !out.status.success() {
        return Err(format!("download failed: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(out.stdout)
}

/// The latest released version, if it is newer than `current`.
pub fn check(current: &str) -> Result<Option<String>, String> {
    let body = curl(&format!("https://api.github.com/repos/{REPO}/releases/latest"))?;
    let v: serde_json::Value = serde_json::from_slice(&body).map_err(|e| e.to_string())?;
    let tag = v["tag_name"].as_str().ok_or("GitHub sent no version")?;
    let new = parse(tag).ok_or_else(|| format!("unexpected version \"{tag}\""))?;
    let old = parse(current).ok_or("bad current version")?;
    Ok((new > old).then(|| format!("{}.{}.{}", new[0], new[1], new[2])))
}

/// Downloads the exe of release `version` and verifies it against its `.sha256` file.
pub fn download(version: &str) -> Result<Vec<u8>, String> {
    parse(version).ok_or("bad version")?;
    let url = format!("https://github.com/{REPO}/releases/download/v{version}/{ASSET}");
    let sum = curl(&format!("{url}.sha256"))?;
    let exe = curl(&url)?;
    let want = String::from_utf8_lossy(&sum).split_whitespace().next().unwrap_or("").to_ascii_lowercase();
    let got: String = crate::asav::sha256(&exe).iter().map(|b| format!("{b:02x}")).collect();
    if want != got {
        return Err("the download does not match its SHA-256; nothing was changed".into());
    }
    Ok(exe)
}

/// Puts `bytes` where `exe` is. A running exe cannot be overwritten on Windows, but it can be
/// renamed: it is moved to `.old`, and restored if the new file cannot take its place.
pub fn swap(exe: &Path, bytes: &[u8]) -> Result<(), String> {
    let (new, old) = (exe.with_extension("new"), exe.with_extension("old"));
    let err = |e: std::io::Error| format!("cannot replace {}: {e}", exe.display());
    std::fs::write(&new, bytes).map_err(err)?;
    let _ = std::fs::remove_file(&old);
    std::fs::rename(exe, &old).map_err(err)?;
    if let Err(e) = std::fs::rename(&new, exe) {
        let _ = std::fs::rename(&old, exe);
        return Err(err(e));
    }
    Ok(())
}

/// Removes what an earlier update left behind.
pub fn cleanup() {
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::fs::remove_file(exe.with_extension("old"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert!(parse("v3.10.0") > parse("3.9.9"));
        assert_eq!(parse("3.1"), None);
        assert_eq!(parse("3.1.0/../x"), None);
    }

    #[test]
    fn hash_and_swap() {
        let hex: String = crate::asav::sha256(b"abc").iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(hex, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let dir = std::env::temp_dir().join(format!("vse-swap-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("app.exe");
        std::fs::write(&exe, b"one").unwrap();
        swap(&exe, b"two").unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"two");
        assert_eq!(std::fs::read(dir.join("app.old")).unwrap(), b"one");
        std::fs::remove_dir_all(dir).unwrap();
    }
}

# Vault Save Editor

A save editor for GTA VI PC saves (tested with the vodka launcher 0.7.3), written in Rust. It is a single
`.exe` with a GUI (egui). No third-party tools are needed.

> Based on Save Garage by NotHGM (https://github.com/NotHGM/save-garage)
>
> **Vault Save Editor is a modified version of Save Garage, not the official one.** NotHGM does not make, check or support it.
> It is not made, approved or endorsed by Rockstar Games or Take-Two Interactive.

## What it edits

Each feature is tagged by how far it has been checked.

| Feature | Status |
| --- | --- |
| Cash wallet, safehouse stash, Family Savings | confirmed in game |
| BuckMe checking (shared by both characters), including an empty account | ported, untested |
| Checklist counters (stunts, challenges, activities, fencing, ...) | confirmed in game |
| Attributes: capacity bars, skills (raise only), special meter | confirmed in game |
| Cheats unlock | confirmed in game |
| Weight, vest removal | confirmed in game |
| Strength / cardio / focus levels, vest wear | ported, untested |
| Saved outfits and wardrobe grant | ported, untested |
| Raw stats editor with search | ported, untested |
| Collectibles: magazines, books and comics, luxury watches, collectible cards, basketball hoops | ported, untested |
| Collectibles: gold doubloons, meteorites, library book swaps | ported, experimental |

Shown read-only in the Checklist tab: story completion (rebuilt by the game from mission records), and the lines that
have no known counter (WAiNK, flamingos/playlists) or no editable item data (underwater, tattoos
and hairstyles).

"Untested" means the code runs on real saves and passes the tests below, but nobody has checked the result in game yet.
Experimental features copy what the reference marks experimental. Please try them on a backup and report back.

## Safety

* Using a cheat in game stops you from saving and turns off other features. Unlocking cheats here only makes them available. Save and back up before you use one.
* Every install first copies the slot to `Documents\gta6-save-backups`; the Backups tab restores one.
* Install refuses while the game or launcher runs, or if the slot changed since you loaded it.
* Edits patch the save in place and keep the rest of the file byte for byte.
* Close the game and the launcher before installing. Use at your own risk: editing saves can corrupt them.

## Use

1. Download or build `vault-save-editor.exe` and run it.
2. Pick a slot on the left (manual saves and autosaves are separate files) and press **Load slot**.
3. Change things in the tabs. The sidebar shows how many edits are pending per tab.
4. Press **Install N changes**, then load the game.

Export: **Backups > Save unencrypted copy** writes the selected slot's decrypted data (JSAV) to
`Documents\gta6-save-exports`, for inspecting or comparing saves. It holds the save as it is on disk, without
pending edits. The game cannot load it, and the editor cannot import it.

Updates: open **About** and press **Check for updates**. The editor contacts github.com only then, checks the
download against the release's SHA-256 and restarts.

## Build

```
cargo build --release
```

The exe is `target/release/vault-save-editor.exe`.

Release builds set `RUSTFLAGS=--remap-path-prefix=%USERPROFILE%=~` so the exe does not carry the builder's user name.

## Tests

```
cargo test --release
```

The tests need private fixtures in `fixtures/` (real saves and expected outputs from the Python engine). They are
gitignored, so the tests fail without them; regenerate them from your own saves.

## Format notes

See [HANDOFF.md](HANDOFF.md) for the save format (ASAV container, JSAV sections, index checksum), the module layout
and what is still open.

## Credits

* [Save Garage](https://github.com/NotHGM/save-garage) by NotHGM (GPL v3 with additional terms): the reverse
  engineering and the Python engine this project ports. See [NOTICE](NOTICE).
* gta6-save-editor by CoreyLyu76, GTA-VI-61-CheatCodes-Unlocker by EizoVoid (cheat mapping), and the other projects
  Save Garage credits in its CREDITS.md.

## License

GNU General Public License version 3 only, with the additional terms of Save Garage's NOTICE for the material ported
from it. See [LICENSE](LICENSE) and [NOTICE](NOTICE). Rockstar's and Take-Two's trademarks and game content stay
theirs.

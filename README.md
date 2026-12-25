# loc-patcher

Indonesian translation patchers for PC games.

Each game is a standalone binary that applies the translation, backs up modified files, and lets you restore the original game or edit the translation text directly.

## Games

| Game | Package | Nexus Mods |
| :--- | :--- | :--- |
| Absolum | `adapter-absolum` | — |
| Bramble: The Mountain King | `adapter-bramble` | [Mod #9](https://www.nexusmods.com/bramblethemountainking/mods/9) |
| Cult of the Lamb | `adapter-cult-of-the-lamb` | — |
| Unravel Two | `adapter-unravel-two` | — |

## Build

```bash
cargo build --release -p adapter-bramble
```

Cross-compile Windows from Linux (requires `cargo-xwin`):

```bash
cargo xwin build --release -p adapter-bramble --target x86_64-pc-windows-msvc
```

CLI usage:

```bash
./adapter-bramble --install "/path/to/game"
./adapter-bramble --restore "/path/to/game"
```

## Notes

- No original game files are included in this repo.
- Backups are saved as `.bak` before modifying game files.
- No network access or telemetry.
- Translations were made with AI assistance and reviewed manually for Indonesian phrasing.

## License

MIT — [wdsfgd](https://github.com/wdsfgd) / [CIJEE](https://www.nexusmods.com/profile/CIJEE)

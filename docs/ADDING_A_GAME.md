# Adding a New Game Adapter

Every game is implemented as an independent crate under `crates/adapter-<game>/` implementing `patcher_core::GameAdapter`.

## 1. Create the crate

```text
crates/adapter-<game>/
├── Cargo.toml
├── README.md                 # Included automatically in GitHub release zips
├── data/
│   ├── cover.jpg             # ~240x320 cover art (optional; use non-copyrighted art)
│   └── id.json.deflate       # Raw deflate (wbits=-15) of {"key": "target"} JSON
└── src/
    ├── main.rs               # Implements GameAdapter + --install / --restore CLI
    └── patcher.rs            # Format-specific read/patch/restore logic + unit tests
```

Register `"crates/adapter-<game>"` in the root `Cargo.toml` `workspace.members`.

## 2. Rules for Adapters

1. **No original game assets in the repo** — store only your translation map (`id -> target`), patching logic, and (if a binary format requires hashes) a minimal structural manifest with zero original prose.
2. **Non-destructive backups** — back up every modified game file as `.bak` before writing, and remove/restore everything in `restore_backup`.
3. **Accept custom JSON** — the **Edit Translation** flow writes the embedded JSON next to the executable so users can tweak strings and re-install immediately.
4. **Add unit tests** — test archive/checksum math and a round-trip rebuild against synthetic or structural inputs without requiring the game installed.
5. **CLI parity** — support `--install <game_dir> [custom.json]` and `--restore <game_dir>` for headless verification.

## 3. Release Naming

Update `.github/workflows/release.yml` only if your crate uses a non-standard binary name. Otherwise, pushing a tag matching `<game>-v<version>` (where the crate is `adapter-<game>`) automatically builds and publishes Windows and Linux release archives with SHA-256 checksums.

# loc-patcher

Standalone, cross-platform Rust + [Slint](https://slint.dev/) GUI patchers for **Indonesian game localizations**.

Each game lives in its own lightweight adapter crate on top of `patcher-core` — no runtime dependencies, no network calls, non-destructive backups, and full support for user-edited translations.

---

## Supported Games

| Game | Crate | Engine / Format | Status |
| :--- | :--- | :--- | :--- |
| **Absolum** | `adapter-absolum` | `data/bigfile` (protobuf entries) | Ready |
| **Bramble: The Mountain King** | `adapter-bramble` | Unreal Engine 4.27 (`Game.locres` v3 + V11 `_P.pak`) | Ready ([Nexus Mods](https://www.nexusmods.com/bramblethemountainking/mods/9)) |
| **Cult of the Lamb** | `adapter-cult-of-the-lamb` | Unity (I2 Localization assets) | Ready |
| **Unravel Two** | `adapter-unravel-two` | PhyreEngine fork (`Data.kit` + chunked LZ4) | Ready |

## Key Features

- **Single self-contained binary** — zero Python, .NET, or external archivers required at runtime.
- **Multilingual GUI** — Indonesian (default), English, and Simplified Chinese (`ID` / `EN` / `中文`).
- **Edit Translation** — exports the embedded translation JSON next to the executable, opens your editor, and rebuilds directly from your edits on the next install.
- **Non-destructive backup & restore** — backs up modified game files (`.bak`) and restores cleanly via GUI or `--restore`.
- **CLI & GUI modes** — supports `--install <game_dir> [custom.json]` and `--restore <game_dir>` for scripting and verification.
- **Offline & private** — no telemetry, no analytics, no HTTP requests.

## Repository Layout

```text
loc-patcher/
├── .github/
│   ├── ISSUE_TEMPLATE/         # Structured bug & translation-fix forms
│   └── workflows/
│       ├── ci.yml              # fmt, clippy, unit tests, Linux & Windows builds
│       └── release.yml         # Tag-triggered builds with SHA-256 checksums
├── crates/
│   ├── patcher-core/           # Shared Slint UI, i18n, async worker, deflate loader
│   ├── adapter-absolum/
│   ├── adapter-bramble/
│   ├── adapter-cult-of-the-lamb/
│   └── adapter-unravel-two/
├── docs/
│   ├── ADDING_A_GAME.md        # Step-by-step guide for new game adapters
│   └── SECURITY.md             # Integrity, backups, and Nexus Mods review notes
├── CHANGELOG.md
├── CONTRIBUTING.md
└── LICENSE                     # MIT
```

## Building from Source

### Prerequisites
- Rust stable toolchain (edition 2024)
- On Linux: standard GUI/fontconfig development headers (`fontconfig`, `freetype`, `libxkbcommon`)
- For cross-compiling Windows from Linux: [`cargo-xwin`](https://github.com/rust-cross/cargo-xwin)

### Commands

```bash
# Run tests across the workspace
cargo test

# Build a specific game patcher (Linux / native OS)
cargo build --release -p adapter-bramble

# Cross-compile for Windows x64 (from Linux)
cargo xwin build --release -p adapter-bramble --target x86_64-pc-windows-msvc

# Run headless CLI install / restore
./target/release/adapter-bramble --install "/path/to/game"
./target/release/adapter-bramble --restore "/path/to/game"
```

## Creating a Release

Releases are per-game and automated via GitHub Actions using the tag format `<game>-v<version>`:

```bash
git tag bramble-v1.0.0
git push origin bramble-v1.0.0
```

GitHub Actions natively builds Windows (`x86_64-pc-windows-msvc`) and Linux (`x86_64-unknown-linux-gnu`), packages each archive with its `README.md`, generates `SHA256SUMS.txt`, and publishes a GitHub Release.

## Legal & Copyright

This repository **does not** distribute original game binaries, copyrighted game archives, or extracted original game scripts. Each adapter only contains Rust patching logic, structural hashes/identifiers where required to rebuild formats, and fan-made Indonesian translation strings.

## Credits & AI Disclosure

- Author: **wdsfgd / CIJEE**
- GitHub: [https://github.com/wdsfgd](https://github.com/wdsfgd)
- Nexus Mods: [https://www.nexusmods.com/profile/CIJEE](https://www.nexusmods.com/profile/CIJEE)
- Translations are produced with AI/LLM assistance (e.g. Gemini 4 Helium for *Bramble: The Mountain King*) combined with glossary enforcement and Indonesian LQA review.

## License

Released under the [MIT License](LICENSE).

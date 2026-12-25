# Contributing

Contributions are welcome — especially Indonesian translation fixes, bug reports, and new game adapters.

## Translation Fixes

1. Open an issue using the **Translation Fix** template (or edit the adapter's translation data and open a PR).
2. Keep placeholders (`{Key}`, `{0}`, `%s`, `<tags>`), quotes, and line breaks intact.
3. Prefer natural, gamer-friendly Indonesian:
   - Use imperative root verbs for UI buttons (`Simpan`, `Buka`, `Terapkan`, `Lanjut`).
   - Avoid corporate `Anda`, sentence-initial `Apakah`, and Jakarta street slang (`gua`/`gue`/`lu`) unless the character genuinely calls for it.

## Code Changes

1. Run formatting and checks before opening a PR:
   ```bash
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets
   cargo test --workspace
   ```
2. **Never commit copyrighted game files** (`.pak`, `.exe`, `.locres`, original game scripts, or official extracted assets).
3. Every adapter must create a `.bak` backup before modifying any existing game file and support restoring it cleanly.
4. Keep runtime behavior strictly offline — no network calls, telemetry, or external binary downloads.

## Adding a New Game

See [docs/ADDING_A_GAME.md](docs/ADDING_A_GAME.md).

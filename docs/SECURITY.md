# Security & Integrity Policy

## Guarantees

Every patcher built from this repository:

- **Runs 100% offline** — no HTTP clients, no telemetry, no update checks, no remote downloads.
- **Uses pure Rust + Slint** — no shell injection, no dropped scripts, no external executables executed at runtime (except launching the user's own text editor when clicking **Edit Translation**).
- **Is non-destructive** — backs up modified game files to `.bak` and supports full restoration via **Restore** / `--restore`.
- **Contains no original game binaries** — only Rust patching logic, minimal structural manifests (hashes/keys where needed), and fan-made Indonesian translations.

## Why Antivirus / Nexus Mods May Flag Compiled Patchers

Windows executables produced with Rust cross-compilation (`windows_subsystem = "windows"`) that are unsigned and modify game files (for example, `adapter-bramble` toggles a 2-byte `bSigned` check in `Bramble_TMK-Win64-Shipping.exe` so an unsigned `_P.pak` translation archive can load) can trigger heuristic false positives or automated quarantine.

To make every release fully auditable:

- All release binaries are built natively from public source via [GitHub Actions](../.github/workflows/release.yml).
- Every release ships with `SHA256SUMS.txt`.
- You can reproduce any build locally with:
  ```bash
  cargo build --release -p adapter-<game>
  ```

## Reporting a Vulnerability

If you discover a security or file-safety bug (such as path traversal or broken backup restoration), please open an issue without posting private keys or game binaries.

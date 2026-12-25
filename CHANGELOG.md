# Changelog

All notable changes to `loc-patcher` are documented here. Individual game releases use tags in the format `<game>-v<version>`.

## Unreleased

### Changed
- `patcher-core`: renamed the **Edit JSON** button to **Edit Translasi** (ID), **Edit Translation** (EN), and **编辑翻译** (ZH-CN) for clearer UX.
- `adapter-bramble`: removed embedded `Game.locres.orig` and original English prose; now rebuilds LocRes v3 purely from a structural hash manifest (`locres_manifest.json`) and `{id: target}` translation map.
- `adapter-bramble`: added unit tests for SHA-1, UE4 `Fnv64BugFix` path hashing, LocRes v3 + V11 `.pak` rebuilding, and JSON parsing.
- Repository: added GitHub Actions CI & per-game release workflows, issue/PR templates, contribution guide, and documentation.

### Added
- `adapter-bramble` (`Bramble: The Mountain King`, UE 4.27) — LocRes v3 + V11 `_P.pak` patcher with automatic backup and restore of the 2-byte `bSigned` check.
- `adapter-unravel-two` (`Unravel Two`, PhyreEngine fork `Data.kit` + chunked LZ4).
- `adapter-cult-of-the-lamb` (`Cult of the Lamb`, Unity I2 Localization).
- `adapter-absolum` (`Absolum`, `data/bigfile`).

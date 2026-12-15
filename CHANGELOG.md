# Changelog

## 0.2.0

- New offline resource audit: largest resources, identical resource groups by SHA-256, repeated uncompressed bytes, exportable TXT without touching the project.
- New offline project comparison: SHA-256 of decompressed file contents, counts of additions/deletions/changes, structure metrics, exportable non-overwriting TXT report.
- CI: use temporary app-scoped HKLM policy on disposable GitHub-hosted runners to address WebView2 Runtime 150+ elevation behavior; remove policy in finally. Release binaries keep debugging disabled.
- Native Rust archive inspector: rejects case-insensitive duplicate paths, file/directory collisions, unsafe Windows filenames and non-regular input files.
- Added corruption/CRC and path-collision regression tests.
- Native desktop close confirmation (does not silently discard edits) and About menu.
- Release gate: actual installed WebView2 editor must initialize offline and pass project edit / ELPX save / reopen smoke test, in addition to Rust tests, install and checksum.
- Release assets are immutable by policy: a published version is never overwritten.
- This is a limited-scope desktop port; the original web editor, iDevices and export engine remain upstream JavaScript/TypeScript. Full parity, native save adapter, Authenticode and signed automatic updates remain future work.

## 0.1.0 experimental

- Tauri desktop shell, native project inspection, complete archive verification and non-overwriting backups.

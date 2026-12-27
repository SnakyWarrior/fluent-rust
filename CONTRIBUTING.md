# Contributing to Fluent Rust

- One fix or one feature per pull request, built and tested.
- The aim is Windows 11's own look and behaviour. Say what you compared with: the real thing on your screen, or WinUI's source.
- Closed Windows binaries are not taken apart here, and code from them is not accepted.
- Code is formatted by hand: do not run `cargo fmt`. Match the lines around yours. New source files stay under 300 lines ([ADR-0001](docs/adr/0001-module-size-and-structure.md)).
- Texts the user sees go through `t!` / `tf!` in `common/`.

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build-all.ps1   # everything, the installer last
powershell -ExecutionPolicy Bypass -File scripts\check.ps1       # linter and tests
```

Notes on every part are in [AGENTS.md](AGENTS.md) and `docs/agents/`.

A change that is not about the Windows 11 look may belong in [WinRust](https://github.com/HuhDept/WinRust), which this project is based on. Follow its own rules there.
